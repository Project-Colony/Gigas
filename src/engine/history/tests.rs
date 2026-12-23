use super::*;
use crate::engine::tree::{Found, NodeId};
use crate::preferences::tests::Folder as Temporary;
use std::collections::BTreeMap;
use std::fs;
use std::sync::Arc;

pub const MIB: u64 = 1024 * 1024;
const DAY: i64 = 24 * 60 * 60;
/// The 22nd of December 2026 at noon, a Tuesday.
const NOON: i64 = 1_797_940_800;
const HOME: &str = "/home/ada";

fn found(name: &std::ffi::OsStr, kind: Kind, size: u64) -> Found<'_> {
    Found {
        name,
        kind,
        size,
        modified: 0,
        seal: 0,
    }
}

/// A tree below `/home/ada`. Each folder is given with what it takes itself.
pub fn nested(folders: &[(&str, u64)]) -> Tree {
    let mut tree = Tree::new(Path::new(HOME), found("ada".as_ref(), Kind::Folder, 0));
    let mut nodes: HashMap<PathBuf, NodeId> = HashMap::from([(PathBuf::new(), tree.root())]);
    for (path, size) in folders {
        let mut folder = PathBuf::new();
        for part in Path::new(path).components() {
            let above = nodes[&folder];
            folder.push(part);
            nodes.entry(folder.clone()).or_insert_with(|| {
                let entry = found(part.as_os_str(), Kind::Folder, 0);
                tree.add(above, entry).unwrap()
            });
        }
        tree.add(nodes[&folder], found("file".as_ref(), Kind::File, *size));
    }
    tree.finish();
    tree
}

/// The same in MiB.
fn tree(folders: &[(&str, u64)]) -> Tree {
    let folders: Vec<_> = folders
        .iter()
        .map(|(path, size)| (*path, size * MIB))
        .collect();
    nested(&folders)
}

fn home() -> Request {
    Request::folder(HOME)
}

fn look(history: &mut History, tree: &Tree, date: i64) {
    history.record(tree, date, Author::Window, Missing::default());
}

fn measure(history: &mut History, tree: &Tree, date: i64) {
    history.record(tree, date, Author::Timer, Missing::default());
}

fn left_out(paths: &[&str]) -> Missing {
    Missing {
        left_out: paths
            .iter()
            .map(|path| Path::new(HOME).join(path))
            .collect(),
        unreadable: Vec::new(),
    }
}

/// The change of a folder since the usual baseline.
fn change(history: &History, tree: &Tree, name: &str) -> Option<Change> {
    let missing = history.columns.last()?.missing.clone().unwrap_or_default();
    let since = history.baseline(&missing)?;
    let path = Path::new(HOME).join(name);
    let size = tree.find(&path).map_or(0, |id| tree.node(id).size);
    history.change(&path, size, &since)
}

fn sizes(history: &History, name: &str) -> Vec<(i64, u64)> {
    let points = history.points(&Path::new(HOME).join(name));
    points
        .iter()
        .map(|point| (point.date, point.size / MIB))
        .collect()
}

#[test]
fn growth_is_told_from_the_analysis_before() {
    let mut history = History::new(&home());
    let first = tree(&[
        ("grown", 200),
        ("same", 200),
        ("shrunk", 200),
        ("tiny", 1),
        ("small", 50),
        ("gone", 200),
    ]);
    look(&mut history, &first, NOON - DAY);
    assert_eq!(change(&history, &first, "grown"), None);

    let second = tree(&[
        ("grown", 262),
        ("same", 200),
        ("shrunk", 40),
        ("tiny", 2),
        ("small", 150),
    ]);
    look(&mut history, &second, NOON);
    let change = |name| change(&history, &second, name);
    assert_eq!(change("grown"), Some(Change::Grown(62 * MIB)));
    assert_eq!(change("same"), Some(Change::Same));
    assert_eq!(change("shrunk"), Some(Change::Shrunk(160 * MIB)));
    assert_eq!(change("small"), Some(Change::Appeared(150 * MIB)));
    assert_eq!(change("tiny"), None);
    assert_eq!(change("gone"), Some(Change::Shrunk(200 * MIB)));
    assert_eq!(sizes(&history, "grown"), [(NOON - DAY, 200), (NOON, 262)]);
    assert_eq!(
        sizes(&history, "shrunk"),
        [(NOON - DAY, 200), (NOON, 40)],
        "one that was large keeps its real size"
    );
    assert_eq!(sizes(&history, "gone"), [(NOON - DAY, 200), (NOON, 0)]);
    assert_eq!(sizes(&history, "").len(), 2, "the root too");

    // One that comes back is new.
    let third = tree(&[("gone", 300)]);
    look(&mut history, &third, NOON + DAY);
    assert_eq!(
        super::tests::change(&history, &third, "gone"),
        Some(Change::Appeared(300 * MIB))
    );
}

