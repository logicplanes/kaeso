use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError, RwLock};
use std::time::Duration;

pub use kaeso_core::agent_protection::Rule;
use kaeso_core::agent_protection::{Action, Protection, STALL_GAP_SECONDS};
use kaeso_core::clock::Clock;
use kaeso_core::limits::{MAX_SESSIONS_PER_DAY, SessionKey};
use kaeso_store::valkey::Valkey;
use redis::Script;
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use tokio::sync::Notify;
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

use crate::model_api::hooks::{Caller, Outcome, Source};
use crate::reads::PgReads;
use crate::services::limits::member_of;
use crate::state::{AppState, CoreState};

const VALKEY_DEADLINE: Duration = Duration::from_secs(2);

/// The project's protection of its agent sessions; every rule off when it has none, or when it
/// can't be read, since the rules only brake what a project's limits already allow.
pub async fn of(state: &CoreState, project: Uuid) -> Arc<Protection> {
    state
        .reads
        .agent_protection(project)
        .await
        .unwrap_or_else(|e| {
            tracing::warn!(error = %e, "cannot read a project's agent protection; its rules are off for now");
            Arc::new(Protection::OFF)
        })
}

impl PgReads {
    pub(crate) async fn read_agent_protection(
        &self,
        project: Uuid,
    ) -> Result<Arc<Protection>, kaeso_store::StoreError> {
        let pg = self.pg.clone();
        let found = self
            .caches
            .agent_protection
            .get_or_refresh(&project.to_string(), move || async move {
                let row = kaeso_store::pg::agent_protection::of_project(&pg, project).await?;
                Ok::<_, kaeso_store::StoreError>(Some(row.map_or(Protection::OFF, |v| {
                    serde_json::from_value(v).unwrap_or_else(|e| {
                        tracing::warn!(error = %e, %project, "a project's agent protection can't be read; its rules are off");
                        Protection::OFF
                    })
                })))
            })
            .await?;
        Ok(found.unwrap_or_else(|| Arc::new(Protection::OFF)))
    }
}

pub async fn forget(state: &AppState, project: Uuid) {
    state
        .caches
        .agent_protection
        .invalidate(&project.to_string())
        .await;
}

/// Why a session is held.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "by", rename_all = "snake_case")]
pub enum Why {
    /// A rule of the project's agent protection tripped after `count` requests.
    Rule { rule: Rule, count: u32 },
    /// A person stopped it.
    Person { user: Uuid, name: String },
}

/// A session Kaeso refuses or slows down, on every gateway.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Hold {
    pub org: Uuid,
    pub project: Uuid,
    /// The session's id as its client sent it.
    pub session: String,
    pub action: Action,
    /// Unix seconds; none while it holds until someone resumes the session.
    pub until: Option<i64>,
    /// Whether the refusal says when it ends: for a stop someone gave a time, not for one that
    /// only ends so that abandoned sessions don't pile up.
    #[serde(default)]
    pub says_until: bool,
    /// The seconds a slowed session's requests wait.
    #[serde(default)]
    pub delay: u16,
    pub why: Why,
    pub at: i64,
}

impl Hold {
    fn over(&self, now: i64) -> bool {
        self.until.is_some_and(|u| u <= now)
    }

    // A person's stop ends the session's running requests too; a rule's stop lets the requests
    // that run finish, since they were admitted before it tripped.
    fn ends_running(&self) -> bool {
        self.action == Action::Stop && matches!(self.why, Why::Person { .. })
    }
}

/// The held sessions, in memory on every gateway: a request reads them without a round trip.
/// Valkey keeps them in one hash; a change is published on the invalidation channel, and every
/// gateway reads the whole hash again when it (re)subscribes, every `RELOAD_EVERY` and soon after
/// a read that failed.
#[derive(Debug, Default)]
pub struct Stops {
    held: RwLock<HashMap<String, Hold>>,
    // Counts the changes to single holds, under the lock on `held`: a read of all of them that
    // began before one may be older than it.
    changes: AtomicU64,
    running: Running,
    // A read of the holds failed or came too late, so `spawn_reload` reads them all again soon.
    missed: Notify,
}

