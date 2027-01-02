use std::panic::AssertUnwindSafe;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, LazyLock, OnceLock};
use std::time::{Duration, Instant};

use futures::future::BoxFuture;
use futures::stream::FuturesUnordered;
use futures::{FutureExt, StreamExt};
use moka::future::Cache;
use serde::Serialize;
use serde::de::DeserializeOwned;
use tokio::sync::{Mutex, OwnedMutexGuard};

use kaeso_core::clock::SharedClock;
use kaeso_crypto::{KeyRing, MacKey};
use kaeso_store::valkey::{Invalidation, Valkey};

mod kept;

use kept::{Dropped, Drops, Held, Kept};

pub const TTL: Duration = Duration::from_secs(30);

pub const UNSUBSCRIBED_TTL: Duration = Duration::from_secs(2);

pub const REFRESH_AFTER: Duration = Duration::from_secs(20);

// An entry a caller asked for within this long is loaded again before it runs out, even when
// nobody asks for it meanwhile: an app that pauses between requests, as a person reading an
// agent's answer does, then finds its key and its project's settings in memory. Every entry is
// still never older than `TTL`, and one changed or taken away is dropped at once.
pub const KEEP_WARM: Duration = Duration::from_secs(60 * 60);

// The entries each cache used last stay loaded for a day, so whoever comes back after a night
// finds them, with a bound on what an install with many projects asks PostgreSQL for meanwhile.
const KEEP_LAST_WARM: Duration = Duration::from_secs(24 * 60 * 60);
const LAST_KEPT: usize = 64;

// How often the entries are looked over for a load ahead of time. Shorter than what is left of
// an entry when it becomes due, `TTL - REFRESH_AFTER`, so none runs out between two looks.
pub const WARM_EVERY: Duration = Duration::from_secs(5);

// The loads ahead of time all caches together begin with at once, so a quiet gateway needs no more
// database connections for them. With many entries due, twice as many run after each `WARM_MORE`,
// up to half of the connections, so they get their turn in time and requests always find some.
const WARM_AT_ONCE: usize = 2;
const WARM_MORE: Duration = Duration::from_millis(500);

const KEY_BLOCK_TTL: Duration = Duration::from_secs(3600);
// A player asks for a finished video in many ranges while it plays and seeks; the job's files
// are taken from the provider's answer to the first of them for this long.
const FINISHED_VIDEO_TTL: Duration = Duration::from_secs(60);

// How long an account whose token was refused and renewed isn't renewed for a refusal again, so a
// provider that refuses every token isn't asked for a new one at each request.
const REFUSED_TOKEN_TTL: Duration = Duration::from_secs(600);

const FLIGHT_IDLE: Duration = Duration::from_secs(60);

// How long callers wait for another's load of the same entry before one of them loads it as well,
// since a load whose server vanished in the middle of a statement may never end. Shorter than
// `WARM_EVERY`, so the next look finds the entry free.
const LANDS_WITHIN: Duration = Duration::from_secs(4);

// An entry is only asked for within its own quarter of an hour.
const USUAL_DAYS_TTL: Duration = Duration::from_secs(15 * 60);
const USUAL_DAYS_BYTES: u64 = 16 * 1024 * 1024;

pub const TOUCH_EVERY: Duration = Duration::from_secs(60);
// An upstream MCP server's version and, for older ones, its session; a session the server has
// ended is rebuilt on its 404 before this runs out.
const HANDSHAKE_TTL: Duration = Duration::from_secs(600);

#[derive(Debug, Default)]
struct Subscription {
    subscribed: AtomicBool,
    epoch: AtomicU64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Seen {
    subscribed: bool,
    epoch: u64,
}

impl Subscription {
    fn seen(&self) -> Seen {
        let epoch = self.epoch.load(Ordering::Acquire);
        Seen {
            subscribed: self.subscribed.load(Ordering::Acquire),
            epoch,
        }
    }

    fn still(&self, seen: Seen) -> bool {
        seen.subscribed && self.seen() == seen
    }

    fn set(&self, subscribed: bool) {
        self.subscribed.store(subscribed, Ordering::Release);
        self.epoch.fetch_add(1, Ordering::AcqRel);
    }
}

// Each lane says whether its last flight was given back before it landed.
#[derive(Clone)]
pub struct Flights(Cache<String, Arc<Mutex<bool>>>);

impl std::fmt::Debug for Flights {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Flights").finish_non_exhaustive()
    }
}

pub struct Flight {
    lane: OwnedMutexGuard<bool>,
    waited: bool,
    takes_over: bool,
}

impl Flight {
    fn on(mut lane: OwnedMutexGuard<bool>, waited: bool) -> Flight {
        let takes_over = std::mem::take(&mut *lane);
        Flight {
            lane,
            waited,
            takes_over,
        }
    }

    // Its load goes on, and whoever waited longest loads as well.
    fn give_back(mut self) {
        *self.lane = true;
    }

    /// Whether another flight had to land first.
    pub fn waited(&self) -> bool {
        self.waited
    }
}

impl Flights {
    fn new(capacity: u64) -> Flights {
        Flights(
            Cache::builder()
                .max_capacity(capacity)
                .time_to_idle(FLIGHT_IDLE)
                .build(),
        )
    }

    async fn lane(&self, key: &str) -> Arc<Mutex<bool>> {
        self.0
            .get_with_by_ref(key, async { Arc::new(Mutex::new(false)) })
            .await
    }

    /// How many hold or wait for the flight of `key`.
    pub async fn aboard(&self, key: &str) -> usize {
        // The cache and this call hold the lane as well.
        Arc::strong_count(&self.lane(key).await).saturating_sub(2)
    }

    pub async fn board(&self, key: &str) -> Flight {
        let lane = self.lane(key).await;
        match lane.clone().try_lock_owned() {
            Ok(guard) => Flight::on(guard, false),
            Err(_) => Flight::on(lane.lock_owned().await, true),
        }
    }

    // `None` while another flight is under way.
    async fn try_board(&self, key: &str) -> Option<Flight> {
        let lane = self.lane(key).await.try_lock_owned().ok()?;
        Some(Flight::on(lane, false))
    }
}

// Waits for `load`, and gives its flight back when it takes longer than others are to wait.
async fn landing<T>(flight: &mut Option<Flight>, load: impl Future<Output = T>) -> T {
    tokio::pin!(load);
    if let Ok(loaded) = tokio::time::timeout(LANDS_WITHIN, &mut load).await {
        return loaded;
    }
    if let Some(flight) = flight.take() {
        flight.give_back();
    }
    load.await
}

type Reload<V> = Arc<dyn Fn() -> BoxFuture<'static, Result<Option<V>, String>> + Send + Sync>;

// Two days before the first use, so a use can be dated back, as the tests do.
static EPOCH: LazyLock<Instant> = LazyLock::new(|| {
    let now = Instant::now();
    now.checked_sub(Duration::from_secs(2 * 86_400))
        .unwrap_or(now)
});

fn millis_since_epoch(at: Instant) -> u64 {
    u64::try_from(at.saturating_duration_since(*EPOCH).as_millis()).unwrap_or(u64::MAX)
}

// Shared by every copy of one entry and kept across its reloads: when a caller last asked for
// it, and how to load it again ahead of time.
struct Warm<V> {
    used: AtomicU64,
    reload: OnceLock<Reload<V>>,
}

impl<V: Send + Sync + 'static> Warm<V> {
    fn new() -> Arc<Warm<V>> {
        Arc::new(Warm {
            used: AtomicU64::new(millis_since_epoch(Instant::now())),
            reload: OnceLock::new(),
        })
    }

    fn used(&self) {
        self.used
            .store(millis_since_epoch(Instant::now()), Ordering::Relaxed);
    }

    fn idle(&self, now: Instant) -> Duration {
        let used = self.used.load(Ordering::Relaxed);
        Duration::from_millis(millis_since_epoch(now).saturating_sub(used))
    }

    // The first loader a caller hands over is kept; every caller of one key loads the same row.
    fn reload_with<E, F, Fut>(&self, load: &F)
    where
        F: FnOnce() -> Fut + Clone + Send + Sync + 'static,
        Fut: Future<Output = Result<Option<V>, E>> + Send + 'static,
        E: std::fmt::Display + Send + 'static,
    {
        if self.reload.get().is_some() {
            return;
        }
        let load = load.clone();
        let _ = self.reload.set(Arc::new(move || {
            let load = load.clone();
            async move { load().await.map_err(|e| e.to_string()) }.boxed()
        }));
    }

    fn reload(&self) -> Option<Reload<V>> {
        self.reload.get().cloned()
    }
}

// How long entries may have been idle and still be loaded ahead of time, given how long each is.
fn kept_warm_for(idle: impl Iterator<Item = Duration>) -> Duration {
    let mut last: Vec<Duration> = idle
        .filter(|idle| *idle > KEEP_WARM && *idle <= KEEP_LAST_WARM)
        .collect();
    last.sort_unstable();
    match last.get(LAST_KEPT) {
        // One more than are kept: only those idle for less than it are.
        Some(first_left_out) => first_left_out
            .saturating_sub(Duration::from_millis(1))
            .max(KEEP_WARM),
        None => KEEP_LAST_WARM,
    }
}

// An entry to load again before it runs out.
struct Due<'a> {
    until: Instant,
    load: Box<dyn FnOnce() -> BoxFuture<'a, usize> + Send + 'a>,
}

// The entries that run out first come first, and each cache's first ones before any second one, so
// a cache with many entries to load never holds the others' up.
fn in_turn<'a>(caches: impl IntoIterator<Item = Vec<Due<'a>>>) -> Vec<Due<'a>> {
    let mut all: Vec<(usize, Due<'a>)> = caches
        .into_iter()
        .flat_map(|mut due| {
            due.sort_by_key(|d| d.until);
            due.into_iter().enumerate()
        })
        .collect();
    all.sort_by_key(|(turn, d)| (*turn, d.until));
    all.into_iter().map(|(_, d)| d).collect()
}

fn warm_at_once(after: Duration, at_most: usize) -> usize {
    let more = u32::try_from(after.as_millis() / WARM_MORE.as_millis()).unwrap_or(u32::MAX);
    WARM_AT_ONCE
        .saturating_mul(2_usize.saturating_pow(more))
        .min(at_most)
}

#[derive(Default)]
struct Warmer<'a> {
    // A load that hangs stays here and counts: given up, it would still hold its connection, and
    // others would take the rest one by one.
    running: FuturesUnordered<BoxFuture<'a, usize>>,
    // Since when entries wait for their turn.
    behind: Option<tokio::time::Instant>,
}

impl<'a> Warmer<'a> {
    // Loads until all are done or the next look is due, and returns how many it loaded.
    async fn load_again(&mut self, due: Vec<Due<'a>>, at_most: usize) -> usize {
        let look = tokio::time::Instant::now();
        let behind = *self.behind.get_or_insert(look);
        let mut due = due.into_iter();
        let mut loaded = 0;
        loop {
            while self.running.len() < warm_at_once(behind.elapsed(), at_most)
                && let Some(next) = due.next()
            {
                // One that panics must not end the loads of every cache.
                let load = AssertUnwindSafe((next.load)()).catch_unwind();
                self.running.push(load.map(|n| n.unwrap_or(0)).boxed());
            }
            if due.as_slice().is_empty() {
                self.behind = None;
            }
            let left = WARM_EVERY.saturating_sub(look.elapsed());
            if self.running.is_empty() || left.is_zero() {
                return loaded;
            }
            // Looks again without one that ended, too, since more may run by then.
            let ended = tokio::time::timeout(WARM_MORE.min(left), self.running.next()).await;
            if let Ok(Some(n)) = ended {
                loaded += n;
            }
        }
    }
}

