//! Where a cache keeps its entries, and the only place they are taken out again.

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use moka::future::Cache;

use super::{Seen, Subscription, TTL, UNSUBSCRIBED_TTL, Warm};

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
    subscription: Arc<Subscription>,
}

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
            subscription,
        })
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
        self.memory.invalidate(key).await;
        self.fallback.invalidate(key).await;
    }

    pub(super) fn drop_group(&self, group: &str) {
        self.dropped.fetch_add(1, Ordering::AcqRel);
        for cache in [&self.memory as &dyn Groups, &self.fallback] {
            cache.drop_group(format!("{group}:"));
        }
    }
}

/// What every cache does when changes may have been missed. Only [`Kept`] can.
pub(super) trait Drops {
    fn clear_subscribed(&self);
    fn clear(&self);
}

impl<V: Send + Sync + 'static> Drops for Kept<V> {
    fn clear_subscribed(&self) {
        self.dropped.fetch_add(1, Ordering::AcqRel);
        self.memory.invalidate_all();
    }

    fn clear(&self) {
        self.dropped.fetch_add(1, Ordering::AcqRel);
        self.memory.invalidate_all();
        self.fallback.invalidate_all();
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
