//! Reads a folder and everything below it into a [`Tree`]. The only caller of
//! `dua-core`.
//!
//! A symbolic link is never followed. Another file system or subvolume is
//! never entered, unless the request names it.

use super::disks;
use super::live::{Branch, LivePart, Totals};
use super::places::real;
use super::problem::Problem;
use super::tree::{Found, Kind, NodeId, Tree, nanoseconds};
use dua_core::{Entry, Metadata, Options, Order};
use std::collections::{BTreeMap, HashSet};
use std::ffi::OsStr;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant, SystemTime};

/// How often the live counts are reported.
const REPORT_EVERY: Duration = Duration::from_millis(100);
/// How often the circle changes meanwhile. The eye follows no faster.
const DRAW_EVERY: Duration = Duration::from_millis(500);

/// What to analyse.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Request {
    pub root: PathBuf,
    /// Mount points and subvolumes below `root` to enter all the same.
    pub enter: Vec<PathBuf>,
    /// Folders that the user left out: seen and not read.
    pub leave_out: Vec<PathBuf>,
}

impl Request {
    pub fn folder(root: impl Into<PathBuf>) -> Self {
        Self {
            root: root.into(),
            enter: Vec::new(),
            leave_out: Vec::new(),
        }
    }

    /// A whole disk, with its parts that are mounted on their own.
    pub fn disk(disk: &disks::Disk) -> Self {
        Self {
            root: disk.root.clone(),
            enter: disk.parts.clone(),
            leave_out: Vec::new(),
        }
    }

    /// The same without the folders of `list`, wherever they are.
    pub fn without(self, list: impl IntoIterator<Item = PathBuf>) -> Self {
        Self {
            leave_out: list.into_iter().collect(),
            ..self
        }
    }

    /// The request with its paths as the system knows them. The user may start
    /// from a link; below the start, none is followed. Of the folders to leave
    /// out, only those below the start are kept, which cannot be told before. The
    /// start itself is always read: somebody asked for it by name.
    pub fn real(self) -> Result<Self, ScanError> {
        let unreadable = |error: io::Error| ScanError::Root(error.into());
        let root = real(&self.root).map_err(unreadable)?;
        if !root.metadata().map_err(unreadable)?.is_dir() {
            return Err(ScanError::NotAFolder);
        }
        let enter = self.enter.iter().filter_map(|path| real(path).ok());
        let mut leave_out = self.leave_out;
        leave_out.retain(|path| path.starts_with(&root) && *path != root);
        Ok(Self {
            enter: enter.collect(),
            root,
            leave_out,
        })
    }
}

impl Request {
    /// The same for a folder below its start.
    pub fn below(&self, folder: &Path) -> Self {
        let inside = |paths: &[PathBuf]| {
            let paths = paths.iter();
            paths
                .filter(|path| path.starts_with(folder) && *path != folder)
                .cloned()
                .collect()
        };
        Self {
            root: folder.to_path_buf(),
            enter: inside(&self.enter),
            leave_out: inside(&self.leave_out),
        }
    }
}

/// The counts while the analysis runs.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Progress {
    pub files: u64,
    pub folders: u64,
    pub size: u64,
    pub unreadable: u64,
}

