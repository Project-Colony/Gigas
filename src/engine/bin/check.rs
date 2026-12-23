//! The questions asked before anything moves. The folder is read again: what
//! the analysis saw may be minutes old.

use super::caution::{self, Caution};
use super::refusal::Refusal;
use crate::engine::caches::{self, Rule};
use crate::engine::copies::{Stamp, compare};
use crate::engine::disks;
use crate::engine::git;
use crate::engine::in_use::{self, CARGO_LOCKS};
use crate::engine::places::Places;
use crate::engine::protection::{Protection, Reason};
use crate::engine::scan::{self, Mark, Request, Scan, ScanError};
use crate::engine::storage::open_normal;
use crate::engine::tree::{Kind, NodeId, Tree};
use std::ffi::OsStr;
use std::fs::{self, File, TryLockError};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

/// Something the user picked in an analysis.
#[derive(Debug, Clone, PartialEq)]
pub struct Candidate {
    pub path: PathBuf,
    /// The rule it was offered under, if it is a known cache.
    pub rule: Option<Rule>,
    pub files: u32,
    pub size: u64,
    seal: u64,
    /// What the user agreed to by writing its name.
    pub agreed: Vec<Caution>,
    /// It goes because this file has the same content.
    pub copy_of: Option<Original>,
}

/// The file that stays in the place of a copy.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Original {
    pub path: PathBuf,
    /// What it was when both were read.
    pub stamp: Stamp,
}

impl Original {
    /// Whether it is where it was, and another file than `copy`.
    fn is_there(&self, copy: &Path) -> Result<(), Refusal> {
        let is_apart = copy
            .symlink_metadata()
            .is_ok_and(|data| data.is_file() && Stamp::of(&data).identity != self.identity());
        // Windows gives no number to tell them apart.
        let is_apart = copy != self.path && (is_apart || !cfg!(unix));
        if is_apart && self.stamp.holds(&self.path) {
            Ok(())
        } else {
            Err(Refusal::NoOriginal(self.path.clone()))
        }
    }

    fn identity(&self) -> Option<(u64, u64)> {
        self.stamp.identity
    }

    /// What there is to read to compare a copy with it.
    pub fn bytes_to_compare(&self) -> u64 {
        2 * self.stamp.length
    }

    /// Compares both files from the first byte to the last. `tell` gets the bytes that
    /// were read.
    pub fn compare(
        &self,
        copy: &Path,
        cancelled: &AtomicBool,
        tell: &mut dyn FnMut(u64),
    ) -> Result<(), Refusal> {
        self.is_there(copy)?;
        let unreadable = |path: &Path| Refusal::Unreadable(path.to_path_buf());
        let own = open_normal(copy).map_err(|_| unreadable(copy))?;
        let original = open_normal(&self.path).map_err(|_| unreadable(&self.path))?;
        match compare::are_same(own, original, cancelled, tell) {
            // It could have been written in meanwhile.
            Ok(Some(true)) => self.is_there(copy),
            Ok(Some(false)) => Err(Refusal::NotACopy(self.path.clone())),
            Ok(None) => Err(Refusal::Cancelled),
            Err(_) => Err(unreadable(copy)),
        }
    }
}

impl Candidate {
    pub fn new(tree: &Tree, node: NodeId, rule: Option<Rule>) -> Self {
        let data = tree.node(node);
        Self {
            path: tree.path(node),
            rule,
            files: data.files,
            size: data.size,
            seal: data.seal,
            agreed: Vec::new(),
            copy_of: None,
        }
    }

    /// The same, which goes only while `original` stays with the same bytes.
    pub fn in_place_of(mut self, original: Original) -> Self {
        self.copy_of = Some(original);
        self
    }
}

/// The rules of this user.
#[derive(Debug, Clone)]
pub struct Guard {
    pub places: Places,
    pub protection: Protection,
}

/// What the user has to know before an item goes.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Review {
    /// Its name has to be written first when there is one.
    pub cautions: Vec<Caution>,
    pub ignored: Ignored,
}

impl Review {
    /// Why its name has to be written, in the active language.
    pub fn warnings(&self) -> Vec<String> {
        caution::sentences(&self.cautions)
    }
}

/// The files that git ignores in an item, without those that are made again: no
/// server has them.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Ignored {
    /// The first ones, files before folders.
    pub first: Vec<PathBuf>,
    pub count: usize,
}

impl Ignored {
    const NAMED: usize = 6;

    fn new(mut paths: Vec<PathBuf>, home: &Path) -> Self {
        paths.retain(|path| !caches::is_made_again(path, home));
        paths.sort_by_cached_key(|path| (path.is_dir(), path.clone()));
        paths.dedup();
        let count = paths.len();
        paths.truncate(Self::NAMED);
        Self {
            first: paths,
            count,
        }
    }
}

/// An item that may go.
#[derive(Debug)]
pub struct Checked {
    pub review: Review,
    /// The locks taken on it. Cargo waits for them, so no build starts between
    /// the check and the move.
    #[expect(dead_code, reason = "released when dropped")]
    locks: Vec<File>,
}