#[test]
fn what_went_to_the_bin_is_not_a_growth() {
    let bin = ".local/share/Trash/files/target";
    let mut history = History::new(&home());
    let before = tree(&[("cache/build", 1200), (".local/share/mail", 300)]);
    look(&mut history, &before, NOON - DAY);
    let after = tree(&[(bin, 1200), (".local/share/mail", 310), ("cache/x", 5)]);
    look(&mut history, &after, NOON);
    let change = |name| change(&history, &after, name);
    assert_eq!(change(bin), None);
    assert_eq!(change(".local/share/Trash"), None);
    assert_eq!(change(".local/share"), Some(Change::Grown(10 * MIB)));
    assert_eq!(change(".local"), Some(Change::Grown(10 * MIB)));
    assert_eq!(change("cache"), Some(Change::Shrunk(1195 * MIB)));
    assert_eq!(change(""), Some(Change::Shrunk(1185 * MIB)), "all of it");

    // Emptied, it is no cleaning of the folder around it either.
    let emptied = tree(&[(".local/share/mail", 310), ("cache/x", 5)]);
    look(&mut history, &emptied, NOON + DAY);
    let change = super::tests::change(&history, &emptied, ".local");
    assert_eq!(change, Some(Change::Same));
}

#[test]
fn analysing_again_at_once_keeps_the_growth() {
    let mut history = History::new(&home());
    let (before, after) = (tree(&[("a", 200)]), tree(&[("a", 350)]));
    let morning = NOON - 4 * 3600;
    look(&mut history, &before, morning);
    for minutes in [120, 125, 130, 160, 190, 195] {
        look(&mut history, &after, morning + minutes * 60);
        let expected = if minutes < 180 {
            Change::Grown(150 * MIB)
        } else {
            Change::Same
        };
        let known = change(&history, &after, "a");
        assert_eq!(known, Some(expected), "after {minutes} minutes");
    }
    // The next day, all of it is compared with the last one of the day before.
    let more = tree(&[("a", 400)]);
    for hours in 0..4 {
        look(&mut history, &more, NOON + DAY + hours * 3600);
        let known = change(&history, &more, "a");
        assert_eq!(known, Some(Change::Grown(50 * MIB)), "after {hours} hours");
    }
}

/// Midnight does not start another day for somebody who is still there.
#[test]
fn an_analysis_right_before_midnight_is_not_the_day_before() {
    let mut history = History::new(&home());
    let midnight = (NOON - DAY..NOON + DAY)
        .find(|at| crate::engine::calendar::day(*at) != crate::engine::calendar::day(at - 1))
        .unwrap();
    look(&mut history, &tree(&[("a", 200)]), midnight - 3 * DAY);
    look(&mut history, &tree(&[("a", 300)]), midnight - 600);
    let now = tree(&[("a", 300)]);
    look(&mut history, &now, midnight + 600);
    assert_eq!(change(&history, &now, "a"), Some(Change::Grown(100 * MIB)));
}

#[test]
fn a_daily_measure_is_never_what_today_is_compared_with() {
    let mut history = History::new(&home());
    look(&mut history, &tree(&[("a", 200)]), NOON - 40 * DAY);
    for days in (1..40).rev() {
        measure(
            &mut history,
            &tree(&[("a", 600 - 10 * days)]),
            NOON - days.cast_signed() * DAY,
        );
    }
    let now = tree(&[("a", 600)]);
    look(&mut history, &now, NOON);
    assert_eq!(change(&history, &now, "a"), Some(Change::Grown(400 * MIB)));
    assert_eq!(sizes(&history, "a").len(), 41, "the chart has them all");

    let mut only_measures = History::new(&home());
    measure(&mut only_measures, &now, NOON - DAY);
    look(&mut only_measures, &now, NOON);
    assert_eq!(only_measures.baseline(&Missing::default()), None);
}

