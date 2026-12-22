//! The sizes of the large folders at each analysis, which give their growth.
//!
//! Each analysed place has one file, with one column per analysis.

use super::scan::Request;
use super::storage::{Held, stored_path};
use super::tree::Tree;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// Smaller folders are not kept.
pub const RECORDED_SIZE: u64 = 100 * 1024 * 1024;

/// After this many analyses, the oldest go.
const MOST_COLUMNS: usize = 90;

const DAY: i64 = 24 * 60 * 60;

/// Two analyses closer than this are about the same state: the growth is told
/// from before both, so that analysing again does not erase it.
const SAME_SITTING: i64 = 60 * 60;

/// One place, analysed the same way each time.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct History {
    #[serde(with = "stored_path")]
    root: PathBuf,
    /// The other disks and subvolumes that were entered: with other ones, the
    /// sizes cannot be compared.
    enter: Vec<Folder>,
    /// When each analysis ended, in seconds since 1970, oldest first.
    dates: Vec<i64>,
    folders: Vec<Series>,
    /// Where each folder is in `folders`.
    #[serde(skip)]
    places: HashMap<PathBuf, usize>,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
struct Folder(#[serde(with = "stored_path")] PathBuf);

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct Series {
    /// From the root, which is an empty path.
    #[serde(with = "stored_path")]
    path: PathBuf,
    /// One per date. `None` when the folder was under [`RECORDED_SIZE`].
    sizes: Vec<Option<u64>>,
}

/// The size of a folder on a date.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Point {
    /// In seconds since 1970.
    pub date: i64,
    pub size: u64,
}

/// What happened to a folder since the analysis that the last one is compared
/// with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Change {
    /// It takes this much more.
    Grown(u64),
    /// It is new, or it was under [`RECORDED_SIZE`]: how much it took is not
    /// known.
    Appeared,
    /// It takes this much less.
    Shrunk(u64),
    Same,
}

impl History {
    /// An empty history.
    pub fn new(request: &Request) -> Self {
        let mut enter: Vec<_> = request.enter.iter().cloned().map(Folder).collect();
        enter.sort();
        Self {
            root: request.root.clone(),
            enter,
            dates: Vec::new(),
            folders: Vec::new(),
            places: HashMap::new(),
        }
    }

