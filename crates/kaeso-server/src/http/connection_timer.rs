use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, Mutex, PoisonError};
use std::task::{Context, Poll};
use std::time::{Duration, Instant};

use tokio::sync::Semaphore;

const IDLE_RECHECK: Duration = Duration::from_secs(5);

type Alarm = Pin<Box<tokio::time::Sleep>>;

/// How long a connection may wait for its next request once the header-read timeout has passed:
/// `timeout` in all while at least half of the listener's connections are free, no longer otherwise.
#[derive(Debug)]
pub struct IdleConnections {
    pub timeout: Duration,
    pub slots: Arc<Semaphore>,
    pub max: usize,
}

impl IdleConnections {
    fn extended(
        &self,
        since: tokio::time::Instant,
        now: tokio::time::Instant,
    ) -> Option<tokio::time::Instant> {
        let end = since + self.timeout;
        let roomy = self.slots.available_permits() >= self.max.div_ceil(2);
        (now < end && roomy).then(|| end.min(now + IDLE_RECHECK))
    }
}

// hyper arms a new header-read timer for every request on a kept-alive connection and drops it
// once the head is read. tokio's timer wheel sits behind one lock, so each connection keeps one
// timer instead and moves it on only when it rings before the deadline it now guards.
#[derive(Clone, Debug)]
pub struct ConnectionTimer {
    spare: Arc<Mutex<Option<Alarm>>>,
    idle: Arc<IdleConnections>,
}

impl ConnectionTimer {
    pub fn new(idle: Arc<IdleConnections>) -> ConnectionTimer {
        ConnectionTimer {
            spare: Arc::default(),
            idle,
        }
    }

    fn take_spare(&self) -> Option<Alarm> {
        self.spare
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take()
    }
}

impl hyper::rt::Timer for ConnectionTimer {
    fn now(&self) -> Instant {
        tokio::time::Instant::now().into_std()
    }

    fn sleep(&self, duration: Duration) -> Pin<Box<dyn hyper::rt::Sleep>> {
        self.sleep_until(self.now() + duration)
    }

    fn sleep_until(&self, deadline: Instant) -> Pin<Box<dyn hyper::rt::Sleep>> {
        Box::pin(Reused {
            alarm: self.take_spare(),
            since: tokio::time::Instant::now(),
            deadline: deadline.into(),
            home: self.spare.clone(),
            idle: self.idle.clone(),
        })
    }

    fn reset(&self, sleep: &mut Pin<Box<dyn hyper::rt::Sleep>>, new_deadline: Instant) {
        if let Some(mut reused) = sleep.as_mut().downcast_mut_pin::<Reused>() {
            reused.since = tokio::time::Instant::now();
            reused.deadline = new_deadline.into();
        } else {
            *sleep = self.sleep_until(new_deadline);
        }
    }
}

struct Reused {
    alarm: Option<Alarm>,
    since: tokio::time::Instant,
    deadline: tokio::time::Instant,
    home: Arc<Mutex<Option<Alarm>>>,
    idle: Arc<IdleConnections>,
}

impl Future for Reused {
    type Output = ();

    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<()> {
        let this = &mut *self;
        let deadline = this.deadline;
        let alarm = this
            .alarm
            .get_or_insert_with(|| Box::pin(tokio::time::sleep_until(deadline)));
        if alarm.deadline() > deadline {
            alarm.as_mut().reset(deadline);
        }
        while alarm.as_mut().poll(cx).is_ready() {
            let now = tokio::time::Instant::now();
            if now >= this.deadline {
                let Some(extended) = this.idle.extended(this.since, now) else {
                    return Poll::Ready(());
                };
                this.deadline = extended;
            }
            alarm.as_mut().reset(this.deadline);
        }
        Poll::Pending
    }
}

impl hyper::rt::Sleep for Reused {}

