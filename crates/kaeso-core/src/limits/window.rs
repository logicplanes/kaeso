//! A limit's window: a calendar period in its time zone from its resets, or for a rolling one the
//! last hours or days in whole UTC hours.

use jiff::civil;
use jiff::tz::TimeZone;
use jiff::{RoundMode, Timestamp, ToSpan, Unit, ZonedDateTime, ZonedDateTimeRound};
use serde::{Deserialize, Serialize};
use time::{Date, OffsetDateTime};

use super::Period;

/// The longest rolling windows: a month of hours, a quarter of days.
pub const MAX_ROLLING_HOURS: u16 = 720;
pub const MAX_ROLLING_DAYS: u16 = 90;

#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize,
)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub enum Weekday {
    #[default]
    Monday,
    Tuesday,
    Wednesday,
    Thursday,
    Friday,
    Saturday,
    Sunday,
}

impl Weekday {
    pub const ALL: [Weekday; 7] = [
        Weekday::Monday,
        Weekday::Tuesday,
        Weekday::Wednesday,
        Weekday::Thursday,
        Weekday::Friday,
        Weekday::Saturday,
        Weekday::Sunday,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Weekday::Monday => "monday",
            Weekday::Tuesday => "tuesday",
            Weekday::Wednesday => "wednesday",
            Weekday::Thursday => "thursday",
            Weekday::Friday => "friday",
            Weekday::Saturday => "saturday",
            Weekday::Sunday => "sunday",
        }
    }

    pub fn parse(s: &str) -> Option<Weekday> {
        Weekday::ALL.into_iter().find(|w| w.as_str() == s)
    }

    fn days_after_monday(self) -> i8 {
        match self {
            Weekday::Monday => 0,
            Weekday::Tuesday => 1,
            Weekday::Wednesday => 2,
            Weekday::Thursday => 3,
            Weekday::Friday => 4,
            Weekday::Saturday => 5,
            Weekday::Sunday => 6,
        }
    }
}

/// When a calendar window begins: the hour of a day, week or month, the week's first day and the
/// month's day. Days stop at 28 so every month has one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(default)]
pub struct Resets {
    pub hour: u8,
    pub weekday: Weekday,
    pub day: u8,
}

impl Default for Resets {
    fn default() -> Resets {
        Resets {
            hour: 0,
            weekday: Weekday::Monday,
            day: 1,
        }
    }
}

impl Resets {
    pub fn is_default(&self) -> bool {
        *self == Resets::default()
    }
}

/// Where a counter's past use is read from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Since {
    /// Everything ever used.
    Ever,
    /// Whole UTC days from this one on, which the daily usage rows hold.
    Days(Date),
    /// From this instant on, which only hourly usage can give.
    At(OffsetDateTime),
}

/// The usage a counter is built from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Past {
    pub since: Since,
    /// Where it ends, as a clock that ran ahead recorded usage at times yet to come. A total
    /// counts that too.
    pub until: Option<OffsetDateTime>,
}

impl Past {
    /// The last UTC day it reaches into.
    pub fn last_day(&self) -> Option<Date> {
        let last = self.until?.checked_sub(time::Duration::NANOSECOND)?;
        Some(last.to_offset(time::UtcOffset::UTC).date())
    }
}

/// The calendar window `now` falls in, as `[start, end)`, or none for minute rates and totals.
pub fn calendar(
    period: Period,
    resets: Resets,
    zone: &TimeZone,
    now: OffsetDateTime,
) -> Option<(OffsetDateTime, OffsetDateTime)> {
    let here = Timestamp::from_second(now.unix_timestamp())
        .ok()?
        .to_zoned_datetime(zone.clone());
    let hour = i8::try_from(resets.hour).ok()?;
    let at = |date: civil::Date| date.at(hour, 0, 0, 0).to_zoned_datetime(zone.clone()).ok();
    let (start, end) = match period {
        Period::Minute | Period::Total | Period::Session => return None,
        Period::Hour => {
            let start = here
                .round(
                    ZonedDateTimeRound::new()
                        .smallest(Unit::Hour)
                        .mode(RoundMode::Trunc),
                )
                .ok()?;
            let end = start.checked_add(1.hour()).ok()?;
            (start, end)
        }
        Period::Day => {
            let mut day = here.date();
            if at(day)? > here {
                day = day.yesterday().ok()?;
            }
            (at(day)?, at(day.tomorrow().ok()?)?)
        }
        Period::Week => {
            let first = resets.weekday.days_after_monday();
            let back = (here.weekday().to_monday_zero_offset() - first).rem_euclid(7);
            let mut day = here.date().checked_sub(i64::from(back).days()).ok()?;
            if at(day)? > here {
                day = day.checked_sub(7.days()).ok()?;
            }
            (at(day)?, at(day.checked_add(7.days()).ok()?)?)
        }
        Period::Month => {
            let day = i8::try_from(resets.day).ok()?;
            let this = here.date().first_of_month().with().day(day).build().ok()?;
            let first = if at(this)? > here {
                this.checked_sub(1.month()).ok()?
            } else {
                this
            };
            (at(first)?, at(first.checked_add(1.month()).ok()?)?)
        }
    };
    Some((instant(&start)?, instant(&end)?))
}

/// The first UTC hour a rolling window of `hours` counts, the current one being its last.
pub fn rolling_start(hours: u16, now: OffsetDateTime) -> OffsetDateTime {
    let hour = now.unix_timestamp().div_euclid(3600) * 3600;
    OffsetDateTime::from_unix_timestamp(hour - (i64::from(hours) - 1) * 3600)
        .unwrap_or(OffsetDateTime::UNIX_EPOCH)
}

fn instant(z: &ZonedDateTime) -> Option<OffsetDateTime> {
    OffsetDateTime::from_unix_timestamp(z.timestamp().as_second()).ok()
}

/// A time zone by its IANA name, or UTC for a name this build doesn't know.
pub fn zone(name: Option<&str>) -> TimeZone {
    name.and_then(|n| TimeZone::get(n).ok())
        .unwrap_or(TimeZone::UTC)
}

/// Whether a zone is UTC by name, so a limit's counter keeps the keys it had before zones.
pub fn is_utc(name: Option<&str>) -> bool {
    matches!(name, None | Some("UTC" | "Etc/UTC"))
}
