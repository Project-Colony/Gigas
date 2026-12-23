//! Reads some folders of an analysis again, and puts what is there now in the place
//! of what the analysis saw. The rest stays as it was. Nothing goes to the history:
//! only a whole analysis is a day of the past.

use super::analysis::Report;
use super::background;
use super::bin::Guard;
use super::history::Missing;
use super::scan::{self, Mark, Progress, Request, Scan, ScanError};
use super::tree::{Kind, NodeId, Tree};
use iced::futures::Stream;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

#[derive(Debug, Clone)]
pub enum Event {
    Progress(Progress),
    Finished(Arc<Report>),
    Failed(ScanError),
}

/// Reads `folders` again, without those that `leave_out` names now. Cancelling it
/// leaves everything as it was. The stream ends after `Finished` or `Failed`.
pub fn start(
    report: Arc<Report>,
    folders: Vec<PathBuf>,
    leave_out: Vec<PathBuf>,
    guard: Guard,
    cancelled: Arc<AtomicBool>,
) -> impl Stream<Item = Event> {
    background::run(move |send| {
        let result = read(
            &report,
            &folders,
            leave_out,
            &guard,
            &cancelled,
            |progress| {
                send(Event::Progress(progress));
            },
        );
        drop(report);
        send(match result {
            Ok(report) => Event::Finished(Arc::new(report)),
            Err(error) => Event::Failed(error),
        });
    })
}

fn read(
    report: &Report,
    folders: &[PathBuf],
    leave_out: Vec<PathBuf>,
    guard: &Guard,
    cancelled: &AtomicBool,
    progress: impl FnMut(Progress),
) -> Result<Report, ScanError> {
    let away = report.tops.iter().find(|top| top.is_away());
    if let Some(top) = away {
        // Its empty folder would take the place of all that is known.
        return Err(ScanError::Away(top.path.clone()));
    }
    let request = report.request.clone().without(leave_out).real()?;
    let scan = scan_again(&report.scan, &request, folders, cancelled, progress)?;
    let mut history = report.history.clone();
    history.replace_last(&scan.tree, Missing::of(&request, &scan));
    let past = (history, None);
    let mut now = Report::new(request, scan, guard, report.date, past);
    // What went to the bin since the analysis is still on the disk.
    if let (Some(rest), Some(before)) = (&mut now.rest, &report.rest) {
        rest.found = rest.found.max(before.found);
    }
    Ok(now)
}

fn scan_again(
    old: &Scan,
    request: &Request,
    folders: &[PathBuf],
    cancelled: &AtomicBool,
    mut progress: impl FnMut(Progress),
) -> Result<Scan, ScanError> {
    let mut before = Progress::default();
    let mut read = |request: &Request| {
        let mut last = before;
        let scan = scan::scan(request, cancelled, |now| {
            last = before.and(now);
            progress(last);
        });
        before = last;
        scan
    };
    let places = outermost(&old.tree, folders);
    if places.contains(&old.tree.root()) {
        return read(request);
    }
    let mut parts = Vec::new();
    let mut scans = Vec::new();
    for node in places {
        let Scan {
            tree,
            unreadable,
            marks,
            ..
        } = read(&request.below(&old.tree.path(node)))?;
        parts.push((node, tree));
        scans.push((unreadable, marks));
    }
    let Some(renewed) = old.tree.renewed(&parts) else {
        return read(request);
    };

    let kept = old.marks.iter().filter_map(|(mark, node)| {
        // What the name of a folder says was not told again.
        let is_a_name = |(place, _): &&(NodeId, Tree)| {
            let name = Mark::of(old.tree.name(*node), true);
            place == node && name.is_some_and(|(name, is_around)| name == *mark && !is_around)
        };
        let root = || {
            let part = parts.iter().position(|part| is_a_name(&part))?;
            renewed.fresh(part, parts[part].1.root())
        };
        Some((*mark, renewed.kept(*node).or_else(root)?))
    });
    let mut marks: Vec<_> = kept.collect();
    let mut unreadable = old.unreadable.clone();
    for (part, (closed, found)) in scans.into_iter().enumerate() {
        let (node, _) = parts[part];
        let folder = old.tree.path(node);
        unreadable.retain(|path, _| !path.starts_with(&folder));
        unreadable.extend(closed);
        let place = |(mark, node)| Some((mark, renewed.fresh(part, node)?));
        marks.extend(found.into_iter().filter_map(place));
    }
    Ok(Scan {
        tree: renewed.tree,
        unreadable,
        marks,
        is_partial: false,
    })
}

/// The folders to read, none inside another one. What is gone, or is not a folder,
/// is read with the one around it.
fn outermost(tree: &Tree, folders: &[PathBuf]) -> Vec<NodeId> {
    let nodes: BTreeSet<_> = folders.iter().map(|path| nearest(tree, path)).collect();
    let is_alone = |node: &NodeId| !tree.ancestors(*node).any(|above| nodes.contains(&above));
    nodes.iter().copied().filter(is_alone).collect()
}

