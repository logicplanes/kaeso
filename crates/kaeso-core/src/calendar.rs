//! Calendar days in a time zone: where they begin and end, and which quarter hours they hold. On
//! the days the clocks change they have 23 or 25 hours, and in some zones they begin at 1:00.

use jiff::tz::TimeZone;
use jiff::{Timestamp, civil};
use time::{Date, Duration, OffsetDateTime, Time, UtcOffset};

/// The quarter hours of a day without a change of the clocks.
pub const QUARTERS: usize = 96;

const QUARTER: i64 = 15 * 60;

/// A time zone and its IANA name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Zone {
    name: String,
    rules: TimeZone,
}

/// A day of a zone, from `start` up to `end`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Day {
    pub date: Date,
    pub start: OffsetDateTime,
    pub end: OffsetDateTime,
}

/// A stretch of time that lies in one UTC day and in one day of a zone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Stretch {
    pub start: OffsetDateTime,
    pub end: OffsetDateTime,
    pub utc: Date,
    pub day: Date,
}

impl Default for Zone {
    fn default() -> Zone {
        Zone {
            name: "UTC".to_owned(),
            rules: TimeZone::UTC,
        }
    }
}

impl Zone {
    /// The zone of that name, or UTC for one this build doesn't know.
    pub fn new(name: &str) -> Zone {
        TimeZone::get(name).map_or_else(
            |_| Zone::default(),
            |rules| Zone {
                name: name.to_owned(),
                rules,
            },
        )
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    fn offset(&self, at: OffsetDateTime) -> UtcOffset {
        Timestamp::from_second(at.unix_timestamp())
            .ok()
            .and_then(|t| UtcOffset::from_whole_seconds(self.rules.to_offset(t).seconds()).ok())
            .unwrap_or(UtcOffset::UTC)
    }

    /// The instant with the zone's own offset, whose date and time are what its clocks show.
    pub fn local(&self, at: OffsetDateTime) -> OffsetDateTime {
        at.to_offset(self.offset(at))
    }

    pub fn date(&self, at: OffsetDateTime) -> Date {
        self.local(at).date()
    }

    /// The first instant of a day: its midnight, or 1:00 where the clocks skip that hour.
    pub fn start(&self, date: Date) -> OffsetDateTime {
        self.at(date, Time::MIDNIGHT)
    }

    /// When the clocks show `time` on a day: the first time of two, and as much after a skipped
    /// hour as `time` is into it.
    pub fn at(&self, date: Date, time: Time) -> OffsetDateTime {
        let instant = || {
            let year = i16::try_from(date.year()).ok()?;
            let month = i8::try_from(u8::from(date.month())).ok()?;
            let day = civil::Date::new(year, month, i8::try_from(date.day()).ok()?).ok()?;
            let at = day
                .at(
                    i8::try_from(time.hour()).ok()?,
                    i8::try_from(time.minute()).ok()?,
                    i8::try_from(time.second()).ok()?,
                    0,
                )
                .to_zoned_datetime(self.rules.clone())
                .ok()?;
            OffsetDateTime::from_unix_timestamp(at.timestamp().as_second()).ok()
        };
        instant().unwrap_or_else(|| date.with_time(time).assume_utc())
    }

    pub fn day(&self, date: Date) -> Day {
        Day {
            date,
            start: self.start(date),
            end: self.start(date.saturating_add(Duration::DAY)),
        }
    }

    /// The day `at` falls in.
    pub fn day_of(&self, at: OffsetDateTime) -> Day {
        self.day(self.date(at))
    }

    /// What the clocks show at each quarter hour of `day`, counted in quarters from midnight: 0 to
    /// 95, with four of them twice, or missing, on a day the clocks change.
    pub fn clock(&self, day: &Day) -> Vec<usize> {
        (0..day.quarters())
            .map(|i| {
                let time = self.local(day.quarter(i)).time();
                usize::from(time.hour()) * 4 + usize::from(time.minute()) / 15
            })
            .collect()
    }

    /// The days from `from` to `to`, cut where a day of UTC or of the zone begins.
    pub fn stretches(&self, from: OffsetDateTime, to: OffsetDateTime) -> Vec<Stretch> {
        let first = from.to_offset(UtcOffset::UTC).date();
        let last = to.to_offset(UtcOffset::UTC).date();
        let mut cuts: Vec<OffsetDateTime> =
            std::iter::successors(Some(first.saturating_sub(Duration::DAY)), |d| d.next_day())
                .take_while(|d| *d <= last.saturating_add(Duration::days(2)))
                .flat_map(|d| [d.midnight().assume_utc(), self.start(d)])
                .filter(|at| *at > from && *at < to)
                .chain([from, to])
                .collect();
        cuts.sort_unstable();
        cuts.dedup();
        cuts.windows(2)
            .filter_map(|pair| {
                let &[start, end] = pair else { return None };
                Some(Stretch {
                    start,
                    end,
                    utc: start.to_offset(UtcOffset::UTC).date(),
                    day: self.date(start),
                })
            })
            .collect()
    }
}

impl Day {
    /// How many quarter hours it has: 96, or 92 and 100 on most days the clocks change.
    pub fn quarters(&self) -> usize {
        usize::try_from((self.end - self.start).whole_seconds() / QUARTER).unwrap_or(QUARTERS)
    }

