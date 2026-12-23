//! The search for identical files, from their length to their whole content. The only
//! caller of `blake3`.
//!
//! Most files are alone with their length, and most of the others differ in their
//! first or last bytes: few of them are read to the end.

use super::compare::{PIECE, Stamp, fill};
use super::rules::Rules;
use super::{Disk, Group, Stays, Twin, blocks, sort};
use crate::engine::analysis::Report;
use crate::engine::background;
use crate::engine::bin::Guard;
use crate::engine::tree::{Kind, NodeId};
use iced::futures::Stream;
use std::collections::{HashMap, HashSet};
use std::fs::File;
use std::hash::Hash;
use std::io::{self, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::time::Duration;

/// What is read at each end of a file.
const EDGE: u64 = 64 * 1024;
const REPORT_EVERY: Duration = Duration::from_millis(100);

/// What to look for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Wanted {
    pub folders: Vec<PathBuf>,
    /// The least length of a file.
    pub minimum: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    /// The length of the files. How many there are is not known yet.
    Lengths,
    /// The first and the last bytes of those that have the same length.
    Edges,
    /// All of those that are still alike, in bytes.
    Contents,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Progress {
    pub step: Step,
    pub done: u64,
    /// 0 when nobody knows.
    pub total: u64,
}

#[derive(Debug, Clone)]
pub enum Event {
    Progress(Progress),
    Found(Found),
}

/// What the search gave.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Found {
    /// Those that take the most space for nothing first.
    pub groups: Vec<Group>,
    /// How many files were compared.
    pub files: u64,
    pub unreadable: u64,
    /// It was stopped: the files that take the least space may be missing.
    pub is_partial: bool,
}

/// Looks for them on threads of its own. Stopping it gives what is known so far, and
/// nothing when no file was read to the end.
pub fn start(
    report: Arc<Report>,
    guard: Guard,
    wanted: Wanted,
    stopped: Arc<AtomicBool>,
) -> impl Stream<Item = Event> {
    background::run(move |send| {
        let found = find(report, &guard, &wanted, &stopped, &mut |progress| {
            send(Event::Progress(progress));
        });
        if let Some(found) = found {
            send(Event::Found(found));
        }
    })
}

/// A file as the disk gives it, before anything is known about the others.
struct Seen {
    node: NodeId,
    path: PathBuf,
    stamp: Stamp,
    taken: u64,
    has_names: bool,
}

/// A file that may have a twin.
#[derive(Debug)]
struct OneFile {
    twin: Twin,
    length: u64,
}

pub(super) fn find(
    report: Arc<Report>,
    guard: &Guard,
    wanted: &Wanted,
    stopped: &AtomicBool,
    tell: &mut dyn FnMut(Progress),
) -> Option<Found> {
    let (files, count) = of_same_length(&report, guard, wanted, stopped, tell)?;
    // The window changes the analysis in place when nobody else holds it.
    drop(report);
    let mut found = Found {
        files: count,
        ..Found::default()
    };
    let threads = threads(&files);

    // The disk gives the first bytes of thousands of files quickly, and nearly all of
    // them end here.
    let total = files.len() as u64;
    let progress = |done| Progress {
        step: Step::Edges,
        done,
        total,
    };
    let done = AtomicU64::new(0);
    let edges = each(
        threads,
        &files,
        stopped,
        &mut || tell(progress(done.load(Ordering::Relaxed))),
        |file| {
            let edges = edges(file);
            done.fetch_add(1, Ordering::Relaxed);
            edges
        },
    );
    if stopped.load(Ordering::Relaxed) {
        return None;
    }
    let alike = group_by(files, edges, &mut found.unreadable, |file, edges| {
        (file.length, *edges)
    });
    let mut alike: Vec<_> = alike.into_iter().filter(|files| files.len() > 1).collect();
    // First what can give the most space back, for somebody who does not wait.
    alike.sort_by_key(|files| {
        let one = files.iter().map(|file| file.twin.taken).max().unwrap_or(0);
        std::cmp::Reverse(one * (files.len() as u64 - 1))
    });

    let class = |(class, files): (usize, Vec<OneFile>)| files.into_iter().map(move |f| (class, f));
    let files: Vec<_> = alike.into_iter().enumerate().flat_map(class).collect();
    let total = files.iter().map(|(_, file)| file.length).sum();
    let progress = |done| Progress {
        step: Step::Contents,
        done,
        total,
    };
    let done = AtomicU64::new(0);
    let contents = each(
        threads,
        &files,
        stopped,
        &mut || tell(progress(done.load(Ordering::Relaxed))),
        |(_, file)| {
            let hash = content(file, stopped, &done);
            // Here, because the disk can take its time for this too.
            let pieces = matches!(hash, Ok(Some(_))).then(|| blocks::pieces(&file.twin.path));
            (hash, pieces.flatten())
        },
    );
    found.is_partial = stopped.load(Ordering::Relaxed);
    let (files, contents): (Vec<_>, Vec<_>) = files
        .into_iter()
        .zip(contents)
        .map(|((class, file), answer)| {
            let (hash, pieces) = answer.unzip();
            ((class, file, pieces.flatten()), hash)
        })
        .unzip();
    let same = group_by(
        files,
        contents,
        &mut found.unreadable,
        |(class, ..), hash| (*class, *hash),
    );
    let same = same.into_iter().filter(|files| files.len() > 1);
    for (number, files) in same.enumerate() {
        let length = files[0].1.length;
        let (mut twins, pieces): (Vec<_>, Vec<_>) = files
            .into_iter()
            .map(|(_, file, pieces)| (file.twin, pieces))
            .unzip();
        let numbers = blocks::numbers(twins.iter().map(|twin| &twin.disk).zip(pieces));
        for (twin, number) in twins.iter_mut().zip(numbers) {
            twin.blocks = number;
        }
        found.groups.push(Group::new(number as u32, length, twins));
    }
    sort(&mut found.groups);
    (!found.is_partial || !found.groups.is_empty()).then_some(found)
}

