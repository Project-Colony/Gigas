//! What goes to the bin only once the user has written its name: it can be made
//! of things that no program makes again.

use super::check::{Candidate, is_browser_profile};
use crate::engine::places::Places;
use crate::engine::scan::{Mark, Scan};
use crate::i18n::{t, t_with};
use crate::wording;
use std::path::{Path, PathBuf};

/// From here on, an item is large enough to hold what nobody remembers.
const LARGE: u64 = 50 * 1024 * 1024 * 1024;
const MANY_FILES: u32 = 100_000;

/// Why the name has to be written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Caution {
    /// A folder right in the home folder, or the whole folder of a program.
    WholeFolder,
    /// The files of a coding assistant.
    Assistant,
    /// Windows programs live in this folder, with the saves of their games.
    WinePrefix(PathBuf),
    /// This file is the disk of a virtual machine.
    VirtualDisk(PathBuf),
    /// A browser profile on another disk: an old copy, or the only one.
    Browser(PathBuf),
    Large,
}

impl Caution {
    /// The sentence to show, in the active language.
    pub fn message(&self) -> String {
        let with_path = |key, path: &Path| t_with(key, &[("path", &wording::short(path))]);
        match self {
            Self::WholeFolder => t("caution_whole_folder").to_string(),
            Self::Assistant => t("caution_assistant").to_string(),
            Self::WinePrefix(path) => with_path("caution_wine", path),
            Self::VirtualDisk(path) => with_path("caution_virtual_disk", path),
            Self::Browser(path) => with_path("caution_browser", path),
            Self::Large => t("caution_large").to_string(),
        }
    }

    /// `scan` is what `candidate` holds now.
    pub(super) fn of(scan: &Scan, candidate: &Candidate, places: &Places) -> Option<Self> {
        let path = &candidate.path;
        let found = scan.marks.iter().find_map(|(mark, node)| {
            let marked = scan.tree.path(*node);
            match mark {
                Mark::WinePrefix if is_wine_prefix(&marked) => Some(Self::WinePrefix(marked)),
                Mark::SteamPrefixes if holds_steam_prefixes(&marked) => {
                    Some(Self::WinePrefix(marked))
                }
                Mark::VirtualDisk => Some(Self::VirtualDisk(marked)),
                Mark::BrowserProfile => Some(Self::Browser(marked)),
                _ => None,
            }
        });
        let around = || {
            path.ancestors().skip(1).find_map(|folder| {
                if is_wine_prefix(folder) || holds_steam_prefixes(folder) {
                    Some(Self::WinePrefix(folder.into()))
                } else if is_browser_profile(folder) {
                    Some(Self::Browser(folder.into()))
                } else {
                    None
                }
            })
        };
        if let Some(caution) = found.or_else(around) {
            return Some(caution);
        }
        // A known cache has been proven, whatever its size and its place.
        if candidate.rule.is_some() {
            return None;
        }
        let assistants = [places.home.join(".claude"), places.home.join(".codex")];
        if assistants.iter().any(|folder| path.starts_with(folder)) {
            return Some(Self::Assistant);
        }
        if is_whole_folder(path, scan.tree.node(scan.tree.root()).is_folder(), places) {
            return Some(Self::WholeFolder);
        }
        (candidate.size >= LARGE || candidate.files >= MANY_FILES).then_some(Self::Large)
    }
}

/// Whether `path` is right in the home folder, or everything that a program
/// keeps there. A lone document is not, unless it is hidden: then it belongs to
/// a program.
fn is_whole_folder(path: &Path, is_folder: bool, places: &Places) -> bool {
    let is_hidden = path
        .file_name()
        .is_some_and(|name| name.as_encoded_bytes().starts_with(b"."));
    let flatpaks = places.home.join(".var/app");
    let programs = [&places.home, &places.config, &places.data, &flatpaks];
    (is_folder || is_hidden)
        && path
            .parent()
            .is_some_and(|above| programs.iter().any(|folder| *folder == above))
}

fn is_wine_prefix(folder: &Path) -> bool {
    folder.join("system.reg").is_file() && folder.join("drive_c").is_dir()
}

/// Whether `folder` is where Steam keeps one Wine prefix per game.
fn holds_steam_prefixes(folder: &Path) -> bool {
    folder.file_name().is_some_and(|name| name == "compatdata")
        && folder
            .parent()
            .and_then(Path::file_name)
            .is_some_and(|name| name == "steamapps")
}