#[test]
fn only_the_branch_that_is_uneven_is_not_compared() {
    let mut history = History::new(&home());
    let before = tree(&[("a/deep/x", 300), ("a/other", 300), ("b", 300)]);
    look(&mut history, &before, NOON - DAY);
    let mut after = tree(&[("a/deep/x", 300), ("a/other", 500), ("b", 500)]);
    let deep = after.find(&Path::new(HOME).join("a/deep")).unwrap();
    after.leave_out(deep);
    let missing = left_out(&["a/deep"]);
    history.record(&after, NOON, Author::Window, missing.clone());

    let since = history.baseline(&missing).unwrap();
    let known = |history: &History, tree: &Tree, name| change(history, tree, name);
    for name in ["", "a", "a/deep", "a/deep/x"] {
        let expected = Some(Change::NotCompared);
        assert_eq!(known(&history, &after, name), expected, "{name}");
        let path = Path::new(HOME).join(name);
        let (path, why) = since.uneven_for(&path).unwrap();
        assert_eq!((path.ends_with("a/deep"), *why), (true, Why::LeftOut));
    }
    let grown = Some(Change::Grown(200 * MIB));
    assert_eq!(known(&history, &after, "a/other"), grown);
    assert_eq!(known(&history, &after, "b"), grown);
    assert_eq!(sizes(&history, "a/deep/x").len(), 1, "nothing is made up");

    // Left out on both dates, there is nothing uneven any more.
    history.record(&after, NOON + DAY, Author::Window, missing);
    assert_eq!(known(&history, &after, "a"), Some(Change::Same));

    // It counts again: the time in between is a gap.
    look(&mut history, &before, NOON + 2 * DAY);
    assert_eq!(known(&history, &before, "a"), Some(Change::NotCompared));
    let points = history.points(&Path::new(HOME).join("a/deep/x"));
    let gaps: Vec<_> = points.iter().map(|point| point.after_a_gap).collect();
    assert_eq!(gaps, [false, true]);
}

#[test]
fn a_folder_that_cannot_be_read_any_more_is_uneven_too() {
    let mut history = History::new(&home());
    let before = tree(&[("a/closed", 300), ("b", 300)]);
    look(&mut history, &before, NOON - DAY);
    let after = tree(&[("a", 10), ("b", 400)]);
    let missing = Missing {
        unreadable: vec![Path::new(HOME).join("a/closed")],
        left_out: Vec::new(),
    };
    history.record(&after, NOON, Author::Window, missing);
    assert_eq!(change(&history, &after, "a"), Some(Change::NotCompared));
    assert_eq!(
        change(&history, &after, "b"),
        Some(Change::Grown(100 * MIB))
    );
    assert_eq!(sizes(&history, "a/closed").len(), 1, "not a size of zero");
}

fn unreadable(paths: &[String]) -> Missing {
    let paths = paths.iter().map(|path| Path::new(HOME).join(path));
    Missing {
        unreadable: paths.collect(),
        left_out: Vec::new(),
    }
}

/// Services leave folders for root alone, under new names after each start.
#[test]
fn folders_that_only_one_date_had_do_not_stop_the_comparison() {
    let service = |start: &str| format!("var/tmp/systemd-private-{start}-colord.service-x");
    let (first, second) = (unreadable(&[service("1f")]), unreadable(&[service("9c")]));
    let mut history = History::new(&home());
    let before = tree(&[("var/lib", 500), ("var/tmp", 200)]);
    history.record(&before, NOON - DAY, Author::Window, first);
    let after = tree(&[("var/lib", 900), ("var/tmp", 200)]);
    history.record(&after, NOON, Author::Window, second);
    let grown = Some(Change::Grown(400 * MIB));
    assert_eq!(change(&history, &after, "var/lib"), grown);
    assert_eq!(change(&history, &after, "var"), grown);
    assert_eq!(change(&history, &after, ""), grown);
    assert_eq!(change(&history, &after, "var/tmp"), Some(Change::Same));
}