// The requests running on this gateway in each session a person may stop, by the session's key in
// its project, so a stop ends them wherever they run. Only requests in a session register, each
// under one of 16 locks picked by the key.
type Shard = HashMap<String, Vec<Entry>>;

#[derive(Debug)]
struct Entry {
    id: u64,
    cut: CancellationToken,
    // The stop that ended the request, which its reply names even once the stop is lifted or over.
    by: Option<Arc<Hold>>,
}

#[derive(Debug, Default)]
struct Running {
    shards: [Mutex<Shard>; 16],
    next: AtomicU64,
}

impl Running {
    fn shard(&self, key: &str) -> std::sync::MutexGuard<'_, Shard> {
        let [first, ..] = &self.shards;
        let at = key
            .chars()
            .last()
            .and_then(|c| c.to_digit(16))
            .map_or(0, |d| d as usize % self.shards.len());
        self.shards
            .get(at)
            .unwrap_or(first)
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    fn cut(&self, key: &str, hold: &Hold) {
        let mut ended = Vec::new();
        if let Some(list) = self.shard(key).get_mut(key) {
            let by = Arc::new(hold.clone());
            for e in list.iter_mut().filter(|e| e.by.is_none()) {
                e.by = Some(by.clone());
                ended.push(e.cut.clone());
            }
        }
        // Outside the lock, which the requests take as they end.
        for t in ended {
            t.cancel();
        }
    }
}

/// A running request in a session; a person's stop of the session cancels its token. It no longer
/// counts once dropped.
#[derive(Debug)]
pub struct InSession {
    stops: Arc<Stops>,
    key: SessionKey,
    id: u64,
}

impl InSession {
    /// The stop that ended the request, if one did.
    pub fn stopped(&self) -> Option<Arc<Hold>> {
        self.stops
            .running
            .shard(self.key.as_str())
            .get(self.key.as_str())?
            .iter()
            .find(|e| e.id == self.id)?
            .by
            .clone()
    }
}

impl Drop for InSession {
    fn drop(&mut self) {
        let mut map = self.stops.running.shard(self.key.as_str());
        if let Some(list) = map.get_mut(self.key.as_str()) {
            list.retain(|e| e.id != self.id);
            if list.is_empty() {
                map.remove(self.key.as_str());
            }
        }
    }
}

/// Counts a running request in its session, so a person's stop of the session cancels `cut`.
pub fn running(stops: &Arc<Stops>, key: &SessionKey, cut: &CancellationToken) -> InSession {
    let id = stops.running.next.fetch_add(1, Ordering::Relaxed);
    stops
        .running
        .shard(key.as_str())
        .entry(key.as_str().to_owned())
        .or_default()
        .push(Entry {
            id,
            cut: cut.clone(),
            by: None,
        });
    InSession {
        stops: stops.clone(),
        key: key.clone(),
        id,
    }
}

pub const RELOAD_EVERY: Duration = Duration::from_secs(15);
// How long after a failed read the holds are read again.
const RETRY_AFTER: Duration = Duration::from_secs(1);
const HELD: &str = "astop";
const DELETE_IF_SAME: &str = "if redis.call('HGET', KEYS[1], ARGV[1]) == ARGV[2] then return redis.call('HDEL', KEYS[1], ARGV[1]) end return 0";

impl Stops {
    pub fn is_empty(&self) -> bool {
        self.held
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .is_empty()
    }

    pub fn get(&self, key: &SessionKey, now: i64) -> Option<Hold> {
        self.held
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .get(key.as_str())
            .filter(|h| !h.over(now))
            .cloned()
    }

    fn put(&self, key: &str, hold: Option<Hold>, now: i64) {
        let stop = hold
            .as_ref()
            .filter(|h| h.ends_running() && !h.over(now))
            .cloned();
        {
            let mut held = self.held.write().unwrap_or_else(PoisonError::into_inner);
            self.changes.fetch_add(1, Ordering::Relaxed);
            match hold {
                Some(h) => held.insert(key.to_owned(), h),
                None => held.remove(key),
            };
        }
        if let Some(stop) = stop {
            self.running.cut(key, &stop);
        }
    }

