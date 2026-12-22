//! Sizes, numbers and dates, written the way each language writes them.

use crate::i18n::{Locale, locale, t, t_with};
use jiff::Timestamp;
use jiff::civil::Date;
use jiff::tz::TimeZone;
use std::time::SystemTime;

/// A size as an amount and its unit, in steps of 1024: `187` and `Gio`.
pub fn amount(bytes: u64) -> (String, &'static str) {
    let mut value = bytes as f64;
    let mut unit = "";
    for name in t("size_units").split(' ') {
        unit = name;
        // What would be written "1000" goes to the next unit.
        if value < 999.5 {
            break;
        }
        value /= 1024.0;
    }
    let text = if value < 9.95 && bytes >= 1000 {
        let text = format!("{value:.1}");
        text.strip_suffix(".0").map_or(text.clone(), str::to_string)
    } else {
        format!("{value:.0}")
    };
    let text = match locale() {
        Locale::Fr => text.replace('.', ","),
        Locale::En => text,
    };
    (text, unit)
}

/// `187 Gio`, on one line.
pub fn size(bytes: u64) -> String {
    let (amount, unit) = amount(bytes);
    format!("{amount}\u{a0}{unit}")
}

/// `2 104` in French, `2,104` in English.
pub fn number(value: u64) -> String {
    let digits = value.to_string();
    let separator = match locale() {
        Locale::Fr => '\u{a0}',
        Locale::En => ',',
    };
    let mut text = String::new();
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            text.push(separator);
        }
        text.push(digit);
    }
    text
}

/// A number in a sentence, from the keys `<key>_one` and `<key>_many`. French
/// has a singular for zero, English does not.
pub fn count(key: &str, value: u64) -> String {
    let one = match locale() {
        Locale::Fr => value < 2,
        Locale::En => value == 1,
    };
    let key = format!("{key}_{}", if one { "one" } else { "many" });
    t_with(&key, &[("n", &number(value))])
}

/// The same, with the numbers up to twelve in letters.
fn count_in_words(key: &str, value: u64) -> String {
    let word = usize::try_from(value)
        .ok()
        .and_then(|value| t("small_numbers").split(' ').nth(value));
    let digits = number(value);
    count(key, value).replacen(&digits, word.unwrap_or(&digits), 1)
}

pub fn now() -> i64 {
    seconds(SystemTime::now())
}

/// A date of the file system, in seconds since 1970.
pub fn seconds(date: SystemTime) -> i64 {
    match date.duration_since(SystemTime::UNIX_EPOCH) {
        Ok(after) => after.as_secs().cast_signed(),
        Err(before) => -before.duration().as_secs().cast_signed(),
    }
}

/// `None` for a date that no calendar has, from a damaged file.
fn date(at: i64) -> Option<Date> {
    let at = Timestamp::from_second(at).ok()?;
    Some(at.to_zoned_datetime(TimeZone::system()).date())
}

fn days_between(from: Date, to: Date) -> i64 {
    to.duration_since(from).as_hours().div_euclid(24)
}

/// `1er décembre`, `hier` or `aujourd’hui`, with the year when it is another
/// one.
pub fn day(at: i64, now: i64) -> String {
    let (Some(date), Some(today)) = (date(at), date(now)) else {
        return t("unknown_date").to_string();
    };
    match days_between(date, today) {
        0 => return t("today").to_string(),
        1 => return t("yesterday").to_string(),
        _ => {}
    }
    let number = match (locale(), date.day()) {
        (Locale::Fr, 1) => "1er".to_string(),
        (_, day) => day.to_string(),
    };
    let month = t("months")
        .split(' ')
        .nth(usize::from(date.month().unsigned_abs()) - 1)
        .unwrap_or_default();
    if date.year() == today.year() {
        format!("{number} {month}")
    } else {
        format!("{number} {month} {}", date.year())
    }
}

