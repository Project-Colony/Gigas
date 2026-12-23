//! The daily measure: reads the places that the user chose and adds one column
//! to their history. It only reads the disk, and uses nothing that moves or
//! deletes: a test below looks at what it is made of.

use super::culprit::{self, Culprit};
use super::disks;
use super::history::{self, Author, History, Trouble};
use super::problem::Problem;
use super::scan::{self, Request, Scan};
use super::storage::{Held, stored_path, stored_paths};
use super::tree::NodeId;
use super::warning::{LARGE_GAIN, News};
use serde::{Deserialize, Serialize};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::time::Instant;

/// It has the night, and the user's programs need the computer more.
const THREADS: usize = 2;

/// With a younger analysis, whoever made it, there is nothing to add.
const RECENT: i64 = 20 * 60 * 60;

/// How long the window tells a warning that nothing could show.
const UNTOLD: i64 = 7 * 24 * 60 * 60;

/// When the disk is nearly full, what took this much is worth a name.
const WORTH_NAMING: u64 = 1024 * 1024 * 1024;

/// A place that is measured every day, analysed as the window does.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Place {
    #[serde(with = "stored_path")]
    pub root: PathBuf,
    #[serde(default, with = "stored_paths")]
    pub enter: Vec<PathBuf>,
}

impl Place {
    pub fn of(request: &Request) -> Self {
        Self {
            root: request.root.clone(),
            enter: request.enter.clone(),
        }
    }

    pub fn request(&self) -> Request {
        Request {
            enter: self.enter.clone(),
            ..Request::folder(&self.root)
        }
    }
}

/// What the last measures did, for Preferences and `gigas status`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Log {
    /// The last one that read a disk, or tried to.
    pub last: Option<Run>,
    /// When one had nothing to do after that, in seconds since 1970.
    #[serde(default)]
    pub skipped: Option<i64>,
    /// When the user was last warned.
    #[serde(default)]
    pub warned: Option<i64>,
    /// The last warning, when nothing could show it.
    #[serde(default)]
    pub untold: Option<Untold>,
}

/// A warning that the user did not see.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Untold {
    /// In seconds since 1970.
    pub date: i64,
    pub title: String,
    /// What the system said.
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Run {
    /// When it started, in seconds since 1970.
    pub date: i64,
    pub seconds: u64,
    pub measured: usize,
    /// The places where something went wrong, and what.
    #[serde(default)]
    pub failed: Vec<Failure>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Failure {
    #[serde(with = "stored_path")]
    pub place: PathBuf,
    /// A sentence, in the language of that day.
    pub reason: String,
}

impl Log {
    fn file(data: &Path) -> PathBuf {
        data.join("measure.json")
    }

    /// What is known. Without its file, or with a damaged one, nothing is.
    pub fn load(data: &Path) -> Self {
        let json = fs::read(Self::file(data)).unwrap_or_default();
        serde_json::from_slice(&json).unwrap_or_default()
    }

    pub fn save(&self, data: &Path) -> io::Result<()> {
        let file = Self::file(data);
        Held::new(&file)?.replace(&serde_json::to_vec_pretty(self)?)
    }
}

/// What came of one place.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    /// With what went wrong with the past sizes, if they had to start over.
    Measured(News, Option<String>),
    /// The window, or an earlier measure, has done it lately.
    Recent,
    /// A window analyses now.
    WindowIsBusy,
    Failed(String),
}

impl Outcome {
    /// For the log, without a name of what is in the place.
    pub fn word(&self) -> String {
        match self {
            Self::Measured(_, None) => "measured".into(),
            Self::Measured(_, Some(problem)) => format!("measured, {problem}"),
            Self::Recent => "analysed lately".into(),
            Self::WindowIsBusy => "a window analyses".into(),
            Self::Failed(reason) => format!("failed, {reason}"),
        }
    }
}

