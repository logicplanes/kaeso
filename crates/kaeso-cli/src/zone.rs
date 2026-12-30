//! The instance's time zone, which a day given or shown is one of. The instance names it with
//! every answer; one that doesn't, from before it counted by its own days, counts in UTC.

use std::sync::OnceLock;

use jiff::Timestamp;
use jiff::civil::Date as CivilDate;
use jiff::tz::TimeZone;
use reqwest::header::HeaderMap;
use time::{Date, OffsetDateTime, UtcOffset};

const HEADER: &str = "kaeso-time-zone";

static ZONE: OnceLock<TimeZone> = OnceLock::new();

/// Remembers the zone an answer names. A process speaks with one instance, so the first counts.
pub fn learn(headers: &HeaderMap) {
    if ZONE.get().is_some() {
        return;
    }
    let named = headers.get(HEADER).and_then(|v| v.to_str().ok());
    if let Some(zone) = named.and_then(|name| TimeZone::get(name).ok()) {
        let _ = ZONE.set(zone);
    }
}

pub fn known() -> Option<&'static TimeZone> {
    ZONE.get()
}

/// `at` on the clocks of `zone`.
pub fn local(at: OffsetDateTime, zone: &TimeZone) -> OffsetDateTime {
    let offset = Timestamp::from_second(at.unix_timestamp())
        .ok()
        .and_then(|t| UtcOffset::from_whole_seconds(zone.to_offset(t).seconds()).ok())
        .unwrap_or(UtcOffset::UTC);
    at.to_offset(offset)
}

/// When `day` begins in `zone`: at its first moment where the clocks skip midnight.
pub fn start(day: Date, zone: &TimeZone) -> OffsetDateTime {
    let civil = i16::try_from(day.year())
        .ok()
        .zip(i8::try_from(u8::from(day.month())).ok())
        .zip(i8::try_from(day.day()).ok())
        .and_then(|((y, m), d)| CivilDate::new(y, m, d).ok());
    civil
        .and_then(|d| d.at(0, 0, 0, 0).to_zoned_datetime(zone.clone()).ok())
        .and_then(|z| OffsetDateTime::from_unix_timestamp(z.timestamp().as_second()).ok())
        .unwrap_or_else(|| day.midnight().assume_utc())
}

#[cfg(test)]
mod tests {
    use time::macros::{date, datetime};

    use super::*;

    #[test]
    fn a_day_is_one_of_the_instances_zone() {
        let berlin = TimeZone::get("Europe/Berlin").unwrap();
        for (now, day) in [
            (datetime!(2026-01-14 23:30 UTC), date!(2026 - 01 - 15)),
            (datetime!(2026-07-14 22:30 UTC), date!(2026 - 07 - 15)),
            (datetime!(2026-07-14 21:30 UTC), date!(2026 - 07 - 14)),
        ] {
            assert_eq!(local(now, &berlin).date(), day, "{now}");
        }
        assert_eq!(
            start(date!(2026 - 03 - 29), &berlin),
            datetime!(2026-03-28 23:00 UTC)
        );
        assert_eq!(
            start(date!(2026 - 03 - 30), &berlin),
            datetime!(2026-03-29 22:00 UTC)
        );
        // Midnight doesn't exist there on this day.
        let santiago = TimeZone::get("America/Santiago").unwrap();
        assert_eq!(
            start(date!(2026 - 09 - 06), &santiago),
            datetime!(2026-09-06 4:00 UTC)
        );
    }
}
