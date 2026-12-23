//! Days, weeks and months in the time zone of this computer. The history is
//! about the days of the user, not about spans of 24 hours.

use jiff::civil::Date;
use jiff::tz::TimeZone;
use jiff::{Span, Timestamp};

/// `None` for a date that no calendar has, from a damaged file.
pub fn date(at: i64) -> Option<Date> {
    let at = Timestamp::from_second(at).ok()?;
    Some(at.to_zoned_datetime(TimeZone::system()).date())
}

/// The number of a day: the next one has the next number.
pub fn day(at: i64) -> i64 {
    const DAY: i64 = 24 * 60 * 60;
    let start = Date::constant(1970, 1, 1);
    date(at).map_or(at.div_euclid(DAY), |date| {
        date.duration_since(start).as_secs().div_euclid(DAY)
    })
}

/// The number of a week, which starts on Monday.
pub fn week(at: i64) -> i64 {
    // The first day of 1970 was a Thursday.
    (day(at) + 3).div_euclid(7)
}

/// The number of a month.
pub fn month(at: i64) -> i64 {
    date(at).map_or(day(at) / 30, |date| {
        i64::from(date.year()) * 12 + i64::from(date.month())
    })
}

/// Reads `7d`, `2w`, `3m`, `1y` before `now`, or a day such as `2026-12-01`.
/// Gives the moment, in seconds since 1970.
pub fn since(text: &str, now: i64) -> Option<i64> {
    if let Ok(day) = text.parse::<Date>() {
        let start = day.to_zoned_datetime(TimeZone::system()).ok()?;
        return Some(start.timestamp().as_second());
    }
    let unit = text.chars().last()?;
    let count: u16 = text.strip_suffix(unit)?.parse().ok()?;
    if count == 0 {
        return None;
    }
    let span = Span::new();
    let span = match unit {
        'd' => span.try_days(count),
        'w' => span.try_weeks(count),
        'm' => span.try_months(count),
        'y' => span.try_years(count),
        _ => return None,
    }
    .ok()?;
    let now = Timestamp::from_second(now).ok()?;
    let before = now
        .to_zoned_datetime(TimeZone::system())
        .checked_sub(span)
        .ok()?;
    Some(before.timestamp().as_second())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The 22nd of December 2026 at noon, a Tuesday.
    const NOW: i64 = 1_797_940_800;
    const DAY: i64 = 86_400;

    #[test]
    fn days_weeks_and_months_follow_each_other() {
        assert_eq!(day(NOW + DAY), day(NOW) + 1);
        assert_eq!(week(NOW - DAY), week(NOW), "Monday");
        assert_eq!(week(NOW - 2 * DAY), week(NOW) - 1, "Sunday");
        assert_eq!(month(NOW - 21 * DAY), month(NOW));
        assert_eq!(month(NOW - 22 * DAY), month(NOW) - 1);
        assert_eq!(day(i64::MAX), i64::MAX / DAY, "a damaged date");
    }

    #[test]
    fn a_span_or_a_day_is_understood_and_nothing_else() {
        let days = |text: &str| since(text, NOW).map(|at| day(NOW) - day(at));
        assert_eq!(days("7d"), Some(7));
        assert_eq!(days("2w"), Some(14));
        assert_eq!(days("1m"), Some(30));
        assert_eq!(days("1y"), Some(365));
        assert_eq!(days("2026-12-01"), Some(21));
        for text in [
            "",
            "d",
            "7",
            "0d",
            "-3d",
            "7 d",
            "é",
            "7é",
            "99999999999d",
            "999999y",
        ] {
            assert_eq!(since(text, NOW), None, "{text}");
        }
    }
}