    /// Reads one session's hold again, after another gateway changed it. A read that fails says
    /// nothing about the hold, so the one known here stays and all are read again soon. The time
    /// is read after Valkey has answered: a stop that ended while the read was under way must not
    /// end a request that started after it.
    pub async fn reload(&self, valkey: &Valkey, key: &str, clock: &dyn Clock) {
        let mut conn = valkey.conn();
        let read: Result<redis::RedisResult<Option<String>>, _> = tokio::time::timeout(
            VALKEY_DEADLINE,
            redis::cmd("HGET")
                .arg(valkey.key(HELD))
                .arg(key)
                .query_async(&mut conn),
        )
        .await;
        let Ok(Ok(found)) = read else {
            self.unread();
            return;
        };
        let now = clock.now().unix_timestamp();
        self.put(key, found.and_then(|j| serde_json::from_str(&j).ok()), now);
    }

    fn unread(&self) {
        metrics::counter!(crate::metrics::VALKEY_FAILURES, "operation" => "session_stops")
            .increment(1);
        self.missed.notify_one();
    }

    /// Reads every hold again; a failed read and the time are handled as in [`Stops::reload`].
    /// When a hold changed here meanwhile, what was read may be older, so it is read again soon.
    pub async fn reload_all(&self, valkey: &Valkey, clock: &dyn Clock) {
        let before = self.changes.load(Ordering::Relaxed);
        let mut conn = valkey.conn();
        let read: Result<redis::RedisResult<HashMap<String, String>>, _> = tokio::time::timeout(
            VALKEY_DEADLINE,
            redis::cmd("HGETALL")
                .arg(valkey.key(HELD))
                .query_async(&mut conn),
        )
        .await;
        let Ok(Ok(all)) = read else {
            self.unread();
            return;
        };
        let now = clock.now().unix_timestamp();
        let fresh: HashMap<String, Hold> = all
            .into_iter()
            .filter_map(|(k, v)| Some((k, serde_json::from_str(&v).ok()?)))
            .collect();
        let stopped: Vec<(String, Hold)> = fresh
            .iter()
            .filter(|(_, h)| h.ends_running() && !h.over(now))
            .map(|(k, h)| (k.clone(), h.clone()))
            .collect();
        {
            let mut held = self.held.write().unwrap_or_else(PoisonError::into_inner);
            if self.changes.load(Ordering::Relaxed) != before {
                self.missed.notify_one();
                return;
            }
            *held = fresh;
        }
        // A stop this gateway didn't hear of ends its requests now; for one it heard of, there
        // are none left to end.
        for (k, h) in stopped {
            self.running.cut(&k, &h);
        }
    }

    /// The holds of a project's sessions, by the client's id of each.
    pub fn of_project(&self, project: Uuid, now: i64) -> Vec<Hold> {
        let mut found: Vec<Hold> = self
            .held
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .values()
            .filter(|h| h.project == project && !h.over(now))
            .cloned()
            .collect();
        found.sort_by(|a, b| b.at.cmp(&a.at).then_with(|| a.session.cmp(&b.session)));
        found
    }

    // The keys of every hold on a session of a project, a person's and the rules'.
    fn keys_of(&self, project: Uuid, session: &str) -> Vec<String> {
        self.held
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .iter()
            .filter(|(_, h)| h.project == project && h.session == session)
            .map(|(k, _)| k.clone())
            .collect()
    }

    // The holds that ended, with what Valkey holds for each.
    fn ended(&self, now: i64) -> Vec<(String, String)> {
        self.held
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .iter()
            .filter(|(_, h)| h.over(now))
            .map(|(k, h)| (k.clone(), serde_json::to_string(h).unwrap_or_default()))
            .collect()
    }

