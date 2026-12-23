//! When a measure is worth a notification: once a day at most, or nobody reads
//! them any more.

use super::calendar::day;
use super::disks::Space;
use crate::i18n::t_with;
use crate::wording;
use std::path::{Path, PathBuf};

/// A folder that took more than this since the measure before is told.
pub const LARGE_GAIN: u64 = 20 * 1024 * 1024 * 1024;

/// What a measure found in one place.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct News {
    pub place: PathBuf,
    /// Of its disk.
    pub space: Option<Space>,
    /// The folder that took the most since the measure before.
    pub gain: Option<(PathBuf, u64)>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Warning {
    pub title: String,
    pub body: String,
    /// What its button opens: a place, and a folder in it.
    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    pub place: PathBuf,
    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    pub folder: Option<PathBuf>,
}

/// Whether so little is free that it has to be told. `limit` is what the user
/// chose; a fifth of a small disk is enough for that disk.
fn is_low(space: Space, limit: u64) -> bool {
    space.free < limit.min(space.total / 5)
}

/// What to tell after a measure, given when the user was last told something.
/// `limit` is the free space that is too little.
pub fn decide(news: &[News], limit: u64, warned: Option<i64>, now: i64) -> Option<Warning> {
    // A date to come is from a clock that was wrong.
    if warned.is_some_and(|warned| warned <= now && day(warned) == day(now)) {
        return None;
    }
    let low = |news: &News| news.space.is_some_and(|space| is_low(space, limit));
    let grew = |news: &News| news.gain.as_ref().map_or(0, |(_, gain)| *gain);
    let worst = news
        .iter()
        .filter(|news| low(news) || grew(news) > LARGE_GAIN)
        .max_by_key(|news| (low(news), grew(news)))?;

    let free = worst.space.map(|space| wording::size(space.free));
    let free = free.as_deref().unwrap_or("?");
    let limit = wording::size(limit);
    let low = low(worst);
    let body = t_with(
        if low { "warning_low" } else { "warning_left" },
        &[("free", free), ("limit", &limit)],
    );
    // The name is in the title: some desktops read the body as HTML.
    let title = match &worst.gain {
        Some((folder, gain)) => t_with(
            "warning_grew",
            &[("name", &name(folder)), ("size", &wording::size(*gain))],
        ),
        None => t_with("warning_full", &[("free", free)]),
    };
    Some(Warning {
        title,
        body,
        place: worst.place.clone(),
        folder: worst.gain.as_ref().map(|(folder, _)| folder.clone()),
    })
}

/// The name alone: a notification can be seen by anybody around.
fn name(folder: &Path) -> String {
    wording::visible(folder.file_name().unwrap_or(folder.as_os_str()))
}

#[cfg(test)]
mod tests {
    use super::*;

    const GIB: u64 = 1024 * 1024 * 1024;
    const DAY: i64 = 86_400;
    const NOW: i64 = 1_797_940_800;

    fn news(total: u64, free: u64, gain: Option<u64>) -> News {
        News {
            place: "/home/ada".into(),
            space: Some(Space {
                total: total * GIB,
                used: (total - free) * GIB,
                free: free * GIB,
            }),
            gain: gain.map(|gain| ("/home/ada/.cache/<b>secret".into(), gain * GIB)),
        }
    }

    fn told(news: News, warned: Option<i64>) -> Option<Warning> {
        decide(&[news], 50 * GIB, warned, NOW)
    }

    #[test]
    fn a_disk_that_fills_up_and_a_large_gain_are_told() {
        assert_eq!(told(news(930, 51, None), None), None);
        assert_eq!(told(news(930, 300, Some(20)), None), None, "exactly 20");
        let low = told(news(930, 49, None), None).unwrap();
        assert!(low.title.contains("49") && low.body.contains("50"));
        assert_eq!(low.folder, None);
        let grew = told(news(930, 300, Some(21)), None).unwrap();
        assert!(grew.title.contains("21") && grew.body.contains("300"));
        // A small disk is not low all its life.
        assert_eq!(told(news(120, 30, None), None), None);
        assert!(told(news(120, 23, None), None).is_some());
    }

    #[test]
    fn it_is_told_once_a_day_and_with_the_name_only() {
        let full = || news(930, 10, Some(5));
        assert_eq!(told(full(), Some(NOW - 60)), None);
        assert!(told(full(), Some(NOW - DAY)).is_some());
        assert!(told(full(), Some(NOW + DAY)).is_some(), "a wrong clock");
        let warning = told(full(), None).unwrap();
        assert!(warning.title.contains("<b>secret"));
        assert!(!warning.title.contains(".cache"), "the name, not its path");
        assert!(!warning.body.contains("secret"));
    }

    #[test]
    fn the_worst_of_several_places_is_told() {
        let mut other = news(1000, 20, None);
        other.place = "/mnt/films".into();
        let all = [news(930, 300, Some(90)), other];
        let warning = decide(&all, 50 * GIB, None, NOW).unwrap();
        assert_eq!(warning.place, Path::new("/mnt/films"));
    }
}