/// The files of the chosen folders that have the length of another one, and how many
/// were looked at. `None` when it was stopped.
fn of_same_length(
    report: &Report,
    guard: &Guard,
    wanted: &Wanted,
    stopped: &AtomicBool,
    tell: &mut dyn FnMut(Progress),
) -> Option<(Vec<OneFile>, u64)> {
    let tree = &report.scan.tree;
    let mut rules = Rules::new(report, guard, &wanted.folders);
    let mut seen = HashSet::new();
    let mut lengths: HashMap<u64, Vec<Seen>> = HashMap::new();
    let mut count = 0;
    // One inside another would give the same file twice, as its own twin.
    let all = &wanted.folders;
    let is_alone = |path: &&PathBuf| {
        let mut others = all.iter().filter(|other| other != path);
        !others.any(|other| path.starts_with(other))
    };
    let folders = all.iter().filter(is_alone);
    let folders: HashSet<_> = folders.filter_map(|path| tree.find(path)).collect();
    let folders = folders.into_iter();
    for (index, node) in folders.flat_map(|folder| tree.below(folder)).enumerate() {
        if index.is_multiple_of(1024) {
            if stopped.load(Ordering::Relaxed) {
                return None;
            }
            tell(Progress {
                step: Step::Lengths,
                done: count,
                total: 0,
            });
        }
        // Another name of a file that was counted elsewhere may be the only one in
        // these folders. Without numbers for the files, the two could not be told apart.
        let kind = tree.node(node).kind;
        let is_a_file = matches!(kind, Kind::File | Kind::SharedFile)
            || cfg!(unix) && kind == Kind::CountedElsewhere;
        let folder = tree.parent(node);
        if !is_a_file || folder.is_none_or(|folder| rules.skips(folder)) {
            continue;
        }
        let path = tree.path(node);
        let Ok(data) = path.symlink_metadata() else {
            continue;
        };
        let stamp = Stamp::of(&data);
        // The length first: a path is compared with every rule.
        let is_long = data.is_file() && stamp.length >= wanted.minimum.max(1);
        if !is_long || rules.skips_file(node) {
            continue;
        }
        // Several names of one file are one file.
        if stamp
            .identity
            .is_some_and(|identity| !seen.insert(identity))
        {
            continue;
        }
        count += 1;
        let (taken, has_names) = taken(&data, tree.node(node).size);
        lengths.entry(stamp.length).or_default().push(Seen {
            node,
            path,
            stamp,
            taken,
            has_names,
        });
    }

    let disk = disks();
    let downloads = guard.places.downloads.as_deref();
    let same = lengths.into_values().filter(|files| files.len() > 1);
    let mut files = Vec::new();
    for seen in same.flatten() {
        if stopped.load(Ordering::Relaxed) {
            return None;
        }
        let folder = tree.parent(seen.node).unwrap_or(seen.node);
        let names = seen.has_names.then_some(Stays::SeveralNames);
        files.push(OneFile {
            length: seen.stamp.length,
            twin: Twin {
                node: Some(seen.node),
                seal: tree.node(seen.node).seal,
                taken: seen.taken,
                disk: disk(&seen.path),
                blocks: 0,
                stays: rules.stays(folder).or(names),
                is_downloaded: downloads.is_some_and(|folder| seen.path.starts_with(folder)),
                path: seen.path,
                stamp: seen.stamp,
            },
        });
    }
    // Neighbours on the disk, most of the time.
    files.sort_by(|a, b| a.twin.path.cmp(&b.twin.path));
    Some((files, count))
}

/// The space of a file, and whether it has other names.
#[cfg(unix)]
fn taken(data: &std::fs::Metadata, _: u64) -> (u64, bool) {
    use std::os::unix::fs::MetadataExt;
    (data.blocks() * 512, data.nlink() > 1)
}

/// The analysis knows the space. Windows does not count the names while it lists.
#[cfg(not(unix))]
fn taken(_: &std::fs::Metadata, known: u64) -> (u64, bool) {
    (known, false)
}

#[cfg(target_os = "linux")]
fn disks() -> impl Fn(&Path) -> Disk {
    let mounts = crate::engine::disks::Mounts::now();
    move |path| {
        mounts
            .disk(path)
            .map_or_else(Disk::default, |(name, format)| Disk {
                name: Some(name),
                format,
            })
    }
}