    /// When a quarter hour begins, counted from the day's first.
    pub fn quarter(&self, i: usize) -> OffsetDateTime {
        let after = Duration::seconds(QUARTER.saturating_mul(i64::try_from(i).unwrap_or(i64::MAX)));
        self.start.saturating_add(after)
    }
}

#[cfg(test)]
mod tests {
    use time::macros::{date, datetime};

    use super::*;

    fn day(zone: &str, date: Date) -> (OffsetDateTime, usize) {
        let day = Zone::new(zone).day(date);
        (day.start, day.quarters())
    }

    #[test]
    fn a_day_begins_at_the_zones_midnight_in_winter_and_in_summer() {
        let berlin = Zone::new("Europe/Berlin");
        // Half past midnight in Berlin.
        assert_eq!(
            berlin.day_of(datetime!(2026-01-14 23:30 UTC)).date,
            date!(2026 - 01 - 15)
        );
        assert_eq!(
            berlin.day_of(datetime!(2026-07-14 22:30 UTC)).date,
            date!(2026 - 07 - 15)
        );
        assert_eq!(
            berlin.start(date!(2026 - 01 - 15)),
            datetime!(2026-01-14 23:00 UTC)
        );
        assert_eq!(
            berlin.start(date!(2026 - 07 - 15)),
            datetime!(2026-07-14 22:00 UTC)
        );
        assert_eq!(Zone::new("Mars/Olympus"), Zone::default());
    }

    #[test]
    fn days_the_clocks_change_have_23_or_25_hours() {
        let spring = day("Europe/Berlin", date!(2026 - 03 - 29));
        assert_eq!(spring, (datetime!(2026-03-28 23:00 UTC), 92));
        let autumn = day("Europe/Berlin", date!(2026 - 10 - 25));
        assert_eq!(autumn, (datetime!(2026-10-24 22:00 UTC), 100));
        assert_eq!(day("Europe/Berlin", date!(2026 - 10 - 26)).1, 96);
        // New York changes them on other Sundays, and Berlin's are whole days there.
        let spring = day("America/New_York", date!(2026 - 03 - 08));
        assert_eq!(spring, (datetime!(2026-03-08 5:00 UTC), 92));
        let autumn = day("America/New_York", date!(2026 - 11 - 01));
        assert_eq!(autumn, (datetime!(2026-11-01 4:00 UTC), 100));
        for whole in [date!(2026 - 03 - 29), date!(2026 - 10 - 25)] {
            assert_eq!(day("America/New_York", whole).1, 96);
        }
        for whole in [date!(2026 - 03 - 08), date!(2026 - 11 - 01)] {
            assert_eq!(day("Europe/Berlin", whole).1, 96);
        }
        // Half an hour only.
        assert_eq!(day("Australia/Lord_Howe", date!(2026 - 04 - 05)).1, 98);
    }

