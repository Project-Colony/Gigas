//! Where the user has been: back and forward, and the way up from an analysis to its
//! disk, then to the computer.

use super::explorer::{Explorer, Stage};
use super::{App, Message, Screen, Side};
use crate::engine::disks::Disk;
use crate::engine::scan::Request;
use crate::i18n::t_with;
use crate::ui::focus;
use crate::wording;
use iced::Task;
use std::path::{Path, PathBuf};

/// The field of the path at the top, while it is written in.
pub const PATH_FIELD: &str = "path";

/// A place that the user can come back to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum View {
    /// Every disk.
    Computer,
    /// The disk around the analysis.
    Disk(PathBuf),
    Folder {
        root: PathBuf,
        folder: PathBuf,
        stage: Stage,
    },
}

#[derive(Debug, Default)]
pub struct Views {
    back: Vec<View>,
    ahead: Vec<View>,
    /// How many times the user went back or forward.
    pub walks: u64,
}

impl Views {
    /// The user left `view` for another one.
    pub fn leave(&mut self, view: View) {
        /// Nobody goes back further.
        const MOST: usize = 200;
        self.ahead.clear();
        self.back.push(view);
        if self.back.len() > MOST {
            self.back.remove(0);
        }
    }

    /// Whether there is somewhere to go back, or forward.
    pub fn can_walk(&self, forward: bool) -> bool {
        if forward {
            !self.ahead.is_empty()
        } else {
            !self.back.is_empty()
        }
    }

    pub fn forget(&mut self) {
        self.back.clear();
        self.ahead.clear();
    }

    fn step(&mut self, forward: bool) -> Option<View> {
        if forward {
            self.ahead.pop()
        } else {
            self.back.pop()
        }
    }

    fn came_from(&mut self, view: View, forward: bool) {
        if forward {
            self.back.push(view);
        } else {
            self.ahead.push(view);
        }
    }
}

impl View {
    pub fn of(explorer: &Explorer) -> Self {
        let tree = explorer.tree();
        Self::Folder {
            root: tree.path(tree.root()),
            folder: tree.path(explorer.folder()),
            stage: explorer.stage,
        }
    }
}

impl App {
    /// What is on screen. `None` when it is nothing to come back to.
    pub(super) fn view_now(&self) -> Option<View> {
        match &self.screen {
            Screen::Start => Some(match &self.above {
                Some(disk) => View::Disk(disk.clone()),
                None => View::Computer,
            }),
            Screen::Ready(explorer) => Some(View::of(explorer)),
            Screen::Reading(_) | Screen::Failed { .. } => None,
        }
    }

    /// Back or forward, over the places that are no longer there.
    pub(super) fn walk(&mut self, forward: bool) -> Task<Message> {
        if self.is_asking() || self.preferences_open {
            return Task::none();
        }
        let Some(now) = self.view_now() else {
            return Task::none();
        };
        self.views.walks += 1;
        while let Some(view) = self.views.step(forward) {
            self.go_to_view(&view);
            if self.view_now().is_some_and(|there| there != now) {
                self.views.came_from(now, forward);
                self.table_offset = 0.0;
                return Task::batch([self.follow_table(), self.look_at_the_disk()]);
            }
        }
        Task::none()
    }

    fn go_to_view(&mut self, view: &View) {
        match view {
            View::Computer => self.go_above(None),
            View::Disk(disk) => self.go_above(Some(disk.clone())),
            View::Folder {
                root,
                folder,
                stage,
            } => {
                let is_it = |explorer: &Explorer| {
                    let tree = explorer.tree();
                    tree.path(tree.root()) == *root
                };
                if self.analysis_at_hand().is_some_and(is_it) {
                    self.go_down();
                } else if self.other().is_some_and(is_it) {
                    self.go_to_other();
                } else {
                    return;
                }
                self.explore(|explorer| {
                    explorer.show(*stage);
                    if let Some(node) = explorer.tree().find(folder) {
                        explorer.visit(node);
                    }
                });
            }
        }
    }

    /// The analysis on screen, or the one below the disks.
    /// Whether Back, or Forward, leads somewhere.
    pub fn can_walk(&self, forward: bool) -> bool {
        self.views.can_walk(forward)
    }

    pub fn analysis_at_hand(&self) -> Option<&Explorer> {
        match &self.screen {
            Screen::Ready(explorer) => Some(explorer),
            _ => self.below.as_deref(),
        }
    }

    pub(super) fn analysis_at_hand_mut(&mut self) -> Option<&mut Explorer> {
        match &mut self.screen {
            Screen::Ready(explorer) => Some(explorer),
            _ => self.below.as_deref_mut(),
        }
    }

    /// The analysis of another place that was on screen before this one.
    pub fn other(&self) -> Option<&Explorer> {
        self.other.as_deref()
    }

    /// Every analysis that is in memory.
    pub(super) fn analyses_mut(&mut self) -> impl Iterator<Item = &mut Box<Explorer>> {
        let known = match &mut self.screen {
            Screen::Ready(explorer) => Some(explorer),
            Screen::Reading(reading) => reading.before.as_mut(),
            Screen::Start | Screen::Failed { .. } => self.below.as_mut(),
        };
        known.into_iter().chain(&mut self.other)
    }

