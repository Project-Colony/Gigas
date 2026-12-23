//! Where identical files are normal, or not to be touched: the folders where nobody
//! looks for them, and the files that never go to the bin.

use crate::engine::analysis::Report;
use crate::engine::bin::Guard;
use crate::engine::disks;
use crate::engine::places::Places;
use crate::engine::scan::{Mark, is_vault};
use crate::engine::storage::open_normal;
use crate::engine::tree::{NodeId, Tree};
use crate::i18n::t;
use std::collections::{HashMap, HashSet};
use std::ffi::OsStr;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

/// Why a file does not go to the bin, though another one has its content.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stays {
    /// Steam put it there, and would download it again.
    Steam,
    /// A program finds it by its place.
    Program,
    /// It is in a Git repository.
    Repository,
    /// Its other names keep its space.
    SeveralNames,
}

impl Stays {
    /// The sentence to show, in the active language.
    pub fn message(self) -> &'static str {
        t(match self {
            Self::Steam => "copy_stays_steam",
            Self::Program => "copy_stays_program",
            Self::Repository => "copy_stays_repository",
            Self::SeveralNames => "copy_stays_names",
        })
    }
}

/// How far below its folder a program can have its libraries:
/// `Game/Engine/Binaries/Linux`.
const DEPTH: usize = 3;

/// The rules for the folders of one analysis. Each folder is looked at once.
pub struct Rules<'a> {
    report: &'a Report,
    guard: &'a Guard,
    /// The folders that the user ticked.
    chosen: &'a [PathBuf],
    /// Where a disk starts.
    tops: HashSet<PathBuf>,
    closed: HashSet<NodeId>,
    skipped: HashMap<NodeId, bool>,
    stays: HashMap<NodeId, Option<Stays>>,
    owners: HashMap<NodeId, Option<Stays>>,
    programs: HashMap<NodeId, Parts>,
}

/// What a folder has of a program, right in it.
#[derive(Debug, Clone, Copy, Default)]
struct Parts {
    library: bool,
    /// Something that can be started.
    start: bool,
}

impl<'a> Rules<'a> {
    pub fn new(report: &'a Report, guard: &'a Guard, chosen: &'a [PathBuf]) -> Self {
        Self {
            closed: closed(report),
            report,
            guard,
            chosen,
            tops: disks::mount_points(),
            skipped: HashMap::new(),
            stays: HashMap::new(),
            owners: HashMap::new(),
            programs: HashMap::new(),
        }
    }

