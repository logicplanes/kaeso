//! A usual day: what today is measured against. The same weekday of the last four weeks, as an app
//! that sleeps at weekends isn't broken on a Saturday; for one too young for that the last seven
//! days, and for a younger one nothing, as a wrong comparison is worse than none.

use rust_decimal::Decimal;
use time::{Date, Duration};

/// The days a usual one is made of.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Basis {
    /// The same weekday of the last four weeks, at least two of them.
    Weekday,
    /// The last seven days.
    Week,
}

const WEEKS: i64 = 4;
const FEWEST_WEEKDAYS: usize = 2;

/// The days before `today` that make a usual one, the latest first. `first` is the day of the first
/// request, which counts for no day itself: it began somewhere in the middle of it. `None` without
/// enough whole days.
pub fn days(today: Date, first: Option<Date>) -> Option<(Basis, Vec<Date>)> {
    let first = first?;
    let whole = |ago: i64| {
        today
            .checked_sub(Duration::days(ago))
            .filter(|d| *d > first)
    };
    let weekdays: Vec<Date> = (1..=WEEKS).filter_map(|w| whole(7 * w)).collect();
    if weekdays.len() >= FEWEST_WEEKDAYS {
        return Some((Basis::Weekday, weekdays));
    }
    let week: Vec<Date> = (1..=7).filter_map(whole).collect();
    (week.len() == 7).then_some((Basis::Week, week))
}

/// The middle of `values`, the mean of the two in the middle of an even number; 0 of none.
pub fn median(mut values: Vec<Decimal>) -> Decimal {
    values.sort_unstable();
    let half = values.len() / 2;
    let at = |i: usize| values.get(i).copied().unwrap_or_default();
    if values.len() % 2 == 1 {
        at(half)
    } else {
        (at(half.saturating_sub(1)) + at(half)) / Decimal::TWO
    }
}

#[cfg(test)]
mod tests {
    use rust_decimal_macros::dec;
    use time::macros::date;

    use super::*;

    const MONDAY: Date = date!(2026 - 12 - 28);

    #[test]
    fn a_usual_monday_is_the_last_four_mondays() {
        let (basis, days) = days(MONDAY, Some(date!(2026 - 01 - 05))).unwrap();
        assert_eq!(basis, Basis::Weekday);
        assert_eq!(
            days,
            [
                date!(2026 - 12 - 21),
                date!(2026 - 12 - 14),
                date!(2026 - 12 - 07),
                date!(2026 - 11 - 30)
            ]
        );
    }

    #[test]
    fn two_whole_weekdays_are_enough_and_the_first_day_is_none() {
        let since = |first| days(MONDAY, Some(first)).map(|(b, d)| (b, d.len()));
        assert_eq!(since(date!(2026 - 12 - 13)), Some((Basis::Weekday, 2)));
        assert_eq!(since(date!(2026 - 12 - 14)), Some((Basis::Week, 7)));
        assert_eq!(since(date!(2026 - 12 - 20)), Some((Basis::Week, 7)));
        assert_eq!(since(date!(2026 - 12 - 21)), None);
        assert_eq!(since(MONDAY), None);
        assert_eq!(days(MONDAY, None), None);
    }

    #[test]
    fn the_median_ignores_one_wild_day() {
        assert_eq!(median(vec![]), Decimal::ZERO);
        assert_eq!(median(vec![dec!(7)]), dec!(7));
        assert_eq!(median(vec![dec!(9), dec!(1), dec!(5)]), dec!(5));
        assert_eq!(
            median(vec![dec!(1000), dec!(10), dec!(12), dec!(11)]),
            dec!(11.5)
        );
    }
}
