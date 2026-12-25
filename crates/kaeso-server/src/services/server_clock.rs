//! Whether this server's clock is right, by the `Date` of answers the gateway gets anyway. A wrong
//! one refuses codes from authenticator apps, single sign-on and signed requests to providers.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, PoisonError};
use std::time::Instant;

use kaeso_core::clock::SharedClock;
use reqwest::header::{AGE, DATE, HeaderMap};
use time::format_description::well_known::Rfc2822;
use time::{Duration, OffsetDateTime};

// Authenticator codes and single sign-on allow about a minute.
const TOLERATED: Duration = Duration::minutes(1);

const CHECKED_WITHIN: std::time::Duration = std::time::Duration::from_secs(3600);

/// Why something must not be ended or deleted because its time seems to be up.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Doubt {
    /// How far this server's clock is ahead of another's, negative when it is behind.
    Off(&'static str, Duration),
    /// No other server has said the time since the start.
    Unchecked,
}

#[derive(Debug)]
struct Reading {
    off: Duration,
    /// The time the other server had when it answered, and when that was.
    theirs: OffsetDateTime,
    at: Instant,
}

#[derive(Debug)]
pub struct ServerClock {
    clock: SharedClock,
    // The last reading of each server asked.
    readings: Mutex<BTreeMap<String, Reading>>,
    warned: AtomicBool,
    started: Instant,
}

impl ServerClock {
    pub fn new(clock: SharedClock) -> ServerClock {
        ServerClock {
            clock,
            readings: Mutex::default(),
            warned: AtomicBool::new(false),
            started: Instant::now(),
        }
    }

    /// Whether what goes by this clock may be more than `tolerated` too early. An install that
    /// reaches no other server goes by its own clock an hour after the start.
    pub fn doubt(&self, tolerated: Duration) -> Option<Doubt> {
        if let Some(off) = self.off().filter(|off| off.abs() > tolerated) {
            return Some(Doubt::Off("other servers", off));
        }
        let heard = !self
            .readings
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .is_empty();
        (!heard && self.started.elapsed() < CHECKED_WITHIN).then_some(Doubt::Unchecked)
    }

    pub fn now(&self) -> OffsetDateTime {
        self.clock.now()
    }

    /// Reads the clock of `server`, which was asked at `asked` and has just answered.
    pub fn heard(&self, server: &str, asked: OffsetDateTime, headers: &HeaderMap) {
        let Some(theirs) = time_of(headers) else {
            return;
        };
        let reading = Reading {
            off: off(asked, self.now(), theirs),
            theirs,
            at: Instant::now(),
        };
        self.readings
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(server.to_owned(), reading);
        match self.off() {
            Some(off) if !self.warned.swap(true, Ordering::Relaxed) => {
                tracing::debug!(compared_with = server, "this server's clock is wrong");
                crate::services::settings_to_check::warn_about_clock(off);
            }
            None if self.warned.swap(false, Ordering::Relaxed) => {
                tracing::info!(compared_with = server, "this server's clock is right again");
            }
            _ => {}
        }
    }

    /// How far this server's clock is ahead, negative when it is behind; `None` while it is right
    /// or nothing says otherwise. Every server asked has to agree, as one may be wrong itself.
    pub fn off(&self) -> Option<Duration> {
        let now = self.now();
        let readings = self.readings.lock().unwrap_or_else(PoisonError::into_inner);
        let mut least: Option<Duration> = None;
        for reading in readings.values() {
            // Someone may have set the clock since. A server that slept looks the same, so the
            // reading itself has to be off too.
            let since = Duration::try_from(reading.at.elapsed()).unwrap_or(Duration::MAX);
            let off = now - reading.theirs.saturating_add(since);
            let agrees = wrong(reading.off)
                && wrong(off)
                && reading.off.is_positive() == off.is_positive()
                && least.is_none_or(|l| l.is_positive() == off.is_positive());
            if !agrees {
                return None;
            }
            if least.is_none_or(|l| off.abs() < l.abs()) {
                least = Some(off);
            }
        }
        least
    }
}

fn wrong(off: Duration) -> bool {
    off.abs() > TOLERATED
}

// A cache on the way passes on when the answer was made, and in `Age` how long ago that was.
fn time_of(headers: &HeaderMap) -> Option<OffsetDateTime> {
    let text = |name| headers.get(name).and_then(|v| v.to_str().ok());
    let made = OffsetDateTime::parse(text(DATE)?.trim(), &Rfc2822).ok()?;
    let age = text(AGE)
        .and_then(|a| a.trim().parse::<u32>().ok())
        .unwrap_or(0);
    made.checked_add(Duration::seconds(age.into()))
}