    fn tree(&self) -> &'a Tree {
        &self.report.scan.tree
    }

    /// Whether nobody looks at `file` because of what it is. [`Self::skips`] is for the
    /// folder that it is in.
    pub fn skips_file(&self, file: NodeId) -> bool {
        is_vault(Path::new(self.tree().name(file)))
            // One file can be on the list of the user.
            || self.guard.protection.keeps_all_of(&self.tree().path(file))
    }

    /// Whether nobody looks into `folder`.
    pub fn skips(&mut self, folder: NodeId) -> bool {
        if let Some(known) = self.skipped.get(&folder) {
            return *known;
        }
        let tree = self.tree();
        let skips = tree.parent(folder).is_some_and(|above| self.skips(above))
            || self.closed.contains(&folder)
            || tree.name(folder) == ".git"
            || self.guard.protection.keeps_all_of(&tree.path(folder));
        self.skipped.insert(folder, skips);
        skips
    }

    /// Why what is in `folder` stays where it is.
    pub fn stays(&mut self, folder: NodeId) -> Option<Stays> {
        if let Some(known) = self.stays.get(&folder) {
            return *known;
        }
        let tree = self.tree();
        let above = match tree.parent(folder) {
            Some(above) => self.stays(above),
            None => self.stays_around(&tree.path(folder)),
        };
        let stays = above.or_else(|| self.owner(folder)).or_else(|| {
            let is_of_a_program = self.is_of_a_program(folder);
            is_of_a_program.then_some(Stays::Program)
        });
        self.stays.insert(folder, stays);
        stays
    }

    /// The same for the folders around the analysis.
    fn stays_around(&self, root: &Path) -> Option<Stays> {
        let around: Vec<_> = root.ancestors().skip(1).collect();
        let mut owners = around.iter().rev();
        let owner = owners.find_map(|folder| belongs_to(folder, &self.guard.places));
        owner.or_else(|| {
            let mut near = around.iter().take(DEPTH);
            let holds = near.any(|folder| !self.is_a_top(folder) && lists_a_program(folder));
            holds.then_some(Stays::Program)
        })
    }

    fn owner(&mut self, folder: NodeId) -> Option<Stays> {
        let path = || self.report.scan.tree.path(folder);
        let owner = self.owners.entry(folder);
        *owner.or_insert_with(|| belongs_to(&path(), &self.guard.places))
    }

    /// Whether a folder is too general for a program in it to say anything about the
    /// rest: a disk, the home folder, the user's own folders.
    fn is_a_top(&self, folder: &Path) -> bool {
        let Places { home, personal, .. } = &self.guard.places;
        folder.parent().is_none()
            // Where macOS puts the other disks.
            || folder.parent() == Some(Path::new("/Volumes"))
            || home.starts_with(folder)
            || personal.iter().any(|own| own == folder)
            || self.tops.contains(folder)
    }

    /// Whether a program is in `folder`, which then needs what is around it. Two copies
    /// of a game have the same files, and both need theirs.
    fn is_of_a_program(&mut self, folder: NodeId) -> bool {
        let path = self.tree().path(folder);
        if self.is_a_top(&path) {
            return false;
        }
        if !self.chosen.iter().any(|chosen| chosen.starts_with(&path)) {
            return self.holds_a_program(folder, DEPTH);
        }
        // The user named this folder, or one in it. It can be a place for everything,
        // with a program somewhere below: only what is laid out as a program counts.
        let parts = self.parts(folder);
        let is_named = self.chosen.contains(&path);
        parts.library
            || parts.start && !is_named
            || self.folders_in(folder).into_iter().any(|inside| {
                is_a_part(self.tree().name(inside)) && self.holds_a_program(inside, DEPTH - 1)
            })
    }

    /// Whether a program is right in `folder`, or up to `depth` folders below.
    fn holds_a_program(&mut self, folder: NodeId, depth: usize) -> bool {
        let parts = self.parts(folder);
        if parts.library || parts.start {
            return true;
        }
        depth > 0
            && self.folders_in(folder).into_iter().any(|inside| {
                // A build, a repository or an environment is about itself.
                let is_apart = self.closed.contains(&inside) || self.owner(inside).is_some();
                !is_apart && self.holds_a_program(inside, depth - 1)
            })
    }

    fn folders_in(&self, folder: NodeId) -> Vec<NodeId> {
        let tree = self.tree();
        let inside = tree.children(folder).iter().copied();
        inside
            .filter(|child| tree.node(*child).is_folder() && tree.name(*child) != ".git")
            .collect()
    }

    fn parts(&mut self, folder: NodeId) -> Parts {
        /// Folders with thousands of names without an end are caches of some kind.
        const MOST_READ: usize = 64;
        let tree = self.tree();
        *self.programs.entry(folder).or_insert_with(|| {
            let mut parts = Parts::default();
            let mut nameless = Vec::new();
            let inside = tree.children(folder).iter().copied();
            for file in inside.filter(|child| !tree.node(*child).is_folder()) {
                match Named::of(tree.name(file)) {
                    Some(Named::Library) => parts.library = true,
                    Some(Named::Start) => parts.start = true,
                    Some(Named::Nothing) => nameless.push(file),
                    None => {}
                }
            }
            // The largest ones first.
            let mut nameless = nameless.into_iter().take(MOST_READ);
            parts.start = parts.start
                || !parts.library && nameless.any(|file| starts_as_a_program(&tree.path(file)));
            parts
        })
    }
}

/// Who a folder belongs to, when it is not the user.
fn belongs_to(folder: &Path, places: &Places) -> Option<Stays> {
    /// Where the system and its programs are.
    const SYSTEM: [&str; 9] = [
        "/usr",
        "/opt",
        "/etc",
        "/var",
        "/nix",
        "/boot",
        "/Applications",
        "/Library",
        "/System",
    ];
    /// The same on Windows, and what Python installs.
    const NAMES: [&str; 6] = [
        "Program Files",
        "Program Files (x86)",
        "ProgramData",
        "Windows",
        "AppData",
        "site-packages",
    ];
    /// What says that a folder is an environment of Python or conda.
    const ENVIRONMENTS: [&str; 2] = ["pyvenv.cfg", "conda-meta"];
    // Some systems keep the home folders in /var/home, and some people keep their
    // settings in a repository that is the home folder.
    if places.home.starts_with(folder) {
        return None;
    }
    let name = folder.file_name().unwrap_or_default();
    let is_hidden = name.as_encoded_bytes().starts_with(b".");
    let of_programs = [&places.config, &places.data, &places.cache, &places.cargo];
    if name == "steamapps" {
        Some(Stays::Steam)
    } else if of_programs.contains(&&folder.to_path_buf())
        // An application of macOS, and what Python and conda install.
        || name.as_encoded_bytes().ends_with(b".app")
        || ENVIRONMENTS.iter().any(|sign| folder.join(sign).symlink_metadata().is_ok())
        || is_hidden && folder.parent() == Some(&places.home)
        || folder == places.home.join("Library")
        || SYSTEM.iter().any(|system| folder == Path::new(system))
        || NAMES.iter().any(|known| name == *known)
    {
        Some(Stays::Program)
    } else {
        let is_repository = folder.join(".git").symlink_metadata().is_ok();
        is_repository.then_some(Stays::Repository)
    }
}