const VERSION_TTL: Duration = Duration::from_secs(600);

const READ: &str = r"
return {redis.call('GET', KEYS[1]) or false, redis.call('PTTL', KEYS[1]), redis.call('GET', KEYS[2]) or ''}
";

const FILL: &str = r"
if (redis.call('GET', KEYS[2]) or '') ~= ARGV[1] then return 0 end
redis.call('SET', KEYS[1], ARGV[2], 'PX', ARGV[3])
return 1
";

const DROP: &str = r"
redis.call('DEL', KEYS[1])
redis.call('INCR', KEYS[2])
redis.call('PEXPIRE', KEYS[2], ARGV[1])
return 1
";

static READ_SCRIPT: std::sync::LazyLock<redis::Script> =
    std::sync::LazyLock::new(|| redis::Script::new(READ));
static FILL_SCRIPT: std::sync::LazyLock<redis::Script> =
    std::sync::LazyLock::new(|| redis::Script::new(FILL));
static DROP_SCRIPT: std::sync::LazyLock<redis::Script> =
    std::sync::LazyLock::new(|| redis::Script::new(DROP));

fn millis(d: Duration) -> u64 {
    u64::try_from(d.as_millis()).unwrap_or(u64::MAX)
}

enum Shared<V> {
    Found(V, Duration),
    Missing(String),
}

#[derive(Clone)]
pub struct TieredCache<V: Clone + Send + Sync + 'static> {
    name: &'static str,
    kept: Arc<Kept<V>>,
    flights: Flights,
    valkey: Valkey,
    subscription: Arc<Subscription>,
    refresh_after: Duration,
    mac: Arc<MacKey>,
}

impl<V: Clone + Send + Sync + 'static> std::fmt::Debug for TieredCache<V> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TieredCache")
            .field("name", &self.name)
            .finish_non_exhaustive()
    }
}

impl<V> TieredCache<V>
where
    V: Clone + Serialize + DeserializeOwned + Send + Sync + 'static,
{
    fn new(
        name: &'static str,
        valkey: Valkey,
        subscription: Arc<Subscription>,
        mac: Arc<MacKey>,
    ) -> Self {
        TieredCache {
            name,
            kept: Kept::new(100_000, subscription.clone()),
            flights: Flights::new(100_000),
            valkey,
            subscription,
            refresh_after: REFRESH_AFTER,
            mac,
        }
    }

    fn valkey_key(&self, key: &str) -> String {
        self.valkey.key(&format!("cache:{}:{key}", self.name))
    }

    fn version_key(&self, key: &str) -> String {
        self.valkey.key(&format!("cache:{}:{key}:v", self.name))
    }

    pub async fn cached(&self, key: &str) -> Option<Arc<V>> {
        self.kept
            .get(key, self.subscription.seen())
            .await
            .map(|h| h.value)
    }

    /// An entry [`Self::get_or_refresh`] or [`Self::cached_or_refresh`] answered with within the
    /// last second, as long as the cache still holds it: found at once, and nothing of the rest
    /// of a look in the cache is done.
    pub fn recent(&self, key: &str) -> Option<Arc<V>> {
        self.kept.recent(key)
    }

    pub async fn keeps_warm(&self, key: &str) -> bool {
        self.kept
            .entry(key)
            .await
            .is_some_and(|h| h.warm.reload().is_some())
    }

    pub async fn get_or_load<E, F, Fut>(&self, key: &str, load: F) -> Result<Option<Arc<V>>, E>
    where
        F: FnOnce() -> Fut,
        Fut: Future<Output = Result<Option<V>, E>>,
    {
        let seen = self.subscription.seen();
        if let Some(h) = self.kept.get(key, seen).await {
            return Ok(Some(h.value));
        }
        Box::pin(self.load_once(key, seen, load)).await
    }

    // Like `get_or_load`, and the entry is loaded again ahead of time: in the background once a
    // caller finds it in its last third, and by `keep_warm` while callers keep asking for it.
    pub async fn get_or_refresh<E, F, Fut>(&self, key: &str, load: F) -> Result<Option<Arc<V>>, E>
    where
        F: FnOnce() -> Fut + Clone + Send + Sync + 'static,
        Fut: Future<Output = Result<Option<V>, E>> + Send + 'static,
        E: std::fmt::Display + Send + 'static,
    {
        let seen = self.subscription.seen();
        let looked = self.kept.looked();
        if let Some(h) = self.kept.get(key, seen).await {
            h.warm.reload_with(&load);
            self.refresh_if_due(key, seen, &h, load).await;
            self.kept.note(key, &h, looked);
            return Ok(Some(h.value));
        }
        let reload = load.clone();
        let loaded = Box::pin(self.load_once(key, seen, load)).await?;
        self.keep_warm_with(key, &reload).await;
        Ok(loaded)
    }

    // Like `cached`, for a caller that loads a missing entry its own way but keeps a hot one fresh.
    pub async fn cached_or_refresh<E, F, Fut>(&self, key: &str, load: F) -> Option<Arc<V>>
    where
        F: FnOnce() -> Fut + Clone + Send + Sync + 'static,
        Fut: Future<Output = Result<Option<V>, E>> + Send + 'static,
        E: std::fmt::Display + Send + 'static,
    {
        let seen = self.subscription.seen();
        let looked = self.kept.looked();
        let h = self.kept.get(key, seen).await?;
        h.warm.reload_with(&load);
        self.refresh_if_due(key, seen, &h, load).await;
        self.kept.note(key, &h, looked);
        Some(h.value)
    }

    // Hands an entry loaded its own way, such as with a check before the load, the loader that
    // keeps it warm.
    pub async fn keep_warm_with<E, F, Fut>(&self, key: &str, load: &F)
    where
        F: FnOnce() -> Fut + Clone + Send + Sync + 'static,
        Fut: Future<Output = Result<Option<V>, E>> + Send + 'static,
        E: std::fmt::Display + Send + 'static,
    {
        if let Some(h) = self.kept.entry(key).await {
            h.warm.reload_with(load);
        }
    }

    // The entries to load again before they run out: those `kept_warm_for` says callers may still
    // want.
    fn due(&self) -> Vec<Due<'_>> {
        let seen = self.subscription.seen();
        if !seen.subscribed {
            return Vec::new();
        }
        let now = Instant::now();
        let kept_for = kept_warm_for(self.kept.entries().map(|(_, h)| h.warm.idle(now)));
        self.kept
            .entries()
            .filter(|(_, h)| {
                h.until > now
                    && h.until.saturating_duration_since(now) <= self.fresh_enough()
                    && h.warm.idle(now) <= kept_for
            })
            .filter_map(|(key, h)| {
                let reload = h.warm.reload()?;
                let key = key.as_ref().clone();
                Some(Due {
                    until: h.until,
                    load: Box::new(move || self.warm_one(key, seen, h.warm, reload).boxed()),
                })
            })
            .collect()
    }

    #[cfg(test)]
    async fn keep_warm(&self) -> usize {
        Warmer::default().load_again(self.due(), 10).await
    }

    async fn warm_one(
        &self,
        key: String,
        seen: Seen,
        warm: Arc<Warm<V>>,
        reload: Reload<V>,
    ) -> usize {
        let Some(flight) = self.flights.try_board(&key).await else {
            return 0;
        };
        self.reload(key, seen, || reload(), flight, warm).await;
        1
    }

    fn fresh_enough(&self) -> Duration {
        TTL.saturating_sub(self.refresh_after)
    }

    // Due by what is left of the entry, not its age: one taken from Valkey keeps only Valkey's
    // remaining time and would otherwise expire before it is ever refreshed.
    async fn refresh_if_due<E, F, Fut>(&self, key: &str, seen: Seen, h: &Held<V>, load: F)
    where
        F: FnOnce() -> Fut + Send + 'static,
        Fut: Future<Output = Result<Option<V>, E>> + Send + 'static,
        E: std::fmt::Display + Send + 'static,
    {
        if seen.subscribed
            && h.until.saturating_duration_since(Instant::now()) <= self.fresh_enough()
            && let Some(flight) = self.flights.try_board(key).await
        {
            let cache = self.clone();
            let (key, warm) = (key.to_owned(), h.warm.clone());
            tokio::spawn(async move { cache.reload(key, seen, load, flight, warm).await });
        }
    }

    // Boxed at its callers: a hit, the hot path, then carries none of a load's state in its future.
    async fn load_once<E, F, Fut>(
        &self,
        key: &str,
        seen: Seen,
        load: F,
    ) -> Result<Option<Arc<V>>, E>
    where
        F: FnOnce() -> Fut,
        Fut: Future<Output = Result<Option<V>, E>>,
    {
        let mut flight = Some(self.flights.board(key).await);
        if flight.as_ref().is_some_and(|f| f.waited) {
            if let Some(h) = self.kept.get(key, self.subscription.seen()).await {
                return Ok(Some(h.value));
            }
            // Everyone tries again after a load that failed, but only one while another goes on.
            flight = flight.filter(|f| f.takes_over);
        }
        let dropped = self.kept.dropped();
        let mut version = None;
        if seen.subscribed {
            match self.valkey_get(key).await {
                Some(Shared::Found(v, left)) => {
                    let v = Arc::new(v);
                    self.remember(key, v.clone(), seen, left, dropped).await;
                    return Ok(Some(v));
                }
                Some(Shared::Missing(v)) => version = Some(v),
                None => {}
            }
        }
        let Some(value) = landing(&mut flight, load()).await? else {
            return Ok(None);
        };
        let value = Arc::new(value);
        if self.kept.dropped() != dropped {
            return Ok(Some(value));
        }
        let kept = match &version {
            Some(v) if self.subscription.still(seen) => self.valkey_fill(key, &value, v).await,
            _ => true,
        };
        // An invalidation that came during the fill's round trip wins, as one during the load does.
        if kept {
            self.remember(key, value.clone(), seen, TTL, dropped).await;
        }
        drop(flight);
        Ok(Some(value))
    }

    // The entry keeps its `Warm`, so a reload neither counts as a use nor loses its loader.
    async fn reload<E, F, Fut>(
        &self,
        key: String,
        seen: Seen,
        load: F,
        flight: Flight,
        warm: Arc<Warm<V>>,
    ) where
        F: FnOnce() -> Fut,
        Fut: Future<Output = Result<Option<V>, E>>,
        E: std::fmt::Display,
    {
        let dropped = self.kept.dropped();
        // Another instance may have refreshed the shared entry already; then it is enough.
        let version = match self.valkey_get(&key).await {
            Some(Shared::Found(value, left)) if left > self.fresh_enough() => {
                let value = Arc::new(value);
                self.kept.keep(key, value, seen, left, warm, dropped).await;
                drop(flight);
                return;
            }
            Some(Shared::Missing(version)) => Some(version),
            Some(Shared::Found(..)) => self.version(&key).await,
            None => None,
        };
        let mut flight = Some(flight);
        let loaded = landing(&mut flight, load()).await;
        let undisturbed = self.subscription.still(seen) && self.kept.dropped() == dropped;
        match loaded {
            Ok(Some(value)) if undisturbed => {
                let value = Arc::new(value);
                let kept = match version {
                    Some(v) => self.valkey_fill(&key, &value, &v).await,
                    None => true,
                };
                if kept {
                    self.kept.keep(key, value, seen, TTL, warm, dropped).await;
                }
            }
            Ok(Some(_)) => {}
            Ok(None) if undisturbed => self.kept.drop_one(&key).await,
            Ok(None) => {}
            Err(e) => {
                tracing::debug!(cache = self.name, error = %e, "cannot refresh a cache entry ahead of time; it expires as usual");
            }
        }
        drop(flight);
    }

    async fn remember(
        &self,
        key: &str,
        value: Arc<V>,
        seen: Seen,
        left: Duration,
        dropped: Dropped,
    ) {
        self.kept
            .keep(key.to_owned(), value, seen, left, Warm::new(), dropped)
            .await;
    }

    pub async fn invalidate(&self, key: &str) {
        self.drop_local(key).await;
        let mut conn = self.valkey.conn();
        let deleted: Result<i64, _> = DROP_SCRIPT
            .key(self.valkey_key(key))
            .key(self.version_key(key))
            .arg(millis(VERSION_TTL))
            .invoke_async(&mut conn)
            .await;
        let published = self
            .valkey
            .publish_invalidation(&format!("{}:{key}", self.name))
            .await;
        if deleted.is_err() || published.is_err() {
            metrics::counter!(crate::metrics::VALKEY_FAILURES, "operation" => "invalidate")
                .increment(1);
            tracing::warn!(
                cache = self.name,
                "cannot publish a cache invalidation; other instances drop the entry within 30 seconds"
            );
        }
    }

    async fn drop_local(&self, key: &str) {
        self.kept.drop_one(key).await;
    }

    fn sealed(&self, key: &str, value: &V) -> Option<Vec<u8>> {
        let json = serde_json::to_vec(value).ok()?;
        let tag = self.mac.tag(&[self.valkey_key(key).as_bytes(), &json]);
        let mut bytes = Vec::with_capacity(tag.len() + json.len());
        bytes.extend_from_slice(&tag);
        bytes.extend_from_slice(&json);
        Some(bytes)
    }

    fn opened(&self, key: &str, bytes: &[u8]) -> Option<V> {
        let (tag, json) = bytes.split_at_checked(MacKey::TAG_LEN)?;
        if !self
            .mac
            .verify(&[self.valkey_key(key).as_bytes(), json], tag)
        {
            metrics::counter!(crate::metrics::VALKEY_FAILURES, "operation" => "cache_mac")
                .increment(1);
            tracing::warn!(
                cache = self.name,
                "a shared cache entry is not signed by this install's master key; loading it from PostgreSQL"
            );
            return None;
        }
        serde_json::from_slice(json)
            .inspect_err(|e| {
                tracing::warn!(cache = self.name, error = %e, "a shared cache entry does not parse; loading it from PostgreSQL");
            })
            .ok()
    }

    async fn valkey_get(&self, key: &str) -> Option<Shared<V>> {
        let mut conn = self.valkey.bulk();
        let (raw, left, version): (Option<Vec<u8>>, i64, String) = READ_SCRIPT
            .key(self.valkey_key(key))
            .key(self.version_key(key))
            .invoke_async(&mut conn)
            .await
            .inspect_err(|e| {
                metrics::counter!(crate::metrics::VALKEY_FAILURES, "operation" => "cache_get")
                    .increment(1);
                tracing::debug!(cache = self.name, error = %e, "cannot read a shared cache entry; loading it from PostgreSQL");
            })
            .ok()?;
        let left = u64::try_from(left).ok().map(Duration::from_millis);
        Some(
            match (raw.and_then(|bytes| self.opened(key, &bytes)), left) {
                (Some(value), Some(left)) => Shared::Found(value, left),
                _ => Shared::Missing(version),
            },
        )
    }

    async fn version(&self, key: &str) -> Option<String> {
        let mut conn = self.valkey.bulk();
        let version: Result<Option<String>, _> = redis::cmd("GET")
            .arg(self.version_key(key))
            .query_async(&mut conn)
            .await;
        version.ok().map(Option::unwrap_or_default)
    }

    async fn valkey_fill(&self, key: &str, value: &V, version: &str) -> bool {
        let Some(bytes) = self.sealed(key, value) else {
            return false;
        };
        let mut conn = self.valkey.bulk();
        let filled: Result<i64, _> = FILL_SCRIPT
            .key(self.valkey_key(key))
            .key(self.version_key(key))
            .arg(version)
            .arg(bytes)
            .arg(millis(TTL))
            .invoke_async(&mut conn)
            .await;
        match filled {
            Ok(n) => n == 1,
            Err(_) => {
                metrics::counter!(crate::metrics::VALKEY_FAILURES, "operation" => "cache_set")
                    .increment(1);
                false
            }
        }
    }
}