/// What was large on the date that counted it still stops it, whichever date
/// that is.
#[test]
fn a_large_folder_that_one_date_did_not_count_stops_the_comparison() {
    let closed = || unreadable(&["a/closed".to_string()]);
    let (with, without) = (tree(&[("a/closed", 300)]), tree(&[("a", 10)]));
    for closed_now in [true, false] {
        let mut history = History::new(&home());
        let (then, now) = if closed_now {
            ((&with, Missing::default()), (&without, closed()))
        } else {
            ((&without, closed()), (&with, Missing::default()))
        };
        history.record(then.0, NOON - DAY, Author::Window, then.1);
        history.record(now.0, NOON, Author::Window, now.1);
        let missing = history.columns[1].missing.clone().unwrap();
        let since = history.baseline(&missing).unwrap();
        let (_, why) = since.uneven_for(&Path::new(HOME).join("a")).unwrap();
        assert_eq!(*why, Why::Unreadable, "closed now: {closed_now}");
    }
}

#[test]
fn a_folder_left_out_and_then_deleted_does_not_stop_the_comparison() {
    let mut history = History::new(&home());
    let mut before = tree(&[("a/out", 300), ("a/in", 300)]);
    let out = before.find(&Path::new(HOME).join("a/out")).unwrap();
    before.leave_out(out);
    history.record(&before, NOON - DAY, Author::Window, left_out(&["a/out"]));
    let after = tree(&[("a/in", 500)]);
    look(&mut history, &after, NOON);
    let grown = Some(Change::Grown(200 * MIB));
    assert_eq!(change(&history, &after, "a"), grown);
}

/// The containers of a user can hold as many folders of other users.
#[test]
fn thousands_of_unreadable_folders_are_compared_in_time() {
    let many = |start: &str| {
        let paths: Vec<_> = (0..20_000)
            .map(|number| format!("containers/{start}-{number}/diff"))
            .collect();
        unreadable(&paths)
    };
    let folders: Vec<_> = (0..500).map(|number| format!("a/{number}")).collect();
    let folders: Vec<_> = folders.iter().map(|name| (name.as_str(), 100)).collect();
    let (before, after) = (tree(&folders), tree(&[("a", 100)]));
    let mut history = History::new(&home());
    let start = std::time::Instant::now();
    history.record(&before, NOON - DAY, Author::Window, many("old"));
    // The folders that are gone are looked for among those that are closed.
    history.record(&after, NOON, Author::Window, many("new"));
    history.baseline(&many("new")).unwrap();
    let took = start.elapsed();
    assert!(took.as_secs() < 3, "{took:?} in a debug build");
}

#[test]
fn a_folder_that_moved_is_found_on_the_other_side() {
    let mut history = History::new(&home());
    let before = tree(&[("old/films", 900), ("work", 300), ("other", 950)]);
    look(&mut history, &before, NOON - DAY);
    let after = tree(&[("videos/films", 905), ("work", 300), ("other", 60)]);
    look(&mut history, &after, NOON);
    let since = history.baseline(&Missing::default()).unwrap();
    let moved = |path: &str, gained: i64| {
        let path = Path::new(HOME).join(path);
        let other = history.moved(&path, gained * MIB.cast_signed(), &since)?;
        Some(other.strip_prefix(HOME).unwrap().to_path_buf())
    };
    // Its name, before the loss of `other` which is as close.
    assert_eq!(moved("videos/films", 905), Some("old/films".into()));
    assert_eq!(moved("old/films", -900), Some("videos/films".into()));
    assert_eq!(moved("videos/films", 700), None, "not the same size");
    assert_eq!(moved("work", 300), None);
}