    fn forget_if_same(&self, key: &str, json: &str) {
        let mut held = self.held.write().unwrap_or_else(PoisonError::into_inner);
        if held
            .get(key)
            .is_some_and(|h| serde_json::to_string(h).unwrap_or_default() == json)
        {
            held.remove(key);
        }
    }
}

/// Reads the holds again every `RELOAD_EVERY`, in case a change wasn't heard, and soon after a
/// read that failed, and drops those that ended.
pub fn spawn_reload(state: AppState, shutdown: tokio_util::sync::CancellationToken) {
    tokio::spawn(async move {
        let mut every = tokio::time::interval(RELOAD_EVERY);
        every.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        let stops = &state.caches.stops;
        loop {
            tokio::select! {
                () = shutdown.cancelled() => return,
                _ = every.tick() => {}
                () = async {
                    stops.missed.notified().await;
                    tokio::time::sleep(RETRY_AFTER).await;
                } => {}
            }
            stops.reload_all(&state.valkey, &*state.clock).await;
            for (k, json) in stops.ended(state.clock.now().unix_timestamp()) {
                let mut conn = state.valkey.conn();
                // Only while it still holds what this gateway read: another may have held the
                // session again meanwhile.
                let _: Result<i64, _> = redis::Script::new(DELETE_IF_SAME)
                    .key(state.valkey.key(HELD))
                    .arg(&k)
                    .arg(&json)
                    .invoke_async(&mut conn)
                    .await;
                stops.forget_if_same(&k, &json);
            }
        }
    });
}

/// Holds a session on every gateway: this one at once, the others as they hear of it.
pub async fn hold(
    state: &AppState,
    key: &SessionKey,
    hold: &Hold,
) -> Result<(), kaeso_store::StoreError> {
    let json = serde_json::to_string(hold).unwrap_or_default();
    let mut conn = state.valkey.conn();
    let _: i64 = redis::cmd("HSET")
        .arg(state.valkey.key(HELD))
        .arg(key.as_str())
        .arg(json)
        .query_async(&mut conn)
        .await?;
    state.caches.stops.put(
        key.as_str(),
        Some(hold.clone()),
        state.clock.now().unix_timestamp(),
    );
    state
        .valkey
        .publish_invalidation(&format!("{HELD}:{}", key.as_str()))
        .await
}

/// Lets a held session go on, on every gateway.
pub async fn release(state: &AppState, key: &SessionKey) -> Result<bool, kaeso_store::StoreError> {
    release_key(state, key.as_str()).await
}

// Whether it deleted a hold.
async fn release_key(state: &AppState, key: &str) -> Result<bool, kaeso_store::StoreError> {
    let mut conn = state.valkey.conn();
    let deleted: i64 = redis::cmd("HDEL")
        .arg(state.valkey.key(HELD))
        .arg(key)
        .query_async(&mut conn)
        .await?;
    state
        .caches
        .stops
        .put(key, None, state.clock.now().unix_timestamp());
    state
        .valkey
        .publish_invalidation(&format!("{HELD}:{key}"))
        .await?;
    Ok(deleted > 0)
}

/// The session a request belongs to for protection: as limits key it, for chat requests the
/// gateway makes.
pub fn session_of(
    caller: &Caller,
    kind: kaeso_kpp::RequestKind,
    source: Source,
    client: Option<&crate::model_api::client_session::ClientSession>,
) -> Option<SessionKey> {
    crate::services::limits::session_of(caller, kind, source, client)
}

/// The hold on a request's session, if any: a person's stop of the session in the project, or a
/// rule's hold on the key and member's session. Costs nothing while no session is held anywhere.
pub fn held(
    state: &AppState,
    session: impl FnOnce() -> Option<(SessionKey, SessionKey)>,
) -> Option<Hold> {
    if state.caches.stops.is_empty() {
        return None;
    }
    let (in_project, of_key) = session()?;
    let now = state.clock.now().unix_timestamp();
    let stops = &state.caches.stops;
    stops
        .get(&in_project, now)
        .or_else(|| stops.get(&of_key, now))
}