impl Progress {
    /// Both together, for folders that are read one after the other.
    pub fn and(self, other: Self) -> Self {
        Self {
            files: self.files + other.files,
            folders: self.folders + other.folders,
            size: self.size + other.size,
            unreadable: self.unreadable + other.unreadable,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ScanError {
    Cancelled,
    NotAFolder,
    /// The starting point cannot be read.
    Root(Problem),
    /// The disk that has to be read again is not there.
    Away(PathBuf),
    /// The analysis stopped before the end.
    Stopped(Problem),
}

/// A sign of what a folder is, given by the name of something in it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mark {
    /// A `CACHEDIR.TAG` file: maybe a cargo build folder.
    CacheTag,
    NodeModules,
    SteamShaders,
    /// A `.git` folder, or the `.git` file of a worktree or submodule.
    Git,
    /// A `HEAD` file: maybe a Git repository without a work folder.
    Head,
    /// A `snapshots` folder: maybe a restic repository.
    Snapshots,
    LilypadVault,
    /// A file that cargo locks while it builds.
    CargoLock,
    /// A file that Firefox or Chromium keeps in each profile.
    BrowserProfile,
    /// A `system.reg` file: maybe a Wine prefix.
    WinePrefix,
    /// A `compatdata` folder: maybe the Wine prefixes of Steam.
    SteamPrefixes,
    /// A `userdata` folder: maybe the saved games of Steam.
    SteamSaves,
    VirtualDisk,
    /// Maybe the disk of a virtual machine, or a photo.
    DiskImage,
}

impl Mark {
    /// The sign that `name` gives, and whether it is about the folder that
    /// holds it, not about the entry itself.
    pub fn of(name: &OsStr, is_folder: bool) -> Option<(Self, bool)> {
        // First, because its name may not be valid text.
        if !is_folder && is_vault(Path::new(name)) {
            return Some((Self::LilypadVault, true));
        }
        if let Some(disk) = Self::of_disk(Path::new(name)).filter(|_| !is_folder) {
            return Some((disk, false));
        }
        match (name.to_str()?, is_folder) {
            (".git", _) => Some((Self::Git, true)),
            ("snapshots", true) => Some((Self::Snapshots, true)),
            ("node_modules", true) => Some((Self::NodeModules, false)),
            ("shadercache", true) => Some((Self::SteamShaders, false)),
            ("CACHEDIR.TAG", false) => Some((Self::CacheTag, true)),
            ("HEAD", false) => Some((Self::Head, true)),
            ("places.sqlite" | "Login Data", false) => Some((Self::BrowserProfile, true)),
            ("system.reg", false) => Some((Self::WinePrefix, true)),
            ("compatdata", true) => Some((Self::SteamPrefixes, false)),
            ("userdata", true) => Some((Self::SteamSaves, false)),
            (".cargo-lock" | ".cargo-build-lock" | ".cargo-artifact-lock", false) => {
                Some((Self::CargoLock, true))
            }
            _ => None,
        }
    }

    /// Whether the name of a file is one of a whole disk.
    fn of_disk(path: &Path) -> Option<Self> {
        const DISKS: [&str; 6] = ["qcow2", "qcow", "vdi", "vmdk", "vhd", "vhdx"];
        const MAYBE: [&str; 2] = ["img", "raw"];
        let end = path.extension()?;
        let is_one_of = |ends: &[&str]| ends.iter().any(|known| end.eq_ignore_ascii_case(known));
        if is_one_of(&DISKS) {
            Some(Self::VirtualDisk)
        } else {
            is_one_of(&MAYBE).then_some(Self::DiskImage)
        }
    }
}

/// Whether a file is a Lilypad vault, wherever it was copied.
pub fn is_vault(path: &Path) -> bool {
    path.extension()
        .is_some_and(|end| end.eq_ignore_ascii_case("lily"))
}

/// The result of a scan.
#[derive(Debug, Clone)]
pub struct Scan {
    pub tree: Tree,
    /// The folders that could not be read, whole or in part, and why.
    pub unreadable: BTreeMap<PathBuf, Problem>,
    pub marks: Vec<(Mark, NodeId)>,
    /// It was stopped before the end: there is more than what it says.
    pub is_partial: bool,
}

/// What a scan tells while it runs.
#[derive(Debug, Clone)]
pub enum Told {
    Counts(Progress),
    /// The two rings of the circle, as far as they are known.
    Circle(Vec<LivePart>),
}

/// Where the scan stops.
struct Limits {
    mount_points: HashSet<PathBuf>,
    entered: HashSet<PathBuf>,
    left_out: HashSet<PathBuf>,
    /// The device of the root and of every entered part. Empty where the
    /// system does not number them.
    devices: HashSet<u64>,
}

impl Limits {
    fn new(request: &Request) -> Self {
        let mut mount_points = disks::mount_points();
        mount_points.remove(&request.root);
        let devices = std::iter::once(&request.root)
            .chain(&request.enter)
            .filter_map(|path| Entry::from_path(path, Options::default()).ok())
            .filter_map(|entry| device(entry.metadata?.as_ref().ok()?))
            .collect();
        Self {
            mount_points,
            entered: request.enter.iter().cloned().collect(),
            left_out: request.leave_out.iter().cloned().collect(),
            devices,
        }
    }

    /// Why a folder is not entered, if it is not.
    fn stop_at(&self, entry: &Entry) -> Option<Kind> {
        let path = entry.path();
        if self.left_out.contains(&path) {
            return Some(Kind::LeftOut);
        }
        if self.entered.contains(&path) {
            return None;
        }
        if self.mount_points.contains(&path) {
            return Some(Kind::Mount);
        }
        let other_device = match &entry.metadata {
            Some(Ok(metadata)) => {
                device(metadata).is_some_and(|device| !self.devices.contains(&device))
            }
            _ => false,
        };
        // Without a mount point of its own, another device is a subvolume on
        // Linux and a mounted disk elsewhere.
        other_device.then_some(if cfg!(target_os = "linux") {
            Kind::Subvolume
        } else {
            Kind::Mount
        })
    }
}

/// Reads everything below `request.root`. Blocks until the end, so the window
/// goes through [`super::analysis::start`].
pub fn scan(
    request: &Request,
    cancelled: &AtomicBool,
    report: impl FnMut(Progress),
) -> Result<Scan, ScanError> {
    scan_with(threads(), request, cancelled, report)
}

fn threads() -> usize {
    thread::available_parallelism().map_or(4, |count| count.get().min(16))
}

/// The same on this many threads.
pub fn scan_with(
    threads: usize,
    request: &Request,
    cancelled: &AtomicBool,
    mut report: impl FnMut(Progress),
) -> Result<Scan, ScanError> {
    let scan = read(threads, request, cancelled, |told| {
        if let Told::Counts(progress) = told {
            report(progress);
        }
    })?;
    if scan.is_partial {
        return Err(ScanError::Cancelled);
    }
    Ok(scan)
}

/// The same for somebody who watches. Stopping it gives what was read so far.
pub fn scan_live(
    request: &Request,
    cancelled: &AtomicBool,
    report: impl FnMut(Told),
) -> Result<Scan, ScanError> {
    read(threads(), request, cancelled, report)
}

fn read(
    threads: usize,
    request: &Request,
    cancelled: &AtomicBool,
    mut report: impl FnMut(Told),
) -> Result<Scan, ScanError> {
    let limits = std::sync::Arc::new(Limits::new(request));
    let descend = {
        let limits = std::sync::Arc::clone(&limits);
        // Without its metadata, a folder gets no node to hold what is in it.
        move |entry: &Entry| {
            matches!(entry.metadata, Some(Ok(_))) && limits.stop_at(entry).is_none()
        }
    };
    let mut walk = dua_core::walk(
        &request.root,
        threads,
        Order::ParentFirst,
        Options::default(),
        descend,
    );

    let mut reader = match walk.next_cancellable(cancelled) {
        Some(Ok(root)) => Reader::new(&request.root, &root)?,
        Some(Err(error)) => return Err(ScanError::Root(error.io_error().into())),
        None => return Err(ScanError::Cancelled),
    };
    let mut reported = Instant::now();
    let mut drawn = reported;
    while let Some(entry) = walk.next_cancellable(cancelled) {
        match entry {
            Ok(entry) => reader.add(&entry, &limits),
            Err(error) => match error.path() {
                Some(path) => reader.unreadable(path, error.io_error()),
                None => return Err(ScanError::Stopped(error.io_error().into())),
            },
        }
        // Reading the clock for each entry would cost more than the entry.
        if reader.progress.files % 256 == 0 && reported.elapsed() >= REPORT_EVERY {
            reported = Instant::now();
            report(Told::Counts(reader.progress));
            if drawn.elapsed() >= DRAW_EVERY {
                drawn = reported;
                report(Told::Circle(reader.totals.circle()));
            }
        }
    }
    report(Told::Counts(reader.progress));
    reader.tree.finish();
    Ok(Scan {
        tree: reader.tree,
        unreadable: reader.unreadable,
        marks: reader.marks,
        is_partial: cancelled.load(Ordering::Relaxed),
    })
}

/// Turns the entries of a walk into a tree.
struct Reader {
    tree: Tree,
    /// The node of each folder, and its part of the circle, by the number the walk
    /// gave it.
    folders: Vec<(NodeId, Branch)>,
    totals: Totals,
    unreadable: BTreeMap<PathBuf, Problem>,
    marks: Vec<(Mark, NodeId)>,
    progress: Progress,
}

impl Reader {
    fn new(path: &Path, root: &Entry) -> Result<Self, ScanError> {
        let metadata = match &root.metadata {
            Some(Ok(metadata)) => metadata,
            Some(Err(error)) => return Err(ScanError::Root(error.into())),
            None => return Err(ScanError::Root(Problem::Gone)),
        };
        let kind = if root.file_type.is_dir() {
            Kind::Folder
        } else {
            Kind::File
        };
        let tree = Tree::new(path, found(root, kind, metadata));
        let mut marks = Vec::new();
        if kind == Kind::File && is_vault(path) {
            marks.push((Mark::LilypadVault, tree.root()));
        }
        if let Some(disk) = Mark::of_disk(path).filter(|_| kind == Kind::File) {
            marks.push((disk, tree.root()));
        }
        Ok(Self {
            folders: vec![(tree.root(), Branch::WHOLE)],
            totals: Totals::default(),
            tree,
            unreadable: BTreeMap::new(),
            marks,
            progress: Progress::default(),
        })
    }

    fn add(&mut self, entry: &Entry, limits: &Limits) {
        // The walk gives a folder before what it holds, so it is known here.
        let (folder, branch) = entry
            .parent_directory_id
            .map_or((self.tree.root(), Branch::WHOLE), |id| {
                self.folders[id.index()]
            });
        let metadata = match &entry.metadata {
            Some(Ok(metadata)) => metadata,
            Some(Err(error)) => {
                self.unreadable(&entry.parent_path, error);
                return;
            }
            None => return,
        };

        let is_folder = entry.file_type.is_dir();
        let node = if is_folder {
            self.progress.folders += 1;
            let kind = limits.stop_at(entry).unwrap_or(Kind::Folder);
            let mut found = found(entry, kind, metadata);
            if kind != Kind::Folder {
                found.size = 0;
            }
            self.progress.size += found.size;
            let branch = self.totals.add_folder(branch, found.name, found.size);
            let node = self.tree.add(folder, found);
            if let (Some(id), Some(node)) = (entry.directory_id, node) {
                let id = id.index();
                if self.folders.len() <= id {
                    let whole = (self.tree.root(), Branch::WHOLE);
                    self.folders.resize(id + 1, whole);
                }
                self.folders[id] = (node, branch);
            }
            node
        } else {
            self.progress.files += 1;
            let found = found(entry, Kind::File, metadata);
            let size = found.size;
            if let Some((identity, names)) = shared_identity(metadata) {
                let (node, is_new) = self.tree.add_link(folder, found, identity, names);
                if is_new {
                    self.progress.size += size;
                    self.totals.add_file(branch, &entry.file_name, size);
                }
                node
            } else {
                self.progress.size += size;
                self.totals.add_file(branch, &entry.file_name, size);
                self.tree.add(folder, found)
            }
        };

        if let Some((mark, about_folder)) = Mark::of(&entry.file_name, is_folder) {
            let node = if about_folder { Some(folder) } else { node };
            self.marks.extend(node.map(|node| (mark, node)));
        }
    }

    fn unreadable(&mut self, path: &Path, error: &io::Error) {
        // Deleted since its folder was read: nothing is missing.
        if error.kind() == io::ErrorKind::NotFound || self.unreadable.contains_key(path) {
            return;
        }
        self.progress.unreadable += 1;
        self.unreadable.insert(path.to_path_buf(), error.into());
    }
}

fn found<'a>(entry: &'a Entry, kind: Kind, metadata: &Metadata) -> Found<'a> {
    let modified = metadata.modified().map_or(0, nanoseconds);
    // The length of a folder says how its system stores it. Windows brings the
    // date of a folder up to date later in the list of its parent, so there the
    // seal relies on the files.
    let is_folder = entry.file_type.is_dir();
    let length = if is_folder { 0 } else { metadata.len() };
    let sealed_date = if is_folder && cfg!(windows) {
        0
    } else {
        modified
    };
    let sort = (is_folder, entry.file_type.is_symlink());
    Found {
        name: &entry.file_name,
        kind,
        size: allocated(metadata),
        modified,
        seal: seal(&entry.file_name, sort, length, sealed_date),
    }
}