/// What a place is worth a warning for. Its free space is told even when there
/// was nothing to measure: an analysis in the window each evening must not hide
/// that the disk is nearly full.
pub fn news_of(place: &Path, outcome: &Outcome) -> Option<News> {
    match outcome {
        Outcome::Measured(news, _) => Some(news.clone()),
        Outcome::Recent | Outcome::WindowIsBusy => Some(News {
            place: place.to_path_buf(),
            space: disks::space(place),
            gain: None,
        }),
        Outcome::Failed(_) => None,
    }
}

/// Reads nothing in `places`, for the same `reason` in all of them.
pub fn none(places: &[Place], reason: &str) -> Vec<(PathBuf, Outcome)> {
    let failed = |place: &Place| (place.root.clone(), Outcome::Failed(reason.to_string()));
    places.iter().map(failed).collect()
}

/// Measures `places` without the folders of `leave_out`. `data` is the folder of
/// the program's data, `now` in seconds since 1970.
pub fn all(
    places: &[Place],
    leave_out: &[PathBuf],
    data: &Path,
    now: i64,
) -> Vec<(PathBuf, Outcome)> {
    let folder = data.join("history");
    let measure = |place: &Place| {
        let request = place.request().without(leave_out.iter().cloned());
        one(request, &folder, now)
    };
    places
        .iter()
        .map(|place| (place.root.clone(), measure(place)))
        .collect()
}

/// Whether the last column of `history` is old enough for another one.
fn is_due(history: &History, now: i64) -> bool {
    let last = history.columns().last().map(|column| now - column.date);
    // A date to come is from a clock that was wrong.
    last.is_none_or(|age| !(0..RECENT).contains(&age))
}

fn one(request: Request, folder: &Path, now: i64) -> Outcome {
    if history::is_analysing(folder) {
        return Outcome::WindowIsBusy;
    }
    let request = match request.real() {
        Ok(request) => request,
        Err(error) => return Outcome::Failed(error.message()),
    };
    let known = History::load(folder, &request).ok();
    if known.as_ref().is_some_and(|known| !is_due(known, now)) {
        return Outcome::Recent;
    }
    let never = AtomicBool::new(false);
    let scan = match scan::scan_with(THREADS, &request, &never, |_| ()) {
        Ok(scan) => scan,
        Err(error) => return Outcome::Failed(error.message()),
    };
    // Where a disk was mounted, only an empty folder is left without it.
    let had_files = known.is_some_and(|known| {
        let last = known.columns().len().checked_sub(1);
        last.and_then(|last| known.size_at(&request.root, last)) > Some(0)
    });
    if had_files && scan.tree.node(scan.tree.root()).files == 0 {
        return Outcome::Failed(Problem::DiskAway.message());
    }
    // The window may have analysed it in the meantime.
    let by = (now, Author::Timer);
    let is_wanted = |history: &History| is_due(history, now);
    let (history, trouble) = history::add(folder, &request, &scan, by, is_wanted);
    let is_kept = matches!(trouble, None | Some(Trouble::Restarted(_)));
    let problem = trouble.map(|trouble| trouble.message());
    match (history, problem) {
        (Some(history), problem) if is_kept => {
            Outcome::Measured(news(&request, &scan, &history), problem)
        }
        (_, Some(problem)) => Outcome::Failed(problem),
        (_, None) => Outcome::Recent,
    }
}

/// What is worth a warning in a place that was just measured.
fn news(request: &Request, scan: &Scan, history: &History) -> News {
    let gain = |least| {
        let (node, gain) = largest_gain(scan, history, least)?;
        Some((scan.tree.path(node), gain))
    };
    News {
        place: request.root.clone(),
        space: disks::space(&request.root),
        gain: gain(LARGE_GAIN + 1).or_else(|| gain(WORTH_NAMING)),
    }
}