impl Drop for Reused {
    fn drop(&mut self) {
        if let Some(alarm) = self.alarm.take() {
            *self.home.lock().unwrap_or_else(PoisonError::into_inner) = Some(alarm);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use hyper::rt::Timer;

    fn closing_at_the_header_timeout() -> ConnectionTimer {
        with_room_for(Duration::ZERO, 1, 1)
    }

    fn with_room_for(timeout: Duration, free: usize, max: usize) -> ConnectionTimer {
        ConnectionTimer::new(Arc::new(IdleConnections {
            timeout,
            slots: Arc::new(Semaphore::new(free)),
            max,
        }))
    }

    fn has_spare(timer: &ConnectionTimer) -> bool {
        timer
            .spare
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .is_some()
    }

    #[tokio::test(start_paused = true)]
    async fn a_connection_reuses_its_timer_and_it_rings_at_the_new_deadline() {
        let timer = closing_at_the_header_timeout();
        let mut first = timer.sleep(Duration::from_secs(30));
        assert!(futures::poll!(first.as_mut()).is_pending());
        drop(first);
        assert!(has_spare(&timer));
        tokio::time::advance(Duration::from_secs(10)).await;
        let started = tokio::time::Instant::now();
        let second = timer.sleep(Duration::from_secs(30));
        assert!(!has_spare(&timer));
        second.await;
        assert_eq!(started.elapsed(), Duration::from_secs(30));
    }

    #[tokio::test(start_paused = true)]
    async fn a_reset_moves_the_deadline_either_way() {
        let timer = closing_at_the_header_timeout();
        let started = tokio::time::Instant::now();
        let mut sooner = timer.sleep(Duration::from_secs(30));
        assert!(futures::poll!(sooner.as_mut()).is_pending());
        timer.reset(&mut sooner, timer.now() + Duration::from_secs(5));
        sooner.await;
        assert_eq!(started.elapsed(), Duration::from_secs(5));

        let started = tokio::time::Instant::now();
        let mut later = timer.sleep(Duration::from_secs(1));
        timer.reset(&mut later, timer.now() + Duration::from_secs(20));
        later.await;
        assert_eq!(started.elapsed(), Duration::from_secs(20));
    }

    #[tokio::test(start_paused = true)]
    async fn an_idle_connection_stays_for_the_idle_timeout_while_half_are_free() {
        let started = tokio::time::Instant::now();
        with_room_for(Duration::from_secs(92), 2, 4)
            .sleep(Duration::from_secs(30))
            .await;
        assert_eq!(started.elapsed(), Duration::from_secs(92));

        let started = tokio::time::Instant::now();
        with_room_for(Duration::from_secs(92), 1, 4)
            .sleep(Duration::from_secs(30))
            .await;
        assert_eq!(started.elapsed(), Duration::from_secs(30));
    }

    #[tokio::test(start_paused = true)]
    async fn an_idle_connection_leaves_soon_after_the_gateway_fills_up() {
        let timer = with_room_for(Duration::from_secs(600), 2, 4);
        let started = tokio::time::Instant::now();
        let mut waiting = timer.sleep(Duration::from_secs(30));
        assert!(
            tokio::time::timeout(Duration::from_secs(61), waiting.as_mut())
                .await
                .is_err()
        );
        let _taken = timer.idle.slots.try_acquire().unwrap();
        waiting.await;
        assert_eq!(started.elapsed(), Duration::from_secs(65));
    }

    #[tokio::test(start_paused = true)]
    async fn a_request_starts_the_idle_time_again() {
        let timer = with_room_for(Duration::from_secs(90), 1, 1);
        let mut waiting = timer.sleep(Duration::from_secs(30));
        assert!(
            tokio::time::timeout(Duration::from_secs(80), waiting.as_mut())
                .await
                .is_err()
        );
        let again = tokio::time::Instant::now();
        timer.reset(&mut waiting, timer.now() + Duration::from_secs(30));
        waiting.await;
        assert_eq!(again.elapsed(), Duration::from_secs(90));
    }
}
