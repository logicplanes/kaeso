//! Where a cache keeps its entries. They are taken out here only, so nothing that remembers an
//! entry can outlive it, and a cache that wants to drop one has no other way.

use std::cell::Cell;
use std::collections::HashMap;
use std::num::NonZeroUsize;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering, fence};
use std::sync::{Arc, LazyLock, Mutex, MutexGuard, PoisonError, Weak};
use std::time::{Duration, Instant};

use moka::future::Cache;

use super::{Seen, Subscription, TTL, UNSUBSCRIBED_TTL, Warm};

// How long an entry is found in `Recent` before the cache is asked for it again, which notes that
// it is in use and loads it ahead of time.
const RECENT: Duration = Duration::from_secs(1);

// In each shard. With more, the rest is asked of the cache, as everything was.
const RECENT_AT_MOST: usize = 256;

pub(super) struct Held<V> {
    pub(super) value: Arc<V>,
    pub(super) until: Instant,
    pub(super) warm: Arc<Warm<V>>,
    // Kept for a moment only, while changes may be missed.
    brief: bool,
}

impl<V> Held<V> {
    pub(super) fn lasts(&self) -> bool {
        !self.brief
    }
}

impl<V> Clone for Held<V> {
    fn clone(&self) -> Self {
        Held {
            value: self.value.clone(),
            until: self.until,
            warm: self.warm.clone(),
            brief: self.brief,
        }
    }
}

pub(super) struct Kept<V: Send + Sync + 'static> {
    memory: Cache<String, Held<V>>,
    fallback: Cache<String, Arc<V>>,
    // Moves before an entry is taken out, so that what was read earlier isn't kept.
    dropped: AtomicU64,
    recent: Recent<V>,
    subscription: Arc<Subscription>,
}

/// How often entries had been taken out when a caller began to look for one.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct Looked(u64);

/// How often entries were about to be taken out when a caller began to read one from elsewhere.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct Dropped(u64);

