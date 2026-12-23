//! `gigas measure`, which the timer starts: reads the places that the user
//! chose, and warns when it is worth it.

use super::{End, data};
use crate::engine::measure::{self, Log, Untold};
use crate::engine::warning::{self, Warning};
use crate::i18n::{self, t};
use crate::{logging, preferences, wording};
use std::path::Path;
use std::time::{Duration, Instant};

/// A timer that was late starts with the session, sometimes before what shows
/// notifications: it gets five minutes.
const TRIES: usize = 11;
const BETWEEN_TRIES: Duration = Duration::from_secs(30);

pub(super) fn run() -> End {
    logging::init_without_a_file();
    let Some(path) = preferences::file_path() else {
        tracing::error!("{}", t("no_home"));
        return End::Failed;
    };
    let prefs = match preferences::load(&path) {
        Ok(prefs) => prefs,
        // The folders to leave out would be read.
        Err(problem) => {
            tracing::error!("{}: {}", path.display(), problem.message());
            return End::Failed;
        }
    };
    i18n::set_locale(prefs.language.locale());
    let Some(data) = data() else {
        tracing::error!("{}", t("no_home"));
        return End::Failed;
    };
    if !prefs.daily.is_on() {
        tracing::info!("no place is measured");
        return End::Done;
    }

    let (now, started) = (wording::now(), Instant::now());
    let places = &prefs.daily.places;
    let outcomes = if prefs.left_out_lost {
        measure::none(places, t("measure_waits"))
    } else {
        let left_out: Vec<_> = prefs.left_out_paths().collect();
        measure::all(places, &left_out, &data, now)
    };
    for (place, outcome) in &outcomes {
        // The system's log keeps no name of what is in it.
        tracing::info!("{}: {}", place.display(), outcome.word());
    }
    let mut log = Log::load(&data);
    measure::write_down(&mut log, &outcomes, now, started);
    let has_failed = log
        .last
        .as_ref()
        .is_some_and(|last| last.date == now && !last.failed.is_empty());
    // Before the notification, which waits for its button.
    save(&log, &data);

    let news: Vec<_> = outcomes
        .iter()
        .filter_map(|(place, outcome)| measure::news_of(place, outcome))
        .collect();
    let warning = warning::decide(&news, prefs.daily.least_free, log.warned, now);
    if let Some(warning) = warning.filter(|_| prefs.daily.warns) {
        tell(&mut log, &data, &warning, now, show, || {
            std::thread::sleep(BETWEEN_TRIES);
        });
    }
    if has_failed { End::Failed } else { End::Done }
}

fn save(log: &Log, data: &Path) {
    if let Err(error) = log.save(data) {
        tracing::warn!("cannot write down what the measure did: {error}");
    }
}

/// Shows `warning` with `show`, which says when it is on screen: only then was
/// the user warned today. What could not be shown is written down for the
/// window.
fn tell(
    log: &mut Log,
    data: &Path,
    warning: &Warning,
    now: i64,
    show: impl Fn(&Warning, &mut dyn FnMut()) -> Result<(), String>,
    pause: impl Fn(),
) {
    let mut reason = String::new();
    for attempt in 0..TRIES {
        if attempt > 0 {
            pause();
        }
        let mut is_shown = false;
        let answer = show(warning, &mut || {
            is_shown = true;
            log.warned = Some(now);
            log.untold = None;
            save(log, data);
        });
        match answer {
            Ok(()) => return,
            Err(error) if is_shown => {
                tracing::warn!("the button of the notification: {error}");
                return;
            }
            Err(error) => reason = error,
        }
    }
    tracing::warn!("no notification: {reason}");
    log.untold = Some(Untold {
        date: now,
        title: warning.title.clone(),
        reason,
    });
    save(log, data);
}

#[cfg(target_os = "linux")]
fn show(warning: &Warning, on_shown: &mut dyn FnMut()) -> Result<(), String> {
    // The window that the button opens gets the same session as this program.
    crate::engine::notification::show(warning, crate::has_display(), on_shown)
}

/// Nothing starts the measure there, and nobody waits for a notification.
#[cfg(not(target_os = "linux"))]
fn show(warning: &Warning, on_shown: &mut dyn FnMut()) -> Result<(), String> {
    on_shown();
    tracing::warn!("{}: {}", warning.title, warning.body);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::preferences::tests::Folder;
    use std::cell::Cell;

    const NOW: i64 = 1_797_940_800;

    fn warning() -> Warning {
        Warning {
            title: "films a pris 21 Gio".into(),
            body: String::new(),
            place: "/home/ada".into(),
            folder: Some("/home/ada/films".into()),
        }
    }

    #[test]
    fn a_warning_that_nobody_saw_is_not_told() {
        let folder = Folder::new("measure-untold");
        let mut log = Log::default();
        let pauses = Cell::new(0);
        let nobody = |_: &Warning, _: &mut dyn FnMut()| Err("no bus".to_string());
        let pause = || pauses.set(pauses.get() + 1);
        tell(&mut log, &folder.0, &warning(), NOW, nobody, pause);
        assert_eq!(pauses.get(), TRIES - 1);
        let read = Log::load(&folder.0);
        assert_eq!(read.warned, None, "the next one is told");
        let untold = read.untold.unwrap();
        assert_eq!(untold.title, warning().title);
        assert_eq!((untold.date, &*untold.reason), (NOW, "no bus"));
    }

    #[test]
    fn a_service_that_comes_late_shows_it_once() {
        let folder = Folder::new("measure-late");
        let mut log = Log {
            untold: Some(Untold {
                date: NOW - 86_400,
                title: String::new(),
                reason: String::new(),
            }),
            ..Log::default()
        };
        let calls = Cell::new(0);
        let late = |_: &Warning, on_shown: &mut dyn FnMut()| {
            calls.set(calls.get() + 1);
            if calls.get() < 3 {
                return Err("not there yet".to_string());
            }
            on_shown();
            // The user knows before anybody presses the button.
            assert_eq!(Log::load(&folder.0).warned, Some(NOW));
            Err("systemd-run failed".to_string())
        };
        tell(&mut log, &folder.0, &warning(), NOW, late, || ());
        assert_eq!(calls.get(), 3);
        assert_eq!((log.warned, log.untold), (Some(NOW), None));
    }
}