    #[test]
    fn zones_off_the_hour_past_twelve_and_that_change_at_midnight() {
        let of = |zone, date| day(zone, date);
        assert_eq!(
            of("Asia/Kolkata", date!(2026 - 07 - 15)),
            (datetime!(2026-07-14 18:30 UTC), 96)
        );
        assert_eq!(
            of("Asia/Kathmandu", date!(2026 - 07 - 15)),
            (datetime!(2026-07-14 18:15 UTC), 96)
        );
        assert_eq!(
            of("Pacific/Kiritimati", date!(2026 - 07 - 15)),
            (datetime!(2026-07-14 10:00 UTC), 96)
        );
        // The clocks go from midnight to 1:00, so the day begins at 1:00.
        assert_eq!(
            of("America/Santiago", date!(2026 - 09 - 06)),
            (datetime!(2026-09-06 04:00 UTC), 92)
        );
        // And from midnight back to 23:00: the day before is the longer one.
        assert_eq!(of("America/Santiago", date!(2026 - 04 - 04)).1, 100);
        assert_eq!(of("America/Santiago", date!(2026 - 04 - 05)).1, 96);
        assert_eq!(of("Africa/Cairo", date!(2026 - 04 - 24)).1, 92);
        assert_eq!(of("Africa/Cairo", date!(2026 - 10 - 29)).1, 100);
    }

    #[test]
    fn days_of_utc_stay_what_they_were() {
        let utc = Zone::new("UTC");
        assert_eq!(utc, Zone::default());
        let mut date = date!(2026 - 01 - 01);
        while date.year() == 2026 {
            let day = utc.day(date);
            assert_eq!(
                (day.start, day.quarters()),
                (date.midnight().assume_utc(), 96)
            );
            assert_eq!(utc.date(day.end - Duration::SECOND), date);
            date += Duration::DAY;
        }
    }

    #[test]
    fn the_clock_shows_an_hour_twice_or_not_at_all() {
        let berlin = Zone::new("Europe/Berlin");
        let clock = |date| berlin.clock(&berlin.day(date));
        let autumn = clock(date!(2026 - 10 - 25));
        assert_eq!(autumn.get(8..16), Some(&[8, 9, 10, 11, 8, 9, 10, 11][..]));
        assert_eq!(autumn.last(), Some(&95));
        let spring = clock(date!(2026 - 03 - 29));
        assert_eq!(spring.get(6..10), Some(&[6, 7, 12, 13][..]));
        assert_eq!(clock(date!(2026 - 12 - 30)), (0..96).collect::<Vec<_>>());
    }

    #[test]
    fn stretches_follow_each_other_without_a_gap() {
        for zone in [
            "UTC",
            "Europe/Berlin",
            "America/New_York",
            "Asia/Kolkata",
            "Asia/Kathmandu",
            "America/Santiago",
            "Africa/Cairo",
            "Pacific/Kiritimati",
        ] {
            let zone = Zone::new(zone);
            let (from, to) = (
                datetime!(2026-01-01 0:00 UTC),
                datetime!(2026-12-30 12:00 UTC),
            );
            let all = zone.stretches(from, to);
            assert_eq!(all.first().map(|s| s.start), Some(from));
            assert_eq!(all.last().map(|s| s.end), Some(to));
            for pair in all.windows(2) {
                let [a, b] = pair else { unreachable!() };
                assert_eq!(a.end, b.start);
                assert!((a.day, a.utc) < (b.day, b.utc), "{zone:?}: {a:?} {b:?}");
            }
            for s in &all {
                let last = s.end - Duration::SECOND;
                assert_eq!((zone.date(last), last.date()), (s.day, s.utc), "{zone:?}");
            }
        }
    }
}
