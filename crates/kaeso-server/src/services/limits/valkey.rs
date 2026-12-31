use std::collections::{BTreeMap, HashMap};
use std::ops::Deref;
use std::sync::Arc;
use std::time::Duration;

use futures::future::BoxFuture;
use kaeso_core::limits::counters::{Admit, Admitting, Charging as Charge, Dropped, Window};
use kaeso_core::limits::{Limit, Past, Since};
use kaeso_store::pg::limits as store;
use kaeso_store::valkey::Valkey;
use redis::Script;
use sqlx::PgPool;
use time::OffsetDateTime;
use uuid::Uuid;

use super::counters::{Counted, Counters, Finishing};
use super::others::{self, Heard, Others};
use super::{LimitsError, flights, is_rebuilt, ttl, units_used};
use crate::services::usage;

pub type Rebuilds = flights::Flights<LimitsError>;

// A finishing request adds its usage to the in-memory batch and then charges the counters, which
// add nothing to a counter that is missing. A rebuild reads the batch and then sets the counter.
// Run between those two steps, a rebuild would miss the request (read before the add, set after
// the charge found nothing) or count it twice (read after the add, set before the charge). The
// two steps hold this gate shared, and a rebuild's read and set hold it alone, so a rebuild sees
// either both steps or neither.
#[derive(Debug, Default)]
pub struct Charging(tokio::sync::RwLock<()>);

impl Charging {
    pub async fn finishing(&self) -> tokio::sync::RwLockReadGuard<'_, ()> {
        self.0.read().await
    }

    async fn rebuilding(&self) -> tokio::sync::RwLockWriteGuard<'_, ()> {
        self.0.write().await
    }
}

pub(super) const VALKEY_DEADLINE: Duration = Duration::from_secs(2);

// How long a rebuild waits for its turn at the charging gate: longer than the rebuilds of a day's
// first moment take one after another, and no more than a few of them that Valkey leaves hanging.
const GATE_DEADLINE: Duration = Duration::from_secs(10);

// A limit's open reservations live in `<holds>:f` (expiry by request) and `<holds>:r` (amount by
// request), under `Limit::holds`, which stays when the limit's scope and so its counter change;
// `<holds>:j` names those that started videos or image generations still being made.
// `#held` and `#n` in `:r` keep their total and count, and `#jobheld` and `#jobs` those of the
// jobs, so an admission costs the same with 5 or 5,000 streams open; a count that disagrees with
// `:f`, as while an older release still writes, or a total a minute old is summed again from the
// reservations themselves. A rolling limit also keeps, in `:s`, what the reservations of each UTC
// hour hold, and in `:q` each one's hour, so those of an hour the window has left stop counting.
const RELEASE: &str = r"
local function unhour(key, req, amount)
  local hour = redis.call('HGET', key .. ':q', req)
  if hour then
    redis.call('HINCRBY', key .. ':s', 'h' .. hour, -amount)
    redis.call('HDEL', key .. ':q', req)
  end
end
local function release(key, req)
  local r = key .. ':r'
  local amount = tonumber(redis.call('HGET', r, req) or '0')
  unhour(key, req, amount)
  if redis.call('ZREM', key .. ':f', req) == 1 and redis.call('HEXISTS', r, '#n') == 1 then
    redis.call('HINCRBY', r, '#held', -amount)
    if redis.call('HINCRBY', r, '#n', -1) <= 0 then
      redis.call('HDEL', r, '#held', '#n', '#at', '#jobs', '#jobheld')
    end
  end
  redis.call('HDEL', r, req)
  if redis.call('SREM', key .. ':j', req) == 1 and redis.call('HEXISTS', r, '#jobs') == 1 then
    redis.call('HINCRBY', r, '#jobs', -1)
    redis.call('HINCRBY', r, '#jobheld', -amount)
  end
end
";