/// Whether `candidate` can go to the bin now.
pub fn check(
    candidate: &Candidate,
    guard: &Guard,
    cancelled: &AtomicBool,
) -> Result<Checked, Refusal> {
    let answer = ask(candidate, guard, cancelled);
    // Git does not end by itself then, and its answer says nothing.
    if cancelled.load(Ordering::Relaxed) {
        return Err(Refusal::Cancelled);
    }
    answer
}

fn ask(candidate: &Candidate, guard: &Guard, cancelled: &AtomicBool) -> Result<Checked, Refusal> {
    let path = &candidate.path;
    if let Some(reason) = guard.protection.reason(path) {
        return Err(Refusal::Protected(reason));
    }
    if let Some(original) = &candidate.copy_of {
        original.is_there(path)?;
    }
    if path.components().any(|part| part.as_os_str() == ".git") {
        return Err(Refusal::GitStore);
    }
    for folder in path.ancestors().skip(1) {
        if is_restic(folder) {
            return Err(Refusal::Backup(folder.to_path_buf()));
        }
        if git::is_bare(folder) {
            return Err(Refusal::GitStore);
        }
        if folder.starts_with(&guard.places.home) && is_browser_profile(folder) {
            return Err(Refusal::Browser(folder.to_path_buf()));
        }
    }
    if path.starts_with(&guard.places.home) && path.ancestors().any(is_steam_saves) {
        return Err(Refusal::Protected(Reason::Saves));
    }
    can_leave_its_folder(path)?;
    if let Some(bound) = disks::bound(path, &guard.places.data) {
        return Err(Refusal::Bound(bound));
    }

    let scan = read_again(candidate, cancelled)?;
    if let Some(rule) = candidate.rule
        && !(rule.is_proven(path, &guard.places)
            && rule.is_left_to_programs(path, &guard.places.home, cancelled))
    {
        return Err(Refusal::NotACache);
    }

    let mut ignored = holds_nothing_unique(&scan, candidate, &guard.places, cancelled)?;
    let around = git::work_around(path, &guard.places.home, cancelled);
    if let Some((repository, work)) = around {
        return Err(Refusal::Git(repository, work));
    }
    if let Some(repository) = git::repository_around(path) {
        ignored.extend(ignored_in(repository, path, cancelled)?);
    }

    let locks = lock(&scan, candidate, &guard.places)?;
    match in_use::program_using(path) {
        Some(program) => Err(Refusal::InUse(program)),
        None => Ok(Checked {
            review: Review {
                cautions: Caution::all(&scan, candidate, &guard.places),
                ignored: Ignored::new(ignored, &guard.places.home),
            },
            locks,
        }),
    }
}

/// Reads the candidate again, which must be what the analysis saw.
pub fn read_again(candidate: &Candidate, cancelled: &AtomicBool) -> Result<Scan, Refusal> {
    let path = &candidate.path;
    let scan =
        scan::scan(&Request::folder(path), cancelled, |_| ()).map_err(|error| match error {
            ScanError::Cancelled => Refusal::Cancelled,
            // It was there a moment ago.
            ScanError::Root(_) | ScanError::NotAFolder | ScanError::Away(_) => Refusal::Missing,
            ScanError::Stopped(_) => Refusal::Unreadable(path.clone()),
        })?;
    if let Some(folder) = scan.unreadable.keys().next() {
        return Err(Refusal::Unreadable(folder.clone()));
    }
    let tree = &scan.tree;
    if let Some(node) = tree
        .below(tree.root())
        .find(|node| matches!(tree.node(*node).kind, Kind::Mount | Kind::Subvolume))
    {
        return Err(Refusal::OtherDisk(tree.path(node)));
    }
    if tree.node(tree.root()).seal != candidate.seal {
        return Err(Refusal::Changed);
    }
    Ok(scan)
}

/// The folder around an entry decides whether it can be renamed away.
#[cfg(unix)]
fn can_leave_its_folder(path: &Path) -> Result<(), Refusal> {
    use rustix::fs::{Access, access};
    use std::os::unix::fs::MetadataExt;

    let entry = fs::symlink_metadata(path).map_err(|_| Refusal::Missing)?;
    let parent = path.parent().ok_or(Refusal::NotAllowed)?;
    let folder = fs::symlink_metadata(parent).map_err(|_| Refusal::Missing)?;
    let is_mount_point = disks::mount_points().contains(path);
    if is_mount_point || (entry.is_dir() && entry.dev() != folder.dev()) {
        return Err(Refusal::OtherDisk(path.to_path_buf()));
    }
    access(parent, Access::WRITE_OK | Access::EXEC_OK).map_err(|_| Refusal::NotAllowed)
}

#[cfg(not(unix))]
fn can_leave_its_folder(path: &Path) -> Result<(), Refusal> {
    fs::symlink_metadata(path)
        .map(|_| ())
        .map_err(|_| Refusal::Missing)
}

