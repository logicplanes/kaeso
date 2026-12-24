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

#[cfg(test)]
mod tests {
    use std::collections::HashSet;
    use std::time::Duration;

    use super::*;

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn many_at_once_share_a_few_threads_and_all_finish() {
        let limit = at_once();
        let running: Vec<_> = (0..limit * 8)
            .map(|i| {
                tokio::spawn(compute(move || {
                    std::thread::sleep(Duration::from_millis(5));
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
        // A thread may still be on its way back when the next work starts, so a few more are fine.
        assert!(
            threads.len() <= limit * 2,
            "{} threads for {limit} turns",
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
}