fn nearest(tree: &Tree, path: &Path) -> NodeId {
    path.ancestors()
        .find_map(|path| {
            let node = tree.find(path)?;
            let can_be_read = !matches!(tree.node(node).kind, Kind::Mount | Kind::Subvolume);
            // Not through a link that took the place of the folder.
            let is_there = path.symlink_metadata().is_ok_and(|data| data.is_dir());
            (can_be_read && is_there).then_some(node)
        })
        .unwrap_or(tree.root())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::scan::tests::{read, write};
    use crate::preferences::tests::Folder;
    use std::fs;

    /// Everything a tree says, in an order that does not depend on how it was made.
    fn told(scan: &Scan) -> Vec<String> {
        let tree = &scan.tree;
        let mut marks: Vec<_> = scan
            .marks
            .iter()
            .map(|(mark, node)| format!("{mark:?} {}", tree.path(*node).display()))
            .collect();
        marks.sort();
        let nodes = tree.below(tree.root()).map(|id| {
            let node = tree.node(id);
            // Windows brings the space and the date of a folder itself up to date late
            // in the list of its parent. Those of its files are right.
            let (size, gain, modified) = if cfg!(windows) && node.is_folder() {
                (0, 0, None)
            } else {
                (node.size, tree.gain(&[id]), Some(node.modified()))
            };
            format!(
                "{} {} {} {} {} {:?} {:?} {:x} {}",
                tree.path(id).display(),
                size,
                node.files,
                node.small_files,
                node.small_size,
                node.kind,
                modified,
                node.seal,
                gain,
            )
        });
        let mut told: Vec<_> = nodes.chain(marks).collect();
        if cfg!(windows) {
            // By size, which is not known to the byte.
            told.sort();
        }
        told
    }

    /// The same numbers each time.
    struct Dice(u64);

    impl Dice {
        fn roll(&mut self, sides: u64) -> u64 {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            self.0 % sides
        }
    }

    /// Changes something below `folder`: a file comes, grows, goes or gets another
    /// name, which may be a second name of a file from anywhere in `top`.
    fn change(dice: &mut Dice, top: &Path, folder: &Path) {
        let files = |folder: &Path| -> Vec<PathBuf> {
            let scan = read(folder);
            let mut waiting = vec![scan.tree.path(scan.tree.root())];
            let mut files = Vec::new();
            while let Some(folder) = waiting.pop() {
                for entry in fs::read_dir(folder).unwrap().flatten() {
                    if entry.file_type().unwrap().is_dir() {
                        waiting.push(entry.path());
                    } else {
                        files.push(entry.path());
                    }
                }
            }
            files.sort();
            files
        };
        let names = ["a", "b/c", "b/d", "node_modules/e", "b/deep/f", "g"];
        let name = names[dice.roll(names.len() as u64) as usize];
        let place = folder.join(format!("{name}-{}", dice.roll(4)));
        let own = files(folder);
        let any = files(top);
        match dice.roll(5) {
            0 | 1 => {
                let size = [100, 30_000, 90_000, 200_000][dice.roll(4) as usize];
                let _ = fs::remove_file(&place);
                write(&place, size);
            }
            2 if !any.is_empty() => {
                fs::create_dir_all(place.parent().unwrap()).unwrap();
                let source = &any[dice.roll(any.len() as u64) as usize];
                let _ = fs::hard_link(source, &place);
            }
            3 if !own.is_empty() => {
                fs::remove_file(&own[dice.roll(own.len() as u64) as usize]).unwrap();
            }
            4 if !own.is_empty() => {
                let file = &own[dice.roll(own.len() as u64) as usize];
                let _ = fs::rename(file, file.with_extension("moved"));
            }
            _ => {}
        }
    }

    /// Hard links go across the border of what is read again.
    #[test]
    fn reading_a_folder_again_gives_what_a_whole_analysis_gives() {
        let (mut alone, mut whole) = (0, 0);
        for seed in 1..=40_u64 {
            let folder = Folder::new(&format!("again-{seed}"));
            let top = &folder.0;
            let mut dice = Dice(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15));
            for part in ["one", "two/three", "two/four"] {
                fs::create_dir_all(top.join(part)).unwrap();
                for _ in 0..8 {
                    change(&mut dice, top, &top.join(part));
                }
            }
            let mut scan = read(top);
            for round in 0..4 {
                let part = ["one", "two", "two/three"][dice.roll(3) as usize];
                for _ in 0..=dice.roll(4) {
                    change(&mut dice, top, &top.join(part));
                }
                let request = Request::folder(top);
                let go = AtomicBool::new(false);
                let node = scan.tree.find(&top.join(part)).unwrap();
                let new = read(&top.join(part)).tree;
                match scan.tree.renewed(&[(node, new)]) {
                    Some(_) => alone += 1,
                    None => whole += 1,
                }
                scan = scan_again(&scan, &request, &[top.join(part)], &go, |_| ()).unwrap();
                assert_eq!(told(&scan), told(&read(top)), "seed {seed}, round {round}");
            }
        }
        // Windows knows every file by its number, and is never in doubt.
        assert!(
            alone > 60 && (whole > 5 || cfg!(windows)),
            "{alone} and {whole}"
        );
    }

    #[test]
    fn what_is_gone_is_read_with_the_folder_around_it() {
        let folder = Folder::new("again-gone");
        let top = &folder.0;
        write(&top.join("a/b/file"), 200_000);
        write(&top.join("a/other/file"), 200_000);
        write(&top.join("c/file"), 100_000);
        let scan = read(top);
        let places = |folders: &[&str]| -> Vec<PathBuf> {
            let folders: Vec<_> = folders.iter().map(|path| top.join(path)).collect();
            let nodes = outermost(&scan.tree, &folders).into_iter();
            // The walk goes through a folder in no fixed order.
            let mut places: Vec<_> = nodes.map(|node| scan.tree.path(node)).collect();
            places.sort();
            places
        };
        assert_eq!(
            places(&["a/b/file", "a/b", "a/other"]),
            [top.join("a/b"), top.join("a/other")]
        );
        fs::remove_dir_all(top.join("a/b")).unwrap();
        assert_eq!(places(&["a/b"]), [top.join("a")]);
        assert_eq!(
            places(&["a/b", "c", "a/other"]),
            [top.join("a"), top.join("c")]
        );
        assert_eq!(places(&["/elsewhere"]), std::slice::from_ref(top));

        let go = AtomicBool::new(false);
        let again = |folders: &[PathBuf]| {
            scan_again(&scan, &Request::folder(top), folders, &go, |_| ()).unwrap()
        };
        assert_eq!(told(&again(&[top.join("a/b")])), told(&read(top)));
        let stopped = AtomicBool::new(true);
        let request = Request::folder(top);
        let cancelled = scan_again(&scan, &request, &[top.join("a")], &stopped, |_| ());
        assert_eq!(cancelled.unwrap_err(), ScanError::Cancelled);
    }

    /// Counting a folder again must not look like growth.
    #[test]
    fn a_folder_that_counts_again_is_read_and_compared_as_missing() {
        use crate::engine::history::{Author, Change, History};
        use crate::engine::places::Places;
        use crate::engine::protection::Protection;
        const MIB: usize = 1 << 20;
        let folder = Folder::new("again-count");
        let top = &folder.0.canonicalize().unwrap();
        write(&top.join("a/large"), 120 * MIB);
        write(&top.join("b/large"), 110 * MIB);
        let places = Places::below(top);
        let guard = Guard {
            protection: Protection::new(&places, &[]),
            places,
        };
        let request = Request::folder(top)
            .without([top.join("a")])
            .real()
            .unwrap();
        let mut history = History::new(&request);
        let go = AtomicBool::new(false);
        let scan = || scan::scan(&request, &go, |_| ()).unwrap();
        for day in 0..3 {
            let scan = scan();
            history.record(
                &scan.tree,
                day * 86_400,
                Author::Window,
                Missing::of(&request, &scan),
            );
        }
        let report = Report::new(request.clone(), scan(), &guard, 0, (history, None));

        let again =
            super::read(&report, &[top.join("a")], Vec::new(), &guard, &go, |_| ()).unwrap();
        assert!(again.request.leave_out.is_empty());

        let elsewhere = top.with_extension("elsewhere");
        fs::rename(top, &elsewhere).unwrap();
        fs::create_dir(top).unwrap();
        let away = super::read(&report, &[top.join("a")], Vec::new(), &guard, &go, |_| ());
        assert_eq!(away.unwrap_err(), ScanError::Away(top.clone()));
        fs::remove_dir(top).unwrap();
        fs::rename(&elsewhere, top).unwrap();
        let tree = &again.scan.tree;
        let node = tree.find(&top.join("a/large")).expect("it was read");
        assert!(tree.node(node).size >= 120 * MIB as u64);
        assert_eq!(again.history.columns().len(), 3, "no day more");
        let missing = Missing::of(&again.request, &again.scan);
        let since = again.history.baseline(&missing).unwrap();
        let size = tree.node(tree.root()).size;
        assert_eq!(
            again.history.change(top, size, &since),
            Some(Change::NotCompared)
        );
        let points = again.history.points(top);
        assert_eq!(points.last().unwrap().size, size, "today has one size");
    }
}
