//! `gigas status`: what is kept, what is measured every day, and how it went.

use super::output::{self, Said, about, date};
use super::{End, JSON_VERSION};
use crate::engine::disks;
use crate::engine::history::{Author, History, every_history};
use crate::engine::measure::Log;
use crate::engine::schedule::{Schedule, TimerState};
use crate::i18n::{t, t_with};
use crate::preferences::Prefs;
use crate::wording;
use serde_json::{Value, json};
use std::path::Path;

pub fn run(data: &Path, prefs: &Prefs, json: bool) -> Said {
    let timer = Schedule::of_user().map_or(TimerState::Unsupported, |schedule| schedule.state());
    let histories = every_history(&data.join("history"));
    let log = Log::load(data);
    if json {
        Said::json(&as_json(&histories, prefs, timer, &log), End::Done)
    } else {
        Said::done(as_text(&histories, prefs, timer, &log).replace('\u{a0}', " "))
    }
}

fn name_of(timer: TimerState) -> &'static str {
    match timer {
        TimerState::Active => "active",
        TimerState::Stopped => "stopped",
        TimerState::Outdated => "outdated",
        TimerState::Missing => "missing",
        TimerState::Unsupported => "unsupported",
    }
}

fn is_measured(prefs: &Prefs, history: &History) -> bool {
    let mut places = prefs.daily.measured().iter();
    places.any(|place| place.root == history.root())
}

fn as_json(histories: &[History], prefs: &Prefs, timer: TimerState, log: &Log) -> Value {
    let places = histories.iter().map(|history| {
        let last = history.columns().last();
        let size = history.size_at(history.root(), history.columns().len().saturating_sub(1));
        let space = disks::space(history.root());
        about(
            history.root(),
            json!({
                "analyses": history.columns().len(),
                "last": last.map(|column| date(column.date)),
                "last_by": last.map(|column| column.by),
                "size": size,
                "disk_free": space.map(|space| space.free),
                "disk_total": space.map(|space| space.total),
                "measured_daily": is_measured(prefs, history),
            }),
        )
    });
    let last = log.last.as_ref().map(|run| {
        let failed = run.failed.iter();
        let failed = failed.map(|one| about(&one.place, json!({ "reason": one.reason })));
        json!({
            "date": date(run.date),
            "seconds": run.seconds,
            "measured": run.measured,
            "failed": failed.collect::<Vec<_>>(),
        })
    });
    let untold = log.untold.as_ref().map(|untold| {
        json!({
            "date": date(untold.date),
            "warning": untold.title,
            "reason": untold.reason,
        })
    });
    json!({
        "version": JSON_VERSION,
        "places": places.collect::<Vec<_>>(),
        "daily_measure": {
            "places": output::paths(prefs.daily.measured().iter().map(|place| place.root.as_path())),
            "timer": name_of(timer),
            "last": last,
            "nothing_to_do": log.skipped.map(date),
            "warning_not_shown": untold,
        },
    })
}

fn as_text(histories: &[History], prefs: &Prefs, timer: TimerState, log: &Log) -> String {
    let now = wording::now();
    let mut lines = Vec::new();
    if histories.is_empty() {
        lines.push(t("status_nothing").to_string());
    }
    for history in histories {
        lines.push(wording::visible(history.root()));
        if let Some(last) = history.columns().last() {
            let key = match last.by {
                Author::Window => "status_last_window",
                Author::Timer => "status_last_timer",
            };
            let day = wording::day(last.date, now);
            let time = wording::clock(last.date);
            lines.push(format!(
                "  {}",
                t_with(key, &[("day", &day), ("time", &time)])
            ));
        }
        if let Some(space) = disks::space(history.root()) {
            let (free, total) = (wording::size(space.free), wording::size(space.total));
            let line = t_with("status_free", &[("free", &free), ("total", &total)]);
            lines.push(format!("  {line}"));
        }
    }
    lines.push(String::new());
    lines.push(daily_state(prefs, timer).to_string());
    lines.extend(last_run(log, now));
    lines.join("\n")
}