/// `aujourd’hui`, `hier`, `il y a 3 mois`.
pub fn ago(at: i64, now: i64) -> String {
    let (Some(date), Some(today)) = (date(at), date(now)) else {
        return t("unknown_date").to_string();
    };
    match days_between(date, today) {
        // A date to come is from a clock that was wrong.
        ..0 => day(at, now),
        0 => t("today").to_string(),
        1 => t("yesterday").to_string(),
        days @ 2..61 => count("days_ago", days.unsigned_abs()),
        days @ 61..730 => count("months_ago", days.unsigned_abs() / 30),
        days => count("years_ago", days.unsigned_abs() / 365),
    }
}

/// How long something took: `en trois semaines`.
pub fn within(from: i64, to: i64) -> String {
    const HOUR: u64 = 3600;
    const DAY: u64 = 24 * HOUR;
    let seconds = (to - from).max(0).unsigned_abs();
    let rounded = |unit: u64| (seconds + unit / 2) / unit;
    match seconds {
        ..5400 => count_in_words("within_minutes", (seconds / 60).max(1)),
        5400..129_600 => count_in_words("within_hours", rounded(HOUR)),
        129_600..1_123_200 => count_in_words("within_days", rounded(DAY)),
        1_123_200..5_184_000 => count_in_words("within_weeks", rounded(7 * DAY)),
        _ => count_in_words("within_months", rounded(30 * DAY)),
    }
}

/// `14 h 05`.
pub fn clock(at: i64) -> String {
    let Ok(at) = Timestamp::from_second(at) else {
        return t("unknown_date").to_string();
    };
    let at = at.to_zoned_datetime(TimeZone::system());
    match locale() {
        Locale::Fr => format!("{}\u{a0}h\u{a0}{:02}", at.hour(), at.minute()),
        Locale::En => format!("{}:{:02}", at.hour(), at.minute()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::demo::with_globals;
    use crate::i18n::set_locale;

    const GIB: u64 = 1 << 30;
    const DAY: i64 = 86_400;

    #[test]
    fn sizes_and_numbers_follow_the_language() {
        with_globals(|| {
            set_locale(Locale::Fr);
            assert_eq!(size(187 * GIB), "187\u{a0}Gio");
            assert_eq!(size(GIB * 42 / 10), "4,2\u{a0}Gio");
            assert_eq!(size(4 * GIB), "4\u{a0}Gio");
            assert_eq!(size(1000 * GIB), "1\u{a0}Tio");
            assert_eq!(size(512), "512\u{a0}o");
            assert_eq!(size(u64::MAX), "16384\u{a0}Tio");
            assert_eq!(number(1_234_567), "1\u{a0}234\u{a0}567");
            assert_eq!(count("files", 0), "0 fichier");

            set_locale(Locale::En);
            assert_eq!(size(GIB * 42 / 10), "4.2\u{a0}GiB");
            assert_eq!(number(1_234_567), "1,234,567");
            assert_eq!(count("files", 0), "0 files");
            assert_eq!(count("files", 1), "1 file");
        });
    }

    #[test]
    fn dates_and_spans_are_said_the_way_people_say_them() {
        with_globals(|| {
            set_locale(Locale::Fr);
            // The 22nd of December 2026 at noon, in every time zone.
            let now = 1_797_940_800;
            assert_eq!(day(now, now), "aujourd’hui");
            assert_eq!(day(now - DAY, now), "hier");
            assert_eq!(day(now - 21 * DAY, now), "1er décembre");
            assert_eq!(day(now - 365 * DAY, now), "22 décembre 2025");
            assert_eq!(ago(now - 9 * DAY, now), "il y a 9 jours");
            assert_eq!(ago(now - 90 * DAY, now), "il y a 3 mois");
            assert_eq!(ago(now - 900 * DAY, now), "il y a 2 ans");
            assert_eq!(within(now - 21 * DAY, now), "en trois semaines");
            assert_eq!(within(now - DAY, now), "en 24 heures");
            assert_eq!(within(now - 3600, now), "en 60 minutes");
            assert_eq!(within(now, now), "en une minute");
            assert_eq!(within(now - 200 * DAY, now), "en sept mois");
            assert_eq!(day(i64::MAX, now), "date inconnue");
        });
    }
}
