use std::sync::{Arc, LazyLock};

use tokio::sync::Semaphore;
use tokio::task::JoinError;

// More threads than processors only take turns on them, and each keeps memory it worked in: 64
// large requests at once made about a hundred threads, which held several times what the requests
// did. Twice the processors leaves room beside a few very large bodies.
fn at_once() -> usize {
    let processors = std::thread::available_parallelism().map_or(1, std::num::NonZero::get);
    (processors * 2).max(4)
}

static TURNS: LazyLock<Arc<Semaphore>> = LazyLock::new(|| Arc::new(Semaphore::new(at_once())));

/// Computes on a blocking thread, a few at a time and in the order asked for. Work whose caller
/// stops waiting before its turn is never started.
pub(crate) async fn compute<T, F>(work: F) -> Result<T, JoinError>
where
    T: Send + 'static,
    F: FnOnce() -> T + Send + 'static,
{
    // The semaphore is never closed, and without a turn the work would only run beside the others.
    let turn = Arc::new(TURNS.clone().acquire_owned().await.ok());
    // Work whose caller went away keeps the turn until it ends. Otherwise the turn ends once the
    // caller has the result: by then the thread is free for the next one, which would start another.
    let working = turn.clone();
    let done = tokio::task::spawn_blocking(move || {
        let _turn = working;
        work()
    })
    .await;
    drop(turn);
    done
}

/// Frees a value of a request of `bytes` bytes. A long conversation is thousands of texts, which
/// the caller doesn't wait for; a short one is freed sooner than it is handed over. Only a turn
/// that is free at once is taken, so freeing never queues, and never before a computation.
pub(crate) fn let_go<T: Send + 'static>(bytes: usize, value: T) {
    if bytes < crate::model_api::pipeline::OFF_THREAD_BYTES {
        return;
    }
    if let Ok(turn) = TURNS.clone().try_acquire_owned() {
        tokio::task::spawn_blocking(move || {
            drop(value);
            drop(turn);
        });
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::Duration;

    use super::*;

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn many_at_once_share_a_few_threads_and_all_finish() {
        let limit = at_once();
        let all = limit * 8;
        let (now, most) = (Arc::new(AtomicUsize::new(0)), Arc::new(AtomicUsize::new(0)));
        let running: Vec<_> = (0..all)
            .map(|i| {
                let (now, most) = (now.clone(), most.clone());
                tokio::spawn(compute(move || {
                    most.fetch_max(now.fetch_add(1, Ordering::SeqCst) + 1, Ordering::SeqCst);
                    std::thread::sleep(Duration::from_millis(5));
                    now.fetch_sub(1, Ordering::SeqCst);
                    (i, std::thread::current().id())
                }))
            })
            .collect();
        let mut threads = HashSet::new();
        for (i, task) in running.into_iter().enumerate() {
            let (of, thread) = task.await.unwrap().unwrap();
            assert_eq!(of, i);
            threads.insert(thread);
        }
        let most = most.load(Ordering::SeqCst);
        assert!(most <= limit, "{most} at once for {limit} turns");
        // A thread may still be on its way back when the next work starts, which takes longer on a
        // busy machine, so how many there are isn't exact; one for each work would be too many.
        assert!(
            threads.len() <= all / 2,
            "{} threads for {all} works",
            threads.len()
        );
    }

    #[tokio::test]
    async fn work_that_panics_gives_its_turn_back() {
        for _ in 0..at_once() * 2 {
            assert!(
                compute(|| std::panic::resume_unwind(Box::new("broken")))
                    .await
                    .is_err_and(|e: JoinError| e.is_panic())
            );
        }
        assert_eq!(compute(|| 3).await.unwrap(), 3);
    }

    struct Freed(tokio::sync::mpsc::UnboundedSender<std::thread::ThreadId>);

    impl Drop for Freed {
        fn drop(&mut self) {
            let _ = self.0.send(std::thread::current().id());
        }
    }

    #[tokio::test]
    async fn a_long_request_is_let_go_elsewhere_and_a_short_one_or_a_busy_pool_here() {
        let here = std::thread::current().id();
        let long = crate::model_api::pipeline::OFF_THREAD_BYTES;
        let (sender, mut freed) = tokio::sync::mpsc::unbounded_channel();
        let_go(long - 1, Freed(sender.clone()));
        assert_eq!(freed.try_recv(), Ok(here));
        // Another test may hold every turn for a moment, and then it is freed here.
        let mut elsewhere = false;
        for _ in 0..1_000 {
            let_go(long, Freed(sender.clone()));
            elsewhere = freed.recv().await != Some(here);
            if elsewhere {
                break;
            }
            tokio::task::yield_now().await;
        }
        assert!(elsewhere);
        let all = u32::try_from(at_once()).unwrap();
        let turns = TURNS.clone().acquire_many_owned(all).await.unwrap();
        let_go(long, Freed(sender));
        assert_eq!(freed.try_recv(), Ok(here));
        drop(turns);
    }
}