/// Whether the daily measure is on, and whether it works.
pub fn daily_state(prefs: &Prefs, timer: TimerState) -> &'static str {
    t(match (prefs.daily.is_on(), timer) {
        (false, _) => "daily_off",
        (true, TimerState::Active) => "daily_on",
        (true, TimerState::Unsupported) => "daily_unsupported",
        (true, _) => "daily_broken",
    })
}

/// How the last measure went, one sentence per line.
pub fn last_run(log: &Log, now: i64) -> Vec<String> {
    let at = |date| (wording::day(date, now), wording::clock(date));
    let mut lines = Vec::new();
    if let Some(run) = &log.last {
        let (day, time) = at(run.date);
        let took = wording::lasted(run.seconds);
        let said = [("day", &*day), ("time", &*time), ("took", &*took)];
        lines.push(t_with("daily_last", &said));
        lines.extend(run.failed.iter().map(|failure| {
            let place = wording::visible(&failure.place);
            t_with(
                "daily_failed",
                &[("path", &place), ("reason", &failure.reason)],
            )
        }));
    }
    if let Some(skipped) = log.skipped {
        let (day, time) = at(skipped);
        lines.push(t_with("daily_skipped", &[("day", &day), ("time", &time)]));
    }
    if let Some(untold) = &log.untold {
        let (day, time) = at(untold.date);
        lines.push(t_with(
            "daily_untold",
            &[
                ("day", &day),
                ("time", &time),
                ("warning", &untold.title),
                ("error", &untold.reason),
            ],
        ));
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::demo::with_globals;
    use crate::engine::history::{Missing, tests::nested};
    use crate::engine::measure::{Failure, Place, Run, Untold};
    use crate::engine::scan::Request;

    #[test]
    fn the_state_is_told_as_text_and_as_json() {
        with_globals(|| {
            let request = Request::folder("/home/ada");
            let mut history = History::new(&request);
            let tree = nested(&[("a", 1 << 30)]);
            let now = wording::now();
            history.record(&tree, now - 86_400, Author::Timer, Missing::default());
            let mut prefs = Prefs::default();
            prefs.daily.places.push(Place::of(&request));
            let log = Log {
                last: Some(Run {
                    date: now - 86_400,
                    seconds: 75,
                    measured: 0,
                    failed: vec![Failure {
                        place: "/mnt/away".into(),
                        reason: "Parti.".into(),
                    }],
                }),
                skipped: Some(now),
                warned: None,
                untold: Some(Untold {
                    date: now,
                    title: "films a pris 21 Gio".into(),
                    reason: "no bus".into(),
                }),
            };
            let json = as_json(
                std::slice::from_ref(&history),
                &prefs,
                TimerState::Active,
                &log,
            );
            assert_eq!(json["places"][0]["size"], 1_u64 << 30);
            assert_eq!(json["places"][0]["last_by"], "timer");
            assert_eq!(json["places"][0]["measured_daily"], true);
            assert_eq!(json["daily_measure"]["timer"], "active");
            assert_eq!(json["daily_measure"]["last"]["seconds"], 75);
            assert_eq!(
                json["daily_measure"]["warning_not_shown"]["reason"],
                "no bus"
            );

            // The switch is off, and the place stays on the list.
            let mut off = prefs.clone();
            off.daily.stopped = true;
            let json = as_json(
                std::slice::from_ref(&history),
                &off,
                TimerState::Active,
                &log,
            );
            assert_eq!(json["places"][0]["measured_daily"], false);
            assert_eq!(json["daily_measure"]["places"], json!([]));
            assert_eq!(daily_state(&off, TimerState::Missing), t("daily_off"));

            let text = as_text(&[history], &prefs, TimerState::Outdated, &log);
            for part in [
                "/home/ada",
                "hier",
                "/mnt/away",
                "Parti.",
                "films a pris 21 Gio",
                "no bus",
                t("daily_broken"),
            ] {
                assert!(text.contains(part), "{part} in {text}");
            }
            let nothing = as_text(&[], &Prefs::default(), TimerState::Missing, &Log::default());
            assert!(nothing.contains(t("status_nothing")) && nothing.contains(t("daily_off")));
        });
    }
}