/// What the circle of the past shows adds up to what was recorded.
#[test]
fn a_day_of_the_past_adds_up_to_its_total() {
    let mut history = History::new(&home());
    let then = tree(&[
        ("a/big", 400),
        ("a/small", 30),
        ("b", 500),
        ("gone/x", 300),
        ("tiny", 40),
    ]);
    look(&mut history, &then, NOON - DAY);
    let now = tree(&[("a/big", 900), ("a/new", 200), ("b", 100), ("tiny", 40)]);
    look(&mut history, &now, NOON);

    let past = history.past(&now, now.root(), 0).unwrap();
    assert_eq!((past.date, past.size / MIB), (NOON - DAY, 1270));
    let told: Vec<_> = past
        .parts
        .iter()
        .map(|part| {
            (
                part.path.file_name().unwrap().to_str().unwrap(),
                part.size / MIB,
            )
        })
        .collect();
    assert_eq!(told, [("a", 430), ("b", 500), ("gone", 300)]);
    let is_there: Vec<_> = past.parts.iter().map(|part| part.node.is_some()).collect();
    assert_eq!(
        is_there,
        [true, true, false],
        "the order is the one of today"
    );
    let known: u64 = past.parts.iter().map(|part| part.size).sum();
    assert_eq!((past.size - known) / MIB, 40, "the rest was too small");
    let inside: Vec<_> = past.parts[0]
        .inside
        .iter()
        .map(|part| part.path.file_name().unwrap())
        .collect();
    assert_eq!(inside, ["big"]);
    assert_eq!(past.parts[2].inside[0].path.file_name().unwrap(), "x");

    let a = now.find(&Path::new(HOME).join("a")).unwrap();
    let past = history.past(&now, a, 0).unwrap();
    assert_eq!((past.size / MIB, past.parts.len()), (430, 1));
    let new = now.find(&Path::new(HOME).join("a/new")).unwrap();
    assert_eq!(history.past(&now, new, 0), None, "it was not there");
}

#[test]
fn a_clock_that_was_wrong_leaves_the_line_of_time_in_order() {
    let mut history = History::new(&home());
    let tree = tree(&[("a", 200)]);
    let days = |history: &History| -> Vec<_> {
        let points = history.points(&Path::new(HOME).join("a"));
        points
            .iter()
            .map(|point| (point.date - NOON) / DAY)
            .collect()
    };
    for day in [50, 90, 40] {
        look(&mut history, &tree, NOON + day * DAY);
    }
    assert_eq!(days(&history), [40], "the others are still to come");
    look(&mut history, &tree, NOON + 60 * DAY);
    assert_eq!(days(&history), [40, 50, 60]);
    look(&mut history, &tree, NOON + 100 * DAY);
    assert_eq!(days(&history), [40, 50, 60, 90, 100], "none was lost");
}

#[test]
fn a_clock_that_was_ahead_for_a_day_does_not_cost_the_past() {
    let mut history = History::new(&home());
    let tree = tree(&[("a", 200)]);
    for day in 0..60 {
        measure(&mut history, &tree, NOON + day * DAY);
    }
    for minutes in [0, 5] {
        look(&mut history, &tree, NOON + 860 * DAY + minutes * 60);
    }
    look(&mut history, &tree, NOON + 60 * DAY);
    assert_eq!(sizes(&history, "a").len(), 61);
}

#[test]
fn old_analyses_become_one_a_week_then_one_a_month() {
    use crate::engine::calendar::{day, month, week};
    let mut history = History::new(&home());
    let tree = tree(&[("a", 200)]);
    // A window every tenth day, and two measures a day.
    for step in 0..2 * 900 {
        let date = NOON + step * DAY / 2;
        if step % 20 == 0 {
            look(&mut history, &tree, date);
        } else {
            measure(&mut history, &tree, date);
        }
    }
    let last = history.columns.last().unwrap().date;
    let ages: Vec<_> = history
        .columns
        .iter()
        .map(|column| (day(last) - day(column.date), column.date))
        .collect();
    let of = |from: i64, to: i64| -> Vec<i64> {
        let between = ages.iter().filter(|(age, _)| (from..=to).contains(age));
        between.map(|(_, date)| *date).collect()
    };
    let is_one_per =
        |dates: &[i64], period: fn(i64) -> i64| dates.is_sorted_by(|a, b| period(*a) < period(*b));
    assert_eq!(of(1, 60).len(), 60);
    let weeks = of(61, 365);
    assert!(is_one_per(&weeks, week) && (43..=45).contains(&weeks.len()));
    let months = of(366, 1000);
    assert!(is_one_per(&months, month) && (17..=20).contains(&months.len()));

    // What somebody looked at stays before a measure of the same period.
    let looked = history
        .columns
        .iter()
        .filter(|column| column.by == Author::Window);
    assert!(looked.count() >= 6 + 25 + 17);
    assert_eq!(sizes(&history, "a").len(), history.columns.len());
}