/// The longest a person stops a session for, when not until someone resumes it: 7 days, as long
/// as a session's counters last.
pub const MAX_STOP_MINUTES: u32 = 10_080;

/// A person stops a session of a project on every gateway: its running requests end with the
/// refusal, and later ones are refused until `until`, or until someone resumes it. `timed` when
/// the person chose the time, which the refusal then names.
pub async fn stop(
    state: &AppState,
    (org, project): (Uuid, Uuid),
    session: &str,
    by: (Uuid, String),
    (until, timed): (i64, bool),
) -> Result<Hold, kaeso_store::StoreError> {
    let h = Hold {
        org,
        project,
        session: session.to_owned(),
        action: Action::Stop,
        until: Some(until),
        says_until: timed,
        delay: 0,
        why: Why::Person {
            user: by.0,
            name: by.1,
        },
        at: state.clock.now().unix_timestamp(),
    };
    hold(state, &SessionKey::in_project(project, session), &h).await?;
    Ok(h)
}

/// Lets a session of a project go on: a person's stop and every rule's hold on it. Whether there
/// was one to lift.
pub async fn resume(
    state: &AppState,
    project: Uuid,
    session: &str,
) -> Result<bool, kaeso_store::StoreError> {
    let mut keys = state.caches.stops.keys_of(project, session);
    let own = SessionKey::in_project(project, session).as_str().to_owned();
    if !keys.contains(&own) {
        keys.push(own);
    }
    let mut any = false;
    for k in &keys {
        any |= release_key(state, k).await?;
    }
    Ok(any)
}

/// Whether a session of a project is held now, by a person or a rule.
pub fn is_held(state: &AppState, project: Uuid, session: &str) -> bool {
    let now = state.clock.now().unix_timestamp();
    let stops = &state.caches.stops;
    stops
        .get(&SessionKey::in_project(project, session), now)
        .is_some()
        || stops
            .of_project(project, now)
            .iter()
            .any(|h| h.session == session)
}

/// The most sessions people may hold stopped in one project at once.
pub const MOST_STOPS: usize = 1_000;

/// How many sessions people hold stopped in a project now.
pub fn stops_in(state: &AppState, project: Uuid) -> usize {
    state
        .caches
        .stops
        .of_project(project, state.clock.now().unix_timestamp())
        .iter()
        .filter(|h| matches!(h.why, Why::Person { .. }))
        .count()
}

/// The refusal of a request in a stopped session, which says why and how to go on.
pub fn refusal(hold: &Hold) -> crate::model_api::hooks::Refusal {
    let until = hold
        .until
        .filter(|_| hold.says_until)
        .and_then(|u| OffsetDateTime::from_unix_timestamp(u).ok())
        .and_then(|u| {
            u.format(&time::format_description::well_known::Rfc3339)
                .ok()
        });
    let why = match &hold.why {
        Why::Rule {
            rule: Rule::Repeats,
            count,
        } => format!("it repeated the same tool calls {count} times"),
        Why::Rule {
            rule: Rule::Errors,
            count,
        } => format!("it got the same error {count} times in a row"),
        Why::Rule {
            rule: Rule::Stalls,
            count,
        } => format!("{count} replies in a row added nothing"),
        Why::Rule {
            rule: Rule::Bursts,
            count,
        } => format!("it sent {count} requests in a minute"),
        Why::Person { name, .. } => format!("{name} stopped it"),
    };
    let message = match until {
        Some(t) => format!("Session stopped: {why}; it goes on at {t}, or start a new session."),
        None => format!("Session stopped: {why}; start a new session."),
    };
    crate::model_api::hooks::Refusal {
        status: 429,
        message,
        retry_after: None,
        retry: Some(kaeso_kpp::Retry::AfterReset),
        param: None,
        left: None,
    }
}

