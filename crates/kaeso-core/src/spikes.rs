//! Spikes: an hour of spend, tokens, requests or errors far above what the same organization,
//! project, member or key usually does. The usual is the larger of two medians: the same hour on
//! each of the seven days before, which knows a working day from a night, and the 24 hours
//! before, which knows this week from the ones before. Medians, so one busy day or hour doesn't
//! raise the usual by itself; the larger one, so a quiet hour after a busy day, or a busy hour of
//! an ordinary day, isn't taken for a spike. The same hour a week before counts too, so work that
//! runs on one day a week, such as a weekly job, is usual on its day. A floor for each kind keeps small numbers quiet: a
//! project that went from 2 requests to 9 hasn't spiked.

use serde::{Deserialize, Serialize};

/// What spikes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Metric {
    /// Cost in US dollars.
    Spend,
    /// Input, output and cache tokens.
    Tokens,
    Requests,
    /// Failed requests.
    Errors,
}

impl Metric {
    pub const ALL: [Metric; 4] = [
        Metric::Spend,
        Metric::Tokens,
        Metric::Requests,
        Metric::Errors,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Metric::Spend => "spend",
            Metric::Tokens => "tokens",
            Metric::Requests => "requests",
            Metric::Errors => "errors",
        }
    }

    /// Spend, tokens and requests rise together and count as one spike; errors count apart.
    pub fn family(self) -> &'static str {
        match self {
            Metric::Spend | Metric::Tokens | Metric::Requests => "usage",
            Metric::Errors => "errors",
        }
    }

    /// The least an hour must reach, and rise above its usual by, to be a spike: 10 USD, 2
    /// million tokens, 1,000 requests or 100 failed requests. About what one person's busy hour
    /// with a coding agent comes to, so one person at work never alarms a whole organization.
    pub fn floor(self) -> f64 {
        match self {
            Metric::Spend => 10.0,
            Metric::Tokens => 2_000_000.0,
            Metric::Requests => 1_000.0,
            Metric::Errors => 100.0,
        }
    }
}

/// How many times its usual an hour must be to spike.
pub const FACTOR: f64 = 3.0;

/// The hours back a baseline reads: seven days.
pub const HOURS: usize = 168;

/// How long a spike counts as the same one after its last spiking hour: a new alert needs two
/// quiet hours first, so one long spike sends one alert.
pub const QUIET_MINUTES: i64 = 120;

/// What an hour is usually, from the hours before it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Usual {
    /// The median of the same hour on each of the seven days before.
    pub same_hour: f64,
    /// The median of the 24 hours before.
    pub recent: f64,
    /// The same hour a week before, for work that runs on some days only, such as a weekly job.
    pub week_ago: f64,
}

impl Usual {
    pub fn value(&self) -> f64 {
        self.same_hour.max(self.recent).max(self.week_ago)
    }
}

fn median(mut v: Vec<f64>) -> f64 {
    v.sort_by(f64::total_cmp);
    let n = v.len();
    match n {
        0 => 0.0,
        _ if n % 2 == 1 => v.get(n / 2).copied().unwrap_or_default(),
        _ => {
            let (a, b) = (
                v.get(n / 2 - 1).copied().unwrap_or_default(),
                v.get(n / 2).copied().unwrap_or_default(),
            );
            (a + b) / 2.0
        }
    }
}

/// The usual of an hour from the `HOURS` hours before it, `hours[0]` the one just before. `None`
/// for a subject without a day of past: a new project or key has no usual yet, and its first
/// busy day is no spike.
pub fn usual(hours: &[f64], had_past: bool) -> Option<Usual> {
    if !had_past {
        return None;
    }
    let at = |k: usize| hours.get(k).copied().unwrap_or_default();
    Some(Usual {
        same_hour: median((1..=7).map(|d| at(24 * d - 1)).collect()),
        recent: median((0..24).map(at).collect()),
        week_ago: at(HOURS - 1),
    })
}

/// Whether an hour of `now` spikes against its usual.
pub fn spikes(metric: Metric, now: f64, usual: &Usual) -> bool {
    let floor = metric.floor();
    let u = usual.value();
    now >= floor && now >= FACTOR * u && now - u >= floor
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flat(v: f64) -> Vec<f64> {
        vec![v; HOURS]
    }

    #[test]
    fn a_subject_without_a_day_of_past_has_no_usual() {
        assert_eq!(usual(&flat(0.0), false), None);
        let u = usual(&flat(0.0), true).unwrap();
        assert_eq!(u.value(), 0.0);
    }

    #[test]
    fn an_hour_three_times_its_usual_and_above_the_floor_spikes() {
        let u = usual(&flat(100.0), true).unwrap();
        assert_eq!(u.value(), 100.0);
        assert!(!spikes(Metric::Requests, 299.0, &u), "below the floor");
        let u = usual(&flat(1_000.0), true).unwrap();
        assert!(!spikes(Metric::Requests, 2_999.0, &u));
        assert!(spikes(Metric::Requests, 3_000.0, &u));
        // From nothing, the floor alone decides.
        let none = usual(&flat(0.0), true).unwrap();
        assert!(!spikes(Metric::Spend, 9.99, &none));
        assert!(spikes(Metric::Spend, 10.0, &none));
    }

    #[test]
    fn working_hours_are_usual_for_working_hours_and_a_busy_day_is_not_the_usual() {
        // Busy from 9 to 17 every day, quiet otherwise; the hour is 14:00, `hours[0]` 13:00.
        let mut hours = vec![0.0; HOURS];
        for (k, h) in hours.iter_mut().enumerate() {
            let hour_of_day = (13 + 24 * 8 - k) % 24;
            *h = if (9..17).contains(&hour_of_day) {
                2_000.0
            } else {
                50.0
            };
        }
        let u = usual(&hours, true).unwrap();
        assert_eq!(u.same_hour, 2_000.0);
        assert!(!spikes(Metric::Requests, 5_000.0, &u));
        assert!(spikes(Metric::Requests, 6_000.0, &u));
        // One day twenty times as busy at this hour moves neither median.
        hours[24 * 3 - 1] = 40_000.0;
        assert_eq!(usual(&hours, true).unwrap().same_hour, 2_000.0);
    }

    #[test]
    fn a_weekly_job_is_usual_on_its_day() {
        // Busy at this hour once a week, quiet otherwise: the same hour a week before knows it.
        let mut hours = flat(0.0);
        hours[HOURS - 1] = 5_000.0;
        let u = usual(&hours, true).unwrap();
        assert_eq!(u.same_hour, 0.0);
        assert!(!spikes(Metric::Requests, 5_000.0, &u));
        assert!(spikes(Metric::Requests, 15_000.0, &u));
    }

    #[test]
    fn a_quiet_hour_after_a_busy_day_keeps_the_days_usual() {
        // The same hour was quiet all week, but the last day ran busy: the 24 hours before count.
        let mut hours = flat(10.0);
        for h in hours.iter_mut().take(24) {
            *h = 3_000.0;
        }
        let u = usual(&hours, true).unwrap();
        assert_eq!(u.recent, 3_000.0);
        assert!(!spikes(Metric::Requests, 4_000.0, &u));
    }
}