pub struct MemoryCache<V: Send + Sync + 'static> {
    name: &'static str,
    kept: Arc<Kept<V>>,
    flights: Flights,
    valkey: Valkey,
    subscription: Arc<Subscription>,
    refresh_after: Duration,
}

impl<V: Send + Sync + 'static> Clone for MemoryCache<V> {
    fn clone(&self) -> Self {
        MemoryCache {
            name: self.name,
            kept: self.kept.clone(),
            flights: self.flights.clone(),
            valkey: self.valkey.clone(),
            subscription: self.subscription.clone(),
            refresh_after: self.refresh_after,
        }
    }
}

impl<V: Send + Sync + 'static> std::fmt::Debug for MemoryCache<V> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MemoryCache")
            .field("name", &self.name)
            .finish_non_exhaustive()
    }
}

impl<V: Send + Sync + 'static> MemoryCache<V> {
    fn new(name: &'static str, valkey: Valkey, subscription: Arc<Subscription>) -> Self {
        MemoryCache {
            name,
            kept: Kept::new(10_000, subscription.clone()),
            flights: Flights::new(10_000),
            valkey,
            subscription,
            refresh_after: REFRESH_AFTER,
        }
    }

    /// As [`TieredCache::recent`].
    pub fn recent(&self, group: &str, rest: &str) -> Option<Arc<V>> {
        self.kept.recent(&[group, ":", rest].concat())
    }

    pub async fn keeps_warm(&self, group: &str, rest: &str) -> bool {
        self.kept
            .entry(&format!("{group}:{rest}"))
            .await
            .is_some_and(|h| h.warm.reload().is_some())
    }

    fn fresh_enough(&self) -> Duration {
        TTL.saturating_sub(self.refresh_after)
    }

    pub async fn get_or_load<E, F, Fut>(
        &self,
        group: &str,
        rest: &str,
        load: F,
    ) -> Result<Option<Arc<V>>, E>
    where
        F: FnOnce() -> Fut,
        Fut: Future<Output = Result<Option<V>, E>>,
    {
        let key = format!("{group}:{rest}");
        let seen = self.subscription.seen();
        if let Some(h) = self.kept.get(&key, seen).await {
            return Ok(Some(h.value));
        }
        Box::pin(self.load_once(key, seen, load)).await
    }

    // Like `get_or_load`, and an entry in its last third is loaded again in the background,
    // so a caller that keeps using it never waits for the load.
    pub async fn get_or_refresh<E, F, Fut>(
        &self,
        group: &str,
        rest: &str,
        load: F,
    ) -> Result<Option<Arc<V>>, E>
    where
        F: FnOnce() -> Fut + Clone + Send + Sync + 'static,
        Fut: Future<Output = Result<Option<V>, E>> + Send + 'static,
        E: std::fmt::Display + Send + 'static,
    {
        let key = format!("{group}:{rest}");
        let seen = self.subscription.seen();
        let looked = self.kept.looked();
        if let Some(h) = self.kept.get(&key, seen).await {
            h.warm.reload_with(&load);
            self.kept.note(&key, &h, looked);
            if h.lasts()
                && h.until.saturating_duration_since(Instant::now()) <= self.fresh_enough()
                && let Some(flight) = self.flights.try_board(&key).await
            {
                let cache = self.clone();
                tokio::spawn(async move { cache.reload(key, seen, load, flight, h.warm).await });
            }
            return Ok(Some(h.value));
        }
        let reload = load.clone();
        let loaded = Box::pin(self.load_once(key.clone(), seen, load)).await?;
        if let Some(h) = self.kept.entry(&key).await {
            h.warm.reload_with(&reload);
        }
        Ok(loaded)
    }

    // The entry keeps its `Warm`, so a reload neither counts as a use nor loses its loader.
    async fn reload<E, F, Fut>(
        &self,
        key: String,
        seen: Seen,
        load: F,
        flight: Flight,
        warm: Arc<Warm<V>>,
    ) where
        F: FnOnce() -> Fut,
        Fut: Future<Output = Result<Option<V>, E>>,
        E: std::fmt::Display,
    {
        let dropped = self.kept.dropped();
        let mut flight = Some(flight);
        let loaded = landing(&mut flight, load()).await;
        let undisturbed = self.subscription.still(seen) && self.kept.dropped() == dropped;
        match loaded {
            Ok(Some(value)) if undisturbed => {
                let value = Arc::new(value);
                self.kept.keep(key, value, seen, TTL, warm, dropped).await;
            }
            Ok(None) if undisturbed => self.kept.drop_one(&key).await,
            Ok(_) => {}
            Err(e) => {
                tracing::debug!(cache = self.name, error = %e, "cannot refresh a cache entry ahead of time; it expires as usual");
            }
        }
        drop(flight);
    }

    // The entries to load again before they run out: those `kept_warm_for` says callers may still
    // want.
    fn due(&self) -> Vec<Due<'_>> {
        let seen = self.subscription.seen();
        if !seen.subscribed {
            return Vec::new();
        }
        let now = Instant::now();
        let kept_for = kept_warm_for(self.kept.entries().map(|(_, h)| h.warm.idle(now)));
        self.kept
            .entries()
            .filter(|(_, h)| {
                h.until.saturating_duration_since(now) <= self.fresh_enough()
                    && h.warm.idle(now) <= kept_for
            })
            .filter_map(|(key, h)| {
                let reload = h.warm.reload()?;
                let key = key.as_ref().clone();
                Some(Due {
                    until: h.until,
                    load: Box::new(move || self.warm_one(key, seen, h.warm, reload).boxed()),
                })
            })
            .collect()
    }

    #[cfg(test)]
    async fn keep_warm(&self) -> usize {
        Warmer::default().load_again(self.due(), 10).await
    }

    async fn warm_one(
        &self,
        key: String,
        seen: Seen,
        warm: Arc<Warm<V>>,
        reload: Reload<V>,
    ) -> usize {
        let Some(flight) = self.flights.try_board(&key).await else {
            return 0;
        };
        self.reload(key, seen, || reload(), flight, warm).await;
        1
    }

    /// Answers with `value` for a moment while the entry can't be loaded, so callers don't all try.
    pub async fn assume(&self, group: &str, rest: &str, value: V) {
        self.kept
            .keep_briefly(format!("{group}:{rest}"), Arc::new(value))
            .await;
    }

    async fn load_once<E, F, Fut>(
        &self,
        key: String,
        seen: Seen,
        load: F,
    ) -> Result<Option<Arc<V>>, E>
    where
        F: FnOnce() -> Fut,
        Fut: Future<Output = Result<Option<V>, E>>,
    {
        let mut flight = Some(self.flights.board(&key).await);
        if flight.as_ref().is_some_and(|f| f.waited) {
            if let Some(h) = self.kept.get(&key, self.subscription.seen()).await {
                return Ok(Some(h.value));
            }
            // Everyone tries again after a load that failed, but only one while another goes on.
            flight = flight.filter(|f| f.takes_over);
        }
        let dropped = self.kept.dropped();
        let Some(value) = landing(&mut flight, load()).await? else {
            return Ok(None);
        };
        let value = Arc::new(value);
        self.kept
            .keep(key, value.clone(), seen, TTL, Warm::new(), dropped)
            .await;
        drop(flight);
        Ok(Some(value))
    }

    pub async fn invalidate_group(&self, group: &str) {
        self.drop_group(group).await;
        if self
            .valkey
            .publish_invalidation(&format!("{}:{group}", self.name))
            .await
            .is_err()
        {
            metrics::counter!(crate::metrics::VALKEY_FAILURES, "operation" => "invalidate")
                .increment(1);
            tracing::warn!(
                cache = self.name,
                "cannot publish a cache invalidation; other instances drop the entry within 30 seconds"
            );
        }
    }

    async fn drop_group(&self, group: &str) {
        self.kept.drop_group(group).await;
    }
}

