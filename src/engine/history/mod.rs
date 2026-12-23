//! The sizes of the large folders at each analysis, which give their growth.
//!
//! Each analysed place has one file, with one column per analysis. The window
//! and the daily measure both add to it.

mod baseline;
mod file;
mod past;
#[cfg(test)]
pub mod tests;
mod thinning;

pub use baseline::{Baseline, Why};
pub use file::{Trouble, add, every_history, is_analysing, say_analysing};
pub use past::{Past, PastPart};

use super::scan::{Request, Scan};
use super::storage::stored_paths;
use super::trash;
use super::tree::{Kind, Tree};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

/// Smaller folders are not kept, unless they were larger once.
pub const RECORDED_SIZE: u64 = 100 * 1024 * 1024;

/// One place, analysed the same way each time.
#[derive(Debug, Clone, PartialEq)]
pub struct History {
    root: PathBuf,
    /// The other disks and subvolumes that were entered: with other ones, the
    /// sizes cannot be compared.
    enter: Vec<PathBuf>,
    /// One per analysis, in the order they were made.
    columns: Vec<Column>,
    folders: Vec<Series>,
    /// Where each folder is in `folders`.
    places: HashMap<PathBuf, usize>,
    /// Which of them are bins. What goes there is not a growth.
    bins: Vec<usize>,
}

/// One analysis.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Column {
    /// When it ended, in seconds since 1970.
    pub date: i64,
    pub by: Author,
    /// `None` when it comes from version 0.1.0, which did not write it down.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub missing: Option<Missing>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Author {
    /// Somebody looked at it.
    Window,
    /// The daily measure.
    Timer,
}

/// What an analysis does not count, although it is below its root.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Missing {
    #[serde(default, with = "stored_paths", skip_serializing_if = "Vec::is_empty")]
    pub left_out: Vec<PathBuf>,
    #[serde(default, with = "stored_paths", skip_serializing_if = "Vec::is_empty")]
    pub unreadable: Vec<PathBuf>,
}

impl Missing {
    pub fn of(request: &Request, scan: &Scan) -> Self {
        Self {
            left_out: request.leave_out.clone(),
            unreadable: scan.unreadable.keys().cloned().collect(),
        }
    }

    fn paths(&self) -> impl Iterator<Item = &PathBuf> {
        self.left_out.iter().chain(&self.unreadable)
    }
}

/// The sizes of one folder over time.
#[derive(Debug, Clone, PartialEq)]
struct Series {
    /// From the root, which is an empty path.
    path: PathBuf,
    /// The columns where its size became another one, and that size: zero once
    /// it is gone, `None` when it was not measured. Before the first of them it
    /// was not there, or under [`RECORDED_SIZE`].
    sizes: Vec<(u32, Option<u64>)>,
}

impl Series {
    fn at(&self, column: usize) -> Option<u64> {
        let after = self
            .sizes
            .partition_point(|(from, _)| *from as usize <= column);
        self.sizes[..after].last()?.1
    }

    fn push(&mut self, column: usize, size: Option<u64>) {
        if self.sizes.last().and_then(|(_, last)| *last) != size {
            let column = u32::try_from(column).expect("fewer than 4 billion analyses");
            self.sizes.push((column, size));
        }
    }
}

/// The size of a folder on a date.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Point {
    /// Which analysis it comes from.
    pub column: usize,
    /// In seconds since 1970.
    pub date: i64,
    pub size: u64,
    /// The folder was not measured by an analysis between the point before and
    /// this one.
    pub after_a_gap: bool,
}

/// What happened to a folder since the analysis it is compared with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Change {
    /// It takes this much more.
    Grown(u64),
    /// It is new, or it was under [`RECORDED_SIZE`], and takes this much. How much
    /// it took is not known.
    Appeared(u64),
    /// It takes this much less.
    Shrunk(u64),
    Same,
    /// Something in it, or around it, was only counted on one of the two dates.
    NotCompared,
}