#[test]
fn thinning_keeps_what_the_columns_say() {
    let mut history = History::new(&home());
    let one = tree(&[("a", 200), ("gone", 200)]);
    let two = tree(&[("a", 300)]);
    look(&mut history, &one, NOON - 400 * DAY);
    look(&mut history, &one, NOON - 100 * DAY);
    look(&mut history, &two, NOON - 100 * DAY + 3600);
    look(&mut history, &two, NOON - DAY);
    let later = NOON;
    look(&mut history, &two, later);
    let kept = [(NOON - 400 * DAY, 200), (NOON - 100 * DAY + 3600, 0)];
    assert_eq!(sizes(&history, "gone")[..2], kept);
    assert_eq!(history.columns.len(), 4);

    // Once every size of a folder is gone, so is the folder.
    history
        .columns
        .iter_mut()
        .for_each(|column| column.date = NOON);
    look(&mut history, &two, NOON + DAY);
    assert_eq!(history.series_of(&Path::new(HOME).join("gone")), None);
}

/// Writes a small file as version 0.1.0 did.
const OF_0_1_0: &str = r#"{"root":"/home/ada","enter":[],"dates":[1797854400,1797940800],
"folders":[{"path":"","sizes":[524288000,734003200]},{"path":"a","sizes":[209715200,419430400]},
{"path":"b","sizes":[null,209715200]},{"path":"broken","sizes":[1]}]}"#;

fn scan(tree: Tree) -> Scan {
    Scan {
        tree,
        unreadable: BTreeMap::new(),
        marks: Vec::new(),
        is_partial: false,
    }
}

fn keep(folder: &Path, tree: Tree, date: i64) -> (Option<History>, Option<Trouble>) {
    add(folder, &home(), &scan(tree), (date, Author::Window), |_| {
        true
    })
}

#[test]
fn a_file_of_0_1_0_is_read_and_goes_on() {
    let folder = Temporary::new("history-old");
    let file = History::new(&home()).file(&folder.0);
    fs::write(&file, OF_0_1_0).unwrap();
    let old = History::load(&folder.0, &home()).unwrap();
    assert_eq!(sizes(&old, "a"), [(NOON - DAY, 200), (NOON, 400)]);
    assert_eq!(sizes(&old, "b"), [(NOON, 200)]);
    assert_eq!(sizes(&old, "broken"), []);
    assert!(old.columns.iter().all(|column| column.by == Author::Window));

    let now = tree(&[("a", 1000), ("b", 200)]);
    let (history, trouble) = keep(&folder.0, now.clone(), NOON + DAY);
    let history = history.unwrap();
    assert_eq!(trouble, None);
    assert_eq!(change(&history, &now, "a"), Some(Change::Grown(600 * MIB)));
    assert_eq!(History::load(&folder.0, &home()).unwrap(), history);
}

#[test]
fn a_file_that_nobody_understands_is_put_away() {
    let folder = Temporary::new("history-damaged");
    let file = History::new(&home()).file(&folder.0);
    for number in 1..=2 {
        fs::write(&file, "{").unwrap();
        let (history, trouble) = keep(&folder.0, tree(&[("a", 200)]), NOON);
        assert_eq!(history.unwrap().columns.len(), 1);
        let Some(Trouble::Restarted(away)) = trouble else {
            panic!("the user has to know: {trouble:?}");
        };
        assert_eq!(fs::read(&away).unwrap(), b"{");
        let name = away.file_name().unwrap().to_str().unwrap();
        assert!(name.contains(".damaged-20") && name.ends_with(".json"));
        assert_eq!(name.ends_with("-2.json"), number == 2, "{name}");
        assert!(History::load(&folder.0, &home()).is_ok());
    }
    assert_eq!(
        every_history(&folder.0).len(),
        1,
        "without the damaged ones"
    );

    // What a later version wrote is not touched.
    let later = r#"{"format":3,"root":"/home/ada","enter":[],"folders":{"new":1}}"#;
    fs::write(&file, later).unwrap();
    let (history, trouble) = keep(&folder.0, tree(&[("a", 200)]), NOON);
    assert!(history.is_some());
    assert_eq!(trouble, Some(Trouble::Newer(file.clone())));
    assert_eq!(fs::read_to_string(&file).unwrap(), later);
}