/// The folder that took the most since the column before, if it is `least` or
/// more: the deepest one that explains it.
fn largest_gain(scan: &Scan, history: &History, least: u64) -> Option<(NodeId, u64)> {
    let tree = &scan.tree;
    let (last, before) = history.columns().split_last()?;
    let missing = last.missing.clone().unwrap_or_default();
    let since = history.compared_with(before.len().checked_sub(1)?, &missing);
    let change = |node: NodeId| history.change(&tree.path(node), tree.node(node).size, &since);
    let gain = |node: NodeId| culprit::gain(change(node));
    // Not only from the top: what left at one place hides what came at another.
    let folders = tree.below(tree.root());
    let folders = folders.filter(|node| {
        let node = tree.node(*node);
        node.is_folder() && node.size >= least
    });
    let gains: Vec<_> = folders
        .map(|node| (node, gain(node)))
        .filter(|(_, gain)| *gain >= least)
        .collect();
    let holds_another = |node: NodeId| {
        let mut others = gains.iter();
        others.any(|(other, _)| tree.parent(*other) == Some(node))
    };
    let (node, gain) = gains
        .iter()
        .copied()
        .filter(|(node, _)| !holds_another(*node))
        .max_by_key(|(_, gain)| *gain)?;
    match culprit::find(tree, node, change) {
        Some(Culprit::One(deeper, gain)) => Some((deeper, gain)),
        _ => Some((node, gain)),
    }
}

