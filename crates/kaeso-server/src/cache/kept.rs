//! Where a cache keeps its entries. They are taken out here only, so nothing that remembers an
//! entry can outlive it, and a cache that wants to drop one has no other way.

use std::cell::Cell;
use std::collections::HashMap;
use std::num::NonZeroUsize;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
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
    // Moves before an entry is taken out, so that a load which began earlier isn't kept.
    dropped: AtomicU64,
    recent: Recent<V>,
    subscription: Arc<Subscription>,
}

/// How often entries had been taken out when a caller began to look for one.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct Looked(u64);

impl<V: Send + Sync + 'static> Kept<V> {
    pub(super) fn new(capacity: u64, subscription: Arc<Subscription>) -> Arc<Kept<V>> {
        Arc::new(Kept {
            memory: Cache::builder()
                .max_capacity(capacity)
                .time_to_live(TTL)
                .support_invalidation_closures()
                .build(),
            fallback: Cache::builder()
                .max_capacity(capacity)
                .time_to_live(UNSUBSCRIBED_TTL)
                .support_invalidation_closures()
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

    /// Moves whenever an entry is about to be taken out.
    pub(super) fn dropped(&self) -> u64 {
        self.dropped.load(Ordering::Acquire)
    }

    pub(super) async fn keep(
        &self,
        key: String,
        value: Arc<V>,
        seen: Seen,
        left: Duration,
        warm: Arc<Warm<V>>,
    ) {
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
        self.memory.insert(key, held).await;
    }

    pub(super) async fn keep_briefly(&self, key: String, value: Arc<V>) {
        self.fallback.insert(key, value).await;
    }

    pub(super) async fn drop_one(&self, key: &str) {
        self.dropped.fetch_add(1, Ordering::AcqRel);
        let _dropped = self.recent.forgets(key.to_owned());
        self.memory.invalidate(key).await;
        self.fallback.invalidate(key).await;
    }

    pub(super) fn drop_group(&self, group: &str) {
        self.dropped.fetch_add(1, Ordering::AcqRel);
        for cache in [&self.memory as &dyn Groups, &self.fallback] {
            cache.drop_group(format!("{group}:"));
        }
        self.recent.forget_all();
    }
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
        self.dropped.fetch_add(1, Ordering::AcqRel);
        self.memory.invalidate_all();
        self.recent.forget_all();
    }

    fn clear(&self) {
        self.dropped.fetch_add(1, Ordering::AcqRel);
        self.memory.invalidate_all();
        self.fallback.invalidate_all();
        self.recent.forget_all();
    }
}

trait Groups {
    fn drop_group(&self, prefix: String);
}

impl<T: Clone + Send + Sync + 'static> Groups for Cache<String, T> {
    fn drop_group(&self, prefix: String) {
        if self
            .invalidate_entries_if(move |k, _| k.starts_with(&prefix))
            .is_err()
        {
            self.invalidate_all();
        }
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
}