#[test]
fn another_disk_in_the_same_folder_is_another_place() {
    let request = home();
    let wider = Request {
        enter: vec!["/home/ada/disk".into()],
        ..request.clone()
    };
    let file = |request| History::new(request).file(Path::new("/x"));
    assert_ne!(file(&request), file(&wider));
    // What is left out does not make another place.
    let less = request.clone().without(["/home/ada/films".into()]);
    assert_eq!(file(&request), file(&less));
}

#[test]
#[cfg(unix)]
fn a_folder_whose_name_is_not_text_is_kept() {
    use std::os::unix::ffi::OsStrExt;
    let folder = Temporary::new("history-bytes");
    let name = |bytes: &'static [u8]| Path::new(std::ffi::OsStr::from_bytes(bytes));
    let request =
        Request::folder(name(b"/home/caf\xe9")).without([name(b"/home/caf\xe9/\xff").into()]);
    let tree = Tree::new(&request.root, found("".as_ref(), Kind::Folder, 200 * MIB));
    let (history, _) = add(
        &folder.0,
        &request,
        &scan(tree),
        (NOON, Author::Timer),
        |_| true,
    );
    assert_eq!(
        History::load(&folder.0, &request).unwrap(),
        history.unwrap()
    );
}

/// The window and the daily measure write at the same time: nothing is lost.
#[test]
fn two_programs_can_add_at_once() {
    let folder = Temporary::new("history-two");
    let path = Arc::new(folder.0.clone());
    let day_of = |writer: i64, step: i64| NOON + (2 * step + writer) * DAY;
    let writers = [0, 1].map(|writer| {
        let path = Arc::clone(&path);
        std::thread::spawn(move || {
            for step in 0..15 {
                let (_, trouble) = keep(&path, tree(&[("a", 200)]), day_of(writer, step));
                assert_eq!(trouble, None);
            }
        })
    });
    for writer in writers {
        writer.join().unwrap();
    }
    let history = History::load(&folder.0, &home()).unwrap();
    assert_eq!(history.columns.len(), 30);
    let is_held = is_analysing(&folder.0);
    let one = say_analysing(&folder.0).unwrap();
    let other = say_analysing(&folder.0).unwrap();
    drop(one);
    assert!(!is_held && is_analysing(&folder.0));
    drop(other);
    assert!(!is_analysing(&folder.0));
}

/// Run with `cargo test --release -- --ignored --nocapture a_long_history`.
#[test]
#[ignore = "measures the time of a release build"]
fn a_long_history_of_many_folders_loads_quickly() {
    let folder = Temporary::new("history-long");
    let request = home();
    let mut history = History::new(&request);
    let columns = 130;
    history.columns = (0..columns)
        .map(|day| Column {
            date: NOON + day * DAY,
            by: Author::Timer,
            missing: Some(Missing::default()),
        })
        .collect();
    // One folder in five changes every day, the others now and then.
    for number in 0..20_000_u64 {
        let path = format!(
            ".cache/builds/project-{}/target/debug/{number}",
            number % 90
        );
        let mut series = Series {
            path: path.into(),
            sizes: Vec::new(),
        };
        let every = if number % 5 == 0 { 1 } else { 17 };
        for column in 0..columns.unsigned_abs() {
            let size = 150 * MIB + number * 4096 + column / every * 123 * 4096;
            series.push(column as usize, Some(size));
        }
        history.folders.push(series);
    }
    history.index();
    let file = history.file(&folder.0);
    history
        .save(&crate::engine::storage::Held::new(&file).unwrap())
        .unwrap();
    let size = fs::metadata(&file).unwrap().len();
    let start = std::time::Instant::now();
    let read = History::load(&folder.0, &request).unwrap();
    let took = start.elapsed();
    println!("{} folders, {size} bytes, {took:?}", read.folders.len());
    assert!(took.as_millis() < 100, "time for SQLite: {took:?}");
}