impl<V: Send + Sync + 'static> Kept<V> {
    pub(super) fn new(capacity: u64, subscription: Arc<Subscription>) -> Arc<Kept<V>> {
        Arc::new(Kept {
            memory: Cache::builder()
                .max_capacity(capacity)
                .time_to_live(TTL)
                .build(),
            fallback: Cache::builder()
                .max_capacity(capacity)
                .time_to_live(UNSUBSCRIBED_TTL)
                .build(),
            dropped: AtomicU64::new(0),
            recent: Recent::new(*SHARDS),
            subscription,
        })
    }

    /// An entry asked for within the last second, without the work of a look in the cache. It is
    /// gone from here when it is gone from the cache, and when its time is up.
    pub(super) fn recent(&self, key: &str) -> Option<Arc<V>> {
        self.recent
            .get(key, Instant::now())
            .filter(|_| self.subscription.seen().subscribed)
    }

    /// Before [`Kept::get`] of an entry to [`Kept::note`].
    pub(super) fn looked(&self) -> Looked {
        self.recent.looked()
    }

    /// Lets [`Kept::recent`] find `held`, unless an entry was taken out since `looked`.
    pub(super) fn note(&self, key: &str, held: &Held<V>, looked: Looked) {
        if held.lasts() {
            self.recent.note(key, held, looked, Instant::now());
        }
    }

    pub(super) async fn get(&self, key: &str, seen: Seen) -> Option<Held<V>> {
        if seen.subscribed
            && let Some(h) = self.memory.get(key).await
        {
            if h.until > Instant::now() {
                h.warm.used();
                return Some(h);
            }
            self.memory.invalidate(key).await;
        }
        self.fallback.get(key).await.map(|value| Held {
            value,
            until: Instant::now() + UNSUBSCRIBED_TTL,
            warm: Warm::new(),
            brief: true,
        })
    }

    /// The entry as it is, without noting a use.
    pub(super) async fn entry(&self, key: &str) -> Option<Held<V>> {
        self.memory.get(key).await
    }

    #[cfg(test)]
    pub(super) async fn settle(&self) {
        self.memory.run_pending_tasks().await;
    }

    pub(super) fn entries(&self) -> impl Iterator<Item = (Arc<String>, Held<V>)> + '_ {
        self.memory.iter()
    }

    /// Before a value to [`Kept::keep`] is read. Moves whenever an entry is about to be taken out.
    pub(super) fn dropped(&self) -> Dropped {
        Dropped(self.dropped.load(Ordering::Acquire))
    }

    // The fence and the one in `keep` leave no gap between them: either the entry is there already
    // and taken out, or the one who keeps it finds that this moved.
    fn begin_drop(&self) {
        self.dropped.fetch_add(1, Ordering::AcqRel);
        fence(Ordering::SeqCst);
    }

    /// Keeps `value`, unless an entry was taken out since `dropped`: that may have been because of
    /// a change to what the caller read, such as a credential replaced meanwhile.
    pub(super) async fn keep(
        &self,
        key: String,
        value: Arc<V>,
        seen: Seen,
        left: Duration,
        warm: Arc<Warm<V>>,
        dropped: Dropped,
    ) {
        if self.dropped() != dropped {
            return;
        }
        if !self.subscription.still(seen) {
            return self.keep_briefly(key, value).await;
        }
        let _replaced = self.recent.forgets(key.clone());
        let held = Held {
            value,
            until: Instant::now() + left.min(TTL),
            warm,
            brief: false,
        };
        put(&self.memory, key.clone(), held).await;
        fence(Ordering::SeqCst);
        if self.dropped() != dropped {
            self.memory.invalidate(&key).await;
        }
    }

    pub(super) async fn keep_briefly(&self, key: String, value: Arc<V>) {
        put(&self.fallback, key, value).await;
    }

    pub(super) async fn drop_one(&self, key: &str) {
        self.begin_drop();
        let _dropped = self.recent.forgets(key.to_owned());
        self.memory.invalidate(key).await;
        self.fallback.invalidate(key).await;
    }

    pub(super) async fn drop_group(self: &Arc<Self>, group: &str) {
        let (kept, prefix) = (self.clone(), format!("{group}:"));
        // On its own, so that it goes on when the caller is gone before it is through.
        let drops = tokio::spawn(async move {
            kept.begin_drop();
            drop_all_of(&kept.memory, &prefix).await;
            drop_all_of(&kept.fallback, &prefix).await;
            kept.recent.forget_all();
        });
        if drops.await.is_err() {
            self.clear();
        }
    }
}

// One by one. moka can drop entries by a rule too, but it may forget the rule while it clears up,
// and then an entry that was written just before stays.
async fn drop_all_of<T: Clone + Send + Sync + 'static>(cache: &Cache<String, T>, prefix: &str) {
    let of_group = cache.iter().filter(|(key, _)| key.starts_with(prefix));
    for key in of_group.map(|(key, _)| key).collect::<Vec<_>>() {
        cache.invalidate(&*key).await;
    }
}

// An entry dropped with all others, or whose time is up, stays in the cache unseen until it is
// cleared away. Writing over it would show it for a moment before its new value is there, so it
// goes first.
async fn put<T: Clone + Send + Sync + 'static>(cache: &Cache<String, T>, key: String, entry: T) {
    if !cache.contains_key(&key) {
        cache.invalidate(&key).await;
    }
    cache.insert(key, entry).await;
}

/// What every cache does when changes may have been missed. Only [`Kept`] can.
pub(super) trait Drops {
    #[cfg(test)]
    fn taken_out(&self) -> u64;
    fn clear_subscribed(&self);
    fn clear(&self);
}

impl<V: Send + Sync + 'static> Drops for Kept<V> {
    #[cfg(test)]
    fn taken_out(&self) -> u64 {
        self.looked().0
    }

    fn clear_subscribed(&self) {
        self.begin_drop();
        self.memory.invalidate_all();
        self.recent.forget_all();
    }

    fn clear(&self) {
        self.begin_drop();
        self.memory.invalidate_all();
        self.fallback.invalidate_all();
        self.recent.forget_all();
    }
}