/// `sort` is whether it is a folder, and whether it is a link.
fn seal(name: &OsStr, sort: (bool, bool), length: u64, modified: i64) -> u64 {
    // DefaultHasher::new always gives the same sum in one run of the program,
    // and a seal is never saved.
    let mut seal = DefaultHasher::new();
    name.hash(&mut seal);
    sort.hash(&mut seal);
    (length, modified).hash(&mut seal);
    seal.finish()
}

/// The seal that an analysis gives to a file with this name, length and date.
pub fn seal_of_file(name: &OsStr, length: u64, modified: SystemTime) -> u64 {
    seal(name, (false, false), length, nanoseconds(modified))
}

/// The space a file takes, as opposed to its length.
#[cfg(any(windows, target_os = "macos"))]
fn allocated(metadata: &Metadata) -> u64 {
    metadata.allocated_size()
}

#[cfg(not(any(windows, target_os = "macos")))]
fn allocated(metadata: &Metadata) -> u64 {
    use std::os::unix::fs::MetadataExt;
    metadata.blocks() * 512
}

/// The number of the disk an entry is on.
#[cfg(windows)]
fn device(_: &Metadata) -> Option<u64> {
    None
}

#[cfg(unix)]
#[allow(clippy::unnecessary_wraps)] // Windows has none.
fn device(metadata: &Metadata) -> Option<u64> {
    #[cfg(not(target_os = "macos"))]
    use std::os::unix::fs::MetadataExt;
    Some(metadata.dev())
}

