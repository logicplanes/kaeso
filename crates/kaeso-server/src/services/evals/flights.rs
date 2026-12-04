use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use kaeso_store::pg::evals as store;
use tokio::sync::Notify;
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

use crate::state::AppState;

// A third of `LEASE`, so a slow database round doesn't let a lease run out under a live call.
const RENEW_EVERY: Duration = Duration::from_secs(20);
// How soon this gateway's calls stop after a cancel that another gateway took.
const WATCH_EVERY: Duration = Duration::from_secs(1);

// A result of a run: its item and candidate.
type Key = (Uuid, Uuid);

/// The eval calls this gateway sends now, by run, so a cancel stops them wherever it was asked.
#[derive(Debug, Default)]
pub struct Flights {
    runs: Mutex<HashMap<Uuid, Flight>>,
    made: AtomicU64,
    workers: AtomicUsize,
    landed: Notify,
    closed: AtomicBool,
}

/// A worker of this gateway, counted from before its task starts until it ends.
pub(super) struct Working(AppState);

impl Working {
    pub(super) fn new(state: &AppState) -> Working {
        state.evals.workers.fetch_add(1, Ordering::SeqCst);
        Working(state.clone())
    }
}

impl Drop for Working {
    fn drop(&mut self) {
        self.0.evals.workers.fetch_sub(1, Ordering::SeqCst);
        self.0.evals.landed.notify_waiters();
    }
}

#[derive(Debug)]
struct Flight {
    id: u64,
    stop: CancellationToken,
    calls: HashSet<Key>,
}

impl Flights {
    fn lock(&self) -> MutexGuard<'_, HashMap<Uuid, Flight>> {
        self.runs.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The gateway is shutting down: calls in flight may end, but no more start here.
    pub fn close(&self) {
        self.closed.store(true, Ordering::SeqCst);
    }

    pub fn closed(&self) -> bool {
        self.closed.load(Ordering::SeqCst)
    }

    /// Stops this gateway's calls of the run at once.
    pub fn stop(&self, run: Uuid) {
        if let Some(f) = self.lock().get(&run) {
            f.stop.cancel();
        }
    }

    /// The eval calls this gateway has in flight.
    pub fn calls(&self) -> usize {
        self.lock().values().map(|f| f.calls.len()).sum()
    }

    /// Waits until this gateway has no eval call in flight and no worker that may start one.
    pub async fn idle(&self) {
        loop {
            let landed = self.landed.notified();
            tokio::pin!(landed);
            landed.as_mut().enable();
            if self.workers.load(Ordering::SeqCst) == 0 && self.calls() == 0 {
                return;
            }
            landed.await;
        }
    }

    // The run's stop token, and the flight's id when this call started it.
    fn board(&self, run: Uuid, key: Key) -> (CancellationToken, Option<u64>) {
        let mut runs = self.lock();
        let mut started = None;
        let flight = runs.entry(run).or_insert_with(|| {
            let id = self.made.fetch_add(1, Ordering::Relaxed);
            started = Some(id);
            Flight {
                id,
                stop: CancellationToken::new(),
                calls: HashSet::new(),
            }
        });
        flight.calls.insert(key);
        (flight.stop.clone(), started)
    }

    fn land(&self, run: Uuid, key: Key) {
        let mut runs = self.lock();
        if let Some(f) = runs.get_mut(&run) {
            f.calls.remove(&key);
            if f.calls.is_empty() {
                runs.remove(&run);
            }
        }
        drop(runs);
        self.landed.notify_waiters();
    }

    // The calls of the run's flight `id`; `None` once that flight has landed.
    fn keys(&self, run: Uuid, id: u64) -> Option<Vec<Key>> {
        self.lock()
            .get(&run)
            .filter(|f| f.id == id)
            .map(|f| f.calls.iter().copied().collect())
    }
}

/// A call in flight; it lands when this is dropped.
pub(super) struct Boarded<'a> {
    flights: &'a Flights,
    run: Uuid,
    key: Key,
    pub(super) stop: CancellationToken,
}

impl Drop for Boarded<'_> {
    fn drop(&mut self) {
        self.flights.land(self.run, self.key);
    }
}

pub(super) fn board(state: &AppState, run: Uuid, key: Key) -> Boarded<'_> {
    let (stop, started) = state.evals.board(run, key);
    if let Some(id) = started {
        tokio::spawn(watch(state.clone(), run, id));
    }
    Boarded {
        flights: &state.evals,
        run,
        key,
        stop,
    }
}

// While the run has calls on this gateway: stops them once the run is cancelled on any gateway,
// and renews their leases so no other gateway takes them over.
async fn watch(state: AppState, run: Uuid, flight: u64) {
    let mut renewed = Instant::now();
    loop {
        tokio::time::sleep(WATCH_EVERY).await;
        let Some(keys) = state.evals.keys(run, flight) else {
            return;
        };
        match store::stopping(&state.pg, run).await {
            Ok(true) => state.evals.stop(run),
            Ok(false) => {}
            Err(e) => tracing::warn!(error = %e, "couldn't check whether an eval was cancelled"),
        }
        if renewed.elapsed() >= RENEW_EVERY {
            let until = state.clock.now() + super::LEASE;
            match store::renew(&state.pg, run, &keys, until).await {
                Ok(()) => renewed = Instant::now(),
                Err(e) => tracing::warn!(error = %e, "couldn't renew the leases of eval calls"),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_flight_lands_with_its_last_call_and_a_stop_reaches_every_call_of_its_run() {
        let flights = Flights::default();
        let (run, other) = (Uuid::now_v7(), Uuid::now_v7());
        let a = (Uuid::now_v7(), Uuid::now_v7());
        let b = (Uuid::now_v7(), Uuid::now_v7());
        let (first, started) = flights.board(run, a);
        let id = started.unwrap_or(u64::MAX);
        let (second, again) = flights.board(run, b);
        let (elsewhere, _) = flights.board(other, a);
        assert_eq!((again, flights.calls()), (None, 3));
        flights.stop(run);
        assert!(first.is_cancelled() && second.is_cancelled());
        assert!(!elsewhere.is_cancelled());
        flights.land(run, a);
        assert_eq!(flights.keys(run, id).map(|k| k.len()), Some(1));
        flights.land(run, b);
        assert_eq!(flights.keys(run, id), None);
        let (fresh, started) = flights.board(run, a);
        assert!(started.is_some() && !fresh.is_cancelled());
        assert_eq!(
            flights.keys(run, id),
            None,
            "a new flight isn't the old one"
        );
    }

    #[tokio::test]
    async fn idle_waits_for_the_last_call() {
        let flights = Flights::default();
        flights.idle().await;
        let run = Uuid::now_v7();
        let key = (Uuid::now_v7(), Uuid::now_v7());
        flights.board(run, key);
        let mut idle = std::pin::pin!(flights.idle());
        assert!(futures::poll!(idle.as_mut()).is_pending());
        flights.land(run, key);
        idle.await;
    }
}
