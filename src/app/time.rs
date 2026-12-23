//! What is about time: a day of the past on screen, the day that today is
//! compared with, the folders that no longer count, and the daily measure.

use super::bin::Undo;
use super::explorer::{Explorer, Step};
use super::{App, Message, Screen};
use crate::cli::Opening;
use crate::engine::background;
use crate::engine::measure::{Log, Place};
use crate::engine::scan::Request;
use crate::engine::schedule::{Schedule, TimerState};
use crate::engine::tree::NodeId;
use crate::i18n::{t, t_with};
use crate::preferences::LeftOut;
use crate::wording;
use iced::Task;
use std::path::{Path, PathBuf};

/// What to do with the timer of the daily measure.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TimerWork {
    /// Installs it, or writes it again when the program moved.
    Install,
    Remove,
    Look,
}

/// The state of the timer after the work, and what went wrong.
pub type TimerAnswer = (TimerState, Option<String>);

/// What the window knows of the daily measure.
#[derive(Debug, Default)]
pub struct Daily {
    /// `None` until the system has answered.
    pub timer: Option<TimerState>,
    pub log: Log,
}

impl App {
    /// Whether the call-out asks for the daily measure: once, after a first
    /// analysis, where the system can do it.
    pub fn asks_for_daily(&self) -> bool {
        let can = !matches!(self.daily.timer, None | Some(TimerState::Unsupported));
        can && !self.prefs.daily.asked && !self.prefs.daily.is_on()
    }

    pub(super) fn travel(&mut self, change: impl FnOnce(&mut Explorer)) {
        if self.is_asking() {
            return;
        }
        self.explore_beside(change);
        self.menu = None;
        self.carried = None;
        self.table_offset = 0.0;
    }

    pub(super) fn travel_by(&mut self, step: Step) {
        self.travel(|explorer| explorer.travel_by(step));
    }

    /// Compares today with an analysis of the user's choice, or as usual.
    pub(super) fn compare_with(&mut self, column: Option<usize>) {
        self.travel(|explorer| explorer.compare_with(column));
    }

    /// The day that the user chose stays the same in the next analysis.
    pub(super) fn follow_comparison(&self, before: &Explorer, now: &mut Explorer) {
        let chosen = before.baseline().filter(|_| before.is_chosen_day());
        let columns = now.report().history.columns();
        let column = chosen.and_then(|since| columns.iter().position(|one| one.date == since.date));
        if column.is_some() {
            now.compare_with(column);
        }
    }

    /// Stops counting a folder, now and in every analysis to come.
    pub(super) fn do_not_count(&mut self, node: NodeId) -> Task<Message> {
        if self.is_asking() {
            return Task::none();
        }
        let Screen::Ready(explorer) = &self.screen else {
            return Task::none();
        };
        let tree = explorer.tree();
        if !tree.node(node).is_folder() || tree.parent(node).is_none() {
            return Task::none();
        }
        let path = tree.path(node);
        // With what was left out in it, which it takes the place of.
        let size = explorer.room_of(node);
        let name = wording::visible(tree.name(node));
        let inner = self.prefs.left_out.iter();
        let inner = inner.filter(|other| other.path.starts_with(&path) && other.path != path);
        let undo = Undo::LeaveOut(path.clone(), inner.cloned().collect());
        let left_out = LeftOut { path, size };
        self.edit(move |prefs| {
            // One that holds others takes their place.
            let list = &mut prefs.left_out;
            list.retain(|other| !other.path.starts_with(&left_out.path));
            list.push(left_out.clone());
        });
        self.again = None;
        self.explore(|explorer| explorer.leave_out(node));
        self.rebind_waiting();
        self.undo.push(undo);
        self.tell_with_undo(t_with("now_left_out", &[("name", &name)]))
    }

    /// Counts a folder again. Nobody knows what it holds now, so it is read.
    pub(super) fn count_again(&mut self, path: &Path) -> Task<Message> {
        let is_on_screen = self.is_left_out_on_screen(path);
        self.forget_left_out(path);
        if is_on_screen {
            self.read_again(vec![path.to_path_buf()], super::again::Told::Nothing)
        } else {
            Task::none()
        }
    }

    /// Takes back [`App::do_not_count`]: what was left out inside is again.
    pub(super) fn count_as_before(&mut self, path: &Path, inner: Vec<LeftOut>) -> Task<Message> {
        self.edit(move |prefs| {
            for one in &inner {
                if !prefs.left_out.contains(one) {
                    prefs.left_out.push(one.clone());
                }
            }
        });
        self.count_again(path)
    }

    fn is_left_out_on_screen(&self, path: &Path) -> bool {
        let Screen::Ready(explorer) = &self.screen else {
            return false;
        };
        let node = explorer.tree().find(path);
        node.is_some_and(|node| explorer.left_out().contains_key(&node))
    }