// The session's state: the last step (`s`), error (`e`) and reply (`o`) with how many times in a
// row each came (`sn`, `en`, `on`), when its last request came (`t`), its requests by minute
// (`m<minute>`) and the minute a burst last tripped (`fb`). A run trips its rule once, at the
// request that makes it as long as the rule's count. With the day's gate (`KEYS[2]`), a key and
// member's sessions beyond the cap go unwatched, as they share one budget under limits.
const STEP: &str = r"
local now = tonumber(ARGV[1])
local step, step_error, error, reply = ARGV[2], ARGV[3], ARGV[4], ARGV[5]
local repeats, errors, stalls = tonumber(ARGV[6]), tonumber(ARGV[7]), tonumber(ARGV[8])
local per_minute, factor, gap = tonumber(ARGV[9]), tonumber(ARGV[10]), tonumber(ARGV[11])
local k = KEYS[1]
if redis.call('SISMEMBER', KEYS[2], ARGV[12]) == 0 then
  if redis.call('SCARD', KEYS[2]) >= tonumber(ARGV[13]) then return {} end
  redis.call('SADD', KEYS[2], ARGV[12])
  redis.call('EXPIRE', KEYS[2], 172800)
end
local f = redis.call('HMGET', k, 's', 'sn', 'e', 'en', 'o', 'on', 't', 'fb')
local out = {}
local function run(last, n, this)
  if this == '' then return 0 end
  if this == last then return tonumber(n or '0') + 1 end
  return 1
end
local sn = run(f[1], f[2], step)
local err = step_error
if err == '' then err = error end
local en = run(f[3], f[4], err)
local on = tonumber(f[6] or '0')
if reply ~= '-' then
  if now - tonumber(f[7] or now) > gap then on = 0 end
  if reply == '' or reply == f[5] then on = on + 1 else on = 0 end
end
local function trip(after, n, rule)
  if after > 0 and n == after then
    table.insert(out, rule)
    table.insert(out, n)
  end
end
trip(repeats, sn, 'r')
trip(errors, en, 'e')
if reply ~= '-' then trip(stalls, on, 's') end
local minute = math.floor(now / 60)
local prev = minute
if f[7] then prev = math.floor(tonumber(f[7]) / 60) end
local stale = {}
for m = prev - 30, math.min(prev, minute - 31) do table.insert(stale, 'm' .. m) end
if #stale > 0 then redis.call('HDEL', k, unpack(stale)) end
local here = redis.call('HINCRBY', k, 'm' .. minute, 1)
if per_minute > 0 and here >= per_minute and f[8] ~= tostring(minute) then
  local fields = {}
  for m = minute - 30, minute - 1 do table.insert(fields, 'm' .. m) end
  local busy = {}
  for _, c in ipairs(redis.call('HMGET', k, unpack(fields))) do
    if c then table.insert(busy, tonumber(c)) end
  end
  if #busy >= tonumber(ARGV[14]) then
    table.sort(busy)
    local half = math.floor(#busy / 2)
    local median = busy[half + 1]
    if #busy % 2 == 0 then median = (busy[half] + busy[half + 1]) / 2 end
    if here >= factor * median then
      table.insert(out, 'b')
      table.insert(out, here)
      redis.call('HSET', k, 'fb', minute)
    end
  end
end
local set = {'sn', sn, 'en', en, 'on', on, 't', now}
if step ~= '' then table.insert(set, 's') table.insert(set, step) end
if err ~= '' then table.insert(set, 'e') table.insert(set, err) end
if reply ~= '-' then table.insert(set, 'o') table.insert(set, reply) end
redis.call('HSET', k, unpack(set))
redis.call('EXPIRE', k, 86400)
return out
";

static STEP_SCRIPT: std::sync::LazyLock<Script> = std::sync::LazyLock::new(|| Script::new(STEP));

/// What a request told of its session, for the rules: the agent's last step from the request,
/// the error it got, and what its reply said.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Signals {
    /// The session was stopped, so the request was refused before it ran: it says nothing of
    /// what the agent does.
    pub held: bool,
    pub step: Option<kaeso_core::agent_protection::Step>,
    /// `Some(None)` for a reply without text or tool calls; `None` when no reply was read.
    pub said: Option<Option<u64>>,
}