#[derive(Clone, Debug)]
pub struct Caches {
    pub sessions: TieredCache<kaeso_store::pg::sessions::SessionRow>,
    pub api_keys: TieredCache<kaeso_store::pg::keys::KeyAuth>,
    pub org_keys: TieredCache<kaeso_store::pg::keys::OrgKeyAuth>,
    pub credentials: MemoryCache<crate::services::credentials::Resolved>,
    pub project_models: TieredCache<kaeso_store::pg::catalogue::ProjectModels>,
    pub project_limits: TieredCache<Vec<kaeso_core::limits::Limit>>,
    pub org_limits: TieredCache<Vec<kaeso_core::limits::Limit>>,
    /// The groups a member is in, per organization and person, for group limits and the log.
    pub member_group_ids: TieredCache<Vec<uuid::Uuid>>,
    pub log_settings: TieredCache<crate::services::logs::Cached>,
    pub response_cache: TieredCache<crate::services::response_cache::Cached>,
    pub agent_protection: TieredCache<kaeso_core::agent_protection::Protection>,
    /// The agent sessions held on every gateway, stopped or slowed down.
    pub stops: Arc<crate::services::agent_protection::Stops>,
    stops_valkey: Valkey,
    // The gateway's clock, which a hold's end and a request's check of it are both read from.
    stops_clock: SharedClock,
    pub portal: TieredCache<crate::portal::snapshot::PortalSnapshot>,
    pub prompt_heads: TieredCache<crate::services::prompts::Head>,
    pub prompt_versions: TieredCache<kaeso_core::prompts::Template>,
    pub mcp_credentials: MemoryCache<crate::services::mcp_connections::Held>,
    pub guardrails: MemoryCache<crate::services::guardrails::Armed>,
    /// Whether an organization has an active source.
    pub with_sources: MemoryCache<bool>,
    pub mcp_handshakes: Cache<String, Arc<kaeso_upstream::mcp::Handshake>>,
    pub client_documents: Cache<String, Arc<kaeso_store::pg::agents::Client>>,
    pub portal_tokens: TieredCache<crate::portal::auth::TokenAuth>,
    pub kpmr_changed: Arc<tokio::sync::Notify>,
    /// Agents whose MCP tool list changed, on any gateway, for the streams that tell clients.
    pub agent_tools: tokio::sync::broadcast::Sender<uuid::Uuid>,
    pub touched: Cache<uuid::Uuid, ()>,
    pub unknown_keys: Cache<String, ()>,
    pub key_blocks: Cache<String, time::OffsetDateTime>,
    pub time_zone: Cache<(), Arc<str>>,
    /// The days before today an overview compares it with, per organization or project of it,
    /// quarter of an hour and time zone.
    pub usual_days: Cache<
        (uuid::Uuid, Option<uuid::Uuid>, time::OffsetDateTime, String),
        Arc<crate::platform::overview::Past>,
    >,
    pub finished_videos: Cache<uuid::Uuid, Arc<kaeso_kpp::VideoJob>>,
    /// The log content parts this gateway wrote, per project, as it last wrote them.
    pub log_parts: Cache<
        (uuid::Uuid, kaeso_store::clickhouse::parts::Hash),
        crate::services::log_parts::Written,
    >,
    pub refreshes: Flights,
    pub refused_tokens: Cache<uuid::Uuid, ()>,
    subscription: Arc<Subscription>,
}

// Renamed when prices moved out of the overrides, and when cached audio got a price of its own: an
// older release writes entries without them, which would be read as none.
const PROJECT_MODELS: &str = "pmod3";

impl Caches {
    pub fn new(valkey: &Valkey, keyring: &KeyRing, clock: &SharedClock) -> Caches {
        let subscription = Arc::new(Subscription::default());
        let mac = Arc::new(MacKey::derive(keyring, "cache"));
        Caches {
            sessions: TieredCache::new("ses", valkey.clone(), subscription.clone(), mac.clone()),
            api_keys: TieredCache::new("key", valkey.clone(), subscription.clone(), mac.clone()),
            org_keys: TieredCache::new("opk", valkey.clone(), subscription.clone(), mac.clone()),
            credentials: MemoryCache::new("cred", valkey.clone(), subscription.clone()),
            project_models: TieredCache::new(
                PROJECT_MODELS,
                valkey.clone(),
                subscription.clone(),
                mac.clone(),
            ),
            // Renamed with each change an older release would misread during a rolling update:
            // limit scopes (read as every request), then windows and measures (a rolling or
            // output-only limit read as a calendar one on all tokens, and an older entry read in
            // UTC whatever the organization's time zone).
            project_limits: TieredCache::new(
                "plim3",
                valkey.clone(),
                subscription.clone(),
                mac.clone(),
            ),
            // Renamed when limits could count a group: an older release reads one as no limit at
            // all and would store the organization's limits without it.
            org_limits: TieredCache::new(
                "olim3",
                valkey.clone(),
                subscription.clone(),
                mac.clone(),
            ),
            member_group_ids: TieredCache::new(
                "mgrp",
                valkey.clone(),
                subscription.clone(),
                mac.clone(),
            ),
            log_settings: TieredCache::new(
                "lcfg",
                valkey.clone(),
                subscription.clone(),
                mac.clone(),
            ),
            // Renamed when it gained the cost in replies and the organization's currency: an older
            // release writes entries without them while the cost setting may be off.
            response_cache: TieredCache::new(
                "rcfg2",
                valkey.clone(),
                subscription.clone(),
                mac.clone(),
            ),
            agent_protection: TieredCache::new(
                "apro",
                valkey.clone(),
                subscription.clone(),
                mac.clone(),
            ),
            stops: Arc::default(),
            stops_valkey: valkey.clone(),
            stops_clock: clock.clone(),
            portal: TieredCache::new("ptl", valkey.clone(), subscription.clone(), mac.clone()),
            prompt_heads: TieredCache::new(
                "prh",
                valkey.clone(),
                subscription.clone(),
                mac.clone(),
            ),
            prompt_versions: TieredCache::new(
                "prv",
                valkey.clone(),
                subscription.clone(),
                mac.clone(),
            ),
            mcp_credentials: MemoryCache::new("mcred", valkey.clone(), subscription.clone()),
            guardrails: MemoryCache::new("grd", valkey.clone(), subscription.clone()),
            with_sources: MemoryCache::new("srcs", valkey.clone(), subscription.clone()),
            mcp_handshakes: Cache::builder()
                .max_capacity(10_000)
                .time_to_live(HANDSHAKE_TTL)
                .build(),
            client_documents: Cache::builder()
                .max_capacity(10_000)
                .time_to_live(HANDSHAKE_TTL)
                .build(),
            portal_tokens: TieredCache::new(
                "ptok",
                valkey.clone(),
                subscription.clone(),
                mac.clone(),
            ),
            kpmr_changed: Arc::new(tokio::sync::Notify::new()),
            agent_tools: tokio::sync::broadcast::channel(256).0,
            touched: Cache::builder()
                .max_capacity(1_000_000)
                .time_to_live(TOUCH_EVERY)
                .build(),
            unknown_keys: Cache::builder()
                .max_capacity(100_000)
                .time_to_live(TTL)
                .build(),
            key_blocks: Cache::builder()
                .max_capacity(100_000)
                .time_to_live(KEY_BLOCK_TTL)
                .build(),
            time_zone: Cache::builder().max_capacity(1).time_to_live(TTL).build(),
            usual_days: Cache::builder()
                .max_capacity(USUAL_DAYS_BYTES)
                .weigher(|_, past: &Arc<crate::platform::overview::Past>| past.weight())
                .time_to_live(USUAL_DAYS_TTL)
                .build(),
            finished_videos: Cache::builder()
                .max_capacity(10_000)
                .time_to_live(FINISHED_VIDEO_TTL)
                .build(),
            log_parts: Cache::builder().max_capacity(200_000).build(),
            refreshes: Flights::new(10_000),
            refused_tokens: Cache::builder()
                .max_capacity(10_000)
                .time_to_live(REFUSED_TOKEN_TTL)
                .build(),
            subscription,
        }
    }

    pub fn listen(&self, valkey: &Valkey) {
        let mut rx = valkey.subscribe_invalidations();
        let caches = self.clone();
        tokio::spawn(async move {
            while let Some(event) = rx.recv().await {
                caches.apply(event).await;
            }
            caches.subscription.set(false);
        });
    }

    pub fn is_subscribed(&self) -> bool {
        self.subscription.seen().subscribed
    }

    // Through Valkey every gateway hears it, this one too; without the subscription only this
    // gateway's streams can.
    pub async fn agent_tools_changed(&self, valkey: &Valkey, agent: uuid::Uuid) {
        if self.is_subscribed()
            && valkey
                .publish_invalidation(&format!("agtl:{agent}"))
                .await
                .is_ok()
        {
            return;
        }
        let _ = self.agent_tools.send(agent);
    }

    // Every cache of entries, which are dropped together when invalidations may have been missed
    // and loaded ahead of time. Named field by field, so a new field must be placed in or out.
    fn tiers(&self) -> [&dyn Tier; 18] {
        let Caches {
            sessions,
            api_keys,
            org_keys,
            credentials,
            project_models,
            project_limits,
            org_limits,
            member_group_ids,
            log_settings,
            response_cache,
            agent_protection,
            stops: _,
            stops_valkey: _,
            stops_clock: _,
            portal,
            prompt_heads,
            prompt_versions,
            mcp_credentials,
            guardrails,
            with_sources,
            mcp_handshakes: _,
            client_documents: _,
            portal_tokens,
            kpmr_changed: _,
            agent_tools: _,
            touched: _,
            unknown_keys: _,
            key_blocks: _,
            time_zone: _,
            usual_days: _,
            finished_videos: _,
            log_parts: _,
            refreshes: _,
            refused_tokens: _,
            subscription: _,
        } = self;
        [
            sessions,
            api_keys,
            org_keys,
            credentials,
            project_models,
            project_limits,
            org_limits,
            member_group_ids,
            log_settings,
            response_cache,
            agent_protection,
            portal,
            prompt_heads,
            prompt_versions,
            mcp_credentials,
            guardrails,
            with_sources,
            portal_tokens,
        ]
    }

