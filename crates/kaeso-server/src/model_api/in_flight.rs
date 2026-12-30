use std::collections::HashMap;
use std::future::Future;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use tokio::sync::Notify;
use tokio_util::sync::CancellationToken;
use tokio_util::task::TaskTracker;
use tokio_util::task::task_tracker::TaskTrackerToken;

// Every poll of a cancellation token locks it, so requests wait on children of a few shards
// rather than all on one token.
const CUT_SHARDS: usize = 16;

#[derive(Debug)]
pub struct InFlight {
    tracker: TaskTracker,
    cut: CancellationToken,
    shards: Box<[CancellationToken]>,
    finishing: Arc<Finishing>,
    serving: Arc<Serving>,
}

impl Default for InFlight {
    fn default() -> Self {
        let cut = CancellationToken::new();
        InFlight {
            tracker: TaskTracker::new(),
            shards: (0..CUT_SHARDS).map(|_| cut.child_token()).collect(),
            cut,
            finishing: Arc::default(),
            serving: Arc::default(),
        }
    }
}

#[derive(Debug, Default)]
struct Finishing {
    open: AtomicUsize,
    watchers: AtomicUsize,
    settled: Notify,
}

// The requests this gateway is sending to each model now, for `least_busy` routes. Every
// request counts, so the counts are split by key to keep requests off each other's lock.
#[derive(Debug, Default)]
struct Serving([Mutex<HashMap<u64, u64>>; 16]);

impl Serving {
    fn lock(&self, key: u64) -> std::sync::MutexGuard<'_, HashMap<u64, u64>> {
        let [first, ..] = &self.0;
        let at = usize::try_from(key % 16).unwrap_or(0);
        self.0
            .get(at)
            .unwrap_or(first)
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }
}

/// A request a model is serving; it counts until this is dropped.
#[derive(Debug)]
pub struct Busy {
    serving: Arc<Serving>,
    key: u64,
}

impl Drop for Busy {
    fn drop(&mut self) {
        let mut map = self.serving.lock(self.key);
        if let Some(n) = map.get_mut(&self.key) {
            *n = n.saturating_sub(1);
            if *n == 0 {
                map.remove(&self.key);
            }
        }
    }
}

struct Open(Arc<Finishing>);

impl Drop for Open {
    fn drop(&mut self) {
        if self.0.open.fetch_sub(1, Ordering::SeqCst) == 1
            && self.0.watchers.load(Ordering::SeqCst) > 0
        {
            self.0.settled.notify_waiters();
        }
    }
}

struct Watching<'a>(&'a AtomicUsize);

impl Drop for Watching<'_> {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

impl InFlight {
    pub fn serve(&self, key: u64) -> Busy {
        *self.serving.lock(key).entry(key).or_default() += 1;
        Busy {
            serving: self.serving.clone(),
            key,
        }
    }

    pub fn busy(&self, key: u64) -> u64 {
        self.serving.lock(key).get(&key).copied().unwrap_or(0)
    }

    pub fn token(&self) -> TaskTrackerToken {
        self.tracker.token()
    }

    pub fn spawn<F>(&self, work: F)
    where
        F: Future<Output = ()> + Send + 'static,
    {
        self.tracker.spawn(work);
    }

    pub fn finish<F>(&self, work: F)
    where
        F: Future<Output = ()> + Send + 'static,
    {
        self.finishing.open.fetch_add(1, Ordering::SeqCst);
        let open = Open(self.finishing.clone());
        self.tracker.spawn(async move {
            work.await;
            drop(open);
        });
    }

    /// Runs `work` to its end also when whoever waits for it leaves, and gives what it came to;
    /// `None` when the gateway stopped first.
    pub async fn through<T, F>(&self, work: F) -> Option<T>
    where
        T: Send + 'static,
        F: Future<Output = T> + Send + 'static,
    {
        let (done, outcome) = tokio::sync::oneshot::channel();
        let work = crate::http::request_id::within(work);
        self.finish(async move {
            let _ = done.send(work.await);
        });
        outcome.await.ok()
    }

    pub async fn settled(&self) {
        let f = &*self.finishing;
        f.watchers.fetch_add(1, Ordering::SeqCst);
        let _watching = Watching(&f.watchers);
        loop {
            let notified = f.settled.notified();
            tokio::pin!(notified);
            notified.as_mut().enable();
            if f.open.load(Ordering::SeqCst) == 0 {
                return;
            }
            notified.await;
        }
    }

    pub fn cutter(&self) -> CancellationToken {
        self.cut.clone()
    }

    pub fn cut(&self) -> CancellationToken {
        self.shards
            .get(crate::shard::of_this_thread(CUT_SHARDS))
            .unwrap_or(&self.cut)
            .child_token()
    }

    /// Waits for everything in flight to end by itself; `false` when `overdue` came first.
    pub async fn end_by_themselves(&self, overdue: &CancellationToken) -> bool {
        self.tracker.close();
        tokio::select! {
            biased;
            () = self.tracker.wait() => true,
            () = overdue.cancelled() => false,
        }
    }

    pub async fn end(&self, wait: Duration) -> usize {
        self.cut.cancel();
        self.tracker.close();
        let _ = tokio::time::timeout(wait, self.tracker.wait()).await;
        self.tracker.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn every_request_token_is_cut_at_shutdown() {
        let in_flight = InFlight::default();
        let tokens: Vec<_> = (0..CUT_SHARDS * 2).map(|_| in_flight.cut()).collect();
        assert!(tokens.iter().all(|t| !t.is_cancelled()));
        in_flight.end(Duration::ZERO).await;
        assert!(tokens.iter().all(CancellationToken::is_cancelled));
        assert!(in_flight.cut().is_cancelled());
    }

    #[test]
    fn a_model_is_busy_with_each_request_until_it_ends() {
        let in_flight = InFlight::default();
        let (a, b) = (1, 17);
        assert_eq!(in_flight.busy(a), 0);
        let first = in_flight.serve(a);
        let second = in_flight.serve(a);
        let other = in_flight.serve(b);
        assert_eq!((in_flight.busy(a), in_flight.busy(b)), (2, 1));
        drop(first);
        assert_eq!(in_flight.busy(a), 1);
        drop((second, other));
        assert_eq!((in_flight.busy(a), in_flight.busy(b)), (0, 0));
    }

    #[tokio::test]
    async fn work_goes_on_to_its_end_when_whoever_waited_for_it_leaves() {
        let in_flight = InFlight::default();
        assert_eq!(in_flight.through(async { 7 }).await, Some(7));

        let (go, wait) = tokio::sync::oneshot::channel::<()>();
        let done = Arc::new(AtomicUsize::new(0));
        let noted = done.clone();
        let mut asked = Box::pin(in_flight.through(async move {
            let _ = wait.await;
            noted.store(1, Ordering::SeqCst);
        }));
        assert!(futures::poll!(asked.as_mut()).is_pending());
        drop(asked);
        go.send(()).unwrap();
        in_flight.settled().await;
        assert_eq!(done.load(Ordering::SeqCst), 1);
    }

    #[tokio::test]
    async fn settled_waits_for_every_finishing_task() {
        let in_flight = InFlight::default();
        in_flight.settled().await;
        let (release, released) = tokio::sync::oneshot::channel::<()>();
        in_flight.finish(async move {
            let _ = released.await;
        });
        let mut settled = std::pin::pin!(in_flight.settled());
        assert!(futures::poll!(settled.as_mut()).is_pending());
        release.send(()).unwrap();
        settled.await;
        in_flight.settled().await;
    }
}