/// A rule a request tripped, which the request log keeps beside it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Tripped {
    pub rule: Rule,
    pub count: u32,
    pub action: Action,
}

/// Counts a finished request in its session's state and acts on the rules it trips. Runs after
/// the reply ended, so it costs the app nothing; one round trip, only in sessions of a project
/// whose protection is on.
pub async fn observe(state: &AppState, outcome: &Outcome) -> Vec<Tripped> {
    if outcome.agent_signals.held {
        return Vec::new();
    }
    let Some(caller) = outcome.caller.clone() else {
        return Vec::new();
    };
    let Some(key) = session_of(
        &caller,
        outcome.kind,
        outcome.source,
        outcome.client_session.as_deref(),
    ) else {
        return Vec::new();
    };
    let p = of(state, caller.project_id).await;
    if !p.is_on() {
        return Vec::new();
    }
    let now = state.clock.now();
    let hex = |v: u64| format!("{v:016x}");
    let step = outcome.agent_signals.step;
    let error = (kaeso_core::agent_protection::lasting_error(outcome.status)).then(|| {
        let mut h = kaeso_core::agent_protection::Fnv::default();
        h.add(&outcome.status.to_be_bytes());
        h.add(outcome.error_kind.as_deref().unwrap_or_default().as_bytes());
        h.add_bounded(
            outcome
                .error_message
                .as_deref()
                .unwrap_or_default()
                .as_bytes(),
        );
        h.finish()
    });
    let said = match outcome.agent_signals.said {
        _ if outcome.is_error() => "-".to_owned(),
        Some(Some(h)) => hex(h),
        Some(None) => String::new(),
        None => "-".to_owned(),
    };
    let inputs = Inputs {
        step: step.map_or_else(String::new, |s| hex(s.with_results)),
        step_error: step.and_then(|s| s.error).map_or_else(String::new, hex),
        error: error.map_or_else(String::new, hex),
        said,
    };
    let owner = SessionKey::overflow(caller.key_id, member_of(&caller));
    let tripped = match count(state, (&key, &owner), now, &p, &inputs).await {
        Ok(t) => t,
        Err(e) => {
            tracing::warn!(error = %e, "cannot count a request in its session's protection");
            return Vec::new();
        }
    };
    if tripped.is_empty() {
        return tripped;
    }
    let session_id = outcome
        .client_session
        .as_ref()
        .map(|c| c.session.clone())
        .unwrap_or_default();
    act(state, &caller, (&key, &session_id), &p, &tripped, now).await;
    tripped
}

/// What one request carries into its session's state, each as an opaque fingerprint: the
/// agent's step, the error of its failed results, the error it got itself, and what its reply
/// said (empty for a reply that said nothing, `-` when there was no reply to read).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Inputs {
    pub step: String,
    pub step_error: String,
    pub error: String,
    pub said: String,
}

/// Counts one request in a session's state at `now` and answers the rules it trips: one round
/// trip. `owner` is the key and member's overflow session, which names their day's gate.
pub async fn count(
    state: &AppState,
    (key, owner): (&SessionKey, &SessionKey),
    now: OffsetDateTime,
    p: &Protection,
    inputs: &Inputs,
) -> Result<Vec<Tripped>, kaeso_store::StoreError> {
    let on = |a: Action, after: u16| {
        if a == Action::Off {
            0
        } else {
            i64::from(after)
        }
    };
    let mut script = STEP_SCRIPT.prepare_invoke();
    script
        .key(state.valkey.key(&format!("agst:{}", key.as_str())))
        .key(
            state
                .valkey
                .key(&format!("sessgate:{}:{}", owner.as_str(), now.date())),
        )
        .arg(now.unix_timestamp())
        .arg(&inputs.step)
        .arg(&inputs.step_error)
        .arg(&inputs.error)
        .arg(&inputs.said)
        .arg(on(p.repeats.action, p.repeats.after))
        .arg(on(p.errors.action, p.errors.after))
        .arg(on(p.stalls.action, p.stalls.after))
        .arg(if p.bursts.action == Action::Off {
            0
        } else {
            i64::from(p.bursts.per_minute)
        })
        .arg(p.bursts.factor)
        .arg(STALL_GAP_SECONDS)
        .arg(key.as_str())
        .arg(MAX_SESSIONS_PER_DAY)
        .arg(kaeso_core::agent_protection::BURST_HISTORY_MINUTES);
    let mut conn = state.valkey.conn();
    let out: Vec<redis::Value> =
        tokio::time::timeout(VALKEY_DEADLINE, script.invoke_async(&mut conn))
            .await
            .map_err(|_| kaeso_store::StoreError::Config("valkey timed out".to_owned()))??;
    Ok(tripped(&out, p))
}