    // Returns how many entries it loaded again.
    async fn keep_warm<'a>(&'a self, warmer: &mut Warmer<'a>, at_most: usize) -> usize {
        let due = in_turn(self.tiers().map(Tier::due));
        warmer.load_again(due, at_most).await
    }

    /// Loads entries again before they run out, with at most half of the `connections` to
    /// PostgreSQL at once, or the only one.
    pub fn spawn_keep_warm(&self, connections: u32, shutdown: tokio_util::sync::CancellationToken) {
        let at_most = usize::try_from(connections / 2)
            .unwrap_or(usize::MAX)
            .max(1);
        let caches = self.clone();
        tokio::spawn(async move {
            let mut warmer = Warmer::default();
            let mut every = tokio::time::interval(WARM_EVERY);
            every.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
            loop {
                tokio::select! {
                    () = shutdown.cancelled() => return,
                    _ = every.tick() => {}
                }
                let loaded = caches.keep_warm(&mut warmer, at_most).await;
                if loaded > 0 {
                    tracing::debug!(loaded, "loaded cache entries again before they ran out");
                }
            }
        });
    }

    async fn apply(&self, event: Invalidation) {
        match event {
            Invalidation::Connected => {
                self.clear_subscribed();
                self.subscription.set(true);
                self.kpmr_changed.notify_one();
                self.stops
                    .reload_all(&self.stops_valkey, &*self.stops_clock)
                    .await;
            }
            Invalidation::Disconnected => {
                self.subscription.set(false);
                self.clear_subscribed();
            }
            Invalidation::Message(m) => match m.split_once(':') {
                Some(("ses", key)) => self.sessions.drop_local(key).await,
                Some(("key", key)) => self.api_keys.drop_local(key).await,
                Some(("opk", key)) => self.org_keys.drop_local(key).await,
                Some(("cred", group)) => self.credentials.drop_group(group).await,
                Some((PROJECT_MODELS, key)) => self.project_models.drop_local(key).await,
                Some(("plim3", key)) => self.project_limits.drop_local(key).await,
                Some(("olim3", key)) => self.org_limits.drop_local(key).await,
                Some(("mgrp", key)) => self.member_group_ids.drop_local(key).await,
                Some(("lcfg", key)) => self.log_settings.drop_local(key).await,
                Some(("rcfg2", key)) => self.response_cache.drop_local(key).await,
                Some(("apro", key)) => self.agent_protection.drop_local(key).await,
                Some(("astop", key)) => {
                    self.stops
                        .reload(&self.stops_valkey, key, &*self.stops_clock)
                        .await;
                }
                Some(("prh", key)) => self.prompt_heads.drop_local(key).await,
                Some(("prv", key)) => self.prompt_versions.drop_local(key).await,
                Some(("ptl", key)) => self.portal.drop_local(key).await,
                Some(("ptok", key)) => self.portal_tokens.drop_local(key).await,
                Some(("mcred", group)) => self.mcp_credentials.drop_group(group).await,
                Some(("grd", group)) => self.guardrails.drop_group(group).await,
                Some(("srcs", group)) => self.with_sources.drop_group(group).await,
                Some(("kpmr", _)) => self.kpmr_changed.notify_one(),
                Some(("agtl", agent)) => {
                    if let Ok(id) = agent.parse() {
                        let _ = self.agent_tools.send(id);
                    }
                }
                _ => self.clear_local(),
            },
        }
    }

    fn clear_subscribed(&self) {
        for tier in self.tiers() {
            tier.kept().clear_subscribed();
        }
        self.mcp_handshakes.invalidate_all();
    }

    fn clear_local(&self) {
        for tier in self.tiers() {
            tier.kept().clear();
        }
        self.mcp_handshakes.invalidate_all();
    }
}

trait Tier: Send + Sync {
    #[cfg(test)]
    fn name(&self) -> &'static str;
    fn due(&self) -> Vec<Due<'_>>;
    fn kept(&self) -> &dyn Drops;
}

impl<V> Tier for TieredCache<V>
where
    V: Clone + Serialize + DeserializeOwned + Send + Sync + 'static,
{
    #[cfg(test)]
    fn name(&self) -> &'static str {
        self.name
    }

    fn due(&self) -> Vec<Due<'_>> {
        TieredCache::due(self)
    }

    fn kept(&self) -> &dyn Drops {
        &*self.kept
    }
}

impl<V: Send + Sync + 'static> Tier for MemoryCache<V> {
    #[cfg(test)]
    fn name(&self) -> &'static str {
        self.name
    }

    fn due(&self) -> Vec<Due<'_>> {
        MemoryCache::due(self)
    }

    fn kept(&self) -> &dyn Drops {
        &*self.kept
    }
}