    /// The history of the place that `request` analyses. No file is an empty
    /// one. A file that cannot be read is an error, and stays as it is.
    pub fn load(folder: &Path, request: &Request) -> io::Result<Self> {
        let new = Self::new(request);
        let json = match fs::read(new.file(folder)) {
            Ok(json) => json,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(new),
            Err(error) => return Err(error),
        };
        let mut saved: Self = serde_json::from_slice(&json)?;
        if saved.root != new.root || saved.enter != new.enter {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "this file is about another folder",
            ));
        }
        let columns = saved.dates.len();
        saved.folders.retain(|series| series.sizes.len() == columns);
        saved.index();
        Ok(saved)
    }

    /// `held` is [`History::file`].
    pub fn save(&self, held: &Held) -> io::Result<()> {
        held.replace(&serde_json::to_vec(self)?)
    }

    /// The file that keeps it in `folder`.
    pub fn file(&self, folder: &Path) -> PathBuf {
        let paths = std::iter::once(&self.root).chain(self.enter.iter().map(|Folder(path)| path));
        let mut sum = 0xcbf2_9ce4_8422_2325_u64;
        // FNV-1a: the standard library's hash may change with its version.
        for path in paths {
            for byte in path.as_os_str().as_encoded_bytes().iter().chain(&[0]) {
                sum = (sum ^ u64::from(*byte)).wrapping_mul(0x0100_0000_01b3);
            }
        }
        folder.join(format!("{sum:016x}.json"))
    }

    fn index(&mut self) {
        self.places = self
            .folders
            .iter()
            .enumerate()
            .map(|(place, series)| (series.path.clone(), place))
            .collect();
    }

    /// Adds the analysis that ended at `date`, in seconds since 1970.
    pub fn record(&mut self, tree: &Tree, date: i64) {
        let column = self.dates.len();
        self.dates.push(date);
        for series in &mut self.folders {
            series.sizes.push(None);
        }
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
                self.folders.push(Series {
                    path,
                    sizes: vec![None; column + 1],
                });
                self.folders.len() - 1
            });
            self.folders[place].sizes[column] = Some(node.size);
        }
        self.thin();
    }

    /// The analysis that the last one is compared with.
    fn compared(&self) -> Option<usize> {
        let (last, before) = self.dates.split_last()?;
        let earlier = before.iter().rposition(|date| last - date >= SAME_SITTING);
        // They all are of the same sitting: the first one says the most.
        earlier.or((!before.is_empty()).then_some(0))
    }

    /// Keeps the last two analyses, the one they are compared with, and one per
    /// day before them.
    fn thin(&mut self) {
        let count = self.dates.len();
        let compared = self.compared();
        let mut keep: Vec<bool> = (0..count)
            .map(|column| {
                column + 2 >= count
                    || Some(column) == compared
                    || self.dates[column].div_euclid(DAY) != self.dates[column + 1].div_euclid(DAY)
            })
            .collect();
        let mut extra = keep
            .iter()
            .filter(|kept| **kept)
            .count()
            .saturating_sub(MOST_COLUMNS);
        for kept in &mut keep {
            if extra > 0 && *kept {
                *kept = false;
                extra -= 1;
            }
        }
        if keep.iter().all(|kept| *kept) {
            return;
        }
        let retain = |column: &mut usize| {
            *column += 1;
            keep[*column - 1]
        };
        let mut column = 0;
        self.dates.retain(|_| retain(&mut column));
        for series in &mut self.folders {
            let mut column = 0;
            series.sizes.retain(|_| retain(&mut column));
        }
        self.folders
            .retain(|series| series.sizes.iter().any(Option::is_some));
        self.index();
    }

    /// When the analysis that the last one is compared with ended, in seconds
    /// since 1970.
    pub fn previous_date(&self) -> Option<i64> {
        Some(self.dates[self.compared()?])
    }

    /// The change of a folder that takes `size` now. `path` is whole. `None`
    /// before the second analysis, and for a folder that is too small to have
    /// been kept on either date.
    pub fn change(&self, path: &Path, size: u64) -> Option<Change> {
        let before = self.compared()?;
        let known = self.series_of(path).and_then(|series| series.sizes[before]);
        match known {
            Some(known) if size > known => Some(Change::Grown(size - known)),
            Some(known) if size < known => Some(Change::Shrunk(known - size)),
            Some(_) => Some(Change::Same),
            None if size >= RECORDED_SIZE => Some(Change::Appeared),
            None => None,
        }
    }

    /// The known sizes of a folder, oldest first. `path` is whole. A clock that
    /// was wrong gives dates out of order, and dates after the last analysis:
    /// those have no place on a line of time.
    pub fn points(&self, path: &Path) -> Vec<Point> {
        let Some(series) = self.series_of(path) else {
            return Vec::new();
        };
        let last = self.dates.last().copied().unwrap_or(i64::MAX);
        let mut points: Vec<_> = self
            .dates
            .iter()
            .zip(&series.sizes)
            .filter(|(date, _)| **date <= last)
            .filter_map(|(date, size)| {
                Some(Point {
                    date: *date,
                    size: (*size)?,
                })
            })
            .collect();
        points.sort_by_key(|point| point.date);
        points
    }

    fn series_of(&self, path: &Path) -> Option<&Series> {
        let place = self.places.get(path.strip_prefix(&self.root).ok()?)?;
        Some(&self.folders[*place])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::tree::{Found, Kind};
    use crate::preferences::tests::Folder as Temporary;

    const MIB: u64 = 1024 * 1024;

    /// A tree of folders directly below `/home/lin`.
    fn tree(folders: &[(&str, u64)]) -> Tree {
        fn found(name: &str, kind: Kind, size: u64) -> Found<'_> {
            Found {
                name: name.as_ref(),
                kind,
                size,
                modified: 0,
                seal: 0,
            }
        }
        let mut tree = Tree::new(Path::new("/home/lin"), found("lin", Kind::Folder, 0));
        for (name, size) in folders {
            let folder = tree.add(tree.root(), found(name, Kind::Folder, 0)).unwrap();
            tree.add(folder, found("file", Kind::File, *size));
        }
        tree.finish();
        tree
    }

    fn save(history: &History, folder: &Path) {
        let file = history.file(folder);
        history.save(&Held::new(&file).unwrap()).unwrap();
    }

    fn change(history: &History, tree: &Tree, name: &str) -> Option<Change> {
        let path = Path::new("/home/lin").join(name);
        let size = tree.find(&path).map_or(0, |id| tree.node(id).size);
        history.change(&path, size)
    }

    #[test]
    fn growth_is_told_from_the_analysis_before() {
        let mut history = History::new(&Request::folder("/home/lin"));
        let first = tree(&[
            ("grown", 200 * MIB),
            ("same", 200 * MIB),
            ("shrunk", 200 * MIB),
            ("tiny", MIB),
            ("small", 50 * MIB),
            ("gone", 200 * MIB),
        ]);
        history.record(&first, 1_000);
        assert_eq!(
            change(&history, &first, "grown"),
            None,
            "nothing to compare"
        );

        let second = tree(&[
            ("grown", 262 * MIB),
            ("same", 200 * MIB),
            ("shrunk", 40 * MIB),
            ("tiny", 2 * MIB),
            ("small", 150 * MIB),
        ]);
        history.record(&second, 9_000);
        let change = |name| change(&history, &second, name);
        assert_eq!(change("grown"), Some(Change::Grown(62 * MIB)));
        assert_eq!(change("same"), Some(Change::Same));
        assert_eq!(change("shrunk"), Some(Change::Shrunk(160 * MIB)));
        assert_eq!(change("small"), Some(Change::Appeared));
        assert_eq!(change("tiny"), None);
        assert_eq!(change("gone"), Some(Change::Shrunk(200 * MIB)));
        assert_eq!(history.previous_date(), Some(1_000));
        assert_eq!(
            history.points(Path::new("/home/lin/grown")),
            [
                Point {
                    date: 1_000,
                    size: 200 * MIB
                },
                Point {
                    date: 9_000,
                    size: 262 * MIB
                }
            ]
        );
        assert_eq!(
            history.points(Path::new("/home/lin")).len(),
            2,
            "the root too"
        );
    }

    /// Gigas asks for a new analysis after a folder was put back.
    #[test]
    fn analysing_again_at_once_keeps_the_growth() {
        let mut history = History::new(&Request::folder("/home/lin"));
        let (before, after) = (tree(&[("a", 200 * MIB)]), tree(&[("a", 350 * MIB)]));
        history.record(&before, 0);
        for minutes in [600, 605, 610, 640, 670, 675] {
            history.record(&after, minutes * 60);
            let known = change(&history, &after, "a");
            let expected = if minutes < 660 {
                Change::Grown(150 * MIB)
            } else {
                Change::Same
            };
            assert_eq!(known, Some(expected), "after {minutes} minutes");
        }
    }

    #[test]
    fn a_clock_that_was_wrong_leaves_the_line_of_time_in_order() {
        let mut history = History::new(&Request::folder("/home/lin"));
        let tree = tree(&[("a", 200 * MIB)]);
        let dates = |history: &History| -> Vec<_> {
            let points = history.points(Path::new("/home/lin/a"));
            points.iter().map(|point| point.date / DAY).collect()
        };
        for day in [50, 90, 40] {
            history.record(&tree, day * DAY);
        }
        assert_eq!(dates(&history), [40], "the others are still to come");
        history.record(&tree, 60 * DAY);
        assert_eq!(dates(&history), [40, 50, 60]);
        history.record(&tree, 100 * DAY);
        assert_eq!(dates(&history), [40, 50, 60, 90, 100], "none was lost");
    }

    #[test]
    fn a_history_is_read_back_and_a_damaged_one_is_kept() {
        let folder = Temporary::new("history");
        let request = Request::folder("/home/lin");
        let mut history = History::load(&folder.0, &request).unwrap();
        history.record(&tree(&[("a", 200 * MIB)]), 1_000);
        save(&history, &folder.0);
        assert_eq!(History::load(&folder.0, &request).unwrap(), history);

        // The same root with one more disk in it is another place.
        let wider = Request {
            enter: vec!["/home/lin/disk".into()],
            ..request.clone()
        };
        let other = History::load(&folder.0, &wider).unwrap();
        assert_eq!(other.previous_date(), None);
        assert_ne!(other.file(&folder.0), history.file(&folder.0));

        fs::write(history.file(&folder.0), "{").unwrap();
        assert!(History::load(&folder.0, &request).is_err());
        assert_eq!(fs::read(history.file(&folder.0)).unwrap(), b"{");
    }

    #[test]
    #[cfg(unix)]
    fn a_folder_whose_name_is_not_text_is_kept() {
        use std::os::unix::ffi::OsStrExt;
        let folder = Temporary::new("history-bytes");
        let root = Path::new(std::ffi::OsStr::from_bytes(b"/home/caf\xe9"));
        let request = Request::folder(root);
        let history = History::new(&request);
        save(&history, &folder.0);
        assert_eq!(History::load(&folder.0, &request).unwrap(), history);
    }

    #[test]
    fn old_analyses_are_thinned_to_one_a_day_and_then_go() {
        let mut history = History::new(&Request::folder("/home/lin"));
        let tree = tree(&[("a", 200 * MIB)]);
        for hour in 0..48 {
            history.record(&tree, hour * 3_600);
        }
        assert_eq!(history.dates, [23 * 3_600, 46 * 3_600, 47 * 3_600]);

        for day in 2..200 {
            history.record(&tree, day * DAY);
        }
        assert_eq!(history.dates.len(), MOST_COLUMNS);
        assert_eq!(history.dates.last(), Some(&(199 * DAY)));
        assert_eq!(history.points(Path::new("/home/lin/a")).len(), MOST_COLUMNS);
    }
}