// The other server answered at some time between the two, so only what lies outside counts.
fn off(asked: OffsetDateTime, answered: OffsetDateTime, theirs: OffsetDateTime) -> Duration {
    if theirs < asked {
        asked - theirs
    } else if theirs > answered {
        answered - theirs
    } else {
        Duration::ZERO
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use std::sync::Arc;

    use kaeso_core::clock::ManualClock;
    use time::macros::datetime;

    use super::*;

    const NOON: OffsetDateTime = datetime!(2026-12-24 12:00:00 UTC);

    fn dated(date: &str, age: Option<&str>) -> HeaderMap {
        let mut headers = HeaderMap::new();
        headers.insert(DATE, date.parse().unwrap());
        if let Some(age) = age {
            headers.insert(AGE, age.parse().unwrap());
        }
        headers
    }

    fn at(time: OffsetDateTime) -> (ManualClock, ServerClock) {
        let clock = ManualClock::new(time);
        (clock.clone(), ServerClock::new(Arc::new(clock)))
    }

    fn minutes(clock: &ServerClock) -> Option<i64> {
        clock.off().map(|off| {
            // A real moment passes between the reading and the question.
            (off.as_seconds_f64() / 60.0).round() as i64
        })
    }

    const AT_NOON: &str = "Thu, 24 Dec 2026 12:00:00 GMT";

    #[test]
    fn a_clock_more_than_a_minute_off_is_wrong_in_either_direction() {
        for (ours, expected) in [
            (NOON, None),
            (NOON + Duration::seconds(50), None),
            (NOON - Duration::seconds(50), None),
            (NOON + Duration::minutes(10), Some(10)),
            (NOON - Duration::minutes(10), Some(-10)),
        ] {
            let (_, clock) = at(ours);
            assert_eq!(clock.off(), None, "nothing was heard yet");
            clock.heard("kpmr.example.com", ours, &dated(AT_NOON, None));
            assert_eq!(minutes(&clock), expected, "{ours}");
        }
    }

    #[test]
    fn a_slow_answer_and_one_from_a_cache_say_nothing_against_the_clock() {
        let (_, clock) = at(NOON + Duration::minutes(3));
        clock.heard("slow.example.com", NOON, &dated(AT_NOON, None));
        assert_eq!(clock.off(), None);

        let (_, clock) = at(NOON + Duration::hours(2));
        clock.heard(
            "cached.example.com",
            clock.now(),
            &dated(AT_NOON, Some("7200")),
        );
        assert_eq!(clock.off(), None);
    }

    #[test]
    fn a_server_with_a_wrong_clock_itself_needs_another_that_agrees() {
        let (_, clock) = at(NOON);
        let ahead = dated("Thu, 24 Dec 2026 12:30:00 GMT", None);
        clock.heard("wrong.example.com", NOON, &ahead);
        assert_eq!(minutes(&clock), Some(-30));
        clock.heard("right.example.com", NOON, &dated(AT_NOON, None));
        assert_eq!(clock.off(), None);

        clock.heard(
            "right.example.com",
            NOON,
            &dated("Thu, 24 Dec 2026 11:30:00 GMT", None),
        );
        assert_eq!(clock.off(), None, "one says fast, the other slow");
        clock.heard(
            "right.example.com",
            NOON,
            &dated("Thu, 24 Dec 2026 12:20:00 GMT", None),
        );
        assert_eq!(
            minutes(&clock),
            Some(-20),
            "the smaller difference is certain"
        );
    }

    #[test]
    fn a_clock_that_was_set_right_is_right_at_once_and_a_sleep_makes_none_wrong() {
        let (ours, clock) = at(NOON + Duration::minutes(10));
        clock.heard("kpmr.example.com", clock.now(), &dated(AT_NOON, None));
        assert_eq!(minutes(&clock), Some(10));
        ours.set(NOON);
        assert_eq!(clock.off(), None);

        let (ours, clock) = at(NOON);
        clock.heard("kpmr.example.com", NOON, &dated(AT_NOON, None));
        ours.advance(Duration::hours(8));
        assert_eq!(clock.off(), None);
    }

    #[test]
    fn answers_without_a_readable_time_are_left_out() {
        let (_, clock) = at(NOON);
        clock.heard("kpmr.example.com", NOON, &HeaderMap::new());
        clock.heard("kpmr.example.com", NOON, &dated("yesterday", None));
        assert_eq!(clock.off(), None);
    }
}
