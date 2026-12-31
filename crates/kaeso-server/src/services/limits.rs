use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use futures::future::BoxFuture;
use kaeso_core::cost::{Lacks, Unpriced};
use kaeso_core::currency::RateBook;
use kaeso_core::limits::{
    self, Kind, Level, Limit, Measure, Past, Period, SessionKey, Since, Subject, Target,
};
use kaeso_store::StoreError;
use kaeso_store::pg::limits as store;
use redis::Script;
use time::OffsetDateTime;
use uuid::Uuid;

use crate::model_api::hooks::{
    Admission, Caller, Counts, Left, Limits, Refusal, Reservation, Serving,
};
use crate::reads::PgReads;
use crate::services::exchange_rates as rates;
use crate::services::usage;
use crate::state::{AppState, CoreState};

mod flights;
pub mod others;

use others::Heard;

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

const IN_FLIGHT_MARGIN: Duration = Duration::from_secs(300);

const VALKEY_DEADLINE: Duration = Duration::from_secs(2);

// How long a rebuild waits for its turn at the charging gate: longer than the rebuilds of a day's
// first moment take one after another, and no more than a few of them that Valkey leaves hanging.
const GATE_DEADLINE: Duration = Duration::from_secs(10);

#[derive(Debug, thiserror::Error)]
pub enum LimitsError {
    #[error("valkey: {0}")]
    Valkey(#[from] redis::RedisError),
    #[error("valkey did not answer in time")]
    Timeout,
    #[error(transparent)]
    Store(#[from] StoreError),
    #[error("unexpected limit script answer {0:?}")]
    Protocol(Vec<i64>),
    #[error("counters could not be rebuilt")]
    NotRebuilt,
}

fn in_flight_ttl(timeout: Duration) -> i64 {
    i64::try_from(timeout.saturating_add(IN_FLIGHT_MARGIN).as_secs()).unwrap_or(i64::MAX)
}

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

// How long a started job holds its reservations without news of it. The background job that
// asks providers about unbilled jobs renews the hold of every one still running, so only a job
// Kaeso can no longer reach lets its hold lapse.
pub const JOB_HOLD: Duration = Duration::from_secs(3600);

// The background job that bills ended jobs runs every minute, so asking sooner rarely helps.
const JOB_RETRY: Duration = Duration::from_secs(60);

fn job_retry() -> i64 {
    i64::try_from(JOB_RETRY.as_secs()).unwrap_or(60)
}

#[derive(Debug, Default)]
pub struct Distrusted {
    doubts: Mutex<Doubts>,
}

#[derive(Debug, Default)]
struct Doubts {
    counters: HashMap<String, Doubt>,
    owed: Vec<Owed>,
}

#[derive(Debug, Default)]
struct Doubt {
    until: i64,
    requests: Vec<String>,
    holds: String,
}

/// A charge whose limits couldn't be read when its request ended, so counters it belongs to may
/// lack it. Each is dropped once, before it is read again; PostgreSQL has the usage, or this
/// gateway until it is written.
#[derive(Clone, Debug)]
struct Owed {
    caller: Caller,
    model: Option<Uuid>,
    model_id: String,
    provider: String,
    requests: Vec<String>,
    // The quarter hour it falls in, as no window begins within one.
    at: OffsetDateTime,
    // The start of a job counts in request budgets alone; the others go on holding its worst case.
    starts_job: bool,
    // The counters that have it, or were dropped for it.
    dropped: HashSet<String>,
}

impl Owed {
    fn new(
        caller: &Caller,
        target: Target<'_>,
        request_id: &str,
        at: OffsetDateTime,
        starts_job: bool,
    ) -> Owed {
        Owed {
            caller: caller.clone(),
            model: target.model,
            model_id: target.model_id.to_owned(),
            provider: target.provider.to_owned(),
            requests: vec![request_id.to_owned()],
            at: usage::whole(at, 900),
            starts_job,
            dropped: HashSet::new(),
        }
    }

    fn is_like(&self, o: &Owed) -> bool {
        self.caller == o.caller
            && self.model == o.model
            && self.model_id == o.model_id
            && self.provider == o.provider
            && self.at == o.at
            && self.starts_job == o.starts_job
            && self.dropped == o.dropped
    }

    // Whether the charge may belong to a budget another request counts against. Who is in a
    // shared group isn't known here, so any member's may.
    fn may_count(&self, l: &Limit) -> bool {
        let c = &self.caller;
        let counts = match l.subject {
            Subject::Org(org) => org == c.org_id && self.in_projects(l),
            Subject::Group(_) => {
                l.bound_org == Some(c.org_id)
                    && self.in_projects(l)
                    && c.user_id.is_some()
                    && (!l.each || l.bound == c.user_id)
            }
            _ => l.counts(c.project_id, member_of(c), c.key_id),
        };
        counts
            && l.scope.matches(Target {
                model: self.model,
                model_id: &self.model_id,
                provider: &self.provider,
            })
            && self.is_charged_to(l)
    }

    fn in_projects(&self, l: &Limit) -> bool {
        l.projects.is_empty() || l.projects.contains(&self.caller.project_id)
    }

    fn is_charged_to(&self, l: &Limit) -> bool {
        !self.starts_job || l.kind == Kind::RequestBudget
    }
}

impl Distrusted {
    /// The counters to be dropped, those of charges whose limits aren't known not among them.
    pub fn len(&self) -> usize {
        self.lock().counters.len()
    }

    /// The charges whose limits couldn't be read.
    pub fn owed(&self) -> usize {
        self.lock().owed.len()
    }

    pub fn is_empty(&self) -> bool {
        let doubts = self.lock();
        doubts.counters.is_empty() && doubts.owed.is_empty()
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Doubts> {
        self.doubts.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn add(&self, now: i64, doubts: Vec<(String, Doubt)>) {
        let counters = &mut self.lock().counters;
        counters.retain(|_, d| d.until > now);
        for (key, doubt) in doubts {
            let known = counters.entry(key).or_default();
            known.until = known.until.max(doubt.until);
            known.requests.extend(doubt.requests);
            known.holds = doubt.holds;
        }
    }

    fn owe(&self, owed: Owed) {
        let list = &mut self.lock().owed;
        match list.iter_mut().find(|o| o.is_like(&owed)) {
            Some(known) => known.requests.extend(owed.requests),
            None => list.push(owed),
        }
    }

    // Forgets a charge whose counters are dropped, or keeps those that joined it since.
    fn paid(&self, owed: &Owed) {
        let list = &mut self.lock().owed;
        let Some(at) = list.iter().position(|o| {
            o.requests.first() == owed.requests.first() && o.starts_job == owed.starts_job
        }) else {
            return;
        };
        let mut rest = list.remove(at);
        rest.requests
            .drain(..owed.requests.len().min(rest.requests.len()));
        if !rest.requests.is_empty() {
            rest.dropped.clone_from(&owed.dropped);
            list.push(rest);
        }
    }

    fn take(&self, keys: &[String]) -> Vec<(String, Doubt)> {
        let counters = &mut self.lock().counters;
        keys.iter()
            .filter_map(|k| counters.remove(k).map(|d| (k.clone(), d)))
            .collect()
    }

    // The budgets of `applicable` that may lack charges, with their requests and time, each the
    // first time it is asked about.
    fn lacking<'l>(
        &self,
        applicable: &[&'l Limit],
    ) -> Vec<(&'l Limit, Vec<String>, OffsetDateTime)> {
        let mut found = Vec::new();
        for owed in &mut self.lock().owed {
            for l in applicable {
                if owed.may_count(l) && owed.dropped.insert(l.counter(owed.at)) {
                    found.push((*l, owed.requests.clone(), owed.at));
                }
            }
        }
        found
    }
}

fn script_type(l: &Limit) -> i64 {
    match l.kind {
        Kind::Duration => 6,
        _ if l.period == Period::Session => 5,
        Kind::RequestRate | Kind::ToolCallRate => 1,
        Kind::TokenRate => 2,
        Kind::TokenBudget | Kind::SpendBudget | Kind::RequestBudget if l.rolling.is_some() => 4,
        Kind::TokenBudget | Kind::SpendBudget | Kind::RequestBudget | Kind::ToolCallBudget => 3,
    }
}

/// How long a session's counters outlive its last request: a session resumed within it counts
/// on, one resumed later counts afresh.
pub const SESSION_TTL: Duration = Duration::from_secs(7 * 86_400);

// How long a counter outlives its window: a rolling one by an hour, a calendar one by days to spare.
fn ttl(l: &Limit) -> i64 {
    if let Some(hours) = l.rolling_hours() {
        return (i64::from(hours) + 1) * 3600;
    }
    match l.period {
        Period::Minute => 120,
        Period::Hour => 3 * 3600,
        Period::Day => 3 * 86_400,
        Period::Week => 10 * 86_400,
        Period::Month | Period::Total => 40 * 86_400,
        Period::Session => i64::try_from(SESSION_TTL.as_secs()).unwrap_or(i64::MAX),
    }
}

/// The first hour a rolling window counts, `0` for every other limit.
fn first_hour(l: &Limit, at: OffsetDateTime) -> i64 {
    if l.period == Period::Session {
        return ttl(l);
    }
    if l.rolling.is_some() {
        l.start(at).map_or(0, OffsetDateTime::unix_timestamp)
    } else {
        0
    }
}

/// What usage amounts to in a limit's units: its spend, its requests, or the tokens it measures.
pub fn units_used(l: &Limit, u: &store::Used) -> i64 {
    match l.kind {
        Kind::SpendBudget => kaeso_core::cost::nano_usd(u.cost),
        Kind::RequestBudget | Kind::RequestRate => u.succeeded,
        Kind::ToolCallBudget | Kind::Duration => 0,
        _ => l.measure.of(u.input, u.output, u.cache_read, u.cache_write),
    }
}

/// What a request adds to a limit: its spend, one request, or the tokens the limit measures.
pub fn units_of(l: &Limit, c: &Charge) -> i64 {
    match l.kind {
        Kind::SpendBudget => c.nano_usd,
        Kind::RequestBudget => c.requests,
        Kind::ToolCallBudget => c.tool_calls,
        Kind::Duration => 0,
        _ if l.measure == kaeso_core::limits::Measure::All => c.tokens,
        _ => l.measure.of(c.input, c.output, c.cache_read, c.cache_write),
    }
}

pub fn member_of(c: &Caller) -> Option<Subject> {
    c.user_id
        .map(Subject::User)
        .or(c.service_account_id.map(Subject::ServiceAccount))
}

pub async fn project_limits(
    state: &CoreState,
    project: Uuid,
) -> Result<Arc<Vec<Limit>>, StoreError> {
    state.reads.project_limits(project).await
}

pub async fn org_limits(state: &CoreState, org: Uuid) -> Result<Arc<Vec<Limit>>, StoreError> {
    state.reads.org_limits(org).await
}

impl PgReads {
    pub(crate) async fn read_project_limits(
        &self,
        project: Uuid,
    ) -> Result<Arc<Vec<Limit>>, StoreError> {
        let pg = self.pg.clone();
        let found = self
            .caches
            .project_limits
            .get_or_refresh(&project.to_string(), move || async move {
                let rows = store::list(&pg, project).await?;
                rows.iter()
                    .map(store::LimitRow::limit)
                    .collect::<Result<Vec<_>, _>>()
                    .map(Some)
            })
            .await?;
        Ok(found.unwrap_or_default())
    }

    pub(crate) async fn read_org_limits(&self, org: Uuid) -> Result<Arc<Vec<Limit>>, StoreError> {
        let pg = self.pg.clone();
        let found = self
            .caches
            .org_limits
            .get_or_refresh(&org.to_string(), move || async move {
                let rows = store::list_of_org(&pg, org).await?;
                rows.iter()
                    .map(store::LimitRow::limit)
                    .collect::<Result<Vec<_>, _>>()
                    .map(Some)
            })
            .await?;
        Ok(found.unwrap_or_default())
    }

    pub(crate) async fn read_member_groups(
        &self,
        org: Uuid,
        user: Uuid,
    ) -> Result<Arc<Vec<Uuid>>, StoreError> {
        let pg = self.pg.clone();
        let found = self
            .caches
            .member_group_ids
            .get_or_refresh(&format!("{org}:{user}"), move || async move {
                kaeso_store::pg::groups::ids_of_user(&pg, org, user)
                    .await
                    .map(Some)
            })
            .await?;
        Ok(found.unwrap_or_default())
    }
}

/// The limits a project's requests may count against: the project's own and its
/// organization's, which [`Limit::counts`] narrows to those that count the project.
#[derive(Clone, Debug)]
pub struct Applying {
    project: Arc<Vec<Limit>>,
    org: Arc<Vec<Limit>>,
    /// The organization's group limits of the groups the request's member is in, bound to them.
    groups: Vec<Limit>,
}

impl Applying {
    pub fn iter(&self) -> impl Iterator<Item = &Limit> {
        self.project
            .iter()
            .chain(self.org.iter())
            .chain(self.groups.iter())
    }

    pub fn admitting(&self, caller: &Caller, target: Target<'_>, timeout: Duration) -> Vec<&Limit> {
        limits::applicable(
            self.iter(),
            caller.project_id,
            member_of(caller),
            caller.key_id,
            target,
        )
        .into_iter()
        .filter(|l| l.kind != Kind::TokenRate || timeout <= Duration::from_secs(24 * 60 * 60))
        .collect()
    }

    // The limits that count a request to any of `targets`, each once, those of its session bound
    // to it.
    fn of_any(
        &self,
        caller: &Caller,
        targets: &[Target<'_>],
        session: Option<&SessionKey>,
        timeout: Duration,
    ) -> (Vec<&Limit>, Vec<Limit>) {
        let mut own: Vec<&Limit> = Vec::new();
        let mut of_session: Vec<Limit> = Vec::new();
        for target in targets {
            for l in self.admitting(caller, *target, timeout) {
                if !own.iter().any(|o| o.id == l.id) {
                    own.push(l);
                }
            }
            for l in self.of_session(caller, *target, session) {
                if !of_session.iter().any(|o| o.id == l.id) {
                    of_session.push(l);
                }
            }
        }
        (own, of_session)
    }

    /// The limits each session has that count this request of `session`, bound to it.
    pub fn of_session(
        &self,
        caller: &Caller,
        target: Target<'_>,
        session: Option<&SessionKey>,
    ) -> Vec<Limit> {
        session.map_or_else(Vec::new, |s| {
            limits::applicable_to_session(
                self.iter(),
                caller.project_id,
                member_of(caller),
                caller.key_id,
                target,
                s,
            )
        })
    }

    /// Whether a limit of each session counts this request: admission then has work to do.
    pub fn limits_session(&self, caller: &Caller, target: Target<'_>) -> bool {
        self.iter().any(|l| {
            l.period == Period::Session
                && l.counts(caller.project_id, member_of(caller), caller.key_id)
                && l.scope.matches(target)
        })
    }

    /// Whether a spend budget counts this request, its session's included.
    pub fn budgets_spend(
        &self,
        caller: &Caller,
        target: Target<'_>,
        timeout: Duration,
        session: Option<&SessionKey>,
    ) -> bool {
        self.admitting(caller, target, timeout)
            .iter()
            .any(|l| l.kind == Kind::SpendBudget)
            || self
                .of_session(caller, target, session)
                .iter()
                .any(|l| l.kind == Kind::SpendBudget)
    }

    /// Whether a session's tool call budget counts this request, so its reply's tool calls must
    /// be counted.
    pub fn counts_session_tool_calls(&self, caller: &Caller, target: Target<'_>) -> bool {
        self.iter().any(|l| {
            l.kind == Kind::ToolCallBudget
                && l.counts(caller.project_id, member_of(caller), caller.key_id)
                && l.scope.matches(target)
        })
    }
}

/// The session a request counts in for limits: the one its client names, as the key and member
/// that sent it. Only chat requests the gateway makes count; other requests, those the console
/// makes and those a source reports belong to no session here.
pub fn session_of(
    caller: &Caller,
    kind: kaeso_kpp::RequestKind,
    source: crate::model_api::hooks::Source,
    client: Option<&crate::model_api::client_session::ClientSession>,
) -> Option<SessionKey> {
    if kind != kaeso_kpp::RequestKind::Generate || source != crate::model_api::hooks::Source::Api {
        return None;
    }
    client.map(|c| SessionKey::of(&c.session, caller.key_id, member_of(caller)))
}

/// The limits a request of `user` in `project` may count against. A group's limits bind to the
/// member here; the groups are read only when the organization has a group's limit.
pub async fn limits_for(
    state: &CoreState,
    org: Uuid,
    project: Uuid,
    user: Option<Uuid>,
) -> Result<Applying, StoreError> {
    let (project, org_list) = tokio::join!(project_limits(state, project), org_limits(state, org));
    let org_list = org_list?;
    let groups = match user {
        Some(user)
            if org_list
                .iter()
                .any(|l| matches!(l.subject, Subject::Group(_))) =>
        {
            let of = member_groups(state, org, user).await?;
            org_list
                .iter()
                .filter(|l| matches!(l.subject, Subject::Group(g) if of.contains(&g)))
                .map(|l| l.bound_to(org, user))
                .collect()
        }
        _ => Vec::new(),
    };
    Ok(Applying {
        project: project?,
        org: org_list,
        groups,
    })
}

/// The limits a request starts under, kept with it for when they can't be read at its end.
pub async fn known_to(state: &CoreState, caller: &Caller) -> Option<Arc<Applying>> {
    limits_for(state, caller.org_id, caller.project_id, caller.user_id)
        .await
        .ok()
        .map(Arc::new)
}

/// The groups `user` is in, in `org`, as group limits read them.
pub async fn member_groups(
    state: &CoreState,
    org: Uuid,
    user: Uuid,
) -> Result<Arc<Vec<Uuid>>, StoreError> {
    state.reads.member_groups(org, user).await
}

/// Forgets the groups of people whose groups changed.
pub async fn forget_member_groups(state: &AppState, org: Uuid, users: &[Uuid]) {
    for user in users {
        state
            .caches
            .member_group_ids
            .invalidate(&format!("{org}:{user}"))
            .await;
    }
}

// A tool call counts when it is admitted, in the same per-second counter as a request rate, so
// the limits page reads it the same way. Like model requests, it passes unchecked when the
// counters can't be reached.
pub async fn admit_tool_call(
    state: &AppState,
    (org, project): (Uuid, Uuid),
    member: Option<Subject>,
    key: Option<Uuid>,
    at: OffsetDateTime,
) -> Result<(), Refusal> {
    let user = match member {
        Some(Subject::User(u)) => Some(u),
        _ => None,
    };
    let all = match limits_for(state, org, project, user).await {
        Ok(l) => l,
        Err(e) => {
            tracing::warn!(error = %e, "limits unavailable; the tool call passes unchecked");
            metrics::counter!(crate::metrics::FAIL_OPEN, "reason" => "limits").increment(1);
            return Ok(());
        }
    };
    let applicable = kaeso_core::limits::applicable_to_tools(all.iter(), project, member, key);
    count_one(state, &applicable, at, None).await
}

// A request that reaches a provider outside the model pipeline, such as asking how a video job
// stands or listing voices, spends the provider's quota with the organization's key, so it counts
// against the request rates of its project, member and key, and of its model's limits when it
// has one. It holds no reservation and passes unchecked when the counters can't be reached.
pub async fn admit_follow_up(
    state: &AppState,
    caller: &Caller,
    target: Option<Target<'_>>,
    at: OffsetDateTime,
) -> Result<(), Refusal> {
    let all = match limits_for(state, caller.org_id, caller.project_id, caller.user_id).await {
        Ok(l) => l,
        Err(e) => {
            tracing::warn!(error = %e, "limits unavailable; the request passes unchecked");
            metrics::counter!(crate::metrics::FAIL_OPEN, "reason" => "limits").increment(1);
            return Ok(());
        }
    };
    let applicable = kaeso_core::limits::applicable_to_follow_ups(
        all.iter(),
        caller.project_id,
        member_of(caller),
        caller.key_id,
        target,
    );
    count_one(state, &applicable, at, target.map(|t| t.provider)).await
}

// Asked before a request's guardrails run, so a caller over its request rate can't make Kaeso
// call them; counts nothing, as the request is counted when it is admitted or blocked.
pub async fn within_request_rates(
    state: &AppState,
    caller: &Caller,
    at: OffsetDateTime,
) -> Result<(), Refusal> {
    let all = match limits_for(state, caller.org_id, caller.project_id, caller.user_id).await {
        Ok(l) => l,
        Err(e) => {
            tracing::warn!(error = %e, "limits unavailable; the request passes unchecked");
            metrics::counter!(crate::metrics::FAIL_OPEN, "reason" => "limits").increment(1);
            return Ok(());
        }
    };
    let applicable: Vec<&Limit> = kaeso_core::limits::applicable_to_follow_ups(
        all.iter(),
        caller.project_id,
        member_of(caller),
        caller.key_id,
        None,
    )
    .into_iter()
    .filter(|l| l.enforced())
    .collect();
    if applicable.is_empty() {
        return Ok(());
    }
    let now = at.unix_timestamp();
    let mut pipe = redis::pipe();
    for l in &applicable {
        pipe.cmd("HGETALL").arg(state.valkey.key(&l.counter(at)));
    }
    let mut conn = state.valkey.conn();
    let windows: Vec<HashMap<String, i64>> =
        match tokio::time::timeout(VALKEY_DEADLINE, pipe.query_async(&mut conn)).await {
            Ok(Ok(w)) => w,
            Ok(Err(_)) | Err(_) => {
                tracing::warn!("rate counters unavailable; the request passes unchecked");
                metrics::counter!(crate::metrics::FAIL_OPEN, "reason" => "valkey").increment(1);
                return Ok(());
            }
        };
    let cutoff = now - 60;
    let book = rates::book(state);
    for (l, window) in applicable.iter().zip(&windows) {
        let live: Vec<(i64, i64)> = window
            .iter()
            .filter_map(|(s, n)| s.parse::<i64>().ok().map(|s| (s, *n)))
            .filter(|(s, _)| *s > cutoff)
            .collect();
        let used: i64 = live.iter().map(|(_, n)| n).sum();
        if used >= l.units(&book) {
            let oldest = live.iter().map(|(s, _)| *s).min().unwrap_or(now);
            metrics::counter!(crate::metrics::LIMIT_REFUSALS, "kind" => l.kind.as_str(), "level" => l.subject.level().as_str()).increment(1);
            return Err(refusal(l, at, Why::Over(oldest + 60 - now), None));
        }
    }
    Ok(())
}

// `provider` names the provider a refusal by a limit on it blames: the request's own.
async fn count_one(
    state: &AppState,
    applicable: &[&Limit],
    at: OffsetDateTime,
    provider: Option<&str>,
) -> Result<(), Refusal> {
    if applicable.is_empty() {
        return Ok(());
    }
    let now = at.unix_timestamp();
    let mut pipe = redis::pipe();
    for l in applicable {
        let counter = state.valkey.key(&l.counter(at));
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
    let mut conn = state.valkey.conn();
    let windows: Vec<HashMap<String, i64>> =
        match tokio::time::timeout(VALKEY_DEADLINE, pipe.query_async(&mut conn)).await {
            Ok(Ok(w)) => w,
            Ok(Err(e)) => {
                tracing::warn!(error = %e, "rate counters unavailable; the call passes unchecked");
                metrics::counter!(crate::metrics::FAIL_OPEN, "reason" => "valkey").increment(1);
                return Ok(());
            }
            Err(_) => {
                tracing::warn!("rate counters timed out; the call passes unchecked");
                metrics::counter!(crate::metrics::FAIL_OPEN, "reason" => "valkey").increment(1);
                return Ok(());
            }
        };
    let cutoff = now - 60;
    let book = rates::book(state);
    let mut refused = None;
    let mut undo = redis::pipe();
    for (l, window) in applicable.iter().zip(&windows) {
        let counter = state.valkey.key(&l.counter(at));
        let seconds: Vec<(i64, i64)> = window
            .iter()
            .filter_map(|(s, n)| s.parse::<i64>().ok().map(|s| (s, *n)))
            .collect();
        for (s, _) in seconds.iter().filter(|(s, _)| *s <= cutoff) {
            undo.cmd("HDEL").arg(&counter).arg(*s).ignore();
        }
        let used: i64 = seconds
            .iter()
            .filter(|(s, _)| *s > cutoff)
            .map(|(_, n)| n)
            .sum();
        if refused.is_none() && used > l.units(&book) {
            let oldest = seconds
                .iter()
                .filter(|(s, _)| *s > cutoff)
                .map(|(s, _)| *s)
                .min()
                .unwrap_or(now);
            metrics::counter!(crate::metrics::LIMIT_REFUSALS, "kind" => l.kind.as_str(), "level" => l.subject.level().as_str()).increment(1);
            let by = provider.map(|id| Serving {
                id: id.to_owned(),
                name: provider_name(id),
            });
            refused = Some(refusal(l, at, Why::Over(oldest + 60 - now), by.as_ref()));
        }
    }
    if refused.is_some() {
        for l in applicable {
            undo.cmd("HINCRBY")
                .arg(state.valkey.key(&l.counter(at)))
                .arg(now)
                .arg(-1)
                .ignore();
        }
    }
    let _: Result<(), _> = undo.query_async(&mut conn).await;
    refused.map_or(Ok(()), Err)
}

/// Whether a session that has run up `spent_nano_usd` so far still fits every hard spend budget
/// of its project, member, key and model, as their counters stand now.
pub async fn session_within_budgets(
    state: &AppState,
    caller: &Caller,
    target: (Uuid, &str, &Serving),
    at: OffsetDateTime,
    spent_nano_usd: i64,
) -> Result<(), Refusal> {
    hard_spend(state, caller, target, at, |used, limit| {
        used.saturating_add(spent_nano_usd) >= limit
    })
    .await
}

/// Whether every hard spend budget of the target has room for `worst_nano_usd` more, as
/// admission counts it: a budget that is used up refuses, one that fits it exactly doesn't.
pub async fn spend_fits(
    state: &AppState,
    caller: &Caller,
    target: (Uuid, &str, &Serving),
    at: OffsetDateTime,
    worst_nano_usd: i64,
) -> Result<(), Refusal> {
    hard_spend(state, caller, target, at, |used, limit| {
        used >= limit || used.saturating_add(worst_nano_usd) > limit
    })
    .await
}

async fn hard_spend(
    state: &AppState,
    caller: &Caller,
    (model, model_id, provider): (Uuid, &str, &Serving),
    at: OffsetDateTime,
    over: impl Fn(i64, i64) -> bool,
) -> Result<(), Refusal> {
    let Ok(all) = limits_for(state, caller.org_id, caller.project_id, caller.user_id).await else {
        return Ok(());
    };
    let applicable = limits::applicable(
        all.iter(),
        caller.project_id,
        member_of(caller),
        caller.key_id,
        Target::new(model, model_id, &provider.id),
    );
    if let Err(e) = settle(state, &applicable, at).await {
        tracing::warn!(error = %e, "cannot drop the budget counters of a failed charge");
    }
    for l in applicable
        .into_iter()
        .filter(|l| l.kind == Kind::SpendBudget && l.enforced())
    {
        let used = current(state, caller.project_id, l, at).await.unwrap_or(0);
        if over(used, l.units(&rates::book(state))) {
            metrics::counter!(crate::metrics::LIMIT_REFUSALS, "kind" => l.kind.as_str(), "level" => l.subject.level().as_str()).increment(1);
            return Err(refusal(l, at, Why::Over(0), Some(provider)));
        }
    }
    Ok(())
}

pub async fn forget(state: &AppState, project: Uuid) {
    state
        .caches
        .project_limits
        .invalidate(&project.to_string())
        .await;
}

pub async fn forget_org(state: &AppState, org: Uuid) {
    state.caches.org_limits.invalidate(&org.to_string()).await;
}

/// Forgets the cached limits of an organization and every project of it, which carry its time zone.
pub async fn forget_all_of_org(state: &AppState, org: Uuid) -> Result<(), StoreError> {
    forget_org(state, org).await;
    for project in kaeso_store::pg::projects::ids_of_org(&state.pg, org).await? {
        forget(state, project).await;
    }
    Ok(())
}

fn noun(subject: Subject) -> &'static str {
    match subject.level() {
        Level::Org => "the organization's",
        Level::Project => "the project's",
        Level::Member => "the member's",
        Level::Key => "this key's",
        Level::Group => "your group's",
    }
}

#[derive(Clone, Copy)]
enum Why {
    Over(i64),
    Busy,
    HeldByJobs,
    // A transcription, a translation or a voice change is made smaller by shorter audio, and the
    // spend of a web search by leaving it out, not by fewer output tokens.
    TooLarge { audio: bool, searches: bool },
}

// What part of a limit's scope the refused request fell under: its provider when the limit names
// it, so a limit on a whole provider says which; else its model.
fn scope_words(l: &Limit, by: Option<&Serving>) -> String {
    if l.scope.is_every() {
        return String::new();
    }
    match by {
        Some(p) if l.scope.names_provider(&p.id) => format!(" for {}", p.name),
        _ => " for this model".to_owned(),
    }
}

// A follow-up knows only the provider's id; a custom provider is named by it.
fn provider_name(id: &str) -> String {
    kaeso_core::provider::provider(id).map_or_else(|| id.to_owned(), |p| p.name.to_owned())
}

fn refusal(l: &Limit, now: OffsetDateTime, why: Why, by: Option<&Serving>) -> Refusal {
    let scope = scope_words(l, by);
    match why {
        Why::Busy => Refusal {
            status: 429,
            message: format!(
                "{} {}{scope} is nearly used up by requests in progress; retry in a moment.",
                capitalise(noun(l.subject)),
                l.describe()
            ),
            retry_after: Some(Duration::from_secs(1)),
            retry: None,
            param: None,
            left: None,
        },
        Why::HeldByJobs => Refusal {
            status: 429,
            message: format!(
                "{} {}{scope} is held by videos still being made; retry once they have ended.",
                capitalise(noun(l.subject)),
                l.describe()
            ),
            retry_after: Some(JOB_RETRY),
            retry: None,
            param: None,
            left: None,
        },
        Why::TooLarge { audio: true, .. } => Refusal {
            status: 429,
            message: format!(
                "This request could exceed {} {}{scope}; send shorter audio.",
                noun(l.subject),
                l.describe()
            ),
            retry_after: None,
            retry: Some(kaeso_kpp::Retry::Futile),
            param: None,
            left: None,
        },
        Why::TooLarge { searches: true, .. } if l.kind == Kind::SpendBudget => Refusal {
            status: 429,
            message: format!(
                "This request could exceed {} {}{scope}; send it without a web search.",
                noun(l.subject),
                l.describe()
            ),
            retry_after: None,
            retry: Some(kaeso_kpp::Retry::Futile),
            param: None,
            left: None,
        },
        Why::TooLarge { .. } => Refusal {
            status: 429,
            message: format!(
                "This request could exceed {} {}{scope}; ask for fewer output tokens.",
                noun(l.subject),
                l.describe()
            ),
            retry_after: None,
            retry: Some(kaeso_kpp::Retry::Futile),
            param: None,
            left: None,
        },
        Why::Over(retry) if l.kind.is_rate() => {
            let secs = u64::try_from(retry.max(1)).unwrap_or(1);
            Refusal {
                status: 429,
                message: format!(
                    "Rate limit reached: {} {}{scope}; retry in {}.",
                    noun(l.subject),
                    l.describe(),
                    crate::auth::throttle::wait(secs)
                ),
                retry_after: Some(Duration::from_secs(secs)),
                retry: None,
                param: None,
                left: None,
            }
        }
        Why::Over(_) if l.period == Period::Session => Refusal {
            status: 429,
            message: format!(
                "Session limit reached: {} {}{scope}; start a new session.",
                noun(l.subject),
                l.describe()
            ),
            // The session never frees it up; a new session, or a raised limit, can pass.
            retry_after: None,
            retry: Some(kaeso_kpp::Retry::AfterReset),
            param: None,
            left: None,
        },
        Why::Over(retry) => {
            // A rolling window frees up as its oldest hour leaves it, which admission works out in
            // whole seconds from the second `now` falls in, so that hour ends exactly.
            let reset_at = match l.rolling {
                Some(_) => (retry > 0)
                    .then(|| OffsetDateTime::from_unix_timestamp(now.unix_timestamp() + retry).ok())
                    .flatten(),
                None => l.resets_at(now),
            };
            let at = |t: OffsetDateTime| {
                t.format(&time::format_description::well_known::Rfc3339)
                    .unwrap_or_default()
            };
            let resets = match (l.rolling, reset_at) {
                (Some(_), Some(t)) => format!("its oldest use leaves the window at {}.", at(t)),
                (Some(_), None) => "it frees up as its oldest use leaves the window.".to_owned(),
                (None, Some(t)) => format!("it resets at {}.", at(t)),
                (None, None) => "it does not reset, so raise the limit to continue.".to_owned(),
            };
            Refusal {
                status: 429,
                message: format!(
                    "Budget used up: {} {}{scope}; {resets}",
                    noun(l.subject),
                    l.describe()
                ),
                // A total budget has no reset and so no `Retry-After`; it is still a used-up
                // quota, which only a raised limit lifts.
                retry_after: reset_at.map(|t| until(now, t)),
                retry: Some(kaeso_kpp::Retry::AfterReset),
                param: None,
                left: None,
            }
        }
    }
}

// The wait until a budget's period resets, in whole seconds rounded up so a retry at that
// moment finds the new period.
fn until(now: OffsetDateTime, reset: OffsetDateTime) -> Duration {
    let left = reset - now;
    let secs = left.whole_seconds().max(0) + i64::from(left.subsec_nanoseconds() > 0);
    Duration::from_secs(u64::try_from(secs.max(1)).unwrap_or(1))
}

fn unpriced_refusal(subject: Subject, u: &Unpriced) -> Refusal {
    let feature = &u.feature;
    let message = match (subject.level(), u.lacks) {
        (Level::Org, Some(Lacks::Cap(cap))) => {
            format!("The organization has a spend budget, so a web search needs `{cap}`.")
        }
        (Level::Project, Some(Lacks::Cap(cap))) => {
            format!("The project has a spend budget, so a web search needs `{cap}`.")
        }
        (Level::Member, Some(Lacks::Cap(cap))) => {
            format!("The member has a spend budget, so a web search needs `{cap}`.")
        }
        (Level::Key, Some(Lacks::Cap(cap))) => {
            format!("This key has a spend budget, so a web search needs `{cap}`.")
        }
        (Level::Group, Some(Lacks::Cap(cap))) => {
            format!("Your group has a spend budget, so a web search needs `{cap}`.")
        }
        (Level::Org, Some(Lacks::Price)) => {
            "The organization has a spend budget, so a web search needs a price in Models › Prices."
                .to_owned()
        }
        (Level::Project, Some(Lacks::Price)) => {
            "The project has a spend budget, so a web search needs a price in Models › Prices."
                .to_owned()
        }
        (Level::Member, Some(Lacks::Price)) => {
            "The member has a spend budget, so a web search needs a price in Models › Prices."
                .to_owned()
        }
        (Level::Key, Some(Lacks::Price)) => {
            "This key has a spend budget, so a web search needs a price in Models › Prices."
                .to_owned()
        }
        (Level::Group, Some(Lacks::Price)) => {
            "Your group has a spend budget, so a web search needs a price in Models › Prices."
                .to_owned()
        }
        (level, None) => unpriced_message(level, feature),
    };
    Refusal {
        status: 403,
        message,
        retry_after: None,
        retry: None,
        param: Some(u.param),
        left: None,
    }
}

fn unpriced_message(level: Level, feature: &str) -> String {
    match level {
        Level::Org => format!(
            "The organization has a spend budget that can't price `{feature}`; ask an admin."
        ),
        Level::Project => {
            format!("The project has a spend budget that can't price `{feature}`; ask an admin.")
        }
        Level::Member => {
            format!("The member has a spend budget that can't price `{feature}`; ask an admin.")
        }
        Level::Key => {
            format!("This key has a spend budget that can't price `{feature}`; ask an admin.")
        }
        Level::Group => {
            format!("Your group has a spend budget that can't price `{feature}`; ask an admin.")
        }
    }
}

fn capitalise(s: &str) -> String {
    let mut c = s.chars();
    c.next()
        .map(|f| f.to_uppercase().chain(c).collect())
        .unwrap_or_default()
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

// What `l` has used: what PostgreSQL has and what this gateway has yet to write, each write once.
// For a rebuild, the second is read under the gate it then sets the counter under.
async fn read_used<'a>(
    state: &'a AppState,
    project: Uuid,
    l: &Limit,
    span: Span,
    // For a rebuild: the writes of other gateways PostgreSQL has.
    others: Option<&[Uuid]>,
) -> Result<Read<'a>, LimitsError> {
    let (pg, project_id) = (&state.pg, Some(project));
    let reading = state.usage.reading();
    for _ in 0..READS {
        let mut asked = reading.writes();
        asked.extend(others.unwrap_or_default());
        let (mut sums, beside) = match span {
            Span::Whole(past) => {
                let (used, beside) = store::used_beside(pg, project_id, l, past, &asked).await?;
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
            let alone = tokio::time::timeout(GATE_DEADLINE, state.charging.rebuilding()).await;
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
            let mut writes: Vec<(Uuid, bool)> = asked.iter().map(|id| (*id, held(id))).collect();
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
    state: &AppState,
    project: Uuid,
    l: &Limit,
    past: Past,
) -> Result<store::Used, LimitsError> {
    let read = read_used(state, project, l, Span::Whole(past), None).await?;
    Ok(read.sums.into_values().next().unwrap_or_default())
}

async fn mark(state: &AppState, counters: &[String]) -> Result<(), LimitsError> {
    let mut script = MARK_SCRIPT.prepare_invoke();
    for key in counters {
        script.key(key);
    }
    let mut conn = state.valkey.conn();
    tokio::time::timeout(VALKEY_DEADLINE, script.invoke_async::<i64>(&mut conn))
        .await
        .map_err(|_| LimitsError::Timeout)??;
    Ok(())
}

/// Marks the counters of `limits`, which are missing, and has the other gateways write what they
/// hold, once for all of them. Waits as long as for any answer of Valkey, the turn included. When
/// the question can't be put or takes longer, the counters are built as well and raised later.
pub async fn hear_others(
    state: &AppState,
    limits: impl IntoIterator<Item = &Limit>,
    at: OffsetDateTime,
) -> Heard {
    let counters: Vec<String> = limits
        .into_iter()
        .filter(|l| is_rebuilt(l))
        .map(|l| state.valkey.key(&l.counter(at)))
        .collect();
    if counters.is_empty() {
        return Heard::default();
    }
    match tokio::time::timeout(VALKEY_DEADLINE, others::hear(state, counters)).await {
        Ok(heard) => heard,
        Err(_) => Heard::unknown(),
    }
}

/// When a counter that was built without an answer of every gateway is compared once more: longer
/// than the time between two writes of a gateway.
pub const RAISED_AFTER: Duration = Duration::from_secs(15);

/// Raises a counter to what its limit has used at least by now. What is read may lack what other
/// gateways hold, never the reverse, so the higher of the two is the closer one.
pub async fn raise(
    state: &AppState,
    project: Uuid,
    l: &Limit,
    at: OffsetDateTime,
) -> Result<bool, LimitsError> {
    let span = span_of(l, at);
    let read = read_used(state, project, l, span, Some(&[])).await?;
    let mut script = RAISE_SCRIPT.key(state.valkey.key(&l.counter(at)));
    script.arg(if l.rolling.is_some() { "a" } else { "v" });
    for (slot, used) in &read.sums {
        let (units, count) = match span {
            Span::Whole(_) => ("v".to_owned(), "n".to_owned()),
            Span::Hours(..) => (format!("b{slot}"), format!("c{slot}")),
        };
        script.arg(units).arg(units_used(l, used));
        script.arg(count).arg(used.succeeded);
    }
    let mut conn = state.valkey.conn();
    Ok(script.invoke_async::<i64>(&mut conn).await? == 1)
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

async fn rebuild(
    state: &AppState,
    project: Uuid,
    l: &Limit,
    now: OffsetDateTime,
    heard: &Heard,
) -> Result<(), LimitsError> {
    let mut others = heard.written.clone();
    // Another gateway may write again after it has answered, such as for a third one's question.
    // A charge kept with such a write names it, and the sums are read again with it.
    for _ in 0..READS {
        let unknown = set_from_usage(state, project, l, now, &others).await?;
        if unknown.is_empty() {
            if heard.missing > 0 {
                others::raise_later(state, project, l, now);
            }
            return Ok(());
        }
        others.extend(unknown);
    }
    Err(LimitsError::NotRebuilt)
}

// Sets a missing counter from the usage, or gives the writes to ask about as well.
async fn set_from_usage(
    state: &AppState,
    project: Uuid,
    l: &Limit,
    now: OffsetDateTime,
    others: &[Uuid],
) -> Result<Vec<Uuid>, LimitsError> {
    let read = read_used(state, project, l, span_of(l, now), Some(others)).await?;
    let average = if read.sums.values().all(|u| u.succeeded == 0) {
        average(state, project, l, now, |u| units_used(l, u)).await?
    } else {
        0
    };
    let key = state.valkey.key(&l.counter(now));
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
    let mut conn = state.valkey.conn();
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
    state: &AppState,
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
    let (history, _) = store::used_beside(&state.pg, Some(project), l, past, &[]).await?;
    Ok(if history.succeeded > 0 {
        units(&history).saturating_add(history.succeeded - 1) / history.succeeded
    } else {
        0
    })
}

async fn rebuild_once(
    state: &AppState,
    project: Uuid,
    l: &Limit,
    now: OffsetDateTime,
    heard: &Heard,
) -> Result<(), Arc<LimitsError>> {
    let key = state.valkey.key(&l.counter(now));
    let (st, limit, heard) = (state.clone(), l.clone(), heard.clone());
    state
        .rebuilds
        .run(key, move || async move {
            rebuild(&st, project, &limit, now, &heard).await
        })
        .await
}

// Admits a request with its session's limits bound to `session`; `None` when `gated` and the
// session is one more than its key and member may start today.
async fn admit_in(
    state: &AppState,
    a: &Admission,
    all: &Applying,
    targets: &[Target<'_>],
    (session, gated): (Option<SessionKey>, bool),
) -> Option<Result<Reservation, Refusal>> {
    let (mut applicable, sessions) = all.of_any(&a.caller, targets, session.as_ref(), a.timeout);
    applicable.extend(sessions.iter());
    if applicable.is_empty() {
        return Some(Ok(Reservation::default()));
    }
    if let Some(u) = &a.unpriced
        && let Some(l) = applicable
            .iter()
            .filter(|l| l.kind == Kind::SpendBudget)
            .max_by_key(|l| l.subject.level())
    {
        metrics::counter!(crate::metrics::LIMIT_REFUSALS, "kind" => l.kind.as_str(), "level" => l.subject.level().as_str()).increment(1);
        return Some(Err(unpriced_refusal(l.subject, u)));
    }
    if let Err(e) = settle(state, &applicable, a.at).await {
        return Some(fail(&applicable, &e));
    }
    let gate = (gated && !sessions.is_empty())
        .then(|| session.as_ref().map(|s| (session_gate(state, a, a.at), s)))
        .flatten();
    let book = rates::book(state);
    for attempt in 0..2 {
        let refused = |i: usize, why: Why| {
            let l = applicable.get(i).copied().ok_or_else(unavailable)?;
            metrics::counter!(crate::metrics::LIMIT_REFUSALS, "kind" => l.kind.as_str(), "level" => l.subject.level().as_str()).increment(1);
            let mut r = refusal(l, a.at, why, Some(&a.provider));
            // Nothing is left of a limit that is used up or held by requests in flight.
            r.left = match why {
                Why::Over(retry) => left(l, a.at, l.units(&book), retry, &book),
                Why::Busy => left(l, a.at, l.units(&book), 1, &book),
                Why::HeldByJobs => left(l, a.at, l.units(&book), job_retry(), &book),
                Why::TooLarge { .. } => None,
            };
            Err(r)
        };
        let gate = gate.as_ref().map(|(set, s)| (set.as_str(), *s));
        match run_admit(state, a, &applicable, gate).await {
            Ok(Admit::Pass(used)) => {
                let mut held = reservation(state, a, targets, &applicable);
                held.left = applicable
                    .iter()
                    .zip(used)
                    .filter_map(|(l, (used, reset))| left(l, a.at, used, reset, &book))
                    .collect();
                if !sessions.is_empty() {
                    held.session.clone_from(&session);
                }
                return Some(Ok(held));
            }
            Ok(Admit::OverCap) => return None,
            Ok(Admit::Refused(i, retry)) => return Some(refused(i, Why::Over(retry))),
            Ok(Admit::Busy(i)) => return Some(refused(i, Why::Busy)),
            Ok(Admit::HeldByJobs(i)) => return Some(refused(i, Why::HeldByJobs)),
            Ok(Admit::TooLarge(i)) => {
                return Some(refused(
                    i,
                    Why::TooLarge {
                        audio: a.sends_audio,
                        searches: a.runs_searches,
                    },
                ));
            }
            Ok(Admit::Missing(list)) if attempt == 0 => {
                let missing: Vec<&Limit> = list
                    .into_iter()
                    .filter_map(|i| applicable.get(i).copied())
                    .collect();
                let heard = hear_others(state, missing.iter().copied(), a.at).await;
                for l in missing {
                    let project = a.caller.project_id;
                    if let Err(e) = rebuild_once(state, project, l, a.at, &heard).await {
                        return Some(fail(&applicable, &e));
                    }
                }
            }
            Ok(Admit::Missing(_)) => {
                return Some(fail(&applicable, &LimitsError::NotRebuilt));
            }
            Err(e) => return Some(fail(&applicable, &e)),
        }
    }
    Some(fail(&applicable, &LimitsError::NotRebuilt))
}

// The sessions a key and member started today, which `ADMIT` counts against
// `MAX_SESSIONS_PER_DAY`.
fn session_gate(state: &AppState, a: &Admission, at: OffsetDateTime) -> String {
    let owner = SessionKey::overflow(a.caller.key_id, member_of(&a.caller));
    state
        .valkey
        .key(&format!("sessgate:{}:{}", owner.as_str(), at.date()))
}

#[derive(Debug, Default)]
pub struct ValkeyLimits;

impl Limits for ValkeyLimits {
    fn admits_unlimited(&self) -> bool {
        false
    }

    fn admit<'a>(
        &'a self,
        state: &'a AppState,
        a: &'a Admission,
    ) -> BoxFuture<'a, Result<Reservation, Refusal>> {
        Box::pin(async move {
            let all = match limits_for(
                state,
                a.caller.org_id,
                a.caller.project_id,
                a.caller.user_id,
            )
            .await
            {
                Ok(l) => l,
                Err(e) => {
                    tracing::error!(error = %e, "cannot load limits; refusing the request");
                    return Err(Refusal {
                        status: 503,
                        message:
                            "Kaeso cannot check this project's limits right now; try again shortly."
                                .into(),
                        retry_after: Some(RECHECK_AFTER),
                        retry: None,
                        param: None,
                        left: None,
                    });
                }
            };
            let targets: Vec<Target<'_>> = std::iter::once((&a.catalogue_model_id, &a.model_id))
                .chain(a.further.iter().map(|(id, model)| (id, model)))
                .map(|(id, model)| Target::new(*id, model, &a.provider.id))
                .collect();
            match admit_in(state, a, &all, &targets, (a.session.clone(), true)).await {
                Some(done) => done,
                // The key and member started too many sessions today: this one shares their
                // overflow session's counters.
                None => {
                    let overflow = SessionKey::overflow(a.caller.key_id, member_of(&a.caller));
                    admit_in(state, a, &all, &targets, (Some(overflow), false))
                        .await
                        .unwrap_or_else(|| fail(&[], &LimitsError::NotRebuilt))
                }
            }
        })
    }

    fn release<'a>(
        &'a self,
        state: &'a AppState,
        held: &'a Reservation,
        request_id: &'a str,
    ) -> BoxFuture<'a, ()> {
        Box::pin(async move {
            if let Err(e) = release(state, held, request_id).await {
                metrics::counter!(crate::metrics::VALKEY_FAILURES, "operation" => "reservation")
                    .increment(1);
                tracing::warn!(error = %e, "cannot release a failed step's reservation; it expires with its timeout");
            }
        })
    }
}

const RECHECK_AFTER: Duration = crate::model_api::errors::STORE_RETRY_AFTER;

fn unavailable() -> Refusal {
    Refusal {
        status: 503,
        message: "Kaeso cannot check this project's hard budgets right now; try again shortly."
            .into(),
        retry_after: Some(RECHECK_AFTER),
        retry: None,
        param: None,
        left: None,
    }
}

// What the reply header says of a limit: its name, amount, what is left and when it frees up.
// Only enforced limits (rates and hard budgets) are reported; `used` is -1 for the others.
fn left(l: &Limit, at: OffsetDateTime, used: i64, reset: i64, book: &RateBook) -> Option<Left> {
    if !l.enforced() || used < 0 {
        return None;
    }
    let kind = match (l.kind, l.measure) {
        (Kind::RequestRate | Kind::RequestBudget, _) => "requests",
        (Kind::TokenRate | Kind::TokenBudget, Measure::All) => "tokens",
        (Kind::TokenRate | Kind::TokenBudget, Measure::Input) => "input_tokens",
        (Kind::TokenRate | Kind::TokenBudget, Measure::Output) => "output_tokens",
        (Kind::TokenRate | Kind::TokenBudget, Measure::Cached) => "cached_tokens",
        (Kind::SpendBudget, _) => "spend",
        (Kind::ToolCallRate | Kind::ToolCallBudget, _) => "tool_calls",
        (Kind::Duration, _) => "seconds",
    };
    // A rolling window frees its oldest hour next, which admission works out.
    let reset = if l.period == Period::Session {
        None
    } else if l.kind.is_rate() || l.rolling.is_some() {
        Some(reset.max(0))
    } else {
        l.resets_at(at).map(|t| (t - at).whole_seconds().max(0))
    };
    let window = match (l.rolling, l.period) {
        (Some(days), Period::Day) => format!("{days}d"),
        (Some(hours), _) => format!("{hours}h"),
        (None, p) => p.as_str().to_owned(),
    };
    let counts = match l.kind {
        Kind::RequestRate | Kind::RequestBudget => Counts::Requests,
        Kind::TokenRate | Kind::TokenBudget => Counts::Tokens(l.measure),
        Kind::SpendBudget => Counts::Spend,
        Kind::ToolCallRate | Kind::ToolCallBudget => Counts::ToolCalls,
        Kind::Duration => Counts::Seconds,
    };
    let window_minutes = match (l.rolling, l.period) {
        (Some(days), Period::Day) => Some(i64::from(days) * 1440),
        (Some(hours), _) => Some(i64::from(hours) * 60),
        (None, p) => window_minutes(p),
    };
    Some(Left {
        name: format!(
            "{}.{kind}.{window}",
            if l.each {
                "group_each"
            } else {
                l.subject.level().as_str()
            }
        ),
        model: !l.scope.models.is_empty() || !l.scope.named.is_empty(),
        provider: !l.scope.providers.is_empty(),
        spend: l.kind == Kind::SpendBudget,
        limit: l.units(book),
        remaining: l.units(book).saturating_sub(used).max(0),
        reset,
        counts,
        budget: !l.kind.is_rate(),
        window_minutes,
    })
}

// A month counts as 30 days, as clients that name a window by its length take it.
fn window_minutes(p: Period) -> Option<i64> {
    match p {
        Period::Minute => Some(1),
        Period::Hour => Some(60),
        Period::Day => Some(1440),
        Period::Week => Some(10_080),
        Period::Month => Some(43_200),
        Period::Total | Period::Session => None,
    }
}

fn reserves(l: &Limit) -> bool {
    l.kind == Kind::TokenRate || (!l.kind.is_rate() && l.enforced())
}

fn reservation(
    state: &AppState,
    a: &Admission,
    targets: &[Target<'_>],
    applicable: &[&Limit],
) -> Reservation {
    let holds = |of: &dyn Fn(&Limit) -> bool| {
        applicable
            .iter()
            .filter(|l| reserves(l) && of(l))
            .map(|l| state.valkey.key(&l.holds(a.at)))
            .collect::<Vec<_>>()
    };
    let beside = match targets {
        [own, _, ..] => Some(holds(&|l| !l.scope.matches(*own))),
        _ => None,
    };
    Reservation {
        holds: holds(&|_| true),
        beside,
        ttl: in_flight_ttl(a.timeout),
        left: Vec::new(),
        session: None,
    }
}

pub async fn release(
    state: &AppState,
    held: &Reservation,
    request_id: &str,
) -> Result<(), LimitsError> {
    if !held.is_held() {
        return Ok(());
    }
    let mut script = RELEASE_SCRIPT.prepare_invoke();
    for key in &held.holds {
        script.key(key);
    }
    script.arg(request_id);
    let mut conn = state.valkey.conn();
    tokio::time::timeout(VALKEY_DEADLINE, script.invoke_async::<i64>(&mut conn))
        .await
        .map_err(|_| LimitsError::Timeout)??;
    Ok(())
}

pub async fn extend(
    state: &AppState,
    held: &Reservation,
    request_id: &str,
) -> Result<(), LimitsError> {
    if !held.is_held() {
        return Ok(());
    }
    let until = state.clock.now().unix_timestamp().saturating_add(held.ttl);
    let mut script = EXTEND_SCRIPT.prepare_invoke();
    for key in &held.holds {
        script.key(key);
    }
    script.arg(request_id).arg(until).arg(held.ttl);
    let mut conn = state.valkey.conn();
    tokio::time::timeout(VALKEY_DEADLINE, script.invoke_async::<i64>(&mut conn))
        .await
        .map_err(|_| LimitsError::Timeout)??;
    Ok(())
}

fn fail(applicable: &[&Limit], error: &LimitsError) -> Result<Reservation, Refusal> {
    metrics::counter!(crate::metrics::VALKEY_FAILURES, "operation" => "limits").increment(1);
    if applicable.iter().any(|l| !l.kind.is_rate() && l.hard) {
        tracing::warn!(
            error = %error,
            "limit counters unavailable; refusing a request under a hard budget"
        );
        Err(unavailable())
    } else {
        tracing::warn!(
            error = %error,
            "limit counters unavailable; the request passes unchecked"
        );
        metrics::counter!(crate::metrics::FAIL_OPEN, "reason" => "valkey").increment(1);
        Ok(Reservation::default())
    }
}

enum Admit {
    /// Each limit's used amount and rate reset, `-1` where there is nothing to say.
    Pass(Vec<(i64, i64)>),
    Refused(usize, i64),
    Busy(usize),
    HeldByJobs(usize),
    TooLarge(usize),
    Missing(Vec<usize>),
    /// The session would be one more than its key and member may start today.
    OverCap,
}

async fn run_admit(
    state: &AppState,
    a: &Admission,
    applicable: &[&Limit],
    gate: Option<(&str, &SessionKey)>,
) -> Result<Admit, LimitsError> {
    let now = a.at.unix_timestamp();
    let book = rates::book(state);
    let mut script = ADMIT_SCRIPT.prepare_invoke();
    script.arg(now).arg(a.request_id.to_string());
    for l in applicable {
        script
            .key(state.valkey.key(&l.counter(a.at)))
            .arg(script_type(l))
            .arg(l.units(&book))
            .arg(if l.enforced() { "1" } else { "0" })
            .arg(a.worst.units(l.kind, l.measure))
            .arg(match l.kind {
                Kind::SpendBudget if a.spend_bounded => "1",
                Kind::SpendBudget => "0",
                // A request's tool calls are never known before its reply, so the session's own
                // average stands in for them, as for any request whose worst case is known.
                Kind::ToolCallBudget => "1",
                _ if a.worst.bounded => "1",
                _ => "0",
            })
            .arg(first_hour(l, a.at));
    }
    for l in applicable {
        script.key(state.valkey.key(&l.holds(a.at)));
    }
    match gate {
        Some((set, session)) => {
            script
                .key(set)
                .arg(limits::MAX_SESSIONS_PER_DAY)
                .arg(session.as_str())
                .arg(1);
        }
        None => {
            script.arg(0);
        }
    }
    script.arg(in_flight_ttl(a.timeout));
    let mut conn = state.valkey.conn();
    let out: Vec<i64> = tokio::time::timeout(VALKEY_DEADLINE, script.invoke_async(&mut conn))
        .await
        .map_err(|_| LimitsError::Timeout)??;
    let index = |i: i64| usize::try_from(i - 1).unwrap_or(usize::MAX);
    Ok(match out.as_slice() {
        [0, rest @ ..] if rest.len() == applicable.len() * 2 => Admit::Pass(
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

#[derive(Clone, Copy, Debug, Default)]
pub struct Charge {
    /// Every token, as `cost::total_tokens` counts them; the rest split them for measures.
    pub tokens: i64,
    pub input: i64,
    pub output: i64,
    pub cache_read: i64,
    pub cache_write: i64,
    pub nano_usd: i64,
    pub succeeded: bool,
    /// What it adds to request budgets: one for a request that succeeded, none for the end of a
    /// job, whose request counted when it was started.
    pub requests: i64,
    /// The tool calls its reply made, which a session's tool call budget counts.
    pub tool_calls: i64,
    /// The write its usage goes to PostgreSQL with.
    pub write: Uuid,
}

/// Builds the counters of the limits an observed request is charged to, as admission does for
/// the gateway's own requests, so its charge and the alerts it crosses land. Runs before the
/// request's usage is buffered: a rebuild counts buffered usage, and would count it twice.
pub async fn prepare_observed(
    state: &AppState,
    caller: &Caller,
    target: Target<'_>,
    at: OffsetDateTime,
) {
    let all = match limits_for(state, caller.org_id, caller.project_id, caller.user_id).await {
        Ok(all) => all,
        Err(e) => {
            tracing::warn!(error = %e, "cannot read the project's limits for an observed request");
            return;
        }
    };
    let applicable = limits::applicable(
        all.iter(),
        caller.project_id,
        member_of(caller),
        caller.key_id,
        target,
    );
    let budgets: Vec<&Limit> = applicable
        .into_iter()
        .filter(|l| !l.kind.is_rate())
        .collect();
    let heard = hear_others(state, budgets.iter().copied(), at).await;
    for l in budgets {
        if let Err(e) = rebuild_once(state, caller.project_id, l, at, &heard).await {
            tracing::warn!(error = %e, "cannot build a limit counter for an observed request");
        }
    }
}

/// Adds what a request used to the counters of its limits. `known` are the limits it was admitted
/// under, for when PostgreSQL can't say which ones apply now.
pub async fn charge(
    state: &AppState,
    caller: &Caller,
    target: Target<'_>,
    known: Option<&Applying>,
    (request_id, at): (&str, OffsetDateTime),
    usage: Charge,
) -> Result<Vec<(Limit, i64, i64)>, LimitsError> {
    charge_session(
        state,
        caller,
        (target, None),
        known,
        (request_id, at),
        usage,
    )
    .await
}

/// Charges a request as [`charge`] does, and the limits of its session too.
pub async fn charge_session(
    state: &AppState,
    caller: &Caller,
    (target, session): (Target<'_>, Option<&SessionKey>),
    known: Option<&Applying>,
    (request_id, at): (&str, OffsetDateTime),
    usage: Charge,
) -> Result<Vec<(Limit, i64, i64)>, LimitsError> {
    let owed = || Owed::new(caller, target, request_id, at, false);
    let all = limits_to_charge(state, caller, known, owed).await?;
    let sessions = all.limits().of_session(caller, target, session);
    let applicable = limits::applicable(
        all.limits().iter(),
        caller.project_id,
        member_of(caller),
        caller.key_id,
        target,
    );
    let charged: Vec<&Limit> = applicable
        .into_iter()
        .filter(|l| l.kind != Kind::RequestRate)
        .chain(sessions.iter())
        .collect();
    charge_all(state, &all, &charged, (request_id, at), usage, owed).await
}

// The limits a charge counts against.
enum ToCharge<'a> {
    Current(Applying),
    // They can't be read: those its request was admitted under.
    Known(&'a Applying),
}

impl ToCharge<'_> {
    fn limits(&self) -> &Applying {
        match self {
            ToCharge::Current(all) => all,
            ToCharge::Known(all) => all,
        }
    }
}

// The limits a charge counts against. When neither PostgreSQL nor its request says which they
// are, the charge is owed: every counter it may belong to is dropped before it is read again.
async fn limits_to_charge<'a>(
    state: &AppState,
    caller: &Caller,
    known: Option<&'a Applying>,
    owed: impl Fn() -> Owed,
) -> Result<ToCharge<'a>, LimitsError> {
    let e = match limits_for(state, caller.org_id, caller.project_id, caller.user_id).await {
        Ok(all) => return Ok(ToCharge::Current(all)),
        Err(e) => e,
    };
    if let Some(all) = known {
        tracing::warn!(error = %e, "cannot read the limits a request counts against; charging those it was admitted under");
        return Ok(ToCharge::Known(all));
    }
    tracing::warn!(error = %e, "cannot read the limits a request counts against; their counters are rebuilt before they are read again");
    state.distrusted.owe(owed());
    Err(e.into())
}

async fn charge_all(
    state: &AppState,
    all: &ToCharge<'_>,
    charged: &[&Limit],
    (request_id, at): (&str, OffsetDateTime),
    usage: Charge,
    owed: impl Fn() -> Owed,
) -> Result<Vec<(Limit, i64, i64)>, LimitsError> {
    // A limit set since the request was admitted isn't among those, so it is still owed.
    if matches!(all, ToCharge::Known(_)) {
        let mut owed = owed();
        owed.dropped = charged.iter().map(|l| l.counter(at)).collect();
        state.distrusted.owe(owed);
    }
    if charged.is_empty() {
        return Ok(Vec::new());
    }
    match run_charge(state, charged, request_id, at, usage).await {
        Ok(moved) => Ok(moved),
        Err(e) => {
            distrust(state, charged, &[request_id.to_owned()], at).await;
            Err(e)
        }
    }
}

/// Builds the missing counters of the budgets a charge to `target` at `at` will count in, as
/// admission does, such as a budget made while a realtime session runs or a new budget period it
/// runs into. Run it before buffering the usage to charge: the charge then moves the counter, and
/// the alerts it crosses are sent.
pub async fn build_missing(
    state: &AppState,
    caller: &Caller,
    target: Target<'_>,
    at: OffsetDateTime,
) {
    let Ok(all) = limits_for(state, caller.org_id, caller.project_id, caller.user_id).await else {
        return;
    };
    let budgets: Vec<&Limit> = limits::applicable(
        all.iter(),
        caller.project_id,
        member_of(caller),
        caller.key_id,
        target,
    )
    .into_iter()
    .filter(|l| !l.kind.is_rate())
    .collect();
    if budgets.is_empty() {
        return;
    }
    let mut pipe = redis::pipe();
    for l in &budgets {
        pipe.cmd("HEXISTS")
            .arg(state.valkey.key(&l.counter(at)))
            .arg(if l.rolling.is_some() { "a" } else { "v" });
    }
    let mut conn = state.valkey.conn();
    let built: Vec<bool> =
        match tokio::time::timeout(VALKEY_DEADLINE, pipe.query_async(&mut conn)).await {
            Ok(Ok(built)) => built,
            _ => return,
        };
    let missing: Vec<&Limit> = budgets
        .into_iter()
        .zip(built)
        .filter_map(|(l, built)| (!built).then_some(l))
        .collect();
    let heard = hear_others(state, missing.iter().copied(), at).await;
    for l in missing {
        if let Err(e) = rebuild_once(state, caller.project_id, l, at, &heard).await {
            tracing::warn!(error = %e, "cannot build a limit counter before a charge");
        }
    }
}

/// Builds the counters of budgets a charge found missing all the same, such as one that expired
/// between [`build_missing`] and the charge. The rebuild counts the usage the charge's caller
/// already buffered, so that usage counts once.
pub async fn build_skipped(
    state: &AppState,
    caller: &Caller,
    target: Target<'_>,
    at: OffsetDateTime,
    charged: &[(Limit, i64, i64)],
) {
    let Ok(all) = limits_for(state, caller.org_id, caller.project_id, caller.user_id).await else {
        return;
    };
    let skipped = limits::applicable(
        all.iter(),
        caller.project_id,
        member_of(caller),
        caller.key_id,
        target,
    )
    .into_iter()
    .filter(|l| !l.kind.is_rate() && !charged.iter().any(|(c, _, _)| c.id == l.id))
    .collect::<Vec<_>>();
    let heard = hear_others(state, skipped.iter().copied(), at).await;
    for l in skipped {
        if let Err(e) = rebuild_once(state, caller.project_id, l, at, &heard).await {
            tracing::warn!(error = %e, "cannot build a limit counter a charge found missing");
        }
    }
}

/// Counts the request that started a video or an image generation in its request budgets, which
/// releases what it held of them; its other reservations stay with the job until it ends.
pub async fn charge_started_job(
    state: &AppState,
    caller: &Caller,
    target: Target<'_>,
    known: Option<&Applying>,
    (request_id, at): (&str, OffsetDateTime),
    write: Uuid,
) -> Result<Vec<(Limit, i64, i64)>, LimitsError> {
    let usage = Charge {
        tokens: 0,
        input: 0,
        output: 0,
        cache_read: 0,
        cache_write: 0,
        nano_usd: 0,
        succeeded: true,
        requests: 1,
        tool_calls: 0,
        write,
    };
    let owed = || Owed::new(caller, target, request_id, at, true);
    let all = limits_to_charge(state, caller, known, owed).await?;
    let applicable = limits::applicable(
        all.limits().iter(),
        caller.project_id,
        member_of(caller),
        caller.key_id,
        target,
    );
    let charged: Vec<&Limit> = applicable
        .into_iter()
        .filter(|l| l.kind == Kind::RequestBudget)
        .collect();
    charge_all(state, &all, &charged, (request_id, at), usage, owed).await
}

async fn run_charge(
    state: &AppState,
    charged: &[&Limit],
    request_id: &str,
    at: OffsetDateTime,
    usage: Charge,
) -> Result<Vec<(Limit, i64, i64)>, LimitsError> {
    let mut script = CHARGE_SCRIPT.prepare_invoke();
    script
        .arg(state.clock.now().unix_timestamp())
        .arg(request_id)
        .arg(if usage.succeeded { "1" } else { "0" })
        .arg(usage.write.to_string());
    let hour = at.unix_timestamp().div_euclid(3600) * 3600;
    for l in charged {
        script
            .key(state.valkey.key(&l.counter(at)))
            .arg(script_type(l))
            .arg(units_of(l, &usage))
            .arg(ttl(l))
            .arg(first_hour(l, at))
            .arg(hour);
    }
    for l in charged {
        script.key(state.valkey.key(&l.holds(at)));
    }
    let mut conn = state.valkey.conn();
    let out: Vec<i64> = tokio::time::timeout(VALKEY_DEADLINE, script.invoke_async(&mut conn))
        .await
        .map_err(|_| LimitsError::Timeout)??;
    Ok(charged
        .iter()
        .zip(out.chunks(2))
        .filter_map(|(l, pair)| match pair {
            [before, after] if *before >= 0 => Some(((*l).clone(), *before, *after)),
            _ => None,
        })
        .collect())
}

fn held_key(state: &AppState, request_id: &str) -> String {
    state.valkey.key(&format!("jobhold:{request_id}"))
}

fn job_hold() -> i64 {
    i64::try_from(JOB_HOLD.as_secs()).unwrap_or(i64::MAX)
}

/// Keeps what the request that started a video or an image generation reserved of each budget
/// until [`release_job`], instead of releasing it when the request ends: the provider bills the
/// job later, and every other request must see that money as taken until then.
pub async fn hold_job(
    state: &AppState,
    caller: &Caller,
    target: Target<'_>,
    known: Option<&Applying>,
    (request_id, at): (&str, OffsetDateTime),
) -> Result<(), LimitsError> {
    let all = match limits_for(state, caller.org_id, caller.project_id, caller.user_id).await {
        Ok(all) => ToCharge::Current(all),
        Err(e) => ToCharge::Known(known.ok_or(e)?),
    };
    let held: Vec<&Limit> = limits::applicable(
        all.limits().iter(),
        caller.project_id,
        member_of(caller),
        caller.key_id,
        target,
    )
    .into_iter()
    .filter(|l| l.kind != Kind::RequestRate)
    .collect();
    if held.is_empty() {
        return Ok(());
    }
    let mut script = HOLD_SCRIPT.prepare_invoke();
    script
        .arg(state.clock.now().unix_timestamp())
        .arg(request_id)
        .arg(job_hold());
    for l in &held {
        script
            .key(state.valkey.key(&l.holds(at)))
            .arg(script_type(l));
    }
    script.key(held_key(state, request_id));
    let mut conn = state.valkey.conn();
    tokio::time::timeout(VALKEY_DEADLINE, script.invoke_async::<i64>(&mut conn))
        .await
        .map_err(|_| LimitsError::Timeout)??;
    Ok(())
}

async fn held_counters(state: &AppState, request_id: &str) -> Result<Vec<String>, LimitsError> {
    let mut conn = state.valkey.conn();
    let counters: Vec<String> = tokio::time::timeout(
        VALKEY_DEADLINE,
        redis::cmd("SMEMBERS")
            .arg(held_key(state, request_id))
            .query_async(&mut conn),
    )
    .await
    .map_err(|_| LimitsError::Timeout)??;
    Ok(counters)
}

/// Renews the hold of a job that is still running.
pub async fn extend_job(state: &AppState, request_id: &str) -> Result<(), LimitsError> {
    let counters = held_counters(state, request_id).await?;
    if counters.is_empty() {
        return Ok(());
    }
    let mut script = EXTEND_HELD_SCRIPT.prepare_invoke();
    for key in &counters {
        script.key(key);
    }
    script
        .key(held_key(state, request_id))
        .arg(state.clock.now().unix_timestamp())
        .arg(request_id)
        .arg(job_hold());
    let mut conn = state.valkey.conn();
    tokio::time::timeout(VALKEY_DEADLINE, script.invoke_async::<i64>(&mut conn))
        .await
        .map_err(|_| LimitsError::Timeout)??;
    Ok(())
}

/// Lets go of what a job held, once it is billed or has ended without a cost.
pub async fn release_job(state: &AppState, request_id: &str) -> Result<(), LimitsError> {
    let counters = held_counters(state, request_id).await?;
    if counters.is_empty() {
        return Ok(());
    }
    let mut script = RELEASE_HELD_SCRIPT.prepare_invoke();
    for key in &counters {
        script.key(key);
    }
    script.key(held_key(state, request_id)).arg(request_id);
    let mut conn = state.valkey.conn();
    tokio::time::timeout(VALKEY_DEADLINE, script.invoke_async::<i64>(&mut conn))
        .await
        .map_err(|_| LimitsError::Timeout)??;
    Ok(())
}

// A session's counter has no past to be rebuilt from, so dropping it would forget the session.
fn is_rebuilt(l: &Limit) -> bool {
    !l.kind.is_rate() && l.period != Period::Session
}

fn doubt(
    state: &AppState,
    l: &Limit,
    requests: Vec<String>,
    at: OffsetDateTime,
) -> (String, Doubt) {
    let now = state.clock.now().unix_timestamp();
    (
        state.valkey.key(&l.counter(at)),
        Doubt {
            until: now.saturating_add(ttl(l)),
            requests,
            holds: state.valkey.key(&l.holds(at)),
        },
    )
}

async fn distrust(state: &AppState, charged: &[&Limit], requests: &[String], at: OffsetDateTime) {
    let doubts: Vec<(String, Doubt)> = charged
        .iter()
        .filter(|l| is_rebuilt(l))
        .map(|l| doubt(state, l, requests.to_vec(), at))
        .collect();
    if doubts.is_empty() {
        return;
    }
    if let Err(e) = invalidate(state, &doubts).await {
        tracing::warn!(error = %e, "cannot drop the budget counters of a failed charge; they are dropped before the next request they limit");
        state
            .distrusted
            .add(state.clock.now().unix_timestamp(), doubts);
    }
}

async fn settle(
    state: &AppState,
    applicable: &[&Limit],
    at: OffsetDateTime,
) -> Result<(), LimitsError> {
    if state.distrusted.is_empty() {
        return Ok(());
    }
    let budgets: Vec<&Limit> = applicable
        .iter()
        .copied()
        .filter(|l| is_rebuilt(l))
        .collect();
    let keys: Vec<String> = budgets
        .iter()
        .map(|l| state.valkey.key(&l.counter(at)))
        .collect();
    let mut doubts = state.distrusted.take(&keys);
    let lacking = state.distrusted.lacking(&budgets);
    doubts.extend(
        lacking
            .into_iter()
            .map(|(l, requests, at)| doubt(state, l, requests, at)),
    );
    if doubts.is_empty() {
        return Ok(());
    }
    if let Err(e) = invalidate(state, &doubts).await {
        state
            .distrusted
            .add(state.clock.now().unix_timestamp(), doubts);
        return Err(e);
    }
    Ok(())
}

/// Drops the counters that lack a charge whose limits couldn't be read, once they can be again:
/// for limits no request of this gateway asks about, which another gateway may.
pub async fn settle_owed(state: &AppState) {
    for _ in 0..state.distrusted.owed() {
        let Some(owed) = state.distrusted.lock().owed.first().cloned() else {
            return;
        };
        let c = &owed.caller;
        let Ok(all) = limits_for(state, c.org_id, c.project_id, c.user_id).await else {
            return;
        };
        let target = Target {
            model: owed.model,
            model_id: &owed.model_id,
            provider: &owed.provider,
        };
        let applicable =
            limits::applicable(all.iter(), c.project_id, member_of(c), c.key_id, target);
        let lacking: Vec<&Limit> = applicable
            .into_iter()
            .filter(|l| owed.is_charged_to(l) && !owed.dropped.contains(&l.counter(owed.at)))
            .collect();
        distrust(state, &lacking, &owed.requests, owed.at).await;
        // Only now: a request admitted meanwhile must not read a counter that lacks it. Charges
        // that joined it since are dropped with the next one.
        state.distrusted.paid(&owed);
    }
}

async fn invalidate(state: &AppState, doubts: &[(String, Doubt)]) -> Result<(), LimitsError> {
    let mut script = INVALIDATE_SCRIPT.prepare_invoke();
    for (key, doubt) in doubts {
        script.key(key).key(&doubt.holds).arg(doubt.requests.len());
        for request in &doubt.requests {
            script.arg(request);
        }
    }
    let mut conn = state.valkey.conn();
    tokio::time::timeout(VALKEY_DEADLINE, script.invoke_async::<i64>(&mut conn))
        .await
        .map_err(|_| LimitsError::Timeout)??;
    Ok(())
}

fn rolling_used(
    l: &Limit,
    fields: &std::collections::HashMap<String, i64>,
    now: OffsetDateTime,
) -> Option<i64> {
    let from = first_hour(l, now);
    fields.contains_key("a").then(|| {
        fields
            .iter()
            .filter_map(|(f, v)| f.strip_prefix('b').map(|h| (h, *v)))
            .filter(|(h, _)| h.parse::<i64>().is_ok_and(|h| h >= from))
            .map(|(_, v)| v)
            .sum()
    })
}

/// What each of `budgets` has used in its window, in one read; `None` where nothing counts yet, as
/// before the window's first request.
pub async fn counted(
    state: &AppState,
    budgets: &[&Limit],
    now: OffsetDateTime,
) -> Result<Vec<Option<i64>>, LimitsError> {
    if budgets.is_empty() {
        return Ok(Vec::new());
    }
    let mut pipe = redis::pipe();
    for l in budgets {
        let key = state.valkey.key(&l.counter(now));
        if l.rolling.is_some() {
            pipe.cmd("HGETALL").arg(key);
        } else {
            pipe.cmd("HGET").arg(key).arg("v");
        }
    }
    let mut conn = state.valkey.conn();
    let read: Vec<redis::Value> =
        tokio::time::timeout(VALKEY_DEADLINE, pipe.query_async(&mut conn))
            .await
            .map_err(|_| LimitsError::Timeout)??;
    budgets
        .iter()
        .zip(read)
        .map(|(l, value)| {
            Ok(if l.rolling.is_some() {
                rolling_used(l, &redis::from_redis_value(value)?, now)
            } else {
                redis::from_redis_value(value)?
            })
        })
        .collect::<Result<_, redis::ParsingError>>()
        .map_err(|e| LimitsError::Valkey(e.into()))
}

pub async fn current(
    state: &AppState,
    project: Uuid,
    l: &Limit,
    now: OffsetDateTime,
) -> Option<i64> {
    // Each session has a use of its own, so the limit has none to show.
    if l.period == Period::Session {
        return None;
    }
    if l.kind.is_rate() {
        let mut conn = state.valkey.conn();
        let fields: std::collections::HashMap<String, i64> = redis::cmd("HGETALL")
            .arg(state.valkey.key(&l.counter(now)))
            .query_async(&mut conn)
            .await
            .map_err(|e| unreadable(&LimitsError::Valkey(e)))
            .ok()?;
        let cutoff = now.unix_timestamp() - 60;
        return Some(
            fields
                .iter()
                .filter(|(s, _)| s.parse::<i64>().is_ok_and(|s| s > cutoff))
                .map(|(_, v)| *v)
                .sum(),
        );
    }
    let mut conn = state.valkey.conn();
    let v: Option<i64> = if l.rolling.is_some() {
        let fields: std::collections::HashMap<String, i64> = redis::cmd("HGETALL")
            .arg(state.valkey.key(&l.counter(now)))
            .query_async(&mut conn)
            .await
            .map_err(|e| unreadable(&LimitsError::Valkey(e)))
            .ok()?;
        rolling_used(l, &fields, now)
    } else {
        redis::cmd("HGET")
            .arg(state.valkey.key(&l.counter(now)))
            .arg("v")
            .query_async(&mut conn)
            .await
            .map_err(|e| unreadable(&LimitsError::Valkey(e)))
            .ok()
            .flatten()
    };
    if v.is_some() {
        return v;
    }
    let used = used_by(state, project, l, l.past(now))
        .await
        .map_err(|e| unreadable(&e))
        .ok()?;
    Some(units_used(l, &used))
}

fn unreadable(e: &LimitsError) {
    if matches!(e, LimitsError::Valkey(_)) {
        metrics::counter!(crate::metrics::VALKEY_FAILURES, "operation" => "limit_usage")
            .increment(1);
    }
    tracing::warn!(error = %e, "cannot read what a limit has used");
}

fn batch_held_key(state: &AppState, request_id: &str) -> String {
    state.valkey.key(&format!("batchhold:{request_id}"))
}

/// Notes the counters a batch reserved on when it was admitted, so its release finds them even
/// after its limits changed scope or stopped applying to it.
pub async fn note_batch_hold(state: &AppState, request_id: &str, held: &Reservation) {
    if !held.is_held() {
        return;
    }
    let key = batch_held_key(state, request_id);
    let mut pipe = redis::pipe();
    pipe.cmd("SADD").arg(&key).arg(&held.holds).ignore();
    pipe.cmd("EXPIRE").arg(&key).arg(held.ttl).ignore();
    let mut conn = state.valkey.conn();
    match tokio::time::timeout(VALKEY_DEADLINE, pipe.query_async::<()>(&mut conn)).await {
        Ok(Ok(())) => {}
        // Its release still finds what its limits hold now.
        Ok(Err(_)) | Err(_) => tracing::warn!("cannot note what a batch holds"),
    }
    let mut whole = UNHOUR_SCRIPT.prepare_invoke();
    whole.arg(request_id);
    for k in &held.holds {
        whole.key(k);
    }
    match tokio::time::timeout(VALKEY_DEADLINE, whole.invoke_async::<i64>(&mut conn)).await {
        Ok(Ok(_)) => {}
        Ok(Err(_)) | Err(_) => tracing::warn!("cannot keep a batch's rolling reservations whole"),
    }
}

pub async fn release_batch_hold(
    state: &AppState,
    caller: &Caller,
    target: Target<'_>,
    request_id: kaeso_core::id::RequestId,
    created_at: OffsetDateTime,
    now: OffsetDateTime,
) {
    let request_id = request_id.to_string();
    let noted = batch_held_key(state, &request_id);
    let mut conn = state.valkey.conn();
    // A batch an earlier release admitted noted nothing; releasing a counter it never held
    // changes nothing.
    let mut holds: Vec<String> = tokio::time::timeout(
        VALKEY_DEADLINE,
        redis::cmd("SMEMBERS").arg(&noted).query_async(&mut conn),
    )
    .await
    .ok()
    .and_then(Result::ok)
    .unwrap_or_default();
    if let Ok(all) = limits_for(state, caller.org_id, caller.project_id, caller.user_id).await {
        let applicable = limits::applicable(
            all.iter(),
            caller.project_id,
            member_of(caller),
            caller.key_id,
            target,
        );
        for l in applicable
            .into_iter()
            .filter(|l| !l.kind.is_rate() && l.enforced())
        {
            for at in [created_at, now] {
                let key = state.valkey.key(&l.holds(at));
                if !holds.contains(&key) {
                    holds.push(key);
                }
            }
        }
    }
    if holds.is_empty() {
        return;
    }
    let held = Reservation {
        holds,
        ttl: 0,
        left: Vec::new(),
        session: None,
        beside: None,
    };
    state.limits.release(state, &held, &request_id).await;
    let _ = tokio::time::timeout(
        VALKEY_DEADLINE,
        redis::cmd("DEL").arg(&noted).query_async::<()>(&mut conn),
    )
    .await;
}