// `KEYS` holds each limit's counter, then each limit's holds.
const ADMIT: &str = r"
local now = tonumber(ARGV[1])
local req = ARGV[2]
local ttl = tonumber(ARGV[#ARGV])
-- With a session gate, its key comes last and ARGV ends with the day's cap, the session and 1.
local gate = tonumber(ARGV[#ARGV - 1])
local limits = (#KEYS - gate) / 2
local opens = false
if gate == 1 then
  local set = KEYS[#KEYS]
  if redis.call('SISMEMBER', set, ARGV[#ARGV - 2]) == 0 then
    if redis.call('SCARD', set) >= tonumber(ARGV[#ARGV - 3]) then return {6} end
    opens = true
  end
end
local missing = {}
local own = {}
local used = {}
local resets = {}
local function flying(key)
  local f = key .. ':f'
  local r = key .. ':r'
  local kept = redis.call('HMGET', r, '#held', '#n', '#at', '#jobs', '#jobheld')
  local held = tonumber(kept[1] or '0')
  local counted = tonumber(kept[2] or '-1')
  local summed = tonumber(kept[3] or '0')
  local jobs = tonumber(kept[4] or '-1')
  local by_jobs = tonumber(kept[5] or '0')
  local gone = redis.call('ZRANGEBYSCORE', f, '-inf', now)
  for _, id in ipairs(gone) do
    local amount = tonumber(redis.call('HGET', r, id) or '0')
    unhour(key, id, amount)
    held = held - amount
    redis.call('HDEL', r, id)
    if redis.call('SREM', key .. ':j', id) == 1 then
      jobs = jobs - 1
      by_jobs = by_jobs - amount
    end
  end
  if #gone > 0 then
    redis.call('ZREMRANGEBYSCORE', f, '-inf', now)
    counted = counted - #gone
  end
  local n = redis.call('ZCARD', f)
  local stale = n ~= counted or held < 0 or summed + 60 <= now
  if stale then
    held = 0
    if n > 0 then
      for _, id in ipairs(redis.call('ZRANGE', f, 0, -1)) do
        held = held + tonumber(redis.call('HGET', r, id) or '0')
      end
    end
    summed = now
  end
  if stale or jobs < 0 or by_jobs < 0 then
    jobs, by_jobs = 0, 0
    for _, id in ipairs(redis.call('SMEMBERS', key .. ':j')) do
      if redis.call('ZSCORE', f, id) then
        jobs = jobs + 1
        by_jobs = by_jobs + tonumber(redis.call('HGET', r, id) or '0')
      else
        redis.call('SREM', key .. ':j', id)
      end
    end
  end
  if n > 0 then
    local now_kept = {held, n, summed, jobs, by_jobs}
    local same = true
    for j = 1, 5 do
      if tonumber(kept[j]) ~= now_kept[j] then same = false end
    end
    if not same then
      redis.call('HSET', r, '#held', held, '#n', n, '#at', summed, '#jobs', jobs, '#jobheld', by_jobs)
      if redis.call('TTL', r) == -1 then redis.call('EXPIRE', r, ttl) end
    end
  elseif kept[1] or kept[2] or kept[3] or kept[4] or kept[5] then
    redis.call('HDEL', r, '#held', '#n', '#at', '#jobs', '#jobheld')
  end
  return n, held, jobs, by_jobs
end
-- What the reservations of hours before `from` still hold; hours nothing holds are dropped.
local function aged(key, from)
  local s = key .. ':s'
  local sum = 0
  local fields = redis.call('HGETALL', s)
  for j = 1, #fields, 2 do
    local v = tonumber(fields[j + 1])
    if v <= 0 then
      redis.call('HDEL', s, fields[j])
    elseif tonumber(string.sub(fields[j], 2)) < from then
      sum = sum + v
    end
  end
  return sum
end
-- A rolling budget's fields: `b<hour>` what each UTC hour used, `c<hour>` its requests, `a` the
-- average a request used when it was built. Hours before the window's first are dropped.
local function rolling(key, from)
  local v, count, oldest, avg = 0, 0, nil, 0
  local fields = redis.call('HGETALL', key)
  for j = 1, #fields, 2 do
    local f = fields[j]
    local tag = string.sub(f, 1, 1)
    if f == 'a' then
      avg = tonumber(fields[j + 1])
    elseif tag == 'b' or tag == 'c' then
      local hour = tonumber(string.sub(f, 2))
      if hour < from then
        redis.call('HDEL', key, f)
      elseif tag == 'b' then
        v = v + tonumber(fields[j + 1])
        if tonumber(fields[j + 1]) > 0 and (oldest == nil or hour < oldest) then oldest = hour end
      else
        count = count + tonumber(fields[j + 1])
      end
    end
  end
  return v, count, oldest, avg
end
for i = 1, limits do
  local b = 3 + (i - 1) * 6
  local t = tonumber(ARGV[b])
  local units = tonumber(ARGV[b + 1])
  local enforced = ARGV[b + 2] == '1'
  local reserve = tonumber(ARGV[b + 3])
  local bounded = ARGV[b + 4] == '1'
  local key = KEYS[i]
  local holds = KEYS[limits + i]
  if t == 1 or t == 2 then
    local fields = redis.call('HGETALL', key)
    local sum = 0
    local oldest = nil
    for j = 1, #fields, 2 do
      local sec = tonumber(fields[j])
      if sec <= now - 60 then
        redis.call('HDEL', key, fields[j])
      else
        sum = sum + tonumber(fields[j + 1])
        if oldest == nil or sec < oldest then oldest = sec end
      end
    end
    local retry = 1
    if oldest ~= nil then retry = math.max(oldest + 60 - now, 1) end
    if enforced and sum >= units then return {1, i, retry} end
    -- A request rate counts this request below, so it is used already.
    if t == 1 then
      used[i] = sum + 1
      if oldest == nil then resets[i] = 60 else resets[i] = retry end
    else
      used[i] = sum
      if oldest == nil then resets[i] = 60 else resets[i] = retry end
    end
    if t == 2 then
      if bounded and sum + reserve > units then
        if reserve > units then return {4, i} end
        return {1, i, retry}
      end
      local n, held = flying(holds)
      if n > 0 and sum + held + reserve > units then return {3, i} end
      own[i] = reserve
    end
  elseif t == 4 then
    local from = tonumber(ARGV[b + 5])
    if redis.call('HEXISTS', key, 'a') == 0 then
      table.insert(missing, i)
    else
      local v, count, oldest, avg = rolling(key, from)
      -- The oldest hour leaves the window once as many hours have passed as it holds.
      local span = now - now % 3600 + 3600 - from
      if oldest == nil then resets[i] = span else resets[i] = math.max(oldest + span - now, 1) end
      used[i] = v
      if enforced then
        if v >= units then return {1, i, resets[i]} end
        if count > 0 then avg = math.ceil(v / count) end
        local mine = math.max(avg, reserve)
        -- What doesn't fit now may once older hours leave, unless it exceeds the whole budget.
        if bounded and v + reserve > units then
          if reserve > units then return {4, i} end
          return {1, i, resets[i]}
        end
        local n, held, jobs, by_jobs = flying(holds)
        held = math.max(held - aged(holds, from), 0)
        by_jobs = math.min(by_jobs, held)
        if n > 0 then
          if not bounded and avg <= 0 and n > jobs then return {3, i} end
          if v + held + mine > units then
            if v + held - by_jobs + mine <= units then return {5, i} end
            return {3, i}
          end
        end
        own[i] = mine
      end
    end
  elseif t == 6 then
    local started = redis.call('HGET', key, 's')
    if started then
      used[i] = now - tonumber(started)
      if enforced and used[i] >= units then return {1, i, 0} end
    else
      used[i] = 0
      own[i] = 0
    end
  else
    local counter = redis.call('HMGET', key, 'v', 'n', 'a')
    local v = counter[1]
    -- A session's counter starts empty: it has no past to rebuild.
    if not v and t == 5 then v = '0' end
    if not v then
      table.insert(missing, i)
    elseif enforced then
      v = tonumber(v)
      if v >= units then return {1, i, 0} end
      used[i] = v
      local count = tonumber(counter[2] or '0')
      local avg = tonumber(counter[3] or '0')
      if count > 0 then avg = math.ceil(v / count) end
      local mine = math.max(avg, reserve)
      if bounded and v + reserve > units then return {4, i} end
      local n, held, jobs, by_jobs = flying(holds)
      if n > 0 then
        -- A new session has no average yet; its requests hold their own worst case meanwhile.
        if t ~= 5 and not bounded and avg <= 0 and n > jobs then return {3, i} end
        if v + held + mine > units then
          if v + held - by_jobs + mine <= units then return {5, i} end
          return {3, i}
        end
      end
      own[i] = mine
    end
  end
end
if #missing > 0 then
  local out = {2}
  for _, i in ipairs(missing) do table.insert(out, i) end
  return out
end
for i = 1, limits do
  local t = tonumber(ARGV[3 + (i - 1) * 6])
  if t == 1 then
    redis.call('HINCRBY', KEYS[i], tostring(now), 1)
    redis.call('EXPIRE', KEYS[i], 120)
  elseif t == 6 then
    if own[i] ~= nil then redis.call('HSETNX', KEYS[i], 's', now) end
    redis.call('EXPIRE', KEYS[i], tonumber(ARGV[3 + (i - 1) * 6 + 5]))
  elseif own[i] ~= nil then
    local f = KEYS[limits + i] .. ':f'
    local r = KEYS[limits + i] .. ':r'
    local before = tonumber(redis.call('HGET', r, req) or '0')
    if redis.call('ZADD', f, now + ttl, req) == 1 then redis.call('HINCRBY', r, '#n', 1) end
    redis.call('HSET', r, req, own[i])
    redis.call('HINCRBY', r, '#held', own[i] - before)
    if redis.call('TTL', f) < ttl then redis.call('EXPIRE', f, ttl) end
    if redis.call('TTL', r) < ttl then redis.call('EXPIRE', r, ttl) end
    if t == 4 then
      local holds = KEYS[limits + i]
      unhour(holds, req, before)
      local hour = now - now % 3600
      redis.call('HSET', holds .. ':q', req, hour)
      redis.call('HINCRBY', holds .. ':s', 'h' .. hour, own[i])
      for _, k in ipairs({holds .. ':q', holds .. ':s'}) do
        if redis.call('TTL', k) < ttl then redis.call('EXPIRE', k, ttl) end
      end
    end
  end
end
if opens then
  redis.call('SADD', KEYS[#KEYS], ARGV[#ARGV - 2])
  redis.call('EXPIRE', KEYS[#KEYS], 172800)
end
-- What each limit has used and when its rate window frees it; -1 where there is nothing to say.
local out = {0}
for i = 1, limits do
  table.insert(out, used[i] or -1)
  table.insert(out, resets[i] or -1)
end
return out
";

const EXTEND: &str = r"
local score = tonumber(ARGV[2])
local ttl = tonumber(ARGV[3])
for i = 1, #KEYS do
  local f = KEYS[i] .. ':f'
  if redis.call('ZADD', f, 'XX', 'CH', score, ARGV[1]) == 1 then
    for _, k in ipairs({f, KEYS[i] .. ':r', KEYS[i] .. ':q', KEYS[i] .. ':s'}) do
      if redis.call('TTL', k) < ttl then redis.call('EXPIRE', k, ttl) end
    end
  end
end
return 1
";

// `KEYS` holds each limit's counter, then each limit's holds.
const CHARGE: &str = r"
local now = tonumber(ARGV[1])
local req = ARGV[2]
local succeeded = ARGV[3] == '1'
local write = ARGV[4]
local limits = #KEYS / 2
local out = {}
-- A counter that is being built keeps the charge beside its mark, under the write it goes with.
local function keep(key, slot, add)
  if redis.call('HEXISTS', key, 'w') == 0 then return end
  if add > 0 then redis.call('HINCRBY', key, 'w:' .. slot .. write, add) end
  if succeeded then redis.call('HINCRBY', key, 'wn:' .. slot .. write, 1) end
end
for i = 1, limits do
  local b = 5 + (i - 1) * 5
  local t = tonumber(ARGV[b])
  local add = tonumber(ARGV[b + 1])
  local ttl = tonumber(ARGV[b + 2])
  local from = tonumber(ARGV[b + 3])
  local hour = ARGV[b + 4]
  local key = KEYS[i]
  local holds = KEYS[limits + i]
  if t == 2 then
    release(holds, req)
    if add > 0 then
      redis.call('HINCRBY', key, tostring(now), add)
      redis.call('EXPIRE', key, 120)
    end
    table.insert(out, -1)
    table.insert(out, -1)
  elseif t == 6 then
    local started = redis.call('HGET', key, 's')
    if started then
      local before = tonumber(redis.call('HGET', key, 'e') or '0')
      local after = math.max(now - tonumber(started), before)
      redis.call('HSET', key, 'e', after)
      redis.call('EXPIRE', key, ttl)
      table.insert(out, before)
      table.insert(out, after)
    else
      table.insert(out, -1)
      table.insert(out, -1)
    end
  elseif t == 3 or t == 5 then
    release(holds, req)
    local v = redis.call('HGET', key, 'v')
    if not v and t == 5 then v = '0' end
    if v then
      local after = tonumber(v)
      if add > 0 then
        after = redis.call('HINCRBY', key, 'v', add)
      end
      if succeeded then redis.call('HINCRBY', key, 'n', 1) end
      if ttl > 0 then redis.call('EXPIRE', key, ttl) end
      table.insert(out, tonumber(v))
      table.insert(out, after)
    else
      keep(key, '', add)
      table.insert(out, -1)
      table.insert(out, -1)
    end
  elseif t == 4 then
    release(holds, req)
    if redis.call('HEXISTS', key, 'a') == 1 then
      -- The window the charge lands in: a charge dated before the latest hour, such as a job
      -- billed later or a realtime session's request, doesn't count the hours after it.
      local before = 0
      local last = tonumber(hour)
      for _, f in ipairs(redis.call('HKEYS', key)) do
        local h = string.sub(f, 1, 1) == 'b' and tonumber(string.sub(f, 2))
        if h and h >= from and h <= last then
          before = before + tonumber(redis.call('HGET', key, f))
        end
      end
      if add > 0 then redis.call('HINCRBY', key, 'b' .. hour, add) end
      if succeeded then redis.call('HINCRBY', key, 'c' .. hour, 1) end
      redis.call('EXPIRE', key, ttl)
      table.insert(out, before)
      table.insert(out, before + add)
    else
      keep(key, hour .. ':', add)
      table.insert(out, -1)
      table.insert(out, -1)
    end
  else
    table.insert(out, -1)
    table.insert(out, -1)
  end
end
return out
";

// A started video or image generation keeps what it reserved of each budget, under its starting
// request's id, until the job is billed; `KEYS[#KEYS]` lists the counters it holds. Rates and
// reservations of nothing are released as usual.
const HOLD: &str = r"
local now = tonumber(ARGV[1])
local req = ARGV[2]
local hold = tonumber(ARGV[3])
local held = KEYS[#KEYS]
local kept = 0
for i = 1, #KEYS - 1 do
  local key = KEYS[i]
  local f = key .. ':f'
  local r = key .. ':r'
  local amount = tonumber(redis.call('HGET', r, req) or '0')
  if (ARGV[3 + i] == '3' or ARGV[3 + i] == '4') and amount > 0 and redis.call('ZSCORE', f, req) then
    redis.call('ZADD', f, 'XX', now + hold, req)
    for _, k in ipairs({f, r, key .. ':q', key .. ':s'}) do
      if redis.call('TTL', k) < hold then redis.call('EXPIRE', k, hold) end
    end
    if redis.call('SADD', key .. ':j', req) == 1 and redis.call('HEXISTS', r, '#jobs') == 1 then
      redis.call('HINCRBY', r, '#jobs', 1)
      redis.call('HINCRBY', r, '#jobheld', amount)
    end
    if redis.call('TTL', key .. ':j') < hold then redis.call('EXPIRE', key .. ':j', hold) end
    redis.call('SADD', held, key)
    kept = kept + 1
  else
    release(key, req)
  end
end
if kept > 0 and redis.call('TTL', held) < hold then redis.call('EXPIRE', held, hold) end
return kept
";

const EXTEND_HELD: &str = r"
local now = tonumber(ARGV[1])
local req = ARGV[2]
local hold = tonumber(ARGV[3])
local held = KEYS[#KEYS]
for i = 1, #KEYS - 1 do
  local f = KEYS[i] .. ':f'
  if redis.call('ZSCORE', f, req) then
    redis.call('ZADD', f, 'XX', now + hold, req)
    for _, k in ipairs({f, KEYS[i] .. ':r', KEYS[i] .. ':j', KEYS[i] .. ':q', KEYS[i] .. ':s'}) do
      if redis.call('TTL', k) < hold then redis.call('EXPIRE', k, hold) end
    end
  end
end
if redis.call('TTL', held) < hold then redis.call('EXPIRE', held, hold) end
return 1
";

const RELEASE_HELD: &str = r"
for i = 1, #KEYS - 1 do
  release(KEYS[i], ARGV[1])
end
redis.call('DEL', KEYS[#KEYS])
return 1
";

// Marks the counters that are missing, so charges are kept while they are built. A mark nobody
// builds on goes by itself; one a release before this builds on stays. Like every field of a
// counter it is a number, as those who read a rolling budget's hours take all fields for one.
const MARK: &str = r"
for i = 1, #KEYS do
  if redis.call('HEXISTS', KEYS[i], 'v') == 0 and redis.call('HEXISTS', KEYS[i], 'a') == 0 then
    redis.call('HSETNX', KEYS[i], 'w', 1)
    redis.call('EXPIRE', KEYS[i], 30)
  end
end
return 1
";

// What was charged while a counter was built, by `slot`: only of writes its sums don't hold.
// From `ARGV[first]` on come the writes that were asked about, `+` before one the sums hold, else
// `-`. When a charge came with another, which the sums may hold or not, nothing changes and its
// writes are given instead. Else takes the mark and what was kept away.
const KEPT: &str = r"
local function kept(key, first)
  local held = {}
  for i = first, #ARGV do held[string.sub(ARGV[i], 2)] = string.sub(ARGV[i], 1, 1) == '+' end
  local units, counts, unknown, gone = {}, {}, {}, {'w'}
  local fields = redis.call('HGETALL', key)
  for j = 1, #fields, 2 do
    local tag, rest = string.match(fields[j], '^(wn?):(.+)$')
    if tag then
      local slot, id = string.match(rest, '^(%d+):(.+)$')
      if not slot then slot, id = '', rest end
      if held[id] == nil then
        table.insert(unknown, id)
      elseif not held[id] then
        local to = tag == 'w' and units or counts
        to[slot] = (to[slot] or 0) + tonumber(fields[j + 1])
      end
      table.insert(gone, fields[j])
    end
  end
  if #unknown > 0 then return nil, nil, unknown end
  for _, field in ipairs(gone) do redis.call('HDEL', key, field) end
  return units, counts, unknown
end
";

const REBUILD: &str = r"
if redis.call('HEXISTS', KEYS[1], 'v') == 0 then
  local units, counts, unknown = kept(KEYS[1], 5)
  if not units then return unknown end
  redis.call('HSET', KEYS[1], 'v', tonumber(ARGV[1]) + (units[''] or 0), 'n', tonumber(ARGV[2]) + (counts[''] or 0), 'a', ARGV[4])
  if tonumber(ARGV[3]) > 0 then redis.call('EXPIRE', KEYS[1], tonumber(ARGV[3])) end
end
return {}
";

// A rolling budget's hours: `ARGV` holds its average, its key's lifetime, how many hours follow,
// then each hour with what it used and its requests, then the writes those hold.
const REBUILD_ROLLING: &str = r"
if redis.call('HEXISTS', KEYS[1], 'a') == 0 then
  local last = 3 + tonumber(ARGV[3]) * 3
  local units, counts, unknown = kept(KEYS[1], last + 1)
  if not units then return unknown end
  redis.call('HSET', KEYS[1], 'a', ARGV[1])
  for i = 4, last, 3 do
    redis.call('HSET', KEYS[1], 'b' .. ARGV[i], ARGV[i + 1], 'c' .. ARGV[i], ARGV[i + 2])
  end
  for hour, n in pairs(units) do redis.call('HINCRBY', KEYS[1], 'b' .. hour, n) end
  for hour, n in pairs(counts) do redis.call('HINCRBY', KEYS[1], 'c' .. hour, n) end
  redis.call('EXPIRE', KEYS[1], tonumber(ARGV[2]))
end
return {}
";

// Raises a counter's fields to what was found to be used at least; never lowers one, nor makes a
// counter that is gone. `ARGV` holds each field with its amount.
const RAISE: &str = r"
if redis.call('HEXISTS', KEYS[1], ARGV[1]) == 0 then return 0 end
local raised = 0
for i = 2, #ARGV, 2 do
  local least = tonumber(ARGV[i + 1])
  if tonumber(redis.call('HGET', KEYS[1], ARGV[i]) or '0') < least then
    redis.call('HSET', KEYS[1], ARGV[i], least)
    raised = 1
  end
end
return raised
";

// `KEYS` holds each distrusted counter followed by its limit's holds.
const INVALIDATE: &str = r"
local at = 1
for i = 1, #KEYS, 2 do
  local n = tonumber(ARGV[at])
  at = at + 1
  for _ = 1, n do
    release(KEYS[i + 1], ARGV[at])
    at = at + 1
  end
  redis.call('DEL', KEYS[i])
end
return 1
";

// A batch is charged as its results settle, not in the hour it started, so its reservations stay
// whole until then, however long it runs.
const UNHOUR_ALL: &str = r"
for i = 1, #KEYS do
  unhour(KEYS[i], ARGV[1], tonumber(redis.call('HGET', KEYS[i] .. ':r', ARGV[1]) or '0'))
end
return 1
";

const RELEASE_ALL: &str = r"
for i = 1, #KEYS do
  release(KEYS[i], ARGV[1])
end
return 1
";

static ADMIT_SCRIPT: std::sync::LazyLock<Script> =
    std::sync::LazyLock::new(|| Script::new(&[RELEASE, ADMIT].concat()));
static REBUILD_ROLLING_SCRIPT: std::sync::LazyLock<Script> =
    std::sync::LazyLock::new(|| Script::new(&[KEPT, REBUILD_ROLLING].concat()));
static UNHOUR_SCRIPT: std::sync::LazyLock<Script> =
    std::sync::LazyLock::new(|| Script::new(&[RELEASE, UNHOUR_ALL].concat()));
static RELEASE_SCRIPT: std::sync::LazyLock<Script> =
    std::sync::LazyLock::new(|| Script::new(&[RELEASE, RELEASE_ALL].concat()));
static CHARGE_SCRIPT: std::sync::LazyLock<Script> =
    std::sync::LazyLock::new(|| Script::new(&[RELEASE, CHARGE].concat()));
static REBUILD_SCRIPT: std::sync::LazyLock<Script> =
    std::sync::LazyLock::new(|| Script::new(&[KEPT, REBUILD].concat()));
static MARK_SCRIPT: std::sync::LazyLock<Script> = std::sync::LazyLock::new(|| Script::new(MARK));
static RAISE_SCRIPT: std::sync::LazyLock<Script> = std::sync::LazyLock::new(|| Script::new(RAISE));
static INVALIDATE_SCRIPT: std::sync::LazyLock<Script> =
    std::sync::LazyLock::new(|| Script::new(&[RELEASE, INVALIDATE].concat()));
static EXTEND_SCRIPT: std::sync::LazyLock<Script> =
    std::sync::LazyLock::new(|| Script::new(EXTEND));
static HOLD_SCRIPT: std::sync::LazyLock<Script> =
    std::sync::LazyLock::new(|| Script::new(&[RELEASE, HOLD].concat()));
static EXTEND_HELD_SCRIPT: std::sync::LazyLock<Script> =
    std::sync::LazyLock::new(|| Script::new(EXTEND_HELD));
static RELEASE_HELD_SCRIPT: std::sync::LazyLock<Script> =
    std::sync::LazyLock::new(|| Script::new(&[RELEASE, RELEASE_HELD].concat()));

fn kind(w: Window) -> i64 {
    match w {
        Window::Requests => 1,
        Window::Tokens => 2,
        Window::Calendar { .. } => 3,
        Window::Rolling { .. } => 4,
        Window::Session { .. } => 5,
        Window::Clock { .. } => 6,
    }
}

// How long a counter outlives its last charge.
fn kept_for(w: Window) -> i64 {
    match w {
        Window::Requests | Window::Tokens => 120,
        Window::Calendar { ttl }
        | Window::Rolling { ttl, .. }
        | Window::Session { ttl }
        | Window::Clock { ttl } => ttl,
    }
}

// The first hour a rolling window counts, and for a session's counters how long they are kept.
fn first(w: Window) -> i64 {
    match w {
        Window::Requests | Window::Tokens | Window::Calendar { .. } => 0,
        Window::Rolling { from, .. } => from,
        Window::Session { ttl } | Window::Clock { ttl } => ttl,
    }
}

fn flag(on: bool) -> &'static str {
    if on { "1" } else { "0" }
}

async fn within<T>(answer: impl Future<Output = redis::RedisResult<T>>) -> Result<T, LimitsError> {
    let answer = tokio::time::timeout(VALKEY_DEADLINE, answer).await;
    Ok(answer.map_err(|_| LimitsError::Timeout)??)
}

/// Counters in Valkey, which all gateways of an install share, built from the usage in PostgreSQL
/// and what the gateways have yet to write.
#[derive(Clone, Debug)]
pub struct ValkeyCounters(Arc<Parts>);

#[derive(Debug)]
pub struct Parts {
    pub pg: PgPool,
    pub valkey: Valkey,
    pub usage: Arc<usage::Batch>,
    pub charging: Arc<Charging>,
    pub rebuilds: Arc<Rebuilds>,
    pub others: Arc<Others>,
}

impl Deref for ValkeyCounters {
    type Target = Parts;
    fn deref(&self) -> &Parts {
        &self.0
    }
}

const AVERAGE_DAYS: i64 = 30;

// Usage is written every few seconds and read in milliseconds, so a write that begins during a
// read rarely does so during the next one as well.
const READS: usize = 5;

#[derive(Clone, Copy)]
enum Span {
    /// One sum, under 0.
    Whole(Past),
    /// A sum for each UTC hour from this one on, until the other.
    Hours(OffsetDateTime, Option<OffsetDateTime>),
}

impl Span {
    fn slot(self, r: &store::UsageRow) -> Option<i64> {
        match self {
            Span::Whole(past) => usage::is_in(r, past).then_some(0),
            Span::Hours(from, until) => {
                usage::hour_in(r, (from, until)).map(OffsetDateTime::unix_timestamp)
            }
        }
    }
}

// What a rebuild read: its sums, what they hold, and the gate it then sets the counter under.
struct Read<'a> {
    sums: BTreeMap<i64, store::Used>,
    // The writes that were asked about, and whether the sums hold them.
    writes: Vec<(Uuid, bool)>,
    _gate: Option<tokio::sync::RwLockWriteGuard<'a, ()>>,
}

/// When a counter that was built without an answer of every gateway is compared once more: longer
/// than the time between two writes of a gateway.
pub const RAISED_AFTER: Duration = Duration::from_secs(15);

fn rolling_used(from: i64, fields: &HashMap<String, i64>) -> Option<i64> {
    fields.contains_key("a").then(|| {
        fields
            .iter()
            .filter_map(|(f, v)| f.strip_prefix('b').map(|h| (h, *v)))
            .filter(|(h, _)| h.parse::<i64>().is_ok_and(|h| h >= from))
            .map(|(_, v)| v)
            .sum()
    })
}

// A rolling window's counter holds each hour, so hours leave it as the window moves on.
fn span_of(l: &Limit, now: OffsetDateTime) -> Span {
    let past = l.past(now);
    if l.rolling.is_some() {
        Span::Hours(l.start(now).unwrap_or(now), past.until)
    } else {
        Span::Whole(past)
    }
}

impl ValkeyCounters {
    pub fn new(parts: Parts) -> ValkeyCounters {
        ValkeyCounters(Arc::new(parts))
    }

    // What `l` has used: what PostgreSQL has and what this gateway has yet to write, each write once.
    // For a rebuild, the second is read under the gate it then sets the counter under.
    async fn read_used<'a>(
        &'a self,
        project: Uuid,
        l: &Limit,
        span: Span,
        // For a rebuild: the writes of other gateways PostgreSQL has.
        others: Option<&[Uuid]>,
    ) -> Result<Read<'a>, LimitsError> {
        let (pg, project_id) = (&self.pg, Some(project));
        let reading = self.usage.reading();
        for _ in 0..READS {
            let mut asked = reading.writes();
            asked.extend(others.unwrap_or_default());
            let (mut sums, beside) = match span {
                Span::Whole(past) => {
                    let (used, beside) =
                        store::used_beside(pg, project_id, l, past, &asked).await?;
                    (BTreeMap::from([(0, used)]), beside)
                }
                Span::Hours(from, until) => {
                    let (hours, beside) =
                        store::used_by_hour(pg, project_id, l, (from, until), &asked).await?;
                    let hours = hours.into_iter().map(|h| (h.hour.unix_timestamp(), h.used));
                    (hours.collect(), beside)
                }
            };
            let gate = if others.is_some() {
                let alone = tokio::time::timeout(GATE_DEADLINE, self.charging.rebuilding()).await;
                Some(alone.map_err(|_| LimitsError::Timeout)?)
            } else {
                None
            };
            let whole = reading.each_unwritten(&asked, &beside, (project, l), |r| {
                if let Some(slot) = span.slot(r) {
                    sums.entry(slot).or_default().add(&usage::used_of(r));
                }
            });
            if whole {
                // Under the gate no request of this gateway is between its usage and its charge, so
                // what was charged with a write of its own is among the sums.
                let own = reading.writes();
                let held = |id: &Uuid| own.contains(id) || beside.written.contains(id);
                let mut writes: Vec<(Uuid, bool)> =
                    asked.iter().map(|id| (*id, held(id))).collect();
                writes.extend(
                    own.iter()
                        .filter(|id| !asked.contains(id))
                        .map(|id| (*id, true)),
                );
                return Ok(Read {
                    sums,
                    writes,
                    _gate: gate,
                });
            }
        }
        Err(LimitsError::NotRebuilt)
    }

    /// What `l` has used in `past`: across its organization's projects for an organization's or
    /// a group's limit, else in `project`.
    pub async fn used_by(
        &self,
        project: Uuid,
        l: &Limit,
        past: Past,
    ) -> Result<store::Used, LimitsError> {
        let read = self.read_used(project, l, Span::Whole(past), None).await?;
        Ok(read.sums.into_values().next().unwrap_or_default())
    }

    pub(super) async fn mark(&self, counters: &[String]) -> Result<(), LimitsError> {
        let mut script = MARK_SCRIPT.prepare_invoke();
        for key in counters {
            script.key(key);
        }
        let mut conn = self.valkey.conn();
        tokio::time::timeout(VALKEY_DEADLINE, script.invoke_async::<i64>(&mut conn))
            .await
            .map_err(|_| LimitsError::Timeout)??;
        Ok(())
    }

    /// Marks the counters of `limits`, which are missing, and has the other gateways write what they
    /// hold, once for all of them. Waits as long as for any answer of Valkey, the turn included. When
    /// the question can't be put or takes longer, the counters are built as well and raised later.
    pub async fn hear(&self, limits: &[&Limit], at: OffsetDateTime) -> Heard {
        let counters: Vec<String> = limits
            .iter()
            .filter(|l| is_rebuilt(l))
            .map(|l| self.valkey.key(&l.counter(at)))
            .collect();
        if counters.is_empty() {
            return Heard::default();
        }
        match tokio::time::timeout(VALKEY_DEADLINE, others::hear(self, counters)).await {
            Ok(heard) => heard,
            Err(_) => Heard::unknown(),
        }
    }

    /// Raises a counter to what its limit has used at least by now. What is read may lack what other
    /// gateways hold, never the reverse, so the higher of the two is the closer one.
    pub async fn raise(
        &self,
        project: Uuid,
        l: &Limit,
        at: OffsetDateTime,
    ) -> Result<bool, LimitsError> {
        let span = span_of(l, at);
        let read = self.read_used(project, l, span, Some(&[])).await?;
        let mut script = RAISE_SCRIPT.key(self.valkey.key(&l.counter(at)));
        script.arg(if l.rolling.is_some() { "a" } else { "v" });
        for (slot, used) in &read.sums {
            let (units, count) = match span {
                Span::Whole(_) => ("v".to_owned(), "n".to_owned()),
                Span::Hours(..) => (format!("b{slot}"), format!("c{slot}")),
            };
            script.arg(units).arg(units_used(l, used));
            script.arg(count).arg(used.succeeded);
        }
        let mut conn = self.valkey.conn();
        Ok(script.invoke_async::<i64>(&mut conn).await? == 1)
    }

    async fn rebuild(
        &self,
        project: Uuid,
        l: &Limit,
        now: OffsetDateTime,
        heard: &Heard,
    ) -> Result<(), LimitsError> {
        let mut others = heard.written.clone();
        // Another gateway may write again after it has answered, such as for a third one's question.
        // A charge kept with such a write names it, and the sums are read again with it.
        for _ in 0..READS {
            let unknown = self.set_from_usage(project, l, now, &others).await?;
            if unknown.is_empty() {
                if heard.missing > 0 {
                    others::raise_later(self, project, l, now);
                }
                return Ok(());
            }
            others.extend(unknown);
        }
        Err(LimitsError::NotRebuilt)
    }

    // Sets a missing counter from the usage, or gives the writes to ask about as well.
    async fn set_from_usage(
        &self,
        project: Uuid,
        l: &Limit,
        now: OffsetDateTime,
        others: &[Uuid],
    ) -> Result<Vec<Uuid>, LimitsError> {
        let read = self
            .read_used(project, l, span_of(l, now), Some(others))
            .await?;
        let average = if read.sums.values().all(|u| u.succeeded == 0) {
            self.average(project, l, now, |u| units_used(l, u)).await?
        } else {
            0
        };
        let key = self.valkey.key(&l.counter(now));
        let mut script = if l.rolling.is_some() {
            let mut script = REBUILD_ROLLING_SCRIPT.key(key);
            script.arg(average).arg(ttl(l)).arg(read.sums.len());
            for (hour, used) in &read.sums {
                script.arg(*hour);
                script.arg(units_used(l, used)).arg(used.succeeded);
            }
            script
        } else {
            let used = read.sums.values().next().cloned().unwrap_or_default();
            let mut script = REBUILD_SCRIPT.key(key);
            script.arg(units_used(l, &used)).arg(used.succeeded);
            script.arg(ttl(l)).arg(average);
            script
        };
        for (write, held) in &read.writes {
            script.arg(format!("{}{write}", if *held { '+' } else { '-' }));
        }
        let mut conn = self.valkey.conn();
        // Every charge of this gateway waits for the gate meanwhile.
        let unknown: Vec<String> =
            tokio::time::timeout(VALKEY_DEADLINE, script.invoke_async(&mut conn))
                .await
                .map_err(|_| LimitsError::Timeout)??;
        drop(read);
        Ok(unknown.iter().filter_map(|id| id.parse().ok()).collect())
    }

    // What a request used on average over the last days, which admission reserves for one whose own
    // limit has seen none yet.
    async fn average(
        &self,
        project: Uuid,
        l: &Limit,
        now: OffsetDateTime,
        units: impl Fn(&store::Used) -> i64,
    ) -> Result<i64, LimitsError> {
        let first = now.to_offset(time::UtcOffset::UTC).date() - time::Duration::days(AVERAGE_DAYS);
        let past = Past {
            since: Since::Days(first),
            until: Some(now + time::Duration::days(1)),
        };
        let (history, _) = store::used_beside(&self.pg, Some(project), l, past, &[]).await?;
        Ok(if history.succeeded > 0 {
            units(&history).saturating_add(history.succeeded - 1) / history.succeeded
        } else {
            0
        })
    }

    async fn rebuild_once(
        &self,
        project: Uuid,
        l: &Limit,
        now: OffsetDateTime,
        heard: &Heard,
    ) -> Result<(), Arc<LimitsError>> {
        let key = self.valkey.key(&l.counter(now));
        let (counters, limit, heard) = (self.clone(), l.clone(), heard.clone());
        self.rebuilds
            .run(key, move || async move {
                counters.rebuild(project, &limit, now, &heard).await
            })
            .await
    }
}

// The seconds of a rate's window with what they counted, of which those before the last minute are
// due to be removed.
fn seconds(window: &HashMap<String, i64>) -> impl Iterator<Item = (i64, i64)> {
    window
        .iter()
        .filter_map(|(s, n)| s.parse::<i64>().ok().map(|s| (s, *n)))
}

fn live(window: &HashMap<String, i64>, now: i64) -> Vec<(i64, i64)> {
    seconds(window).filter(|(s, _)| *s > now - 60).collect()
}

fn admitted(out: &[i64], limits: usize) -> Result<Admit, LimitsError> {
    let index = |i: i64| usize::try_from(i - 1).unwrap_or(usize::MAX);
    Ok(match out {
        [0, rest @ ..] if rest.len() == limits * 2 => Admit::Pass(
            rest.as_chunks::<2>()
                .0
                .iter()
                .map(|&[u, r]| (u, r))
                .collect(),
        ),
        [1, i, retry] => Admit::Refused(index(*i), *retry),
        [3, i] => Admit::Busy(index(*i)),
        [5, i] => Admit::HeldByJobs(index(*i)),
        [4, i] => Admit::TooLarge(index(*i)),
        [2, rest @ ..] => Admit::Missing(rest.iter().map(|i| index(*i)).collect()),
        [6] => Admit::OverCap,
        other => return Err(LimitsError::Protocol(other.to_vec())),
    })
}

impl ValkeyCounters {
    fn job_key(&self, request: &str) -> String {
        self.valkey.key(&format!("jobhold:{request}"))
    }

    fn batch_key(&self, request: &str) -> String {
        self.valkey.key(&format!("batchhold:{request}"))
    }

    // The holds a job keeps, by the names Valkey has for them.
    async fn held_by_job(&self, request: &str) -> Result<Vec<String>, LimitsError> {
        let mut conn = self.valkey.conn();
        let mut ask = redis::cmd("SMEMBERS");
        ask.arg(self.job_key(request));
        within(ask.query_async(&mut conn)).await
    }
}

impl Counters for ValkeyCounters {
    fn finishing(&self) -> BoxFuture<'_, Finishing<'_>> {
        Box::pin(self.charging.finishing())
    }

    fn admit<'a>(&'a self, asks: Admitting<'a>) -> Counted<'a, Admit> {
        Box::pin(async move {
            let mut script = ADMIT_SCRIPT.prepare_invoke();
            script.arg(asks.now).arg(asks.request);
            for l in &asks.limits {
                script
                    .key(self.valkey.key(&l.counter))
                    .arg(kind(l.window))
                    .arg(l.units)
                    .arg(flag(l.enforced))
                    .arg(l.reserve)
                    .arg(flag(l.bounded))
                    .arg(first(l.window));
            }
            for l in &asks.limits {
                script.key(self.valkey.key(&l.holds));
            }
            match asks.gate {
                Some(gate) => {
                    script
                        .key(self.valkey.key(gate.sessions))
                        .arg(gate.most)
                        .arg(gate.session)
                        .arg(1);
                }
                None => {
                    script.arg(0);
                }
            }
            script.arg(asks.hold_for);
            let mut conn = self.valkey.conn();
            let out: Vec<i64> = within(script.invoke_async(&mut conn)).await?;
            admitted(&out, asks.limits.len())
        })
    }

    fn charge<'a>(&'a self, charge: Charge<'a>) -> Counted<'a, Vec<Option<(i64, i64)>>> {
        Box::pin(async move {
            let mut script = CHARGE_SCRIPT.prepare_invoke();
            script
                .arg(charge.now)
                .arg(charge.request)
                .arg(flag(charge.succeeded))
                .arg(&charge.write);
            for l in &charge.limits {
                script
                    .key(self.valkey.key(&l.counter))
                    .arg(kind(l.window))
                    .arg(l.add)
                    .arg(kept_for(l.window))
                    .arg(first(l.window))
                    .arg(charge.hour);
            }
            for l in &charge.limits {
                script.key(self.valkey.key(&l.holds));
            }
            let mut conn = self.valkey.conn();
            let out: Vec<i64> = within(script.invoke_async(&mut conn)).await?;
            Ok(out
                .chunks(2)
                .map(|pair| match pair {
                    [before, after] if *before >= 0 => Some((*before, *after)),
                    _ => None,
                })
                .collect())
        })
    }

    fn release<'a>(&'a self, request: &'a str, holds: &'a [String]) -> Counted<'a, ()> {
        Box::pin(async move {
            let mut script = RELEASE_SCRIPT.prepare_invoke();
            for name in holds {
                script.key(self.valkey.key(name));
            }
            script.arg(request);
            let mut conn = self.valkey.conn();
            within(script.invoke_async::<i64>(&mut conn)).await?;
            Ok(())
        })
    }

    fn extend<'a>(
        &'a self,
        request: &'a str,
        holds: &'a [String],
        until: i64,
        hold_for: i64,
    ) -> Counted<'a, ()> {
        Box::pin(async move {
            let mut script = EXTEND_SCRIPT.prepare_invoke();
            for name in holds {
                script.key(self.valkey.key(name));
            }
            script.arg(request).arg(until).arg(hold_for);
            let mut conn = self.valkey.conn();
            within(script.invoke_async::<i64>(&mut conn)).await?;
            Ok(())
        })
    }

    fn count<'a>(&'a self, now: i64, rates: &'a [String]) -> Counted<'a, Vec<Vec<(i64, i64)>>> {
        Box::pin(async move {
            let mut pipe = redis::pipe();
            for name in rates {
                let counter = self.valkey.key(name);
                pipe.cmd("HINCRBY")
                    .arg(&counter)
                    .arg(now)
                    .arg(1)
                    .ignore()
                    .cmd("EXPIRE")
                    .arg(&counter)
                    .arg(120)
                    .ignore()
                    .cmd("HGETALL")
                    .arg(&counter);
            }
            let mut conn = self.valkey.conn();
            let windows: Vec<HashMap<String, i64>> = within(pipe.query_async(&mut conn)).await?;
            let mut old = redis::pipe();
            let mut any = false;
            for (name, window) in rates.iter().zip(&windows) {
                for (s, _) in seconds(window).filter(|(s, _)| *s <= now - 60) {
                    old.cmd("HDEL").arg(self.valkey.key(name)).arg(s).ignore();
                    any = true;
                }
            }
            if any {
                let _: Result<(), _> = old.query_async(&mut conn).await;
            }
            Ok(windows.iter().map(|w| live(w, now)).collect())
        })
    }

    fn uncount<'a>(&'a self, now: i64, rates: &'a [String]) -> Counted<'a, ()> {
        Box::pin(async move {
            let mut pipe = redis::pipe();
            for name in rates {
                pipe.cmd("HINCRBY")
                    .arg(self.valkey.key(name))
                    .arg(now)
                    .arg(-1)
                    .ignore();
            }
            let mut conn = self.valkey.conn();
            pipe.query_async::<()>(&mut conn).await?;
            Ok(())
        })
    }

    fn rates<'a>(&'a self, now: i64, rates: &'a [String]) -> Counted<'a, Vec<Vec<(i64, i64)>>> {
        Box::pin(async move {
            let mut pipe = redis::pipe();
            for name in rates {
                pipe.cmd("HGETALL").arg(self.valkey.key(name));
            }
            let mut conn = self.valkey.conn();
            let windows: Vec<HashMap<String, i64>> = within(pipe.query_async(&mut conn)).await?;
            Ok(windows.iter().map(|w| live(w, now)).collect())
        })
    }

    fn built<'a>(&'a self, budgets: &'a [(String, Window)]) -> Counted<'a, Vec<bool>> {
        Box::pin(async move {
            let mut pipe = redis::pipe();
            for (name, window) in budgets {
                pipe.cmd("HEXISTS").arg(self.valkey.key(name)).arg(
                    if matches!(window, Window::Rolling { .. }) {
                        "a"
                    } else {
                        "v"
                    },
                );
            }
            let mut conn = self.valkey.conn();
            within(pipe.query_async(&mut conn)).await
        })
    }

    fn used<'a>(&'a self, budgets: &'a [(String, Window)]) -> Counted<'a, Vec<Option<i64>>> {
        Box::pin(async move {
            let mut pipe = redis::pipe();
            for (name, window) in budgets {
                let key = self.valkey.key(name);
                if matches!(window, Window::Rolling { .. }) {
                    pipe.cmd("HGETALL").arg(key);
                } else {
                    pipe.cmd("HGET").arg(key).arg("v");
                }
            }
            let mut conn = self.valkey.conn();
            let read: Vec<redis::Value> = within(pipe.query_async(&mut conn)).await?;
            budgets
                .iter()
                .zip(read)
                .map(|((_, window), value)| {
                    Ok(if let Window::Rolling { from, .. } = window {
                        rolling_used(*from, &redis::from_redis_value(value)?)
                    } else {
                        redis::from_redis_value(value)?
                    })
                })
                .collect::<Result<_, redis::ParsingError>>()
                .map_err(|e| LimitsError::Valkey(e.into()))
        })
    }

    fn spent<'a>(
        &'a self,
        project: Uuid,
        limit: &'a Limit,
        at: OffsetDateTime,
    ) -> Counted<'a, i64> {
        Box::pin(async move {
            let used = self.used_by(project, limit, limit.past(at)).await?;
            Ok(units_used(limit, &used))
        })
    }

    fn build<'a>(
        &'a self,
        project: Uuid,
        limits: &'a [&'a Limit],
        at: OffsetDateTime,
        each: bool,
    ) -> BoxFuture<'a, Vec<Arc<LimitsError>>> {
        Box::pin(async move {
            let heard = self.hear(limits, at).await;
            let mut failed = Vec::new();
            for l in limits {
                if let Err(e) = self.rebuild_once(project, l, at, &heard).await {
                    failed.push(e);
                    if !each {
                        break;
                    }
                }
            }
            failed
        })
    }

    fn forget<'a>(&'a self, counters: &'a [Dropped]) -> Counted<'a, ()> {
        Box::pin(async move {
            let mut script = INVALIDATE_SCRIPT.prepare_invoke();
            for dropped in counters {
                script
                    .key(self.valkey.key(&dropped.counter))
                    .key(self.valkey.key(&dropped.holds))
                    .arg(dropped.requests.len());
                for request in &dropped.requests {
                    script.arg(request);
                }
            }
            let mut conn = self.valkey.conn();
            within(script.invoke_async::<i64>(&mut conn)).await?;
            Ok(())
        })
    }

    fn hold_job<'a>(
        &'a self,
        now: i64,
        request: &'a str,
        holds: &'a [(String, Window)],
        hold_for: i64,
    ) -> Counted<'a, ()> {
        Box::pin(async move {
            let mut script = HOLD_SCRIPT.prepare_invoke();
            script.arg(now).arg(request).arg(hold_for);
            for (name, window) in holds {
                script.key(self.valkey.key(name)).arg(kind(*window));
            }
            script.key(self.job_key(request));
            let mut conn = self.valkey.conn();
            within(script.invoke_async::<i64>(&mut conn)).await?;
            Ok(())
        })
    }

    fn extend_job<'a>(&'a self, now: i64, request: &'a str, hold_for: i64) -> Counted<'a, ()> {
        Box::pin(async move {
            let held = self.held_by_job(request).await?;
            if held.is_empty() {
                return Ok(());
            }
            let mut script = EXTEND_HELD_SCRIPT.prepare_invoke();
            for key in &held {
                script.key(key);
            }
            script
                .key(self.job_key(request))
                .arg(now)
                .arg(request)
                .arg(hold_for);
            let mut conn = self.valkey.conn();
            within(script.invoke_async::<i64>(&mut conn)).await?;
            Ok(())
        })
    }

    fn release_job<'a>(&'a self, request: &'a str) -> Counted<'a, ()> {
        Box::pin(async move {
            let held = self.held_by_job(request).await?;
            if held.is_empty() {
                return Ok(());
            }
            let mut script = RELEASE_HELD_SCRIPT.prepare_invoke();
            for key in &held {
                script.key(key);
            }
            script.key(self.job_key(request)).arg(request);
            let mut conn = self.valkey.conn();
            within(script.invoke_async::<i64>(&mut conn)).await?;
            Ok(())
        })
    }

    fn note_batch<'a>(
        &'a self,
        request: &'a str,
        holds: &'a [String],
        ttl: i64,
    ) -> BoxFuture<'a, ()> {
        Box::pin(async move {
            let held: Vec<String> = holds.iter().map(|name| self.valkey.key(name)).collect();
            let key = self.batch_key(request);
            let mut pipe = redis::pipe();
            pipe.cmd("SADD").arg(&key).arg(&held).ignore();
            pipe.cmd("EXPIRE").arg(&key).arg(ttl).ignore();
            let mut conn = self.valkey.conn();
            if within(pipe.query_async::<()>(&mut conn)).await.is_err() {
                // Its release still finds what its limits hold now.
                tracing::warn!("cannot note what a batch holds");
            }
            let mut whole = UNHOUR_SCRIPT.prepare_invoke();
            whole.arg(request);
            for key in &held {
                whole.key(key);
            }
            if within(whole.invoke_async::<i64>(&mut conn)).await.is_err() {
                tracing::warn!("cannot keep a batch's rolling reservations whole");
            }
        })
    }

    fn batch_holds<'a>(&'a self, request: &'a str) -> BoxFuture<'a, Vec<String>> {
        Box::pin(async move {
            let mut conn = self.valkey.conn();
            let mut ask = redis::cmd("SMEMBERS");
            ask.arg(self.batch_key(request));
            let held: Vec<String> = within(ask.query_async(&mut conn)).await.unwrap_or_default();
            let prefix = self.valkey.key("");
            held.iter()
                .filter_map(|key| key.strip_prefix(&prefix))
                .map(str::to_owned)
                .collect()
        })
    }

    fn forget_batch<'a>(&'a self, request: &'a str) -> BoxFuture<'a, ()> {
        Box::pin(async move {
            let mut conn = self.valkey.conn();
            let mut forget = redis::cmd("DEL");
            forget.arg(self.batch_key(request));
            let _ = within(forget.query_async::<()>(&mut conn)).await;
        })
    }
}