impl History {
    /// An empty history.
    pub fn new(request: &Request) -> Self {
        let mut enter = request.enter.clone();
        enter.sort();
        Self {
            root: request.root.clone(),
            enter,
            columns: Vec::new(),
            folders: Vec::new(),
            places: HashMap::new(),
            bins: Vec::new(),
        }
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn columns(&self) -> &[Column] {
        &self.columns
    }

    fn index(&mut self) {
        self.places = self
            .folders
            .iter()
            .enumerate()
            .map(|(place, series)| (series.path.clone(), place))
            .collect();
        let folders = self.folders.iter().enumerate();
        self.bins = folders
            .filter(|(_, series)| trash::is_bin(&whole(&self.root, &series.path)))
            .map(|(place, _)| place)
            .collect();
    }

    /// Adds the analysis that ended at `date`, in seconds since 1970.
    pub fn record(&mut self, tree: &Tree, date: i64, by: Author, missing: Missing) {
        let column = self.columns.len();
        let mut seen = vec![false; self.folders.len()];
        let mut waiting = vec![(tree.root(), PathBuf::new())];
        while let Some((folder, path)) = waiting.pop() {
            let node = tree.node(folder);
            if !node.is_folder() || node.size < RECORDED_SIZE {
                continue;
            }
            waiting.extend(
                tree.children(folder)
                    .iter()
                    .map(|child| (*child, path.join(tree.name(*child)))),
            );
            let place = *self.places.entry(path.clone()).or_insert_with(|| {
                if trash::is_bin(&whole(&self.root, &path)) {
                    self.bins.push(self.folders.len());
                }
                let sizes = Vec::new();
                self.folders.push(Series { path, sizes });
                seen.push(false);
                self.folders.len() - 1
            });
            self.folders[place].push(column, Some(node.size));
            seen[place] = true;
        }
        let missing_paths: HashSet<&Path> = missing.paths().map(PathBuf::as_path).collect();
        // Those that were large once keep their real size.
        for (series, seen) in self.folders.iter_mut().zip(seen) {
            if !seen {
                let path = self.root.join(&series.path);
                series.push(column, size_now(tree, &path, &missing_paths));
            }
        }
        self.columns.push(Column {
            date,
            by,
            missing: Some(missing),
        });
        self.thin();
    }

    /// Puts what was read again since the last analysis in its place: today has one
    /// size. The file is left as it is, because nothing was measured as a whole.
    pub fn replace_last(&mut self, tree: &Tree, missing: Missing) {
        let Some(Column { date, by, .. }) = self.columns.pop() else {
            return;
        };
        let last = self.columns.len();
        for series in &mut self.folders {
            series.sizes.retain(|(column, _)| (*column as usize) < last);
        }
        self.record(tree, date, by, missing);
    }

    /// The known sizes of a folder, oldest first. `path` is whole. A clock that
    /// was wrong gives dates out of order, and dates after the last analysis:
    /// those have no place on a line of time.
    pub fn points(&self, path: &Path) -> Vec<Point> {
        let Some(series) = self.series_of(path) else {
            return Vec::new();
        };
        let mut points = Vec::new();
        let mut after_a_gap = false;
        for column in self.in_order() {
            if let Some(size) = series.at(column) {
                points.push(Point {
                    column,
                    date: self.columns[column].date,
                    size,
                    after_a_gap: after_a_gap && !points.is_empty(),
                });
                after_a_gap = false;
            } else {
                after_a_gap = true;
            }
        }
        points
    }

    /// The columns by date, without those that a wrong clock put in the future.
    fn in_order(&self) -> Vec<usize> {
        let last = self.columns.last().map_or(i64::MAX, |column| column.date);
        let mut order: Vec<_> = (0..self.columns.len())
            .filter(|column| self.columns[*column].date <= last)
            .collect();
        order.sort_by_key(|column| self.columns[*column].date);
        order
    }

    /// Whether a size of this folder was ever kept.
    pub fn knows(&self, path: &Path) -> bool {
        self.series_of(path).is_some()
    }

    /// The size of a folder at one analysis. `path` is whole.
    pub fn size_at(&self, path: &Path, column: usize) -> Option<u64> {
        self.series_of(path)?.at(column)
    }

    /// How much of the folder at `path` was in bins at an analysis. A bin under
    /// [`RECORDED_SIZE`] counts for nothing.
    pub fn in_bins(&self, path: &Path, column: usize) -> u64 {
        let bins = self.bins.iter().map(|place| &self.folders[*place]);
        bins.filter(|bin| whole(&self.root, &bin.path).starts_with(path))
            .filter_map(|bin| bin.at(column))
            .sum()
    }

    /// Every folder with its size at two analyses.
    pub fn sizes_at(
        &self,
        before: usize,
        after: usize,
    ) -> impl Iterator<Item = (PathBuf, Option<u64>, Option<u64>)> {
        self.folders.iter().map(move |series| {
            (
                whole(&self.root, &series.path),
                series.at(before),
                series.at(after),
            )
        })
    }

    fn series_of(&self, path: &Path) -> Option<&Series> {
        let place = self.places.get(path.strip_prefix(&self.root).ok()?)?;
        Some(&self.folders[*place])
    }
}

/// Joining an empty path would add a separator.
fn whole(root: &Path, below: &Path) -> PathBuf {
    if below.as_os_str().is_empty() {
        root.to_path_buf()
    } else {
        root.join(below)
    }
}

/// What a folder takes in `tree`: nothing when it is gone, `None` when the
/// analysis did not measure it.
fn size_now(tree: &Tree, path: &Path, missing: &HashSet<&Path>) -> Option<u64> {
    if path.ancestors().any(|above| missing.contains(above)) {
        return None;
    }
    if let Some(node) = tree.find(path).map(|node| tree.node(node)) {
        return match node.kind {
            Kind::Folder => Some(node.size),
            Kind::Mount | Kind::Subvolume | Kind::LeftOut => None,
            Kind::Gone => Some(0),
            // A file has taken its name.
            Kind::File | Kind::SharedFile | Kind::CountedElsewhere => Some(0),
        };
    }
    // Another disk may be mounted over the folder it was in.
    let above = path.ancestors().skip(1).find_map(|above| tree.find(above));
    let is_hidden = above.is_some_and(|above| tree.node(above).kind.is_elsewhere());
    (!is_hidden).then_some(0)
}
