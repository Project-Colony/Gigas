//! What goes to the bin only once the user has written its name: it can be made
//! of things that no program makes again.

use super::check::{Candidate, is_browser_profile, is_steam_saves};
use crate::engine::places::Places;
use crate::engine::scan::{Mark, Scan};
use crate::i18n::t_with;
use crate::wording;
use std::mem::discriminant;
use std::path::{Path, PathBuf};

/// From here on, an item is large enough to hold what nobody remembers.
const LARGE: u64 = 50 * 1024 * 1024 * 1024;
const MANY_FILES: u32 = 100_000;
/// `.img` and `.raw` are also names of photos and of small systems.
const LARGE_IMAGE: u64 = 4 * 1024 * 1024 * 1024;

/// Why the name has to be written. In the order they are told.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Caution {
    /// Windows programs live in this folder, with the saves of their games.
    WinePrefix(PathBuf),
    /// This file is the disk of a virtual machine.
    VirtualDisk(PathBuf),
    /// A browser profile on another disk: an old copy, or the only one.
    Browser(PathBuf),
    /// The saved games of Steam on another disk.
    Saves(PathBuf),
    /// The files of a coding assistant.
    Assistant,
    /// A folder right in the home folder, or the whole folder of a program.
    WholeFolder,
    Large,
}

impl Caution {
    /// Where it is, when it is not the item as a whole.
    fn place(&self) -> Option<&Path> {
        match self {
            Self::WinePrefix(path)
            | Self::VirtualDisk(path)
            | Self::Browser(path)
            | Self::Saves(path) => Some(path),
            Self::Assistant | Self::WholeFolder | Self::Large => None,
        }
    }

    /// Everything in `candidate` that asks for its name, always in the same
    /// order. `scan` is what it holds now.
    pub(super) fn all(scan: &Scan, candidate: &Candidate, places: &Places) -> Vec<Self> {
        let path = &candidate.path;
        let mut found: Vec<_> = scan
            .marks
            .iter()
            .filter_map(|(mark, node)| {
                let marked = scan.tree.path(*node);
                match mark {
                    Mark::WinePrefix if is_wine_prefix(&marked) => Some(Self::WinePrefix(marked)),
                    Mark::SteamPrefixes if holds_steam_prefixes(&marked) => {
                        Some(Self::WinePrefix(marked))
                    }
                    Mark::VirtualDisk => Some(Self::VirtualDisk(marked)),
                    Mark::DiskImage if is_large_image(&marked) => Some(Self::VirtualDisk(marked)),
                    Mark::BrowserProfile => Some(Self::Browser(marked)),
                    Mark::SteamSaves if is_steam_saves(&marked) => Some(Self::Saves(marked)),
                    _ => None,
                }
            })
            .collect();
        for folder in path.ancestors() {
            if is_wine_prefix(folder) || holds_steam_prefixes(folder) {
                found.push(Self::WinePrefix(folder.into()));
            }
            if is_browser_profile(folder) {
                found.push(Self::Browser(folder.into()));
            }
            if is_steam_saves(folder) {
                found.push(Self::Saves(folder.into()));
            }
        }
        // The walk goes through a folder in no fixed order.
        found.sort();
        // The folder of the prefixes of Steam says it for each of them.
        found.dedup_by(|next, kept| {
            discriminant(next) == discriminant(kept)
                && next
                    .place()
                    .zip(kept.place())
                    .is_some_and(|(next, kept)| next.starts_with(kept))
        });
        // What follows is about what nobody recognised. A known cache has been
        // proven, whatever its size and its place.
        if !found.is_empty() || candidate.rule.is_some() {
            return found;
        }
        let assistants = [places.home.join(".claude"), places.home.join(".codex")];
        let caution = if assistants.iter().any(|folder| path.starts_with(folder)) {
            Some(Self::Assistant)
        } else if is_whole_folder(path, scan.tree.node(scan.tree.root()).is_folder(), places) {
            Some(Self::WholeFolder)
        } else {
            (candidate.size >= LARGE || candidate.files >= MANY_FILES).then_some(Self::Large)
        };
        caution.into_iter().collect()
    }
}

/// What to tell, in the active language: one sentence for each kind, with its
/// first places.
pub(super) fn sentences(cautions: &[Caution]) -> Vec<String> {
    const NAMED: usize = 3;
    cautions
        .chunk_by(|a, b| discriminant(a) == discriminant(b))
        .map(|same| {
            let places = same.iter().filter_map(Caution::place).take(NAMED);
            let mut named = places.map(wording::short).collect::<Vec<_>>().join(", ");
            if same.len() > NAMED {
                let more = wording::count("and_more", (same.len() - NAMED) as u64);
                named = format!("{named} {more}");
            }
            let key = match (&same[0], same.len()) {
                (Caution::WinePrefix(_), _) => "caution_wine",
                (Caution::VirtualDisk(_), 1) => "caution_virtual_disk",
                (Caution::VirtualDisk(_), _) => "caution_virtual_disks",
                (Caution::Browser(_), 1) => "caution_browser",
                (Caution::Browser(_), _) => "caution_browsers",
                (Caution::Saves(_), _) => "caution_saves",
                (Caution::Assistant, _) => "caution_assistant",
                (Caution::WholeFolder, _) => "caution_whole_folder",
                (Caution::Large, _) => "caution_large",
            };
            t_with(key, &[("path", &named)])
        })
        .collect()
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

/// Whether a file that may be a disk image is the disk of a virtual machine: by
/// its folder, or by its length. The space it takes says little, because such a
/// file is mostly holes when it is new.
fn is_large_image(path: &Path) -> bool {
    path.parent()
        .is_some_and(|folder| folder.ends_with("libvirt/images"))
        || path
            .symlink_metadata()
            .is_ok_and(|data| data.len() >= LARGE_IMAGE)
}
