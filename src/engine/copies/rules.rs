//! Where identical files are normal, or not to be touched: the folders where nobody
//! looks for them, and the files that never go to the bin.

use crate::engine::analysis::Report;
use crate::engine::bin::Guard;
use crate::engine::places::Places;
use crate::engine::scan::{Mark, is_vault};
use crate::engine::tree::{NodeId, Tree};
use crate::i18n::t;
use std::collections::{HashMap, HashSet};
use std::ffi::OsStr;
use std::path::Path;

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

/// The rules for the folders of one analysis. Each folder is looked at once.
pub struct Rules<'a> {
    report: &'a Report,
    guard: &'a Guard,
    closed: HashSet<NodeId>,
    skipped: HashMap<NodeId, bool>,
    stays: HashMap<NodeId, Option<Stays>>,
}

impl<'a> Rules<'a> {
    pub fn new(report: &'a Report, guard: &'a Guard) -> Self {
        Self {
            closed: closed(report),
            report,
            guard,
            skipped: HashMap::new(),
            stays: HashMap::new(),
        }
    }

    fn tree(&self) -> &'a Tree {
        &self.report.scan.tree
    }

    /// Whether nobody looks at `file`, because of what it is or where it is.
    pub fn skips_file(&mut self, file: NodeId) -> bool {
        let folder = self.tree().parent(file);
        is_vault(Path::new(self.tree().name(file)))
            || folder.is_none_or(|folder| self.skips(folder))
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
        let path = tree.path(folder);
        let above = match tree.parent(folder) {
            Some(above) => self.stays(above),
            // The folders around the analysis count too.
            None => {
                let around: Vec<_> = path.ancestors().skip(1).collect();
                let mut around = around.into_iter().rev();
                around.find_map(|folder| belongs_to(folder, &self.guard.places))
            }
        };
        let own = || {
            belongs_to(&path, &self.guard.places).or_else(|| {
                let Places { home, personal, .. } = &self.guard.places;
                // A lone library there says nothing about the rest.
                let is_personal = personal.contains(&path) || home.starts_with(&path);
                (!is_personal && holds_a_library(tree, folder)).then_some(Stays::Program)
            })
        };
        let stays = above.or_else(own);
        self.stays.insert(folder, stays);
        stays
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

/// Whether a program is right in `folder`: its libraries are next to it. Two copies of
/// a game have the same ones, and both need theirs.
fn holds_a_library(tree: &Tree, folder: NodeId) -> bool {
    let is_library = |name: &OsStr| {
        let name = name.to_string_lossy().to_lowercase();
        [".dll", ".so", ".dylib"]
            .iter()
            .any(|end| name.ends_with(end))
            || name.contains(".so.")
    };
    let mut inside = tree.children(folder).iter();
    inside.any(|child| !tree.node(*child).is_folder() && is_library(tree.name(*child)))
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