// The entries callers asked for within the last second. It holds no value alive: one the cache has
// let go of is gone here as well.
//
// Every request looks here several times, mostly for the same few entries, and a lock is written to
// by whoever takes it. So each thread has a shard: with one for all, many cores would spend their
// time handing that one piece of memory around. Taking an entry out is rare and visits every shard.
struct Recent<V> {
    shards: Box<[Shard<V>]>,
    // Moves with every entry taken out, after it left the cache and before the shards are visited.
    // Whoever read the entry before either noted it, and it is taken out of the shard, or finds
    // this moved.
    moved: AtomicU64,
}

// As far apart in memory as processors read ahead.
#[repr(align(128))]
struct Shard<V>(Mutex<Lately<V>>);

type Found<V> = HashMap<String, (Weak<V>, Instant)>;

struct Lately<V> {
    found: Found<V>,
    // When all of them are forgotten.
    ends: Option<Instant>,
}

static SHARDS: LazyLock<usize> = LazyLock::new(|| {
    std::thread::available_parallelism()
        .map_or(1, NonZeroUsize::get)
        .min(64)
});

static THREADS: AtomicUsize = AtomicUsize::new(0);

thread_local! {
    static THREAD: Cell<usize> = Cell::new(THREADS.fetch_add(1, Ordering::Relaxed));
}

impl<V> Shard<V> {
    fn open(&self) -> MutexGuard<'_, Lately<V>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

// Forgets an entry when it goes out of scope, so also when the caller that changes the cache is
// gone before it is through.
struct Forgets<'a, V>(&'a Recent<V>, String);

impl<V> Drop for Forgets<'_, V> {
    fn drop(&mut self) {
        self.0.forget(|found| {
            found.remove(&self.1);
        });
    }
}

impl<V> Recent<V> {
    fn new(shards: usize) -> Recent<V> {
        let shard = || {
            Shard(Mutex::new(Lately {
                found: HashMap::new(),
                ends: None,
            }))
        };
        Recent {
            shards: std::iter::repeat_with(shard).take(shards.max(1)).collect(),
            moved: AtomicU64::new(0),
        }
    }

    fn own(&self) -> Option<&Shard<V>> {
        let thread = THREAD.try_with(Cell::get).unwrap_or_default();
        self.shards.get(thread.checked_rem(self.shards.len())?)
    }

    fn get(&self, key: &str, now: Instant) -> Option<Arc<V>> {
        let lately = self.own()?.open();
        let (value, until) = lately.found.get(key)?;
        if *until > now { value.upgrade() } else { None }
    }

    fn looked(&self) -> Looked {
        Looked(self.moved.load(Ordering::Acquire))
    }

    fn note(&self, key: &str, held: &Held<V>, looked: Looked, now: Instant) {
        let Some(shard) = self.own() else { return };
        let mut lately = shard.open();
        if self.looked() != looked {
            return;
        }
        let ends = match lately.ends {
            Some(ends) if ends > now => ends,
            _ => {
                lately.found.clear();
                *lately.ends.insert(now + RECENT)
            }
        };
        if lately.found.len() < RECENT_AT_MOST {
            let found = (Arc::downgrade(&held.value), held.until.min(ends));
            lately.found.insert(key.to_owned(), found);
        }
    }