/// What identifies a file that may have several names, and how many it has.
/// Windows does not give the number of names while it lists a folder.
#[cfg(windows)]
fn shared_identity(metadata: &Metadata) -> Option<((u64, u64), Option<u32>)> {
    metadata.hard_link_id().map(|id| (id, None))
}

#[cfg(unix)]
fn shared_identity(metadata: &Metadata) -> Option<((u64, u64), Option<u32>)> {
    #[cfg(not(target_os = "macos"))]
    use std::os::unix::fs::MetadataExt;
    let names = metadata.nlink();
    (names > 1).then(|| {
        (
            (metadata.dev(), metadata.ino()),
            Some(u32::try_from(names).unwrap_or(u32::MAX)),
        )
    })
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::preferences::tests::Folder;
    use std::fs;

    /// Scans `path`, which must work.
    pub fn read(path: &Path) -> Scan {
        scan(&Request::folder(path), &AtomicBool::new(false), |_| ()).unwrap()
    }

    /// Writes a file of `size` bytes that takes its place on the disk.
    pub fn write(path: &Path, size: usize) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, vec![b'x'; size]).unwrap();
    }

    fn total(scan: &Scan) -> u64 {
        scan.tree.node(scan.tree.root()).size
    }

    #[test]
    fn totals_add_up_and_small_files_are_grouped() {
        let folder = Folder::new("scan-totals");
        let top = &folder.0;
        write(&top.join("a/big"), 300_000);
        write(&top.join("a/deep/deeper/big"), 200_000);
        for index in 0..20 {
            write(&top.join(format!("a/small-{index}")), 1_000);
        }

        let Scan {
            tree, unreadable, ..
        } = read(top);
        assert!(unreadable.is_empty());
        let a = tree.find(&top.join("a")).unwrap();
        let node = tree.node(a);
        assert_eq!((node.files, node.small_files), (22, 20));
        assert_eq!(tree.find(&top.join("a/small-1")), None);

        // Every folder is worth what it holds, plus what it takes itself.
        for id in tree
            .below(tree.root())
            .filter(|id| tree.node(*id).is_folder())
        {
            let held: u64 = tree.children(id).iter().map(|id| tree.node(*id).size).sum();
            let own = tree.node(id).size - held - tree.node(id).small_size;
            assert!(own <= 64 * 1024, "{:?} takes {own} itself", tree.path(id));
        }
        let names: Vec<_> = tree.children(a).iter().map(|id| tree.name(*id)).collect();
        assert_eq!(names, ["big", "deep"], "largest first");
        assert_eq!(tree.node(tree.root()).files, 22);
        assert_eq!(tree.path(a), top.join("a"));
    }

    #[test]
    fn a_file_with_three_names_counts_once_and_always_in_the_same_place() {
        let folder = Folder::new("scan-links");
        let top = &folder.0;
        write(&top.join("b/file"), 500_000);
        fs::create_dir_all(top.join("a/deep")).unwrap();
        fs::create_dir_all(top.join("c")).unwrap();
        fs::hard_link(top.join("b/file"), top.join("a/deep/file")).unwrap();
        fs::hard_link(top.join("b/file"), top.join("c/file")).unwrap();
        // Small ones too, twice in one folder.
        write(&top.join("c/small"), 10_000);
        fs::hard_link(top.join("c/small"), top.join("c/small-2")).unwrap();

        let first = read(top);
        let alone = read(&top.join("b"));
        assert!(total(&first) < 2 * 500_000);
        assert!(total(&alone) >= 500_000);
        for _ in 0..5 {
            let Scan { tree, .. } = read(top);
            let kind = |path: &str| tree.node(tree.find(&top.join(path)).unwrap()).kind;
            assert_eq!(kind("a/deep/file"), Kind::SharedFile);
            assert_eq!(kind("b/file"), Kind::CountedElsewhere);
            assert_eq!(kind("c/file"), Kind::CountedElsewhere);
        }

        let tree = &first.tree;
        let node = |path: &str| tree.find(&top.join(path)).unwrap();
        let c = tree.node(node("c"));
        assert_eq!(c.small_files, 2, "both names are files");
        assert!(c.small_size < 20_000, "its content counts once");

        // Only the last name to go frees the space.
        assert_eq!(tree.gain(&[node("a/deep/file")]), 0);
        assert_eq!(
            tree.gain(&[node("a"), node("b")]),
            tree.node(node("a")).size + tree.node(node("b")).size
                - tree.node(node("a/deep/file")).size
        );
        let every = [node("a"), node("b"), node("c")];
        let sizes: u64 = every.iter().map(|id| tree.node(*id).size).sum();
        assert_eq!(tree.gain(&every), sizes);
        assert_eq!(tree.gain(&[tree.root(), node("a")]), total(&first));
    }

    #[test]
    fn removing_a_counted_name_counts_the_file_under_another() {
        let folder = Folder::new("scan-remove");
        let top = &folder.0;
        write(&top.join("a/file"), 500_000);
        write(&top.join("a/other"), 100_000);
        write(&top.join("b/more"), 100_000);
        write(&top.join("b/both"), 200_000);
        fs::hard_link(top.join("b/both"), top.join("b/both-2")).unwrap();
        fs::hard_link(top.join("a/file"), top.join("b/file")).unwrap();

        let mut tree = read(top).tree;
        tree.remove(tree.find(&top.join("a")).unwrap());
        fs::remove_dir_all(top.join("a")).unwrap();
        let fresh = read(top).tree;

        let list = |tree: &Tree| -> Vec<_> {
            tree.below(tree.root())
                .map(|id| {
                    let node = tree.node(id);
                    (
                        tree.path(id),
                        node.size,
                        node.files,
                        node.kind,
                        node.small_size,
                    )
                })
                .collect()
        };
        assert_eq!(list(&tree), list(&fresh));
        assert_eq!(tree.find(&top.join("a")), None);
        let file = tree.find(&top.join("b/file")).unwrap();
        assert_eq!(tree.gain(&[file]), tree.node(file).size);

        // Nothing is left of a file once its last name goes.
        let b = tree.find(&top.join("b")).unwrap();
        tree.remove(b);
        let root = tree.node(tree.root());
        assert_eq!((tree.gain(&[tree.root()]), root.files), (root.size, 0));
    }

    #[test]
    fn large_files_are_filtered_by_size_and_age() {
        let folder = Folder::new("scan-large");
        let top = &folder.0;
        write(&top.join("old"), 400_000);
        write(&top.join("new"), 500_000);
        write(&top.join("medium"), 100_000);
        let long_ago = std::time::SystemTime::now() - Duration::from_secs(400 * 86_400);
        fs::File::options()
            .write(true)
            .open(top.join("old"))
            .unwrap()
            .set_modified(long_ago)
            .unwrap();

        let tree = read(top).tree;
        let names = |minimum, days: Option<u64>| -> Vec<_> {
            let since =
                days.map(|days| std::time::SystemTime::now() - Duration::from_secs(days * 86_400));
            tree.large_files(minimum, since)
                .into_iter()
                .map(|id| tree.name(id).to_owned())
                .collect()
        };
        assert_eq!(names(200_000, None), ["new", "old"]);
        assert_eq!(names(0, None), ["new", "old", "medium"]);
        assert_eq!(names(0, Some(365)), ["old"]);
        assert_eq!(names(0, Some(500)), [""; 0]);
        let old = tree.node(tree.find(&top.join("old")).unwrap()).modified();
        assert!(old.duration_since(long_ago).unwrap_or_default() < Duration::from_secs(1));
    }

    #[test]
    fn a_folder_that_was_left_out_is_seen_and_not_read() {
        let folder = Folder::new("scan-left-out");
        let top = &real(&folder.0).unwrap();
        write(&top.join("a/deep/file"), 300_000);
        write(&top.join("a/file"), 200_000);
        let list = [top.join("a/deep"), top.clone(), "/elsewhere".into()];
        let request = Request::folder(top).without(list).real().unwrap();
        assert_eq!(request.leave_out, [top.join("a/deep")]);

        let scan = scan(&request, &AtomicBool::new(false), |_| ()).unwrap();
        let node = scan.tree.find(&top.join("a/deep")).unwrap();
        let node = scan.tree.node(node);
        assert_eq!((node.kind, node.size, node.files), (Kind::LeftOut, 0, 0));
        assert!((200_000..300_000).contains(&total(&scan)));
        assert_eq!(scan.tree.find(&top.join("a/deep/file")), None);

        // Leaving it out of an analysis that is there gives the same tree.
        let mut whole = read(top).tree;
        let node = whole.find(&top.join("a/deep")).unwrap();
        whole.leave_out(node);
        let list = |tree: &Tree| -> Vec<_> {
            let nodes = tree.below(tree.root());
            nodes
                .map(|id| (tree.path(id), tree.node(id)))
                .map(|(path, node)| (path, node.size, node.files, node.kind))
                .collect()
        };
        assert_eq!(list(&whole), list(&scan.tree));
    }

    #[test]
    fn a_cancelled_scan_gives_nothing() {
        let folder = Folder::new("scan-cancel");
        write(&folder.0.join("a/file"), 10);
        let result = scan(&Request::folder(&folder.0), &AtomicBool::new(true), |_| ());
        assert_eq!(result.unwrap_err(), ScanError::Cancelled);

        let missing = scan(
            &Request::folder(folder.0.join("nowhere")),
            &AtomicBool::new(false),
            |_| (),
        );
        assert!(matches!(missing, Err(ScanError::Root(_))));
    }

    #[test]
    fn the_seal_changes_with_any_file_inside() {
        let folder = Folder::new("scan-seal");
        let top = &folder.0;
        write(&top.join("a/b/file"), 100);
        write(&top.join("a/large"), 100_000);
        let seal = |path: &Path| {
            let tree = read(path).tree;
            tree.node(tree.root()).seal
        };
        let whole = read(top).tree;
        let a = whole.find(&top.join("a")).unwrap();
        let first = seal(&top.join("a"));
        assert_eq!(
            whole.node(a).seal,
            first,
            "the same alone and in its folder"
        );

        write(&top.join("a/b/file"), 101);
        let second = seal(&top.join("a"));
        assert_ne!(first, second);
        fs::rename(top.join("a/b/file"), top.join("a/b/renamed")).unwrap();
        assert_ne!(second, seal(&top.join("a")));
    }

    #[cfg(unix)]
    mod unix {
        use super::*;
        #[cfg(target_os = "linux")]
        use std::os::unix::ffi::OsStringExt;
        use std::os::unix::fs::{PermissionsExt, symlink};

        #[test]
        fn a_link_is_never_followed_even_in_a_loop() {
            let folder = Folder::new("scan-loop");
            let (top, outside) = (folder.0.join("top"), folder.0.join("outside"));
            write(&top.join("a/file"), 100_000);
            write(&outside.join("huge"), 1_000_000);
            symlink(&top, top.join("a/loop")).unwrap();
            symlink("..", top.join("a/up")).unwrap();
            symlink(&outside, top.join("elsewhere")).unwrap();
            symlink("nowhere", top.join("broken")).unwrap();

            let scan = read(&top);
            assert!(total(&scan) < 500_000);
            assert_eq!(scan.tree.node(scan.tree.root()).files, 5);
            assert_eq!(scan.tree.find(&top.join("elsewhere")), None);
        }

        #[test]
        fn an_unreadable_folder_is_listed_and_the_rest_is_read() {
            let folder = Folder::new("scan-closed");
            let top = &folder.0;
            write(&top.join("closed/file"), 100_000);
            write(&top.join("list-only/file"), 100_000);
            write(&top.join("open/file"), 100_000);
            let mode = |path: &str, mode| {
                fs::set_permissions(top.join(path), fs::Permissions::from_mode(mode)).unwrap();
            };
            mode("closed", 0o000);
            // The names can be read and nothing else.
            mode("list-only", 0o444);
            let is_root = fs::read_dir(top.join("closed")).is_ok();
            let scan = read(top);
            mode("closed", 0o755);
            mode("list-only", 0o755);

            if is_root {
                return; // Nothing is unreadable for root.
            }
            let listed: Vec<_> = scan.unreadable.keys().cloned().collect();
            assert_eq!(listed, [top.join("closed"), top.join("list-only")]);
            assert!(scan.tree.find(&top.join("open/file")).is_some());
        }

        #[test]
        #[cfg(target_os = "linux")] // macOS refuses such a name.
        fn a_name_that_is_not_text_is_kept() {
            let folder = Folder::new("scan-bytes");
            let name = std::ffi::OsString::from_vec(b"caf\xe9 \xff".to_vec());
            let path = folder.0.join(&name).join("file");
            write(&path, 100_000);

            let vault = std::ffi::OsString::from_vec(b"priv\xe9.LILY".to_vec());
            write(&folder.0.join(vault), 100);

            let Scan { tree, marks, .. } = read(&folder.0);
            let found = tree.find(&path).unwrap();
            assert_eq!(tree.path(found), path);
            assert_eq!(marks, [(Mark::LilypadVault, tree.root())]);
        }
    }

    /// `/dev` holds other file systems on every Linux, in a container too.
    #[test]
    #[cfg(target_os = "linux")]
    fn another_file_system_is_seen_and_not_entered() {
        let root = Path::new("/dev");
        let shown = |scan: &Scan| {
            let node = scan.tree.find(Path::new("/dev/pts")).unwrap();
            (scan.tree.node(node).kind, scan.tree.children(node).len())
        };
        assert_eq!(shown(&read(root)), (Kind::Mount, 0));

        let request = Request {
            enter: vec!["/dev/pts".into()],
            ..Request::folder(root)
        };
        let entered = scan(&request, &AtomicBool::new(false), |_| ()).unwrap();
        assert_eq!(shown(&entered).0, Kind::Folder);
        let node = entered.tree.find(Path::new("/dev/pts")).unwrap();
        assert!(entered.tree.node(node).files > 0, "it was read");
    }

    /// Needs btrfs and its program, so it does nothing elsewhere.
    #[test]
    #[cfg(target_os = "linux")]
    fn a_subvolume_is_seen_and_not_entered() {
        let folder = Folder::new("scan-subvolume");
        let inner = folder.0.join("inner");
        let made = std::process::Command::new("btrfs")
            .args(["subvolume", "create"])
            .arg(&inner)
            .output()
            .is_ok_and(|output| output.status.success());
        if !made {
            return;
        }
        write(&inner.join("file"), 100_000);

        let scan = read(&folder.0);
        let node = scan.tree.find(&inner).unwrap();
        assert_eq!(scan.tree.node(node).kind, Kind::Subvolume);
        assert_eq!(scan.tree.node(node).size, 0);
    }

    /// Run with `cargo test --release -- --ignored --nocapture a_million`.
    #[test]
    #[ignore = "writes a million files"]
    fn a_million_small_files_stay_fast_and_light() {
        let folder = Folder::new("scan-million");
        for index in 0..1_000 {
            let path = folder.0.join(format!("{}/{index}", index % 10));
            fs::create_dir_all(&path).unwrap();
            for file in 0..1_000 {
                fs::write(path.join(format!("file-{file}")), b"x").unwrap();
            }
        }
        let start = Instant::now();
        let scan = read(&folder.0);
        let took = start.elapsed();
        println!(
            "{took:?}, {} nodes",
            scan.tree.below(scan.tree.root()).count()
        );
        #[cfg(target_os = "linux")]
        for line in fs::read_to_string("/proc/self/status").unwrap().lines() {
            if line.starts_with("VmHWM") {
                println!("{line}");
            }
        }
        assert_eq!(scan.tree.node(scan.tree.root()).files, 1_000_000);
        assert!(took < Duration::from_secs(20));
    }
}