/// Refuses vaults, backups, browser profiles, and repositories with work that is
/// only there. Gives what the others ignore.
fn holds_nothing_unique(
    scan: &Scan,
    candidate: &Candidate,
    places: &Places,
    cancelled: &AtomicBool,
) -> Result<Vec<PathBuf>, Refusal> {
    let top = &candidate.path;
    let mut ignored = Vec::new();
    for (mark, node) in &scan.marks {
        let folder = scan.tree.path(*node);
        let work = match (mark, candidate.rule) {
            (Mark::LilypadVault, _) => return Err(Refusal::Vault(folder)),
            (Mark::Snapshots, _) if is_restic(&folder) => return Err(Refusal::Backup(folder)),
            (Mark::BrowserProfile, _) if folder.starts_with(&places.home) => {
                return Err(Refusal::Browser(folder));
            }
            (Mark::SteamSaves, _)
                if folder.starts_with(&places.home) && is_steam_saves(&folder) =>
            {
                return Err(Refusal::Protected(Reason::Saves));
            }
            // uv makes the repositories in its cache, and nobody works there.
            (Mark::Git | Mark::Head, Some(Rule::Uv)) => continue,
            // The sources in a package's folder come from its PKGBUILD.
            (Mark::Git, Some(Rule::Paru | Rule::Yay)) => (folder == *top)
                .then(|| git::work_in_package(&folder, cancelled))
                .flatten(),
            (Mark::Head, Some(Rule::Paru | Rule::Yay)) => continue,
            (Mark::Git, _) => git::work_in(&folder, top, cancelled),
            (Mark::Head, _) if git::is_bare(&folder) => git::work_in_bare(&folder, cancelled),
            _ => continue,
        };
        if let Some(work) = work {
            return Err(Refusal::Git(folder, work));
        }
        if matches!(candidate.rule, Some(Rule::Paru | Rule::Yay)) {
            continue;
        }
        match git::worktree_outside(&folder, top, cancelled) {
            Ok(None) => {}
            Ok(Some(worktree)) => return Err(Refusal::Worktree(folder, worktree)),
            Err(work) => return Err(Refusal::Git(folder, work)),
        }
        if *mark == Mark::Git {
            ignored.extend(ignored_in(&folder, &folder, cancelled)?);
        }
    }
    Ok(ignored)
}

fn ignored_in(
    repository: &Path,
    item: &Path,
    cancelled: &AtomicBool,
) -> Result<Vec<PathBuf>, Refusal> {
    git::ignored(repository, item, cancelled)
        .ok_or_else(|| Refusal::Git(repository.into(), git::Work::Unknown))
}

/// Whether Firefox, Chromium or a browser made from them keeps a profile in
/// `folder`: bookmarks, passwords, sessions.
pub fn is_browser_profile(folder: &Path) -> bool {
    ["places.sqlite", "Login Data"]
        .iter()
        .any(|file| folder.join(file).is_file())
}

/// Whether `folder` is where Steam keeps the saved games of each account,
/// wherever a package put it: by what is next to it.
pub fn is_steam_saves(folder: &Path) -> bool {
    folder.file_name().is_some_and(|name| name == "userdata")
        && (folder.with_file_name("steamapps").is_dir()
            || folder.with_file_name("config/loginusers.vdf").is_file())
}

/// Whether `folder` is laid out as a restic repository.
pub fn is_restic(folder: &Path) -> bool {
    folder.join("config").is_file()
        && ["data", "index", "keys", "snapshots"]
            .iter()
            .all(|name| folder.join(name).is_dir())
}

/// Takes the locks that cargo holds while it builds or downloads.
fn lock(scan: &Scan, candidate: &Candidate, places: &Places) -> Result<Vec<File>, Refusal> {
    let mut files: Vec<PathBuf> = scan
        .marks
        .iter()
        .filter(|(mark, _)| *mark == Mark::CargoLock)
        .flat_map(|(_, node)| {
            let folder = scan.tree.path(*node);
            CARGO_LOCKS.map(|name| folder.join(name))
        })
        .collect();
    if candidate.rule == Some(Rule::CargoIncremental)
        && let Some(profile) = candidate.path.parent()
    {
        // Its locks are next to it, and stay.
        files.extend(CARGO_LOCKS.map(|name| profile.join(name)));
    }
    files.sort();
    files.dedup();
    if candidate.rule == Some(Rule::CargoRegistry) {
        files.push(places.cargo.join(OsStr::new(".package-cache")));
    }

    let mut locks = Vec::new();
    for file in files.iter().filter_map(|path| open_normal(path).ok()) {
        match file.try_lock() {
            Ok(()) => locks.push(file),
            Err(TryLockError::WouldBlock) => return Err(Refusal::InUse("cargo".into())),
            // A file system without locks: cargo has none there either.
            Err(TryLockError::Error(_)) => {}
        }
    }
    Ok(locks)
}