    pub(super) fn forget_left_out(&mut self, path: &Path) {
        let path = path.to_path_buf();
        self.edit(move |prefs| prefs.left_out.retain(|other| other.path != path));
    }

    /// The answer to the question of the call-out.
    pub(super) fn answer_daily(&mut self, yes: bool) -> Task<Message> {
        let place = match &self.screen {
            Screen::Ready(explorer) if yes => Some(Place::of(&explorer.report().request)),
            _ => None,
        };
        self.edit(move |prefs| {
            prefs.daily.asked = true;
            prefs.daily.places.extend(place.clone());
            prefs.daily.stopped = false;
        });
        if !yes {
            return Task::none();
        }
        let told = self.tell(t("daily_started").to_string());
        Task::batch([told, self.timer(TimerWork::Install)])
    }

    /// The switch in Preferences. The first time, it takes the place on screen, or
    /// the home folder.
    pub(super) fn switch_daily(&mut self) -> Task<Message> {
        if !self.prefs.daily.places.is_empty() {
            let stopped = !self.prefs.daily.stopped;
            self.edit(move |prefs| prefs.daily.stopped = stopped);
            return self.timer(if stopped {
                TimerWork::Remove
            } else {
                TimerWork::Install
            });
        }
        match self.place_to_measure() {
            Some(place) => self.measure_too(place),
            None => Task::none(),
        }
    }

    /// The place on screen, or the home folder.
    pub fn place_to_measure(&self) -> Option<Place> {
        match &self.screen {
            Screen::Ready(explorer) => Some(Place::of(&explorer.report().request)),
            _ => self.home(),
        }
    }

    pub fn home(&self) -> Option<Place> {
        let home = &self.places.as_ref()?.home;
        Some(Place::of(&Request::folder(home)))
    }

    pub(super) fn measure_too(&mut self, place: Place) -> Task<Message> {
        self.edit(move |prefs| {
            prefs.daily.asked = true;
            prefs.daily.stopped = false;
            if !prefs.daily.places.contains(&place) {
                prefs.daily.places.push(place.clone());
            }
        });
        self.timer(TimerWork::Install)
    }

    pub(super) fn measure_no_more(&mut self, place: Place) -> Task<Message> {
        self.edit(move |prefs| prefs.daily.places.retain(|other| *other != place));
        if self.prefs.daily.places.is_empty() {
            self.timer(TimerWork::Remove)
        } else {
            Task::none()
        }
    }

    /// Works on the timer away from the window: systemd may take its time.
    pub(super) fn timer(&self, work: TimerWork) -> Task<Message> {
        // The tests must not reach the systemd of whoever runs them.
        if cfg!(test) {
            return Task::none();
        }
        let work = background::run(move |send| send(work_on_the_timer(work)));
        Task::run(work, Message::TimerRead)
    }

    /// Keeps the timer in step with the preferences, at launch.
    pub(super) fn follow_timer(&self) -> Task<Message> {
        self.timer(if self.prefs.daily.is_on() {
            TimerWork::Install
        } else {
            TimerWork::Look
        })
    }

    pub(super) fn timer_read(&mut self, (state, problem): TimerAnswer) {
        self.daily.timer = Some(state);
        if let Some(problem) = problem {
            tracing::warn!("the timer of the daily measure: {problem}");
            self.fail(t_with("daily_timer_failed", &[("error", &problem)]));
        }
    }

    pub(super) fn read_daily_log(&mut self) {
        if let Some(data) = &self.data {
            self.daily.log = Log::load(data);
        }
    }

    /// Analyses the place that the command line names.
    pub(super) fn open(&mut self, opening: Opening) -> Task<Message> {
        self.opening = opening.show;
        let prefs = self.prefs.clone();
        // The list of the disks can take a moment.
        let request = background::run(move |send| {
            send(crate::cli::request_for(&opening.path, &prefs));
        });
        Task::run(request, Message::Analyse)
    }

    /// Goes to the folder that the command line names, or to the nearest one
    /// around it.
    pub(super) fn show_opening(&mut self, folder: Option<PathBuf>) {
        let Some(folder) = folder else {
            return;
        };
        self.explore(|explorer| {
            let tree = explorer.tree();
            let folder = crate::engine::places::real(&folder).unwrap_or(folder);
            let found = folder.ancestors().find_map(|folder| tree.find(folder));
            if let Some(node) = found {
                explorer.go_to(node);
            }
        });
    }
}

fn work_on_the_timer(work: TimerWork) -> TimerAnswer {
    let schedule = match Schedule::of_user() {
        Ok(schedule) => schedule,
        Err(error) => return (TimerState::Unsupported, Some(error.to_string())),
    };
    if schedule.state() == TimerState::Unsupported {
        return (TimerState::Unsupported, None);
    }
    let done = match work {
        TimerWork::Install => schedule.install(),
        TimerWork::Remove => schedule.remove(),
        TimerWork::Look => Ok(()),
    };
    (schedule.state(), done.err().map(|error| error.to_string()))
}