    fn forgets(&self, key: String) -> Forgets<'_, V> {
        Forgets(self, key)
    }

    fn forget_all(&self) {
        self.forget(HashMap::clear);
    }

    fn forget(&self, from: impl Fn(&mut Found<V>)) {
        self.moved.fetch_add(1, Ordering::AcqRel);
        for shard in self.shards.iter() {
            from(&mut shard.open().found);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn held(value: &str, until: Instant) -> Held<String> {
        Held {
            value: Arc::new(value.to_owned()),
            until,
            warm: Warm::new(),
            brief: false,
        }
    }

    fn noted(recent: &Recent<String>, key: &str, now: Instant) -> Held<String> {
        let held = held(key, now + TTL);
        recent.note(key, &held, recent.looked(), now);
        held
    }

    #[test]
    fn an_entry_runs_out_with_its_time_in_the_cache_and_within_a_second() {
        let (recent, now) = (Recent::new(1), Instant::now());
        let soon = now + Duration::from_millis(200);
        let (lasts, ends) = (held("lasts", now + TTL), held("ends", soon));
        recent.note("lasts", &lasts, recent.looked(), now);
        recent.note("ends", &ends, recent.looked(), now);
        let found = |key, after: u64| {
            let at = now + Duration::from_millis(after);
            recent.get(key, at).is_some()
        };
        assert!(found("lasts", 0) && found("ends", 0) && found("ends", 199));
        assert!(!found("ends", 200), "its time in the cache is up");
        assert!(found("lasts", 999));
        assert!(!found("lasts", 1_000), "the cache is asked again");

        let later = now + Duration::from_millis(900);
        let late = noted(&recent, "late", later);
        assert!(
            found("late", 999) && !found("late", 1_000),
            "{}",
            late.value
        );
    }

    #[test]
    fn few_are_held_and_those_of_the_second_before_make_room() {
        let (recent, now) = (Recent::new(1), Instant::now());
        let all: Vec<_> = (0..RECENT_AT_MOST + 5)
            .map(|n| noted(&recent, &format!("k{n}"), now))
            .collect();
        let found = |at| {
            all.iter()
                .filter(|h| recent.get(&h.value, at).is_some())
                .count()
        };
        assert_eq!(found(now), RECENT_AT_MOST);
        let next = now + RECENT;
        let new = noted(&recent, "new", next);
        assert_eq!(found(next), 0);
        assert_eq!(recent.get("new", next), Some(new.value));
    }

    #[test]
    fn a_value_the_cache_let_go_of_is_not_held() {
        let (recent, now) = (Recent::new(1), Instant::now());
        let secret = noted(&recent, "a provider's key", now);
        assert!(recent.get("a provider's key", now).is_some());
        drop(secret);
        assert!(recent.get("a provider's key", now).is_none());
    }

    #[test]
    fn what_one_thread_takes_out_no_thread_finds() {
        let (recent, now) = (Recent::new(4), Instant::now());
        let one = held("one", now + TTL);
        let note_everywhere = || {
            for shard in 0..4 {
                std::thread::scope(|s| {
                    s.spawn(|| {
                        THREAD.set(shard);
                        recent.note("one", &one, recent.looked(), now);
                        assert!(recent.get("one", now).is_some());
                    });
                });
            }
            assert!(recent.shards.iter().all(|s| s.open().found.len() == 1));
        };
        let held_anywhere = || recent.shards.iter().any(|s| !s.open().found.is_empty());
        note_everywhere();
        drop(recent.forgets("one".into()));
        assert!(!held_anywhere());
        note_everywhere();
        recent.forget_all();
        assert!(!held_anywhere());
    }

    // Readers and a writer at once: after a change is through, nobody is answered with the value
    // from before it.
    #[test]
    fn nobody_finds_an_old_value_after_a_change_is_through() {
        const CHANGES: u64 = 20_000;
        let recent = Recent::new(3);
        let until = Instant::now() + TTL;
        let in_cache = Mutex::new(held("0", until));
        let start = std::sync::Barrier::new(5);
        // A value somebody still holds must not be found either.
        let alive = Mutex::new(Vec::new());
        let through = AtomicU64::new(0);
        let current = || {
            in_cache
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .clone()
        };
        std::thread::scope(|s| {
            for _ in 0..4 {
                s.spawn(|| {
                    start.wait();
                    while through.load(Ordering::Acquire) < CHANGES {
                        let least = through.load(Ordering::Acquire);
                        let now = Instant::now();
                        let found = recent.get("k", now).unwrap_or_else(|| {
                            let looked = recent.looked();
                            let held = current();
                            recent.note("k", &held, looked, now);
                            held.value
                        });
                        let found: u64 = found.parse().unwrap_or_default();
                        assert!(found >= least, "{found} after {least} was through");
                    }
                });
            }
            start.wait();
            for change in 1..=CHANGES {
                let forgets = recent.forgets("k".into());
                let before = current().value;
                alive
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .push(before);
                *in_cache.lock().unwrap_or_else(PoisonError::into_inner) =
                    held(&change.to_string(), until);
                drop(forgets);
                through.store(change, Ordering::Release);
            }
        });
    }

    fn kept() -> Arc<Kept<String>> {
        let subscription = Arc::new(Subscription::default());
        subscription.set(true);
        Kept::new(1_000, subscription)
    }

    async fn keep(kept: &Kept<String>, value: u64, dropped: Dropped) -> Arc<String> {
        let (value, seen) = (Arc::new(value.to_string()), kept.subscription.seen());
        let warm = Warm::new();
        kept.keep("g:k".into(), value.clone(), seen, TTL, warm, dropped)
            .await;
        value
    }

    async fn take_out(kept: &Arc<Kept<String>>, how: u64) {
        match how {
            0 => kept.drop_group("g").await,
            1 => kept.clear_subscribed(),
            2 => kept.clear(),
            _ => kept.drop_one("g:k").await,
        }
    }

    async fn found(kept: &Kept<String>) -> Option<Arc<String>> {
        if let Some(value) = kept.recent("g:k") {
            return Some(value);
        }
        let looked = kept.looked();
        let held = kept.get("g:k", kept.subscription.seen()).await?;
        kept.note("g:k", &held, looked);
        Some(held.value)
    }

    #[tokio::test]
    async fn what_was_read_before_an_entry_was_taken_out_is_not_kept() {
        for subscribed in [true, false] {
            let kept = kept();
            for how in 0..4 {
                kept.subscription.set(subscribed);
                let dropped = kept.dropped();
                take_out(&kept, how).await;
                keep(&kept, 1, dropped).await;
                assert_eq!(found(&kept).await, None, "{how}, {subscribed}");
                let new = keep(&kept, 2, kept.dropped()).await;
                assert_eq!(found(&kept).await, Some(new), "{how}, {subscribed}");
                take_out(&kept, 2).await;
            }
        }
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn an_entry_taken_out_while_it_is_kept_is_gone() {
        let kept = kept();
        for round in 0..20_000 {
            let dropped = kept.dropped();
            let (keeps, takes) = (kept.clone(), kept.clone());
            let keeps = tokio::spawn(async move { keep(&keeps, round, dropped).await });
            let takes = tokio::spawn(async move { take_out(&takes, round % 32).await });
            assert!(keeps.await.is_ok() && takes.await.is_ok());
            assert_eq!(found(&kept).await, None, "round {round}");
        }
    }

    // As above, with the cache itself: an entry leaves it before the shards are visited, or a
    // reader could still get it there and note it again.
    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn nobody_finds_an_entry_after_it_was_taken_out_of_the_cache() {
        const CHANGES: u64 = 20_000;
        let (kept, through) = (kept(), Arc::new(AtomicU64::new(0)));
        let readers: Vec<_> = (0..4)
            .map(|_| {
                let (kept, through) = (kept.clone(), through.clone());
                tokio::spawn(async move {
                    while through.load(Ordering::Acquire) < CHANGES {
                        let least = through.load(Ordering::Acquire);
                        if let Some(value) = found(&kept).await {
                            let value: u64 = value.parse().unwrap_or_default();
                            assert!(value >= least, "{value} after {least} was through");
                        }
                        // Dropping a group needs a thread as well.
                        tokio::task::yield_now().await;
                    }
                })
            })
            .collect();
        // A value somebody still holds must not be found either.
        let mut alive = Vec::new();
        for change in 1..=CHANGES {
            alive.push(keep(&kept, change - 1, kept.dropped()).await);
            take_out(&kept, change % 32).await;
            through.store(change, Ordering::Release);
        }
        for reader in readers {
            assert!(reader.await.is_ok());
        }
    }
}