#[cfg(not(target_os = "linux"))]
fn disks() -> impl Fn(&Path) -> Disk {
    |_| Disk::default()
}

/// How many files are read at once. One when a disk has to move its head.
fn threads(files: &[OneFile]) -> usize {
    #[cfg(target_os = "linux")]
    {
        let mounts = crate::engine::disks::Mounts::now();
        let mut known = HashSet::new();
        let mut one_each = files
            .iter()
            .filter(|file| known.insert(&file.twin.disk.name));
        if one_each.any(|file| mounts.turns(&file.twin.path)) {
            return 1;
        }
    }
    let _ = files;
    // The rest of the computer goes on working.
    std::thread::available_parallelism().map_or(1, |count| (count.get() / 2).clamp(1, 4))
}

/// Does `work` for each item on a few threads, and calls `tell` meanwhile. What was
/// not begun when it was stopped gives nothing.
fn each<T: Sync, R: Send>(
    threads: usize,
    items: &[T],
    stopped: &AtomicBool,
    tell: &mut dyn FnMut(),
    work: impl Fn(&T) -> R + Sync,
) -> Vec<Option<R>> {
    let mut answers: Vec<_> = items.iter().map(|_| None).collect();
    let next = AtomicUsize::new(0);
    let (sender, receiver) = mpsc::channel();
    std::thread::scope(|scope| {
        for _ in 0..threads {
            let (sender, next, work) = (sender.clone(), &next, &work);
            scope.spawn(move || {
                while !stopped.load(Ordering::Relaxed) {
                    let index = next.fetch_add(1, Ordering::Relaxed);
                    let Some(item) = items.get(index) else {
                        return;
                    };
                    if sender.send((index, work(item))).is_err() {
                        return;
                    }
                }
            });
        }
        drop(sender);
        let mut told = std::time::Instant::now();
        loop {
            match receiver.recv_timeout(REPORT_EVERY) {
                Ok((index, answer)) => answers[index] = Some(answer),
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => break,
            }
            if told.elapsed() >= REPORT_EVERY {
                told = std::time::Instant::now();
                tell();
            }
        }
        tell();
    });
    answers
}

/// What became of the reading of a file.
type Answer = io::Result<Option<blake3::Hash>>;

/// Puts the files with the same `key` together, in the order they came. Those that
/// changed meanwhile, or were not read to the end, go out.
fn group_by<T, K: Eq + Hash>(
    files: Vec<T>,
    answers: Vec<Option<Answer>>,
    unreadable: &mut u64,
    key: impl Fn(&T, &blake3::Hash) -> K,
) -> Vec<Vec<T>> {
    let mut places: HashMap<K, usize> = HashMap::new();
    let mut groups: Vec<Vec<T>> = Vec::new();
    for (file, answer) in files.into_iter().zip(answers) {
        let hash = match answer {
            Some(Ok(Some(hash))) => hash,
            Some(Err(error)) if error.kind() != io::ErrorKind::NotFound => {
                *unreadable += 1;
                continue;
            }
            _ => continue,
        };
        let place = *places.entry(key(&file, &hash)).or_insert_with(|| {
            groups.push(Vec::new());
            groups.len() - 1
        });
        groups[place].push(file);
    }
    groups
}

/// The first and the last bytes. `None` when the file is not what it was.
fn edges(file: &OneFile) -> Answer {
    let twin = &file.twin;
    let Some(mut content) = twin.stamp.open(&twin.path)? else {
        return Ok(None);
    };
    let mut piece = vec![0; EDGE as usize];
    let mut hasher = blake3::Hasher::new();
    let read = fill(&mut content, &mut piece)?;
    hasher.update(&piece[..read]);
    if file.length > EDGE {
        content.seek(SeekFrom::Start(file.length - EDGE))?;
        let read = fill(&mut content, &mut piece)?;
        hasher.update(&piece[..read]);
    }
    Ok(Some(hasher.finalize()))
}

/// The whole of it. `None` when it was stopped, or when the file changed under the
/// reading.
fn content(file: &OneFile, stopped: &AtomicBool, done: &AtomicU64) -> Answer {
    let twin = &file.twin;
    let Some(mut content) = twin.stamp.open(&twin.path)? else {
        done.fetch_add(file.length, Ordering::Relaxed);
        return Ok(None);
    };
    let mut hasher = blake3::Hasher::new();
    let mut piece = vec![0; PIECE];
    loop {
        if stopped.load(Ordering::Relaxed) {
            return Ok(None);
        }
        let read = fill(&mut content, &mut piece)?;
        hasher.update(&piece[..read]);
        done.fetch_add(read as u64, Ordering::Relaxed);
        if read < PIECE {
            break;
        }
    }
    let is_the_same = is_unchanged(&content, &twin.stamp)?;
    Ok(is_the_same.then(|| hasher.finalize()))
}

fn is_unchanged(file: &File, stamp: &Stamp) -> io::Result<bool> {
    Ok(Stamp::of(&file.metadata()?) == *stamp)
}