pub fn hex(bytes: &[u8]) -> String {
    let digit = |nibble: u8| match nibble {
        0..=9 => b'0' + nibble,
        _ => b'a' + nibble - 10,
    };
    let digits = bytes
        .iter()
        .flat_map(|b| [digit(b >> 4), digit(b & 0x0f)])
        .collect();
    String::from_utf8(digits).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::AtomicUsize;

    use secrecy::SecretString;

    use super::*;

    #[test]
    fn hex_writes_two_lowercase_digits_a_byte() {
        assert_eq!(hex(&[0x00, 0x0f, 0xa5, 0xff]), "000fa5ff");
        assert_eq!(hex(&[]), "");
    }

    fn unreachable_valkey() -> Valkey {
        Valkey::new(
            &SecretString::from("redis://127.0.0.1:1"),
            "kaeso-test:",
            None,
        )
        .unwrap_or_else(|e| panic!("{e}"))
    }

    fn ring() -> KeyRing {
        KeyRing::parse(&kaeso_crypto::generate_master_key()).unwrap_or_else(|e| panic!("{e}"))
    }

    fn system_clock() -> SharedClock {
        Arc::new(kaeso_core::clock::SystemClock)
    }

    fn cache(subscription: &Arc<Subscription>) -> TieredCache<String> {
        TieredCache::new(
            "test",
            unreachable_valkey(),
            subscription.clone(),
            Arc::new(MacKey::derive(&ring(), "cache")),
        )
    }

    async fn counted(
        cache: &TieredCache<String>,
        loads: &AtomicUsize,
        value: &str,
    ) -> Option<Arc<String>> {
        cache
            .get_or_load("k", || async {
                loads.fetch_add(1, Ordering::SeqCst);
                tokio::task::yield_now().await;
                Ok::<_, String>(Some(value.to_owned()))
            })
            .await
            .unwrap_or_else(|e| panic!("{e}"))
    }

    #[tokio::test]
    async fn without_the_subscription_a_load_serves_the_next_requests_for_a_moment() {
        let subscription = Arc::new(Subscription::default());
        let cache = cache(&subscription);
        let loads = AtomicUsize::new(0);
        for _ in 0..3 {
            assert_eq!(
                counted(&cache, &loads, "v1").await.as_deref(),
                Some(&"v1".to_owned())
            );
        }
        assert_eq!(loads.load(Ordering::SeqCst), 1);
        assert!(cache.cached("k").await.is_some());
        cache.drop_local("k").await;
        assert_eq!(
            counted(&cache, &loads, "v2").await.as_deref(),
            Some(&"v2".to_owned())
        );
        assert_eq!(loads.load(Ordering::SeqCst), 2);
    }

    #[tokio::test]
    async fn concurrent_misses_share_one_load() {
        let subscription = Arc::new(Subscription::default());
        let cache = cache(&subscription);
        let loads = AtomicUsize::new(0);
        let values = futures::future::join_all((0..32).map(|_| counted(&cache, &loads, "v"))).await;
        assert!(values.iter().all(|v| v.as_deref() == Some(&"v".to_owned())));
        assert_eq!(loads.load(Ordering::SeqCst), 1);
    }

    #[tokio::test]
    async fn a_failed_load_is_not_kept_and_waiters_load_for_themselves() {
        let subscription = Arc::new(Subscription::default());
        let cache = cache(&subscription);
        let loads = AtomicUsize::new(0);
        let failing = || async {
            loads.fetch_add(1, Ordering::SeqCst);
            tokio::task::yield_now().await;
            Err::<Option<String>, _>("down".to_owned())
        };
        let results =
            futures::future::join_all((0..4).map(|_| cache.get_or_load("k", failing))).await;
        assert!(
            results
                .iter()
                .all(|r| r.as_ref().err().map(String::as_str) == Some("down"))
        );
        assert_eq!(loads.load(Ordering::SeqCst), 4);
        assert!(cache.cached("k").await.is_none());
        let missing = cache
            .get_or_load("k", || async { Ok::<Option<String>, String>(None) })
            .await;
        assert_eq!(missing, Ok(None));
    }

    async fn asked_again(cache: &TieredCache<String>, key: &str) {
        let load = || async { Ok::<_, String>(Some("old".to_owned())) };
        for _ in 0..2 {
            let found = cache.get_or_refresh(key, load).await;
            assert_eq!(found, Ok(Some(Arc::new("old".to_owned()))));
        }
        assert_eq!(cache.recent(key).as_deref(), Some(&"old".to_owned()));
    }

    #[tokio::test]
    async fn an_entry_is_no_longer_found_at_once_as_soon_as_it_is_taken_out_or_replaced() {
        let subscription = Arc::new(Subscription::default());
        subscription.set(true);
        let cache = cache(&subscription);

        asked_again(&cache, "k").await;
        cache.drop_local("k").await;
        assert_eq!(cache.recent("k"), None, "one entry is dropped");

        asked_again(&cache, "org:k").await;
        cache.kept.drop_group("org").await;
        assert_eq!(cache.recent("org:k"), None, "its group is dropped");

        asked_again(&cache, "k").await;
        cache.kept.clear_subscribed();
        assert_eq!(cache.recent("k"), None, "changes may have been missed");

        asked_again(&cache, "k").await;
        cache.kept.clear();
        assert_eq!(cache.recent("k"), None, "everything is dropped");

        asked_again(&cache, "k").await;
        let (new, seen) = (Arc::new("new".to_owned()), subscription.seen());
        let dropped = cache.kept.dropped();
        cache.remember("k", new.clone(), seen, TTL, dropped).await;
        assert_eq!(cache.recent("k"), None, "it was loaded again");
        assert_eq!(cache.cached("k").await, Some(new));

        cache.drop_local("k").await;
        asked_again(&cache, "k").await;
        subscription.set(false);
        assert_eq!(cache.recent("k"), None, "the subscription is lost");
    }

    #[tokio::test]
    async fn an_entry_taken_out_while_a_caller_reads_it_is_not_found_at_once_after() {
        let subscription = Arc::new(Subscription::default());
        subscription.set(true);
        let cache = cache(&subscription);
        for taken_out in 0..5 {
            asked_again(&cache, "k").await;
            let looked = cache.kept.looked();
            let held = cache
                .kept
                .get("k", subscription.seen())
                .await
                .unwrap_or_else(|| panic!("kept"));
            match taken_out {
                0 => cache.drop_local("k").await,
                1 => cache.kept.drop_group("k").await,
                2 => cache.kept.clear_subscribed(),
                3 => cache.kept.clear(),
                _ => {
                    let new = Arc::new("new".to_owned());
                    let (seen, dropped) = (subscription.seen(), cache.kept.dropped());
                    cache.remember("k", new, seen, TTL, dropped).await;
                }
            }
            cache.kept.note("k", &held, looked);
            assert_eq!(cache.recent("k"), None, "{taken_out}");
            cache.drop_local("k").await;
        }
    }

    #[tokio::test]
    async fn short_lived_entries_are_never_found_at_once() {
        let subscription = Arc::new(Subscription::default());
        let cache = cache(&subscription);
        let load = || async { Ok::<_, String>(Some("v".to_owned())) };
        for subscribed in [false, true] {
            subscription.set(subscribed);
            cache
                .kept
                .keep_briefly("k".into(), Arc::new("v".to_owned()))
                .await;
            let found = cache.get_or_refresh("k", load).await;
            assert_eq!(found, Ok(Some(Arc::new("v".to_owned()))));
            assert_eq!(cache.recent("k"), None, "subscribed: {subscribed}");
        }
    }

    // A gateway hears of a change by the name of the cache it is for. Each name takes entries out
    // of its own cache and of no other; one nobody knows, a lost connection and a new one take
    // them out of all.
    #[tokio::test]
    async fn every_cache_takes_its_entries_out_when_it_is_told_to() {
        let caches = Caches::new(&unreachable_valkey(), &ring(), &system_clock());
        caches.subscription.set(true);
        let taken_out = || caches.tiers().map(|t| t.kept().taken_out());
        for (at, tier) in caches.tiers().into_iter().enumerate() {
            let before = taken_out();
            let told = Invalidation::Message(format!("{}:x", tier.name()));
            caches.apply(told).await;
            for (n, (after, before)) in taken_out().into_iter().zip(before).enumerate() {
                assert_eq!(after != before, n == at, "{} told, {n}", tier.name());
            }
        }
        for told in [
            Invalidation::Message("a-newer-cache:x".into()),
            Invalidation::Disconnected,
            Invalidation::Connected,
        ] {
            let (before, what) = (taken_out(), format!("{told:?}"));
            caches.apply(told).await;
            for (n, (after, before)) in taken_out().into_iter().zip(before).enumerate() {
                assert_ne!(after, before, "{what}, {n}");
            }
        }
    }

    #[tokio::test]
    async fn a_changed_prompt_drops_its_head_and_nothing_else() {
        let caches = Caches::new(&unreachable_valkey(), &ring(), &system_clock());
        caches.apply(Invalidation::Connected).await;
        let limits = || async { Ok::<_, String>(Some(Vec::new())) };
        caches.project_limits.get_or_load("p", limits).await.ok();
        for name in ["p:support", "p:sales"] {
            caches
                .prompt_heads
                .get_or_load(name, || async {
                    Ok::<_, String>(Some(crate::services::prompts::Head {
                        id: uuid::Uuid::nil(),
                        name: name.into(),
                        latest: 1,
                        labels: Vec::new(),
                    }))
                })
                .await
                .ok();
        }
        caches
            .apply(Invalidation::Message("prh:p:support".into()))
            .await;
        assert!(caches.prompt_heads.cached("p:support").await.is_none());
        assert!(caches.prompt_heads.cached("p:sales").await.is_some());
        assert!(caches.project_limits.cached("p").await.is_some());
    }

    #[tokio::test]
    async fn reconnecting_keeps_short_lived_entries_instead_of_reloading_everything() {
        let valkey = unreachable_valkey();
        let caches = Caches::new(&valkey, &ring(), &system_clock());
        let loads = AtomicUsize::new(0);
        let load = || async {
            loads.fetch_add(1, Ordering::SeqCst);
            Ok::<_, String>(Some(Vec::new()))
        };
        assert!(!caches.is_subscribed());
        caches.project_limits.get_or_load("p", load).await.ok();
        caches.apply(Invalidation::Connected).await;
        assert!(caches.is_subscribed());
        caches.project_limits.get_or_load("p", load).await.ok();
        assert_eq!(loads.load(Ordering::SeqCst), 1);
        caches.apply(Invalidation::Message("plim3:p".into())).await;
        caches.project_limits.get_or_load("p", load).await.ok();
        assert_eq!(loads.load(Ordering::SeqCst), 2);
        caches.apply(Invalidation::Disconnected).await;
        assert!(!caches.is_subscribed());
        caches.project_limits.get_or_load("p", load).await.ok();
        assert_eq!(
            loads.load(Ordering::SeqCst),
            3,
            "subscribed entries go at once"
        );
    }

    #[tokio::test]
    async fn a_load_that_outlives_the_subscription_is_kept_only_briefly() {
        let subscription = Arc::new(Subscription::default());
        subscription.set(true);
        let cache = cache(&subscription);
        let value = cache
            .get_or_load("k", || async {
                subscription.set(false);
                subscription.set(true);
                Ok::<_, String>(Some("v".to_owned()))
            })
            .await;
        assert_eq!(value, Ok(Some(Arc::new("v".to_owned()))));
        assert!(cache.kept.entry("k").await.is_none());
        assert!(cache.cached("k").await.is_some());
    }

    #[tokio::test]
    async fn an_old_entry_is_served_while_it_is_refreshed_in_the_background() {
        let subscription = Arc::new(Subscription::default());
        subscription.set(true);
        let mut cache = cache(&subscription);
        cache.refresh_after = Duration::ZERO;
        let loads = Arc::new(AtomicUsize::new(0));
        let load = |loads: Arc<AtomicUsize>| {
            move || async move {
                let n = loads.fetch_add(1, Ordering::SeqCst) + 1;
                Ok::<_, String>(Some(format!("v{n}")))
            }
        };
        let first = cache.get_or_refresh("k", load(loads.clone())).await;
        assert_eq!(first, Ok(Some(Arc::new("v1".to_owned()))));
        let served = cache.get_or_refresh("k", load(loads.clone())).await;
        assert_eq!(served, Ok(Some(Arc::new("v1".to_owned()))));
        let deadline = Instant::now() + Duration::from_secs(10);
        while cache.cached("k").await.as_deref() != Some(&"v2".to_owned()) {
            assert!(Instant::now() < deadline, "the entry was not refreshed");
            tokio::task::yield_now().await;
        }
        assert_eq!(loads.load(Ordering::SeqCst), 2);
    }

    #[tokio::test]
    async fn an_entry_with_little_time_left_is_refreshed_before_it_expires() {
        let subscription = Arc::new(Subscription::default());
        subscription.set(true);
        let cache = cache(&subscription);
        let seen = subscription.seen();
        let shared = Arc::new("read from valkey".to_owned());
        let (left, dropped) = (Duration::from_secs(5), cache.kept.dropped());
        cache.remember("k", shared, seen, left, dropped).await;
        let served = cache
            .get_or_refresh("k", || async { Ok::<_, String>(Some("v1".to_owned())) })
            .await;
        assert_eq!(served, Ok(Some(Arc::new("read from valkey".to_owned()))));
        let deadline = Instant::now() + Duration::from_secs(10);
        while cache.cached("k").await.as_deref() != Some(&"v1".to_owned()) {
            assert!(Instant::now() < deadline, "the entry was not refreshed");
            tokio::task::yield_now().await;
        }
    }

    #[tokio::test]
    async fn a_refresh_takes_the_entry_another_instance_already_refreshed() {
        let services = kaeso_testkit::services::TestServices::start().await;
        let subscription = Arc::new(Subscription::default());
        subscription.set(true);
        let mac = Arc::new(MacKey::derive(&ring(), "cache"));
        let here = TieredCache::<String>::new(
            "test",
            services.valkey.clone(),
            subscription.clone(),
            mac.clone(),
        );
        let there =
            TieredCache::<String>::new("test", services.valkey.clone(), subscription.clone(), mac);
        let fresh = there
            .get_or_load("k", || async { Ok::<_, String>(Some("fresh".to_owned())) })
            .await;
        assert_eq!(fresh, Ok(Some(Arc::new("fresh".to_owned()))));
        let seen = subscription.seen();
        here.remember(
            "k",
            Arc::new("old".to_owned()),
            seen,
            Duration::from_secs(1),
            here.kept.dropped(),
        )
        .await;
        let loads = Arc::new(AtomicUsize::new(0));
        let load = {
            let loads = loads.clone();
            move || async move {
                loads.fetch_add(1, Ordering::SeqCst);
                Ok::<_, String>(Some("from postgresql".to_owned()))
            }
        };
        let served = here.get_or_refresh("k", load).await;
        assert_eq!(served, Ok(Some(Arc::new("old".to_owned()))));
        let deadline = Instant::now() + Duration::from_secs(10);
        while here.cached("k").await.as_deref() != Some(&"fresh".to_owned()) {
            assert!(Instant::now() < deadline, "the shared entry was not taken");
            tokio::task::yield_now().await;
        }
        assert_eq!(
            loads.load(Ordering::SeqCst),
            0,
            "nothing was read from PostgreSQL"
        );
    }

    #[tokio::test]
    async fn a_load_that_overlaps_a_group_invalidation_is_not_kept() {
        let subscription = Arc::new(Subscription::default());
        subscription.set(true);
        let cache: MemoryCache<String> =
            MemoryCache::new("test", unreachable_valkey(), subscription.clone());
        let started = Arc::new(tokio::sync::Notify::new());
        let release = Arc::new(tokio::sync::Notify::new());
        let loading = {
            let (cache, started, release) = (cache.clone(), started.clone(), release.clone());
            tokio::spawn(async move {
                cache
                    .get_or_load("org", "p:openai", || async move {
                        started.notify_one();
                        release.notified().await;
                        Ok::<_, String>(Some("read before the change".to_owned()))
                    })
                    .await
            })
        };
        started.notified().await;
        cache.drop_group("org").await;
        release.notify_one();
        let served = loading.await.unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(
            served,
            Ok(Some(Arc::new("read before the change".to_owned())))
        );
        let next = cache
            .get_or_load("org", "p:openai", || async {
                Ok::<_, String>(Some("current".to_owned()))
            })
            .await;
        assert_eq!(next, Ok(Some(Arc::new("current".to_owned()))));
    }

    fn memory_cache(subscription: &Arc<Subscription>) -> MemoryCache<String> {
        let mut cache = MemoryCache::new("test", unreachable_valkey(), subscription.clone());
        cache.refresh_after = Duration::ZERO;
        cache
    }

    async fn current(cache: &MemoryCache<String>) -> Option<Arc<String>> {
        let held = cache.kept.get("org:p:openai", cache.subscription.seen());
        held.await.map(|h| h.value)
    }

    // Answers with how many times it was called; the second call never comes back.
    fn losing_the_second(
        loads: &Arc<AtomicUsize>,
    ) -> impl FnOnce() -> BoxFuture<'static, Result<Option<String>, String>>
    + Clone
    + Send
    + Sync
    + 'static {
        let loads = loads.clone();
        move || {
            async move {
                let n = loads.fetch_add(1, Ordering::SeqCst) + 1;
                if n == 2 {
                    futures::future::pending::<()>().await;
                }
                Ok(Some(format!("v{n}")))
            }
            .boxed()
        }
    }

    async fn soon<T>(answer: impl Future<Output = T>) -> T {
        tokio::time::timeout(LANDS_WITHIN * 100, answer)
            .await
            .unwrap_or_else(|_| panic!("it waits for a load that never comes back"))
    }

    #[tokio::test(start_paused = true)]
    async fn a_refresh_that_never_comes_back_holds_no_request_up_for_good() {
        let subscription = Arc::new(Subscription::default());
        subscription.set(true);
        let is = |n: usize| Ok(Some(Arc::new(format!("v{n}"))));

        let memory = memory_cache(&subscription);
        let loads = Arc::new(AtomicUsize::new(0));
        let ask = || memory.get_or_refresh("org", "p:openai", losing_the_second(&loads));
        assert_eq!(ask().await, is(1));
        assert_eq!(ask().await, is(1), "its refresh is the one that is lost");
        memory.kept.drop_one("org:p:openai").await;
        assert_eq!(soon(ask()).await, is(3));
        assert_eq!(ask().await, is(3), "the entry is kept as ever");

        let mut tiered = cache(&subscription);
        tiered.refresh_after = Duration::ZERO;
        let loads = Arc::new(AtomicUsize::new(0));
        let ask = || tiered.get_or_refresh("k", losing_the_second(&loads));
        assert_eq!(ask().await, is(1));
        assert_eq!(ask().await, is(1), "its refresh is the one that is lost");
        tiered.kept.drop_one("k").await;
        assert_eq!(soon(ask()).await, is(3));
    }

    #[tokio::test(start_paused = true)]
    async fn a_request_whose_load_never_comes_back_holds_no_other_up_for_good() {
        let subscription = Arc::new(Subscription::default());
        let lost = || futures::future::pending::<Result<Option<String>, String>>();
        let loads = || futures::future::ready(Ok::<_, String>(Some("v".to_owned())));
        let loaded = Ok(Some(Arc::new("v".to_owned())));

        let memory = memory_cache(&subscription);
        tokio::select! {
            biased;
            _ = memory.get_or_load("org", "p:openai", lost) => panic!("it never ends"),
            found = soon(memory.get_or_load("org", "p:openai", loads)) => assert_eq!(found, loaded),
        }

        let tiered = cache(&subscription);
        tokio::select! {
            biased;
            _ = tiered.get_or_load("k", lost) => panic!("it never ends"),
            found = soon(tiered.get_or_load("k", loads)) => assert_eq!(found, loaded),
        }
    }

    #[tokio::test(start_paused = true)]
    async fn a_slow_load_is_not_repeated_by_everyone_who_waits_for_it() {
        let subscription = Arc::new(Subscription::default());
        subscription.set(true);
        let cache = memory_cache(&subscription);
        let loads = AtomicUsize::new(0);
        let slow = || async {
            loads.fetch_add(1, Ordering::SeqCst);
            tokio::time::sleep(LANDS_WITHIN * 3 / 2).await;
            Ok::<_, String>(Some("v".to_owned()))
        };
        let asked = (0..32).map(|_| cache.get_or_load("org", "p:openai", slow));
        let all = futures::future::join_all(asked).await;
        assert!(all.iter().all(|found| matches!(found, Ok(Some(_)))));
        assert_eq!(loads.load(Ordering::SeqCst), 2, "one of them took over");
    }

    #[tokio::test]
    async fn an_old_memory_entry_is_served_while_it_is_loaded_again_in_the_background() {
        let subscription = Arc::new(Subscription::default());
        subscription.set(true);
        let cache = memory_cache(&subscription);
        let loads = Arc::new(AtomicUsize::new(0));
        let load = |loads: Arc<AtomicUsize>| {
            move || async move {
                let n = loads.fetch_add(1, Ordering::SeqCst) + 1;
                Ok::<_, String>(Some(format!("v{n}")))
            }
        };
        let first = cache
            .get_or_refresh("org", "p:openai", load(loads.clone()))
            .await;
        assert_eq!(first, Ok(Some(Arc::new("v1".to_owned()))));
        let served = cache
            .get_or_refresh("org", "p:openai", load(loads.clone()))
            .await;
        assert_eq!(served, Ok(Some(Arc::new("v1".to_owned()))));
        let deadline = Instant::now() + Duration::from_secs(10);
        while current(&cache).await.as_deref() != Some(&"v2".to_owned()) {
            assert!(Instant::now() < deadline, "the entry was not loaded again");
            tokio::task::yield_now().await;
        }
        assert_eq!(loads.load(Ordering::SeqCst), 2);
    }

    #[tokio::test]
    async fn a_fresh_memory_entry_is_not_loaded_again() {
        let subscription = Arc::new(Subscription::default());
        subscription.set(true);
        let cache: MemoryCache<String> =
            MemoryCache::new("test", unreachable_valkey(), subscription.clone());
        let loads = Arc::new(AtomicUsize::new(0));
        for _ in 0..3 {
            let loads = loads.clone();
            let served = cache
                .get_or_refresh("org", "p:openai", move || async move {
                    loads.fetch_add(1, Ordering::SeqCst);
                    Ok::<_, String>(Some("v1".to_owned()))
                })
                .await;
            assert_eq!(served, Ok(Some(Arc::new("v1".to_owned()))));
        }
        assert!(cache.flights.lane("org:p:openai").await.try_lock().is_ok());
        assert_eq!(loads.load(Ordering::SeqCst), 1);
    }

    #[tokio::test]
    async fn a_memory_refresh_that_overlaps_a_group_invalidation_is_dropped() {
        let subscription = Arc::new(Subscription::default());
        subscription.set(true);
        let cache = memory_cache(&subscription);
        let first = cache
            .get_or_refresh("org", "p:openai", || async {
                Ok::<_, String>(Some("old".to_owned()))
            })
            .await;
        assert_eq!(first, Ok(Some(Arc::new("old".to_owned()))));
        let started = Arc::new(tokio::sync::Notify::new());
        let release = Arc::new(tokio::sync::Notify::new());
        let refreshing = {
            let (started, release) = (started.clone(), release.clone());
            move || async move {
                started.notify_one();
                release.notified().await;
                Ok::<_, String>(Some("read before the change".to_owned()))
            }
        };
        let served = cache.get_or_refresh("org", "p:openai", refreshing).await;
        assert_eq!(served, Ok(Some(Arc::new("old".to_owned()))));
        started.notified().await;
        cache.drop_group("org").await;
        release.notify_one();
        let deadline = Instant::now() + Duration::from_secs(10);
        while cache.flights.lane("org:p:openai").await.try_lock().is_err() {
            assert!(Instant::now() < deadline, "the refresh did not finish");
            tokio::task::yield_now().await;
        }
        cache.kept.settle().await;
        assert_eq!(current(&cache).await, None);
    }

    #[tokio::test]
    async fn a_refresh_that_overlaps_an_invalidation_is_dropped() {
        let subscription = Arc::new(Subscription::default());
        subscription.set(true);
        let mut cache = cache(&subscription);
        cache.refresh_after = Duration::ZERO;
        let first = cache
            .get_or_refresh("k", || async { Ok::<_, String>(Some("old".to_owned())) })
            .await;
        assert_eq!(first, Ok(Some(Arc::new("old".to_owned()))));
        let started = Arc::new(tokio::sync::Notify::new());
        let release = Arc::new(tokio::sync::Notify::new());
        let refreshing = {
            let (started, release) = (started.clone(), release.clone());
            move || async move {
                started.notify_one();
                release.notified().await;
                Ok::<_, String>(Some("read before the change".to_owned()))
            }
        };
        let served = cache.get_or_refresh("k", refreshing).await;
        assert_eq!(served, Ok(Some(Arc::new("old".to_owned()))));
        started.notified().await;
        cache.drop_local("k").await;
        release.notify_one();
        let deadline = Instant::now() + Duration::from_secs(10);
        while cache.flights.lane("k").await.try_lock().is_err() {
            assert!(Instant::now() < deadline, "the refresh did not finish");
            tokio::task::yield_now().await;
        }
        assert!(cache.cached("k").await.is_none());
    }

    fn counting(
        loads: &Arc<AtomicUsize>,
    ) -> impl FnOnce() -> futures::future::Ready<Result<Option<String>, String>>
    + Clone
    + Send
    + Sync
    + 'static {
        let loads = loads.clone();
        move || {
            let n = loads.fetch_add(1, Ordering::SeqCst) + 1;
            futures::future::ready(Ok(Some(format!("v{n}"))))
        }
    }

    fn idle_since(warm: &Warm<String>, ago: Duration) {
        let at = Instant::now().checked_sub(ago).unwrap_or_else(Instant::now);
        warm.used.store(millis_since_epoch(at), Ordering::Relaxed);
    }

    #[tokio::test]
    async fn agent_protection_and_member_groups_are_loaded_again_before_they_run_out() {
        let mut caches = Caches::new(&unreachable_valkey(), &ring(), &system_clock());
        caches.subscription.set(true);
        caches.agent_protection.refresh_after = Duration::ZERO;
        caches.member_group_ids.refresh_after = Duration::ZERO;
        let loads = Arc::new(AtomicUsize::new(0));
        let protection = {
            let loads = loads.clone();
            move || {
                loads.fetch_add(1, Ordering::SeqCst);
                futures::future::ready(Ok::<_, String>(Some(
                    kaeso_core::agent_protection::Protection::OFF,
                )))
            }
        };
        let groups = {
            let loads = loads.clone();
            move || {
                loads.fetch_add(1, Ordering::SeqCst);
                futures::future::ready(Ok::<_, String>(Some(vec![uuid::Uuid::nil()])))
            }
        };
        caches
            .agent_protection
            .get_or_refresh("project", protection)
            .await
            .unwrap_or_else(|e| panic!("{e}"));
        caches
            .member_group_ids
            .get_or_refresh("org:member", groups)
            .await
            .unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(loads.load(Ordering::SeqCst), 2);
        assert_eq!(
            caches.keep_warm(&mut Warmer::default(), WARM_AT_ONCE).await,
            2
        );
        assert_eq!(loads.load(Ordering::SeqCst), 4);
        assert!(caches.agent_protection.cached("project").await.is_some());
        assert!(caches.member_group_ids.cached("org:member").await.is_some());
    }

    // Counts the loads that run at once, each of which takes some time.
    #[derive(Clone, Default)]
    struct Loads {
        running: Arc<AtomicUsize>,
        most: Arc<AtomicUsize>,
    }

    impl Loads {
        async fn one(self, takes: Duration) -> usize {
            let running = self.running.fetch_add(1, Ordering::SeqCst) + 1;
            self.most.fetch_max(running, Ordering::SeqCst);
            tokio::time::sleep(takes).await;
            self.running.fetch_sub(1, Ordering::SeqCst);
            1
        }

        fn most(&self) -> usize {
            self.most.load(Ordering::SeqCst)
        }

        fn due(&self, takes: Duration) -> Due<'static> {
            let loads = self.clone();
            Due {
                until: Instant::now(),
                load: Box::new(move || loads.one(takes).boxed()),
            }
        }

        fn of<V: Send + 'static>(
            &self,
            value: fn() -> V,
        ) -> impl FnOnce() -> BoxFuture<'static, Result<Option<V>, String>> + Clone + Send + Sync + 'static
        {
            let loads = self.clone();
            move || {
                async move {
                    loads.one(Duration::from_millis(20)).await;
                    Ok(Some(value()))
                }
                .boxed()
            }
        }
    }

    #[tokio::test(start_paused = true)]
    async fn all_caches_together_load_two_entries_at_a_time() {
        let mut caches = Caches::new(&unreachable_valkey(), &ring(), &system_clock());
        caches.subscription.set(true);
        caches.with_sources.refresh_after = Duration::ZERO;
        caches.guardrails.refresh_after = Duration::ZERO;
        let loads = Loads::default();
        for n in 0..4 {
            let key = format!("k{n}");
            let sources = loads.of(|| false);
            let known = caches.with_sources.get_or_refresh(&key, "", sources).await;
            assert_eq!(known, Ok(Some(Arc::new(false))));
            let armed = loads.of(crate::services::guardrails::Armed::default);
            let known = caches.guardrails.get_or_refresh(&key, "all", armed).await;
            assert!(matches!(known, Ok(Some(_))));
        }
        assert_eq!(loads.most(), 1);
        assert_eq!(caches.keep_warm(&mut Warmer::default(), 10).await, 8);
        assert_eq!(loads.most(), 2);
    }

    #[tokio::test(start_paused = true)]
    async fn many_entries_are_loaded_again_before_the_next_look() {
        let loads = Loads::default();
        let due = (0..200)
            .map(|_| loads.due(Duration::from_millis(100)))
            .collect();
        let began = tokio::time::Instant::now();
        assert_eq!(Warmer::default().load_again(due, 10).await, 200);
        assert!(began.elapsed() < WARM_EVERY, "{:?}", began.elapsed());
        assert_eq!(loads.most(), 10, "never more than half of the connections");
    }

    #[tokio::test(start_paused = true)]
    async fn more_entries_than_one_look_can_load_go_on_at_once_after_the_next() {
        let loads = Loads::default();
        let due = |n| {
            (0..n)
                .map(|_| loads.due(Duration::from_millis(100)))
                .collect::<Vec<_>>()
        };
        let mut warmer = Warmer::default();
        let began = tokio::time::Instant::now();
        let first = warmer.load_again(due(1000), 10).await;
        assert!((200..1000).contains(&first), "{first}");
        assert!(began.elapsed() < WARM_EVERY * 2, "{:?}", began.elapsed());
        let began = tokio::time::Instant::now();
        warmer.load_again(due(100), 10).await;
        assert!(began.elapsed() < WARM_MORE * 3, "{:?}", began.elapsed());
        assert!(warmer.behind.is_none());
    }

    #[tokio::test(start_paused = true)]
    async fn loads_that_hang_keep_their_places_and_let_the_others_load() {
        let hangs = || Due {
            until: Instant::now(),
            load: Box::new(|| futures::future::pending().boxed()),
        };
        let panics = Due {
            until: Instant::now(),
            load: Box::new(|| {
                futures::future::lazy(|_| -> usize { panic!("a load panics") }).boxed()
            }),
        };
        let others = Loads::default();
        let mut warmer = Warmer::default();
        let due = vec![hangs(), hangs(), panics, others.due(Duration::ZERO)];
        assert_eq!(warmer.load_again(due, 4).await, 1);
        assert_eq!(warmer.running.len(), 2);
        let due = vec![hangs(), hangs(), others.due(Duration::ZERO)];
        assert_eq!(warmer.load_again(due, 4).await, 0);
        assert_eq!(warmer.running.len(), 4, "never more connections than that");
    }

    #[test]
    fn a_cache_with_many_entries_due_lets_the_others_go_between() {
        let now = Instant::now();
        let after = |seconds| now + Duration::from_secs(seconds);
        let cache = |all: &[u64]| -> Vec<Due<'static>> {
            all.iter()
                .map(|s| Due {
                    until: after(*s),
                    load: Box::new(|| futures::future::ready(1).boxed()),
                })
                .collect()
        };
        let order: Vec<Instant> = in_turn([cache(&[3, 1, 2]), cache(&[9]), cache(&[])])
            .iter()
            .map(|d| d.until)
            .collect();
        assert_eq!(order, [1, 9, 2, 3].map(after));
    }

    #[tokio::test]
    async fn clearing_the_caches_drops_every_cache_s_entries() {
        let caches = Caches::new(&unreachable_valkey(), &ring(), &system_clock());
        caches.subscription.set(true);
        let some = || futures::future::ready(Ok::<_, String>(Some(Vec::<uuid::Uuid>::new())));
        for clear in [Caches::clear_subscribed, Caches::clear_local] {
            caches
                .member_group_ids
                .get_or_load("k", some)
                .await
                .unwrap_or_else(|e| panic!("{e}"));
            caches
                .agent_protection
                .get_or_load("k", || {
                    futures::future::ready(Ok::<_, String>(Some(
                        kaeso_core::agent_protection::Protection::OFF,
                    )))
                })
                .await
                .unwrap_or_else(|e| panic!("{e}"));
            clear(&caches);
            assert!(caches.member_group_ids.cached("k").await.is_none());
            assert!(caches.agent_protection.cached("k").await.is_none());
        }
    }

    #[tokio::test]
    async fn an_entry_asked_for_recently_is_loaded_again_before_it_runs_out() {
        let subscription = Arc::new(Subscription::default());
        subscription.set(true);
        let mut cache = cache(&subscription);
        cache.refresh_after = Duration::ZERO;
        let loads = Arc::new(AtomicUsize::new(0));
        let first = cache.get_or_refresh("k", counting(&loads)).await;
        assert_eq!(first, Ok(Some(Arc::new("v1".to_owned()))));
        assert_eq!(cache.keep_warm().await, 1);
        assert_eq!(cache.cached("k").await.as_deref(), Some(&"v2".to_owned()));
        assert_eq!(
            cache.keep_warm().await,
            1,
            "the loader stays with the entry"
        );
        assert_eq!(cache.cached("k").await.as_deref(), Some(&"v3".to_owned()));
        assert_eq!(loads.load(Ordering::SeqCst), 3);
    }

    #[tokio::test]
    async fn an_entry_whose_reload_finds_nothing_is_dropped() {
        let subscription = Arc::new(Subscription::default());
        subscription.set(true);
        let mut cache = cache(&subscription);
        cache.refresh_after = Duration::ZERO;
        let loads = Arc::new(AtomicUsize::new(0));
        let load = {
            let loads = loads.clone();
            move || {
                let n = loads.fetch_add(1, Ordering::SeqCst);
                futures::future::ready(Ok::<_, String>((n == 0).then(|| "v1".to_owned())))
            }
        };
        let first = cache.get_or_refresh("k", load).await;
        assert_eq!(first, Ok(Some(Arc::new("v1".to_owned()))));
        assert_eq!(cache.keep_warm().await, 1);
        assert_eq!(cache.cached("k").await, None);
        assert!(!cache.keeps_warm("k").await);
    }

    #[tokio::test]
    async fn an_entry_nobody_asked_for_lately_is_left_to_run_out() {
        let subscription = Arc::new(Subscription::default());
        subscription.set(true);
        let mut cache = cache(&subscription);
        cache.refresh_after = Duration::ZERO;
        let loads = Arc::new(AtomicUsize::new(0));
        let _ = cache.get_or_refresh("k", counting(&loads)).await;
        let held = cache
            .kept
            .entry("k")
            .await
            .unwrap_or_else(|| panic!("kept"));
        idle_since(&held.warm, KEEP_LAST_WARM + Duration::from_secs(1));
        assert_eq!(cache.keep_warm().await, 0);
        assert_eq!(loads.load(Ordering::SeqCst), 1);
    }

    #[tokio::test]
    async fn the_entries_used_last_stay_loaded_over_a_night_and_older_ones_run_out() {
        let subscription = Arc::new(Subscription::default());
        subscription.set(true);
        let mut cache = cache(&subscription);
        cache.refresh_after = Duration::ZERO;
        let loads = Arc::new(AtomicUsize::new(0));
        let night = Duration::from_secs(15 * 60 * 60);
        for minutes in 0..LAST_KEPT as u64 + 3 {
            let key = format!("k{minutes}");
            let _ = cache.get_or_refresh(&key, counting(&loads)).await;
            let held = cache
                .kept
                .entry(&key)
                .await
                .unwrap_or_else(|| panic!("kept"));
            idle_since(&held.warm, night + Duration::from_secs(60 * minutes));
        }
        let before = loads.load(Ordering::SeqCst);
        assert_eq!(cache.keep_warm().await, LAST_KEPT);
        assert_eq!(loads.load(Ordering::SeqCst), before + LAST_KEPT);
        for (key, loaded_again) in [("k0", true), ("k63", true), ("k64", false), ("k66", false)] {
            let held = cache
                .kept
                .entry(key)
                .await
                .unwrap_or_else(|| panic!("kept"));
            let first = key.trim_start_matches('k').parse::<usize>().unwrap() + 1;
            let is_first = *held.value == format!("v{first}");
            assert_eq!(is_first, !loaded_again, "{key}: {}", held.value);
        }
    }

    #[test]
    fn any_number_of_entries_used_within_the_hour_stay_loaded() {
        let hour = std::iter::repeat_n(KEEP_WARM, 10 * LAST_KEPT);
        assert_eq!(kept_warm_for(hour.clone()), KEEP_LAST_WARM);
        let older = std::iter::repeat_n(KEEP_WARM * 2, LAST_KEPT);
        assert_eq!(
            kept_warm_for(hour.clone().chain(older.clone())),
            KEEP_LAST_WARM
        );
        let one_too_many = hour.chain(older).chain([KEEP_WARM * 3]);
        assert!(kept_warm_for(one_too_many.clone()) >= KEEP_WARM * 2);
        assert!(kept_warm_for(one_too_many) < KEEP_WARM * 3);
    }

    #[tokio::test]
    async fn an_entry_with_time_left_is_not_loaded_ahead_of_time() {
        let subscription = Arc::new(Subscription::default());
        subscription.set(true);
        let cache = cache(&subscription);
        let loads = Arc::new(AtomicUsize::new(0));
        let _ = cache.get_or_refresh("k", counting(&loads)).await;
        assert_eq!(cache.keep_warm().await, 0);
        assert_eq!(loads.load(Ordering::SeqCst), 1);
    }

    #[tokio::test]
    async fn an_entry_loaded_without_a_loader_is_kept_warm_once_it_is_handed_one() {
        let subscription = Arc::new(Subscription::default());
        subscription.set(true);
        let mut cache = cache(&subscription);
        cache.refresh_after = Duration::ZERO;
        let loads = Arc::new(AtomicUsize::new(0));
        let load = counting(&loads);
        let _ = cache.get_or_load("k", load.clone()).await;
        assert_eq!(cache.keep_warm().await, 0, "no loader yet");
        cache.keep_warm_with("k", &load).await;
        assert_eq!(cache.keep_warm().await, 1);
        assert_eq!(cache.cached("k").await.as_deref(), Some(&"v2".to_owned()));
    }

    #[tokio::test]
    async fn nothing_is_loaded_ahead_of_time_without_the_subscription() {
        let subscription = Arc::new(Subscription::default());
        subscription.set(true);
        let mut cache = cache(&subscription);
        cache.refresh_after = Duration::ZERO;
        let loads = Arc::new(AtomicUsize::new(0));
        let _ = cache.get_or_refresh("k", counting(&loads)).await;
        subscription.set(false);
        assert_eq!(cache.keep_warm().await, 0);
        assert_eq!(loads.load(Ordering::SeqCst), 1);
    }

    #[tokio::test]
    async fn an_answer_assumed_while_nothing_loads_never_replaces_one_that_did() {
        let subscription = Arc::new(Subscription::default());
        subscription.set(true);
        let cache = memory_cache(&subscription);
        let away = || futures::future::ready(Err::<Option<String>, _>("away".to_owned()));
        assert_eq!(
            cache.get_or_refresh("org", "p:openai", away).await,
            Err("away".to_owned())
        );
        cache.assume("org", "p:openai", "assumed".to_owned()).await;
        let assumed = cache.get_or_refresh("org", "p:openai", away).await;
        assert_eq!(assumed, Ok(Some(Arc::new("assumed".to_owned()))));
        cache.invalidate_group("org").await;

        let loads = Arc::new(AtomicUsize::new(0));
        let once = {
            let loads = loads.clone();
            move || {
                let first = loads.fetch_add(1, Ordering::SeqCst) == 0;
                futures::future::ready(if first {
                    Ok(Some("v1".to_owned()))
                } else {
                    Err("away".to_owned())
                })
            }
        };
        let first = cache.get_or_refresh("org", "p:openai", once).await;
        assert_eq!(first, Ok(Some(Arc::new("v1".to_owned()))));
        assert_eq!(cache.keep_warm().await, 1);
        assert_eq!(loads.load(Ordering::SeqCst), 2);
        assert_eq!(current(&cache).await.as_deref(), Some(&"v1".to_owned()));
    }

    #[tokio::test]
    async fn a_memory_entry_asked_for_recently_is_loaded_again_before_it_runs_out() {
        let subscription = Arc::new(Subscription::default());
        subscription.set(true);
        let cache = memory_cache(&subscription);
        let loads = Arc::new(AtomicUsize::new(0));
        let first = cache
            .get_or_refresh("org", "p:openai", counting(&loads))
            .await;
        assert_eq!(first, Ok(Some(Arc::new("v1".to_owned()))));
        assert_eq!(cache.keep_warm().await, 1);
        assert_eq!(current(&cache).await.as_deref(), Some(&"v2".to_owned()));
        let loaded = cache
            .kept
            .entry("org:p:openai")
            .await
            .unwrap_or_else(|| panic!("kept"));
        idle_since(&loaded.warm, KEEP_LAST_WARM + Duration::from_secs(1));
        assert_eq!(cache.keep_warm().await, 0);
        assert_eq!(loads.load(Ordering::SeqCst), 2);
    }
}