/// The folders whose content is not the user's: known caches, the packages of a project,
/// Windows prefixes, bare repositories, and what is locked as a whole.
fn closed(report: &Report) -> HashSet<NodeId> {
    let tree = &report.scan.tree;
    let caches = report.caches.iter().map(|cache| cache.node);
    let advised = report.advice.iter().map(|advice| advice.node);
    let marked = report.scan.marks.iter().filter_map(|(mark, node)| {
        let is_closed = match mark {
            Mark::WinePrefix => {
                let mut inside = tree.children(*node).iter();
                inside.any(|child| tree.name(*child) == "drive_c")
            }
            Mark::NodeModules | Mark::SteamPrefixes | Mark::SteamShaders => true,
            Mark::Head => crate::engine::git::is_bare(&tree.path(*node)),
            _ => false,
        };
        is_closed.then_some(*node)
    });
    let marked = marked.chain(report.kept.whole());
    caches.chain(advised).chain(marked).collect()
}

/// What the name of a file says about a program.
enum Named {
    Library,
    Start,
    /// It has no end: a program of Linux or macOS, or anything else.
    Nothing,
}

impl Named {
    fn of(name: &OsStr) -> Option<Self> {
        const LIBRARIES: [&str; 3] = ["dll", "so", "dylib"];
        const STARTS: [&str; 4] = ["exe", "x86_64", "x86", "appimage"];
        let name = name.to_string_lossy().to_lowercase();
        let Some((_, end)) = name.rsplit_once('.') else {
            return Some(Self::Nothing);
        };
        if LIBRARIES.contains(&end) || name.contains(".so.") {
            Some(Self::Library)
        } else if STARTS.contains(&end) {
            Some(Self::Start)
        } else {
            // `blender-4.5`.
            let is_a_number = end.bytes().all(|byte| byte.is_ascii_digit());
            is_a_number.then_some(Self::Nothing)
        }
    }
}

/// Whether the first bytes are those of a program of Linux, macOS or Windows.
fn starts_as_a_program(path: &Path) -> bool {
    const SIGNS: [[u8; 4]; 3] = [
        *b"\x7fELF",
        [0xcf, 0xfa, 0xed, 0xfe],
        // For several processors.
        [0xca, 0xfe, 0xba, 0xbe],
    ];
    let mut first = [0; 4];
    let read = open_normal(path).and_then(|mut file| file.read_exact(&mut first));
    read.is_ok() && SIGNS.contains(&first)
}

/// Whether a folder has the name of a part of a program, as in `Game/Binaries`.
fn is_a_part(name: &OsStr) -> bool {
    const PARTS: [&str; 7] = ["bin", "bin64", "binaries", "engine", "lib", "lib64", "libs"];
    let name = name.to_string_lossy().to_lowercase();
    PARTS.contains(&name.as_str())
}

/// Whether a folder that no analysis read is laid out as the one of a program.
fn lists_a_program(folder: &Path) -> bool {
    let entries = fs::read_dir(folder).into_iter().flatten().flatten();
    entries.into_iter().any(|entry| {
        let is_folder = entry.file_type().is_ok_and(|kind| kind.is_dir());
        let name = entry.file_name();
        if is_folder {
            is_a_part(&name)
        } else {
            matches!(Named::of(&name), Some(Named::Library | Named::Start))
        }
    })
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    #[test]
    fn the_folders_around_the_home_folder_say_nothing_about_it() {
        let places = Places::below(Path::new("/var/home/ada"));
        let of = |folder: &str| belongs_to(Path::new(folder), &places);
        assert_eq!((of("/var"), of("/var/home/ada")), (None, None));
        assert_eq!(of("/usr"), Some(Stays::Program));
        assert_eq!(of("/var/home/ada/.config"), Some(Stays::Program));
        assert_eq!(of("/var/home/ada/Films"), None);
        assert_eq!(of("/mnt/Jeux/steamapps"), Some(Stays::Steam));
    }
}