/// Notes what `outcomes` came to. `started` is when the measure began.
pub fn write_down(log: &mut Log, outcomes: &[(PathBuf, Outcome)], date: i64, started: Instant) {
    let measured = outcomes
        .iter()
        .filter(|(_, outcome)| matches!(outcome, Outcome::Measured(..)));
    let run = Run {
        date,
        seconds: started.elapsed().as_secs(),
        measured: measured.count(),
        failed: outcomes
            .iter()
            .filter_map(|(place, outcome)| match outcome {
                Outcome::Failed(reason) | Outcome::Measured(_, Some(reason)) => Some(Failure {
                    place: place.clone(),
                    reason: reason.clone(),
                }),
                _ => None,
            })
            .collect(),
    };
    log.untold.take_if(|untold| date - untold.date > UNTOLD);
    if run.measured == 0 && run.failed.is_empty() {
        log.skipped = Some(date);
    } else {
        log.last = Some(run);
        log.skipped = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::scan::tests::write;
    use crate::preferences::tests::Folder;

    const MIB: usize = 1024 * 1024;
    const DAY: i64 = 86_400;
    const NOW: i64 = 1_797_940_800;

    fn measure(home: &Path, leave_out: &[PathBuf], data: &Path, now: i64) -> Outcome {
        let place = Place::of(&Request::folder(home));
        all(&[place], leave_out, data, now).remove(0).1
    }

    fn history(home: &Path, data: &Path) -> History {
        let request = Request::folder(home).real().unwrap();
        History::load(&data.join("history"), &request).unwrap()
    }

    #[test]
    fn a_measure_adds_one_column_a_day_and_none_after_a_recent_one() {
        let folder = Folder::new("measure-days");
        let (home, data) = (folder.0.join("home"), folder.0.join("data"));
        write(&home.join("a/one"), 110 * MIB);
        let measured = |outcome| matches!(outcome, Outcome::Measured(..));

        assert!(measured(measure(&home, &[], &data, NOW)));
        assert_eq!(measure(&home, &[], &data, NOW + 19 * 3600), Outcome::Recent);
        assert!(measured(measure(&home, &[], &data, NOW + DAY)));
        let known = history(&home, &data);
        assert_eq!(known.columns().len(), 2);
        assert!(known.columns().iter().all(|one| one.by == Author::Timer));

        // A clock that went back does not stop it for years.
        assert!(measured(measure(&home, &[], &data, NOW - 300 * DAY)));
    }

    #[test]
    fn a_place_that_is_skipped_still_tells_its_free_space_and_no_name() {
        let folder = Folder::new("measure-skipped");
        let news = news_of(&folder.0, &Outcome::Recent).unwrap();
        assert_eq!((news.place.as_path(), &news.gain), (&*folder.0, &None));
        assert!(news.space.is_some_and(|space| space.total > 0));
        assert!(news_of(&folder.0, &Outcome::Failed(String::new())).is_none());

        let gain = Some((folder.0.join("private name"), 1 << 40));
        let grown = Outcome::Measured(News { gain, ..news }, None);
        assert_eq!(grown.word(), "measured");
    }

    #[test]
    fn a_disk_that_is_not_there_does_not_look_like_an_empty_one() {
        let folder = Folder::new("measure-unmounted");
        let (home, data) = (folder.0.join("disk"), folder.0.join("data"));
        write(&home.join("films/one"), 110 * MIB);
        measure(&home, &[], &data, NOW);
        fs::remove_dir_all(home.join("films")).unwrap();
        let outcome = measure(&home, &[], &data, NOW + DAY);
        assert!(matches!(outcome, Outcome::Failed(_)), "{outcome:?}");
        assert_eq!(history(&home, &data).columns().len(), 1);
    }

    #[test]
    fn a_measure_leaves_the_disk_to_a_window_that_analyses() {
        let folder = Folder::new("measure-window");
        let (home, data) = (folder.0.join("home"), folder.0.join("data"));
        write(&home.join("a"), 10);
        let window = history::say_analysing(&data.join("history")).unwrap();
        assert_eq!(measure(&home, &[], &data, NOW), Outcome::WindowIsBusy);
        drop(window);
        assert!(matches!(
            measure(&home, &[], &data, NOW),
            Outcome::Measured(..)
        ));
    }

    #[test]
    fn what_the_user_left_out_is_not_measured_and_a_place_that_is_gone_is_told() {
        let folder = Folder::new("measure-left-out");
        let (home, data) = (folder.0.join("home"), folder.0.join("data"));
        write(&home.join("a/one"), 110 * MIB);
        write(&home.join("b/one"), 110 * MIB);
        let real = Request::folder(&home).real().unwrap().root;
        measure(&real, &[real.join("b")], &data, NOW);
        let known = history(&home, &data);
        let missing = known.columns()[0].missing.clone().unwrap();
        assert_eq!(missing.left_out, [real.join("b")]);
        assert!(known.size_at(&real.join("a"), 0).is_some());
        assert_eq!(known.size_at(&real.join("b"), 0), None);

        let gone = measure(&folder.0.join("nowhere"), &[], &data, NOW);
        let Outcome::Failed(reason) = gone else {
            panic!("{gone:?}");
        };
        let mut log = Log::default();
        let outcomes = [(home, Outcome::Failed(reason.clone()))];
        write_down(&mut log, &outcomes, NOW, Instant::now());
        log.save(&data).unwrap();
        let read = Log::load(&data);
        assert_eq!(read.last.as_ref().unwrap().failed[0].reason, reason);
        assert_eq!(read, log);
        // One with nothing to do does not hide what the last one said.
        write_down(
            &mut log,
            &[(data, Outcome::Recent)],
            NOW + 5,
            Instant::now(),
        );
        assert_eq!((log.skipped, log.last), (Some(NOW + 5), read.last));
    }

    #[test]
    fn the_largest_gain_is_found_beside_a_loss() {
        use crate::engine::history::{Missing, tests::nested};
        const GIB: u64 = 1024 * 1024 * 1024;
        let before = nested(&[("a/deep/x", GIB), ("b", 40 * GIB)]);
        let after = nested(&[("a/deep/x", 24 * GIB), ("b", GIB), ("c", 3 * GIB)]);
        let mut history = History::new(&Request::folder("/home/ada"));
        for (tree, date) in [(&before, NOW - DAY), (&after, NOW)] {
            history.record(tree, date, Author::Timer, Missing::default());
        }
        let scan = Scan {
            tree: after,
            unreadable: Default::default(),
            marks: Vec::new(),
            is_partial: false,
        };
        let largest = |least| {
            let (node, gain) = largest_gain(&scan, &history, least)?;
            Some((scan.tree.path(node), gain / GIB))
        };
        let x = PathBuf::from("/home/ada/a/deep/x");
        assert_eq!(largest(20 * GIB), Some((x.clone(), 23)));
        assert_eq!(largest(GIB), Some((x, 23)));
        assert_eq!(largest(24 * GIB), None);
    }

    #[test]
    fn a_cleaning_that_waits_in_the_bin_is_no_gain() {
        use crate::engine::history::{Missing, tests::nested};
        const GIB: u64 = 1024 * 1024 * 1024;
        let bin = ".local/share/Trash/files/target/debug/deps";
        let before = nested(&[("a/target/debug/deps", 30 * GIB), ("b", GIB)]);
        let after = nested(&[(bin, 30 * GIB), ("b", 3 * GIB)]);
        let mut history = History::new(&Request::folder("/home/ada"));
        for (tree, date) in [(&before, NOW - DAY), (&after, NOW)] {
            history.record(tree, date, Author::Timer, Missing::default());
        }
        let scan = Scan {
            tree: after,
            unreadable: Default::default(),
            marks: Vec::new(),
            is_partial: false,
        };
        assert_eq!(largest_gain(&scan, &history, LARGE_GAIN), None);
        let (node, gain) = largest_gain(&scan, &history, GIB).unwrap();
        assert_eq!(
            (scan.tree.path(node), gain),
            ("/home/ada/b".into(), 2 * GIB)
        );
    }

    /// Whatever the timer starts cannot reach the code that moves files: these
    /// modules only name each other.
    #[test]
    fn nothing_in_a_measure_can_move_or_delete() {
        let modules = [
            ("calendar", include_str!("calendar.rs")),
            ("culprit", include_str!("culprit.rs")),
            ("disks", include_str!("disks.rs")),
            ("history", include_str!("history/mod.rs")),
            ("baseline", include_str!("history/baseline.rs")),
            ("file", include_str!("history/file.rs")),
            ("past", include_str!("history/past.rs")),
            ("thinning", include_str!("history/thinning.rs")),
            ("links", include_str!("links.rs")),
            ("live", include_str!("live.rs")),
            ("measure", include_str!("measure.rs")),
            ("notification", include_str!("notification.rs")),
            ("places", include_str!("places.rs")),
            ("problem", include_str!("problem.rs")),
            ("scan", include_str!("scan.rs")),
            ("schedule", include_str!("schedule.rs")),
            ("storage", include_str!("storage.rs")),
            ("trash", include_str!("trash.rs")),
            ("tree", include_str!("tree.rs")),
            ("renewal", include_str!("tree/renewal.rs")),
            ("warning", include_str!("warning.rs")),
        ];
        for (name, source) in modules {
            // Git writes other line ends on Windows.
            let source = source.replace('\r', "");
            let code = source.split("#[cfg(test)]\nmod tests").next().unwrap();
            let code = code.split("#[cfg(test)]\npub mod tests").next().unwrap();
            let is_code = |line: &&str| !line.trim_start().starts_with("//");
            let code: String = code.lines().filter(is_code).collect();
            for used in code.split("engine::").skip(1).chain(
                code.split("super::")
                    .skip(1)
                    .filter(|used| used.starts_with(|c: char| c.is_ascii_lowercase())),
            ) {
                let end = used.find(|c: char| !(c.is_alphanumeric() || c == '_'));
                let used = &used[..end.unwrap_or(used.len())];
                let is_known = modules.iter().any(|(module, _)| *module == used)
                    || ["super", "stored_path", ""].contains(&used);
                assert!(is_known, "{name} uses {used}");
            }
            for word in ["dua_trash", "remove_dir", "engine::bin"] {
                assert!(!code.contains(word), "{name} has {word}");
            }
        }
    }
}