fn tripped(out: &[redis::Value], p: &Protection) -> Vec<Tripped> {
    out.chunks(2)
        .filter_map(|pair| {
            let [redis::Value::BulkString(rule), redis::Value::Int(count)] = pair else {
                return None;
            };
            let rule = match rule.as_slice() {
                b"r" => Rule::Repeats,
                b"e" => Rule::Errors,
                b"s" => Rule::Stalls,
                b"b" => Rule::Bursts,
                _ => return None,
            };
            Some(Tripped {
                rule,
                count: u32::try_from(*count).unwrap_or(u32::MAX),
                action: p.action(rule),
            })
        })
        .collect()
}

// How long a slowed session stays slowed after it last tripped a rule.
const SLOW_FOR: i64 = 600;
/// How long a rule's stop holds a session unless someone resumes it: a day, as long as its
/// state lasts, so the holds of sessions that were left for new ones don't pile up.
pub const RULE_STOP_FOR: i64 = 86_400;

// Acts on what one request tripped: every rule alerts, and the strongest action holds the session
// once. A slow never replaces a stop that holds it already.
async fn act(
    state: &AppState,
    caller: &Caller,
    (key, session): (&SessionKey, &str),
    p: &Protection,
    tripped: &[Tripped],
    now: OffsetDateTime,
) {
    let strength = |a: Action| match a {
        Action::Stop => 2,
        Action::Slow => 1,
        Action::Alert | Action::Off => 0,
    };
    let strongest = tripped.iter().max_by_key(|t| strength(t.action));
    if let Some(t) = strongest {
        let held = state.caches.stops.get(key, now.unix_timestamp());
        let weaker = held.is_some_and(|h| strength(h.action) > strength(t.action));
        if !weaker {
            hold_for(state, caller, (key, session), p, t, now).await;
        }
    }
    for t in tripped {
        metrics::counter!(crate::metrics::AGENT_RULES_TRIPPED, "rule" => t.rule.as_str(), "action" => t.action.as_str()).increment(1);
        crate::services::notifications::system::session_tripped(
            state,
            (caller.org_id, caller.project_id),
            session,
            t,
            now,
        )
        .await;
    }
}

async fn hold_for(
    state: &AppState,
    caller: &Caller,
    (key, session): (&SessionKey, &str),
    p: &Protection,
    t: &Tripped,
    now: OffsetDateTime,
) {
    let at = now.unix_timestamp();
    let hold = match t.action {
        Action::Stop => Some(Hold {
            org: caller.org_id,
            project: caller.project_id,
            session: session.to_owned(),
            action: Action::Stop,
            until: Some(at + RULE_STOP_FOR),
            says_until: false,
            delay: 0,
            why: Why::Rule {
                rule: t.rule,
                count: t.count,
            },
            at,
        }),
        Action::Slow => Some(Hold {
            org: caller.org_id,
            project: caller.project_id,
            session: session.to_owned(),
            action: Action::Slow,
            until: Some(at + SLOW_FOR),
            says_until: false,
            delay: p.slow_seconds,
            why: Why::Rule {
                rule: t.rule,
                count: t.count,
            },
            at,
        }),
        Action::Alert | Action::Off => None,
    };
    if let Some(h) = &hold
        && let Err(e) = self::hold(state, key, h).await
    {
        tracing::warn!(error = %e, "cannot hold a session that tripped a rule");
    }
}