    /// The other analysis takes the place of this one, which stays at hand.
    pub(super) fn go_to_other(&mut self) {
        if self.other.is_none() || self.is_moving() {
            return;
        }
        self.go_above(None);
        std::mem::swap(&mut self.below, &mut self.other);
        self.go_down();
    }

    /// The disk that the analysis is a part of. `None` for a whole disk.
    pub fn disk_around(&self, explorer: &Explorer) -> Option<&Disk> {
        let root = &explorer.report().request.root;
        let disk = disk_of(self.disks.as_deref()?, root)?;
        (disk.root != *root && disk.space.is_some()).then_some(disk)
    }

    /// The disk that holds `path`.
    pub fn disk_holding(&self, path: &Path) -> Option<&Disk> {
        disk_of(self.disks.as_deref()?, path)
    }

    /// The disk on screen, above the analysis.
    pub fn disk_above(&self) -> Option<&Disk> {
        let above = self.above.as_ref()?;
        self.disks.as_ref()?.iter().find(|disk| disk.root == *above)
    }

    /// Leaves the analysis for what is above it, and keeps it at hand.
    pub(super) fn go_above(&mut self, disk: Option<PathBuf>) {
        if let Screen::Ready(_) = &self.screen {
            let Screen::Ready(explorer) = std::mem::replace(&mut self.screen, Screen::Start) else {
                return;
            };
            self.below = Some(explorer);
            if let Some(explorer) = &mut self.below {
                explorer.back_to_today();
            }
            self.waiting.detach();
        }
        // What is still to be read waits with its analysis.
        self.again = None;
        self.finder = None;
        self.screen = Screen::Start;
        self.above = disk;
        self.side = Side::About;
        self.side_offset = 0.0;
        self.menu = None;
        self.carried = None;
    }

    /// Up from the top of the analysis, or from its disk.
    pub(super) fn go_up_from_the_top(&mut self) -> Task<Message> {
        let disk = match &self.screen {
            Screen::Ready(explorer) => self.disk_around(explorer).map(|disk| disk.root.clone()),
            _ => None,
        };
        self.go_above(disk);
        self.list_disks()
    }

    /// Back to the analysis below the disks.
    pub(super) fn go_down(&mut self) {
        if let Some(explorer) = self.below.take() {
            self.screen = Screen::Ready(explorer);
            self.above = None;
            self.side = Side::About;
            self.side_offset = 0.0;
            self.rebind_waiting();
        }
    }
}

/// The disk that holds `path`: the one with the longest way in common.
fn disk_of<'a>(disks: &'a [Disk], path: &Path) -> Option<&'a Disk> {
    let depth = |place: &PathBuf| place.components().count();
    let nearest = |disk: &&Disk| {
        let tops = std::iter::once(&disk.root).chain(&disk.parts);
        tops.filter(|top| path.starts_with(top)).map(depth).max()
    };
    let around = disks.iter().filter(|disk| nearest(disk).is_some());
    around.max_by_key(nearest)
}

impl App {
    /// Ctrl+L: the path at the top becomes a field, with the folder on screen in it.
    pub(super) fn edit_path(&mut self) -> Task<Message> {
        if self.is_asking() || self.preferences_open {
            return Task::none();
        }
        let path = match &self.screen {
            Screen::Ready(explorer) => explorer.tree().path(explorer.folder()),
            Screen::Failed { request, .. } => request.root.clone(),
            Screen::Reading(reading) => reading.request.root.clone(),
            Screen::Start => self
                .places
                .as_ref()
                .map(|places| places.home.clone())
                .unwrap_or_default(),
        };
        self.path_typed = Some(wording::visible(&path));
        focus::on(PATH_FIELD)
    }

    /// Enter in the field of the path: that folder when the analysis holds it, else
    /// an analysis of it, as `gigas FOLDER` does.
    pub(super) fn go_to_path(&mut self) -> Task<Message> {
        let Some(typed) = self.path_typed.take() else {
            return Task::none();
        };
        let typed = typed.trim().to_string();
        if typed.is_empty() {
            return Task::none();
        }
        let home = self.places.as_ref().map(|places| places.home.clone());
        let path = match (typed.strip_prefix('~'), home) {
            (Some(rest), Some(home)) if rest.is_empty() || rest.starts_with(['/', '\\']) => {
                home.join(rest.trim_start_matches(['/', '\\']))
            }
            _ => PathBuf::from(&typed),
        };
        if let Screen::Ready(explorer) = &self.screen
            && let Some(node) = explorer.tree().find(&path)
        {
            if explorer.tree().node(node).is_folder() {
                self.explore(|explorer| explorer.visit(node));
                return self.follow_table();
            }
            return self.act(Message::GoTo(node));
        }
        if path.is_absolute() && path.is_dir() {
            return self.act(Message::Analyse(Request::folder(path)));
        }
        self.fail(t_with("path_not_found", &[("path", &typed)]));
        Task::none()
    }
}
