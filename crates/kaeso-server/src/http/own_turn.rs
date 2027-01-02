use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::sync::atomic::{AtomicU8, Ordering};
use std::task::{Context, Poll, Wake, Waker};

use futures::task::AtomicWaker;

const POLLING: u8 = 1;
const WOKEN: u8 = 2;

// Polls a future that wakes itself once more in the same turn, instead of through the runtime,
// which would queue the task again and wake another thread for it. hyper does so for every request
// with a body: reading the body wakes the connection that had already delivered all of it.
#[derive(Debug)]
pub struct OwnTurn {
    wakes: Arc<Wakes>,
    waker: Waker,
}

#[derive(Debug, Default)]
struct Wakes {
    // Only ever changed by read-modify-write operations: a wake-up that finds the future being
    // polled must be seen by that turn's end, with everything written before it.
    state: AtomicU8,
    task: AtomicWaker,
}

impl Wake for Wakes {
    fn wake(self: Arc<Self>) {
        self.wake_by_ref();
    }

    fn wake_by_ref(self: &Arc<Self>) {
        if self.state.fetch_or(WOKEN, Ordering::AcqRel) & POLLING == 0 {
            self.task.wake();
        }
    }
}

impl Default for OwnTurn {
    fn default() -> OwnTurn {
        let wakes = Arc::new(Wakes::default());
        OwnTurn {
            waker: Waker::from(wakes.clone()),
            wakes,
        }
    }
}

impl OwnTurn {
    pub fn of<F: Future>(&self, mut future: Pin<&mut F>) -> impl Future<Output = F::Output> {
        std::future::poll_fn(move |cx| self.poll(future.as_mut(), cx))
    }

    fn poll<F: Future>(&self, mut future: Pin<&mut F>, cx: &mut Context<'_>) -> Poll<F::Output> {
        self.wakes.task.register(cx.waker());
        let mut own = Context::from_waker(&self.waker);
        // Once more and no oftener, so a future that always wakes itself leaves the others their turn.
        for _ in 0..2 {
            self.wakes.state.swap(POLLING, Ordering::AcqRel);
            let polled = future.as_mut().poll(&mut own);
            let woken = self.wakes.state.swap(0, Ordering::AcqRel) & WOKEN != 0;
            if polled.is_ready() || !woken {
                return polled;
            }
        }
        cx.waker().wake_by_ref();
        Poll::Pending
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use std::convert::Infallible;
    use std::sync::atomic::AtomicUsize;
    use std::time::Duration;

    use http_body_util::{BodyExt as _, Empty};
    use hyper::body::{Bytes, Incoming};
    use hyper::service::service_fn;
    use hyper_util::rt::TokioIo;
    use tokio::io::AsyncWriteExt as _;

    use super::*;

    #[derive(Default)]
    struct Runtime(AtomicUsize);

    impl Wake for Runtime {
        fn wake(self: Arc<Self>) {
            self.0.fetch_add(1, Ordering::SeqCst);
        }
    }

    impl Runtime {
        fn asked(&self) -> usize {
            self.0.load(Ordering::SeqCst)
        }
    }

    // Wakes itself during its first `wakes` polls and never ends.
    fn restless(wakes: usize, polls: &AtomicUsize) -> impl Future<Output = ()> {
        std::future::poll_fn(move |cx| {
            if polls.fetch_add(1, Ordering::SeqCst) < wakes {
                cx.waker().wake_by_ref();
            }
            Poll::Pending
        })
    }

    #[test]
    fn a_future_that_wakes_itself_is_polled_again_without_the_runtime() {
        let (runtime, polls) = (Arc::new(Runtime::default()), AtomicUsize::new(0));
        let waker = Waker::from(runtime.clone());
        let mut cx = Context::from_waker(&waker);
        let turn = OwnTurn::default();
        let mut future = std::pin::pin!(restless(1, &polls));
        assert!(turn.poll(future.as_mut(), &mut cx).is_pending());
        assert_eq!((polls.load(Ordering::SeqCst), runtime.asked()), (2, 0));
    }

    #[test]
    fn a_future_that_keeps_waking_itself_lets_the_others_have_their_turn() {
        let (runtime, polls) = (Arc::new(Runtime::default()), AtomicUsize::new(0));
        let waker = Waker::from(runtime.clone());
        let mut cx = Context::from_waker(&waker);
        let turn = OwnTurn::default();
        let mut future = std::pin::pin!(restless(usize::MAX, &polls));
        for turns in 1..=3 {
            assert!(turn.poll(future.as_mut(), &mut cx).is_pending());
            assert_eq!(polls.load(Ordering::SeqCst), turns * 2);
            assert_eq!(runtime.asked(), turns);
        }
    }

    #[test]
    fn a_wake_up_between_two_turns_goes_to_the_runtime_each_time() {
        let runtime = Arc::new(Runtime::default());
        let waker = Waker::from(runtime.clone());
        let mut cx = Context::from_waker(&waker);
        let turn = OwnTurn::default();
        let mut kept = None;
        let mut future = std::pin::pin!(std::future::poll_fn(|cx: &mut Context<'_>| {
            kept = Some(cx.waker().clone());
            Poll::<()>::Pending
        }));
        for turns in 1..=3 {
            assert!(turn.poll(future.as_mut(), &mut cx).is_pending());
            assert_eq!(runtime.asked(), turns - 1);
            turn.waker.wake_by_ref();
            turn.waker.wake_by_ref();
            assert_eq!(
                runtime.asked(),
                turns,
                "the turn it asked for is still to come"
            );
        }
    }

    // A lost wake-up leaves one of the two waiting for ever.
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn no_wake_up_from_another_thread_is_lost() {
        const ROUNDS: u32 = 100_000;
        let (ask, mut asked) = tokio::sync::mpsc::channel::<u32>(1);
        let (answer, mut answered) = tokio::sync::mpsc::channel::<u32>(1);
        let held = tokio::spawn(async move {
            let turn = OwnTurn::default();
            let work = std::pin::pin!(async move {
                while let Some(n) = asked.recv().await {
                    answer.send(n).await.unwrap();
                }
            });
            turn.of(work).await;
        });
        let rounds = async {
            for n in 0..ROUNDS {
                ask.send(n).await.unwrap();
                assert_eq!(answered.recv().await, Some(n));
            }
        };
        tokio::time::timeout(Duration::from_secs(60), rounds)
            .await
            .unwrap();
        drop(ask);
        held.await.unwrap();
    }

    #[tokio::test]
    async fn a_connection_asks_the_runtime_for_nothing_after_reading_a_requests_body() {
        let (mut app, gateway) = tokio::io::duplex(4096);
        app.write_all(b"POST / HTTP/1.1\r\nhost: kaeso.example.com\r\ncontent-length: 2\r\n\r\nhi")
            .await
            .unwrap();
        let service = service_fn(|request: hyper::Request<Incoming>| async move {
            assert_eq!(
                request.into_body().collect().await.unwrap().to_bytes(),
                "hi"
            );
            std::future::pending::<()>().await;
            Ok::<_, Infallible>(hyper::Response::new(Empty::<Bytes>::new()))
        });
        let mut connection = std::pin::pin!(
            hyper::server::conn::http1::Builder::new()
                .serve_connection(TokioIo::new(gateway), service)
        );
        let runtime = Arc::new(Runtime::default());
        let waker = Waker::from(runtime.clone());
        let polled = OwnTurn::default().poll(connection.as_mut(), &mut Context::from_waker(&waker));
        assert!(polled.is_pending(), "the handler still waits");
        assert_eq!(runtime.asked(), 0);
    }
}
