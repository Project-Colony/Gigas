//! Where the user has been: back and forward, and the way up from an analysis to its
//! disk, then to the computer.

use super::explorer::{Explorer, Stage};
use super::{App, Message, Screen, Side};
use crate::engine::disks::Disk;
use iced::Task;
use std::path::{Path, PathBuf};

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

impl App {
    /// What is on screen. `None` when it is nothing to come back to.
    pub(super) fn view_now(&self) -> Option<View> {
        match &self.screen {
            Screen::Start => Some(match &self.above {
                Some(disk) => View::Disk(disk.clone()),
                None => View::Computer,
            }),
            Screen::Ready(explorer) => {
                let tree = explorer.tree();
                Some(View::Folder {
                    root: tree.path(tree.root()),
                    folder: tree.path(explorer.folder()),
                    stage: explorer.stage,
                })
            }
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
                return self.follow_table();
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
                if self
                    .analysis_at_hand()
                    .is_none_or(|explorer| !is_it(explorer))
                {
                    return;
                }
                self.go_down();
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

    /// The disk that the analysis is a part of. `None` for a whole disk.
    pub fn disk_around(&self, explorer: &Explorer) -> Option<&Disk> {
        let root = &explorer.report().request.root;
        let disk = disk_of(self.disks.as_deref()?, root)?;
        (disk.root != *root && disk.space.is_some()).then_some(disk)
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
        // What is read again is about what is no longer on screen.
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
