//! The closed list of folders that programs make again by themselves.
//!
//! A folder of a project proves what it is by the files around it. The others
//! are known by their place in the home folder.

use super::git;
use super::in_use::{self, CARGO_LOCKS};
use super::places::{Places, real};
use super::protection::{Protection, Reason};
use super::scan::{Mark, Scan};
use super::steam::{self, Steam};
use super::storage::open_normal;
use super::tree::{NodeId, Tree};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::ffi::OsStr;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::time::{Duration, SystemTime};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Rule {
    CargoTarget,
    /// One profile of a build folder, such as `debug`.
    CargoProfile,
    /// What cargo keeps in a profile to build a little faster the next time.
    CargoIncremental,
    CargoRegistry,
    NodeModules,
    Npm,
    Pnpm,
    Pip,
    Uv,
    GoBuild,
    Ccache,
    Sccache,
    Paru,
    Yay,
    Thumbnails,
    Mesa,
    Nvidia,
    SteamShaders,
}

impl Rule {
    /// The key of its name in the string tables.
    pub fn name_key(self) -> &'static str {
        match self {
            Self::CargoTarget => "cache_cargo_target",
            Self::CargoProfile => "cache_cargo_profile",
            Self::CargoIncremental => "cache_cargo_incremental",
            Self::CargoRegistry => "cache_cargo_registry",
            Self::NodeModules => "cache_node_modules",
            Self::Npm => "cache_npm",
            Self::Pnpm => "cache_pnpm",
            Self::Pip => "cache_pip",
            Self::Uv => "cache_uv",
            Self::GoBuild => "cache_go_build",
            Self::Ccache => "cache_ccache",
            Self::Sccache => "cache_sccache",
            Self::Paru => "cache_paru",
            Self::Yay => "cache_yay",
            Self::Thumbnails => "cache_thumbnails",
            Self::Mesa => "cache_mesa",
            Self::Nvidia => "cache_nvidia",
            Self::SteamShaders => "cache_steam_shaders",
        }
    }

    /// Whether a program writes in it while it builds, for minutes on end.
    fn is_a_build(self) -> bool {
        matches!(
            self,
            Self::CargoTarget
                | Self::CargoProfile
                | Self::CargoIncremental
                | Self::GoBuild
                | Self::Ccache
                | Self::Sccache
        )
    }

    /// The key of the sentence that says how much of a folder it is.
    pub fn source_key(self) -> &'static str {
        match self {
            Self::CargoTarget | Self::CargoProfile | Self::CargoIncremental => {
                "cache_from_cargo_target"
            }
            Self::CargoRegistry => "cache_from_cargo_registry",
            Self::NodeModules => "cache_from_node_modules",
            Self::Npm => "cache_from_npm",
            Self::Pnpm => "cache_from_pnpm",
            Self::Pip => "cache_from_pip",
            Self::Uv => "cache_from_uv",
            Self::GoBuild => "cache_from_go_build",
            Self::Ccache => "cache_from_ccache",
            Self::Sccache => "cache_from_sccache",
            Self::Paru => "cache_from_paru",
            Self::Yay => "cache_from_yay",
            Self::Thumbnails => "cache_from_thumbnails",
            Self::Mesa => "cache_from_mesa",
            Self::Nvidia => "cache_from_nvidia",
            Self::SteamShaders => "cache_from_steam_shaders",
        }
    }

    /// The key of the words that say how much of it there is, to be joined with
    /// another kind in one sentence ("116 Gio de compilations Rust").
    pub fn share_key(self) -> &'static str {
        match self {
            Self::CargoTarget | Self::CargoProfile | Self::CargoIncremental => {
                "cache_of_cargo_target"
            }
            Self::CargoRegistry => "cache_of_cargo_registry",
            Self::NodeModules => "cache_of_node_modules",
            Self::Npm => "cache_of_npm",
            Self::Pnpm => "cache_of_pnpm",
            Self::Pip => "cache_of_pip",
            Self::Uv => "cache_of_uv",
            Self::GoBuild => "cache_of_go_build",
            Self::Ccache => "cache_of_ccache",
            Self::Sccache => "cache_of_sccache",
            Self::Paru | Self::Yay => "cache_of_aur",
            Self::Thumbnails => "cache_of_thumbnails",
            Self::Mesa | Self::Nvidia => "cache_of_shaders",
            Self::SteamShaders => "cache_of_steam_shaders",
        }
    }

    /// The key of what happens once several kinds are gone, the largest first: none
    /// when one of them does not come back by itself.
    pub fn remade_together_key(rules: &[Self]) -> Option<&'static str> {
        if rules.contains(&Self::NodeModules) {
            return None;
        }
        Some(match rules.first()?.consequence_key() {
            "cache_after_build" => "cache_all_remade_build",
            _ => "cache_all_remade",
        })
    }

    /// The key of the sentence that says what happens once it is gone.
    pub fn consequence_key(self) -> &'static str {
        match self {
            Self::CargoIncremental => "cache_after_incremental",
            Self::CargoTarget
            | Self::CargoProfile
            | Self::GoBuild
            | Self::Ccache
            | Self::Sccache => "cache_after_build",
            Self::CargoRegistry | Self::Npm | Self::Pnpm | Self::Pip | Self::Uv => {
                "cache_after_download"
            }
            Self::NodeModules => "cache_after_node_modules",
            Self::Paru | Self::Yay => "cache_after_package",
            Self::Thumbnails => "cache_after_thumbnails",
            Self::Mesa | Self::Nvidia | Self::SteamShaders => "cache_after_shaders",
        }
    }

    /// The key of a shorter one, for a small place.
    pub fn remade_key(self) -> &'static str {
        match self.consequence_key() {
            "cache_after_build" => "cache_remade",
            key => key,
        }
    }

    /// The key of the words that say how it was recognised.
    pub fn proof_key(self) -> &'static str {
        match self {
            Self::CargoTarget => "proof_cargo_target",
            Self::CargoProfile | Self::CargoIncremental => "proof_cargo_profile",
            Self::NodeModules => "proof_node_modules",
            Self::Paru | Self::Yay => "proof_package",
            Self::SteamShaders => "proof_steam_shaders",
            _ => "proof_place",
        }
    }

    /// Whether git has a say: these folders are in projects.
    fn is_in_a_project(self) -> bool {
        matches!(
            self,
            Self::CargoTarget | Self::CargoProfile | Self::CargoIncremental | Self::NodeModules
        )
    }

    /// Whether git leaves the folder alone: it ignores it, and follows nothing in
    /// it. Outside of a repository there is nothing to ask.
    pub fn is_left_to_programs(self, path: &Path, home: &Path, cancelled: &AtomicBool) -> bool {
        !self.is_in_a_project()
            || git::repository_around(path)
                .is_none_or(|repository| git::leaves_alone(repository, path, home, cancelled))
    }

    /// Whether the folder at `path` still is what the rule says.
    pub fn is_proven(self, path: &Path, places: &Places) -> bool {
        match self {
            Self::CargoTarget => is_cargo_target(path),
            Self::CargoProfile => is_cargo_profile(path) && is_in_cargo_target(path),
            Self::CargoIncremental => {
                path.file_name().is_some_and(|name| name == "incremental")
                    && path.parent().is_some_and(|profile| {
                        is_cargo_profile(profile) && is_in_cargo_target(profile)
                    })
            }
            Self::NodeModules => is_node_modules(path, &places.home),
            Self::SteamShaders => is_steam_shaders(path),
            Self::Paru | Self::Yay => {
                path.parent()
                    .is_some_and(|clones| package_clones(places).contains(&(self, clones.into())))
                    && path.join("PKGBUILD").is_file()
            }
            Self::Pnpm if holds_programs(path) => false,
            _ => known_places(places).contains(&(self, path.to_path_buf())),
        }
    }
}

/// A folder of the list that the analysis found.
#[derive(Debug, Clone, PartialEq)]
pub struct Cache {
    pub rule: Rule,
    pub node: NodeId,
    pub path: PathBuf,
    /// Set when it cannot go because of its path.
    pub protected: Option<Reason>,
    /// A build wrote in it during the analysis or right before.
    pub busy: bool,
    /// What can go in the place of the whole.
    pub parts: Vec<CachePart>,
}

/// A part of a cache that can go on its own.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CachePart {
    pub rule: Rule,
    pub node: NodeId,
}

/// A build that wrote its last file longer ago is over.
const STILL_BUILDING: Duration = Duration::from_secs(5 * 60);

/// The caches in an analysis, largest first. One inside another is left out, and
/// what is in a bin already.
pub fn find(scan: &Scan, places: &Places, protection: &Protection) -> Vec<Cache> {
    let tree = &scan.tree;
    let marked = scan.marks.iter().filter_map(|(mark, node)| {
        let rule = match mark {
            Mark::CacheTag => Rule::CargoTarget,
            Mark::NodeModules => Rule::NodeModules,
            _ => return None,
        };
        Some((rule, *node))
    });
    // One for each game.
    let shaders = scan
        .marks
        .iter()
        .filter(|(mark, _)| *mark == Mark::SteamShaders)
        .flat_map(|(_, node)| tree.children(*node))
        .map(|node| (Rule::SteamShaders, *node));
    let placed = known_places(places)
        .into_iter()
        .filter_map(|(rule, path)| Some((rule, tree.find(&path)?)));
    let packages = package_clones(places)
        .into_iter()
        .filter_map(|(rule, path)| Some((rule, tree.find(&path)?)))
        .flat_map(|(rule, clones)| tree.children(clones).iter().map(move |node| (rule, *node)));

    let now = SystemTime::now();
    let never = AtomicBool::new(false);
    let mut caches: Vec<_> = marked
        .chain(shaders)
        .chain(placed)
        .chain(packages)
        .filter(|(_, node)| tree.node(*node).is_folder())
        .map(|(rule, node)| (rule, node, tree.path(node)))
        .filter(|(rule, _, path)| rule.is_proven(path, places))
        .map(|(rule, node, path)| (protection.reason(&path), rule, node, path))
        .filter(|(protected, ..)| *protected != Some(Reason::Bin))
        // Last, because git takes a moment.
        .filter(|(_, rule, _, path)| rule.is_left_to_programs(path, &places.home, &never))
        .map(|(protected, rule, node, path)| Cache {
            rule,
            node,
            parts: if rule == Rule::CargoTarget {
                parts_of_target(tree, node, &path)
            } else {
                Vec::new()
            },
            protected,
            busy: rule.is_a_build() && {
                let quiet_since = tree.node(node).modified() + STILL_BUILDING;
                quiet_since > now || in_use::cargo_builds_in(&path)
            },
            path,
        })
        .collect();
    let nodes: HashSet<_> = caches.iter().map(|cache| cache.node).collect();
    caches.retain(|cache| {
        !tree
            .ancestors(cache.node)
            .any(|above| nodes.contains(&above))
    });
    caches.sort_by_key(|cache| std::cmp::Reverse(tree.node(cache.node).size));
    caches
}

/// The profiles of a build folder, each with its `incremental` folder. Never less:
/// what is in them changed from one version of cargo to the next.
fn parts_of_target(tree: &Tree, target: NodeId, path: &Path) -> Vec<CachePart> {
    let folders = |folder: NodeId| {
        let children = tree.children(folder).iter().copied();
        children.filter(|child| tree.node(*child).is_folder())
    };
    let mut parts = Vec::new();
    for folder in folders(target) {
        let own = path.join(tree.name(folder));
        let profiles: Vec<_> = if is_cargo_profile(&own) {
            vec![folder]
        } else {
            // A platform has profiles of its own.
            folders(folder)
                .filter(|profile| is_cargo_profile(&own.join(tree.name(*profile))))
                .collect()
        };
        for profile in profiles {
            parts.push(CachePart {
                rule: Rule::CargoProfile,
                node: profile,
            });
            let incremental = folders(profile).find(|child| tree.name(*child) == "incremental");
            parts.extend(incremental.map(|node| CachePart {
                rule: Rule::CargoIncremental,
                node,
            }));
        }
    }
    parts
}

/// How much of `folder` is in the caches below it, for each rule, largest
/// first. Protected ones are left out.
pub fn totals_below(caches: &[Cache], tree: &Tree, folder: NodeId) -> Vec<(Rule, u64)> {
    let mut totals: Vec<(Rule, u64)> = Vec::new();
    for cache in caches.iter().filter(|cache| {
        cache.protected.is_none()
            && (cache.node == folder || tree.ancestors(cache.node).any(|above| above == folder))
    }) {
        let size = tree.node(cache.node).size;
        match totals.iter_mut().find(|(rule, _)| *rule == cache.rule) {
            Some((_, total)) => *total += size,
            None => totals.push((cache.rule, size)),
        }
    }
    totals.sort_by_key(|(_, total)| std::cmp::Reverse(*total));
    totals
}

/// The caches with one place each, behind the links on the way.
fn known_places(places: &Places) -> Vec<(Rule, PathBuf)> {
    let Places { home, cache, .. } = places;
    let mut known = vec![
        (Rule::CargoRegistry, places.cargo.join("registry")),
        (Rule::GoBuild, cache.join("go-build")),
    ];
    if cfg!(windows) {
        known.extend([
            (Rule::Npm, cache.join("npm-cache").join("_cacache")),
            (Rule::Pnpm, cache.join("pnpm").join("store")),
            (Rule::Pip, cache.join("pip").join("Cache")),
            (Rule::Uv, cache.join("uv").join("cache")),
            (
                Rule::Sccache,
                cache.join("Mozilla").join("sccache").join("cache"),
            ),
            (Rule::Nvidia, cache.join("NVIDIA").join("DXCache")),
            (Rule::Nvidia, cache.join("NVIDIA").join("GLCache")),
        ]);
    } else {
        known.extend([
            (Rule::Npm, home.join(".npm/_cacache")),
            (Rule::Pnpm, places.data.join("pnpm/store")),
            (Rule::Pnpm, home.join("Library/pnpm/store")),
            (Rule::Pip, cache.join("pip")),
            (Rule::Uv, home.join(".cache/uv")),
            (Rule::Ccache, cache.join("ccache")),
            (Rule::Sccache, cache.join("sccache")),
            (Rule::Sccache, cache.join("Mozilla.sccache")),
            (Rule::Thumbnails, cache.join("thumbnails")),
            (Rule::Mesa, cache.join("mesa_shader_cache")),
            (Rule::Mesa, cache.join("mesa_shader_cache_db")),
            (Rule::Nvidia, cache.join("nvidia/GLCache")),
            (Rule::Nvidia, home.join(".nv/GLCache")),
            (Rule::Nvidia, home.join(".nv/ComputeCache")),
        ]);
    }
    known
        .into_iter()
        .map(|(rule, path)| (rule, real(&path).unwrap_or(path)))
        .collect()
}

/// The stores of pnpm.
pub fn pnpm_stores(places: &Places) -> impl Iterator<Item = PathBuf> {
    let known = known_places(places).into_iter();
    known.filter_map(|(rule, path)| (rule == Rule::Pnpm).then_some(path))
}

/// Whether programs run from this store of pnpm: since its version 11, what is
/// installed for every project is only there, in `links` (`store/v11/links`).
pub fn holds_programs(store: &Path) -> bool {
    let versions = std::fs::read_dir(store).into_iter().flatten().flatten();
    std::iter::once(store.to_path_buf())
        .chain(versions.map(|version| version.path()))
        .any(|folder| folder.join("links").is_dir())
}

/// Where the package helpers of Arch Linux keep one folder per package.
fn package_clones(places: &Places) -> [(Rule, PathBuf); 2] {
    [
        (Rule::Paru, places.cache.join("paru").join("clone")),
        (Rule::Yay, places.cache.join("yay")),
    ]
    .map(|(rule, path)| (rule, real(&path).unwrap_or(path)))
}

/// Whether what git ignores at `path` is made again by itself, so that nobody
/// has to be told about it.
pub fn is_made_again(path: &Path, home: &Path) -> bool {
    let name = path.file_name().and_then(OsStr::to_str).unwrap_or_default();
    matches!(name, "__pycache__" | ".DS_Store" | "Thumbs.db")
        || path.extension().is_some_and(|end| end == "pyc")
        || is_cargo_target(path)
        || is_node_modules(path, home)
}

/// `CACHEDIR.TAG` alone proves nothing: uv puts one on installed programs. Cargo
/// signs its own, next to the profiles or to `.rustc_info.json`. The two are apart
/// when the user gave a folder of its own to what cargo makes on the way.
fn is_cargo_target(path: &Path) -> bool {
    // The text of cargo is 177 bytes long. Anybody can make a longer file.
    let mut tag = Vec::new();
    open_normal(&path.join("CACHEDIR.TAG"))
        .is_ok_and(|file| file.take(512).read_to_end(&mut tag).is_ok())
        && tag.starts_with(b"Signature: 8a477f597d28d172789f06886806bc55")
        && String::from_utf8_lossy(&tag).contains("created by cargo")
        && (path.join(".rustc_info.json").is_file() || in_use::profiles_of(path).next().is_some())
}

/// Cargo locks a file in each profile, with every version so far.
fn is_cargo_profile(path: &Path) -> bool {
    CARGO_LOCKS.iter().any(|name| path.join(name).is_file())
}

/// Whether the build folder is right around, or around the folder of a platform.
fn is_in_cargo_target(profile: &Path) -> bool {
    profile.ancestors().skip(1).take(2).any(is_cargo_target)
}

/// Made again from the project's lock file, which must be there. A program
/// installed with its `node_modules`, such as an editor extension, has none.
fn is_node_modules(path: &Path, home: &Path) -> bool {
    const LOCK_FILES: [&str; 6] = [
        "package-lock.json",
        "npm-shrinkwrap.json",
        "yarn.lock",
        "pnpm-lock.yaml",
        "bun.lock",
        "bun.lockb",
    ];
    let has_one =
        |folder: &Path, names: &[&str]| names.iter().any(|name| folder.join(name).is_file());
    let Some(project) = path.parent() else {
        return false;
    };
    path.file_name().is_some_and(|name| name == "node_modules")
        && has_one(project, &["package.json", "pnpm-workspace.yaml"])
        // The packages of a workspace share the lock file of its top folder.
        && project
            .ancestors()
            .take_while(|folder| *folder != home && folder.parent().is_some())
            .any(|folder| has_one(folder, &LOCK_FILES))
}

/// Every Steam library keeps its shaders next to its games, one folder for each.
fn is_steam_shaders(path: &Path) -> bool {
    matches!(Steam::about(path), Some(steam::About::Shaders(_)))
        && path
            .ancestors()
            .nth(2)
            .is_some_and(|library| library.join("common").is_dir())
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use crate::engine::scan::tests::{read, write};
    use crate::preferences::tests::Folder;
    use std::fs;
    use std::os::unix::fs::symlink;

    pub const CARGO_TAG: &str = "Signature: 8a477f597d28d172789f06886806bc55\n\
        # This file is a cache directory tag created by cargo.\n";
    const UV_TAG: &str = "Signature: 8a477f597d28d172789f06886806bc55\n";

    fn text(path: &Path, content: &str) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, content).unwrap();
    }

    fn found(home: &Path, own: &[&str]) -> Vec<(Rule, String, bool)> {
        let places = Places::below(home);
        let own: Vec<_> = own.iter().map(ToString::to_string).collect();
        let mut caches: Vec<_> = find(&read(home), &places, &Protection::new(&places, &own))
            .into_iter()
            .map(|cache| {
                let path = cache.path.strip_prefix(home).unwrap();
                (
                    cache.rule,
                    path.display().to_string(),
                    cache.protected.is_some(),
                )
            })
            .collect();
        caches.sort_by(|a, b| a.1.cmp(&b.1));
        caches
    }

    #[test]
    fn a_build_that_runs_is_seen_by_its_lock_or_by_its_last_file() {
        let folder = Folder::new("caches-busy");
        let home = &folder.0.canonicalize().unwrap();
        let target = home.join("app/target");
        text(&target.join("CACHEDIR.TAG"), CARGO_TAG);
        text(&target.join(".rustc_info.json"), "{}");
        text(&target.join("debug/.cargo-lock"), "");
        write(&target.join("debug/program"), 100_000);
        write(&home.join(".cache/uv/file"), 100_000);
        let busy = || -> Vec<_> {
            let places = Places::below(home);
            let caches = find(&read(home), &places, &Protection::new(&places, &[]));
            caches
                .into_iter()
                .filter(|cache| cache.busy)
                .map(|cache| cache.rule)
                .collect()
        };
        assert_eq!(busy(), [Rule::CargoTarget], "written a moment ago");

        let old = SystemTime::now() - Duration::from_secs(3600);
        for path in [
            "debug/program",
            "debug/.cargo-lock",
            "CACHEDIR.TAG",
            ".rustc_info.json",
            "debug",
            "",
        ] {
            let file = fs::File::open(target.join(path)).unwrap();
            file.set_modified(old).unwrap();
        }
        assert_eq!(busy(), []);
        let build = fs::File::open(target.join("debug/.cargo-lock")).unwrap();
        build.lock().unwrap();
        assert_eq!(busy(), [Rule::CargoTarget], "cargo holds its lock");
    }

    #[test]
    fn a_cargo_folder_is_known_by_its_files_and_not_by_its_name() {
        let folder = Folder::new("caches-cargo");
        let home = &folder.0;
        for target in [
            "app/target",
            ".cache/keep-one/Xion-target",
            "app/target/nested",
        ] {
            text(&home.join(target).join("CACHEDIR.TAG"), CARGO_TAG);
            text(&home.join(target).join(".rustc_info.json"), "{}");
        }
        // Signed by uv, and installed programs live there.
        text(&home.join("tools/CACHEDIR.TAG"), UV_TAG);
        text(&home.join("tools/.rustc_info.json"), "{}");
        // Only the name.
        text(&home.join("photos/target/a.jpg"), "x");
        // Cargo's tag without its other file.
        text(&home.join("half/CACHEDIR.TAG"), CARGO_TAG);

        assert_eq!(
            found(home, &["~/.cache/keep-*"]),
            [
                (
                    Rule::CargoTarget,
                    ".cache/keep-one/Xion-target".into(),
                    true
                ),
                (Rule::CargoTarget, "app/target".into(), false),
            ]
        );
    }

    /// The folders of `target` that can go on their own, as paths.
    fn parts(home: &Path, target: &str) -> Vec<(Rule, String)> {
        let scan = read(home);
        let places = Places::below(home);
        let caches = find(&scan, &places, &Protection::new(&places, &[]));
        let target = home.join(target);
        let cache = caches.iter().find(|cache| cache.path == target).unwrap();
        let mut parts: Vec<_> = cache
            .parts
            .iter()
            .map(|part| {
                let path = scan.tree.path(part.node);
                assert!(part.rule.is_proven(&path, &places), "{}", path.display());
                let path = path.strip_prefix(&target).unwrap();
                (part.rule, path.display().to_string())
            })
            .collect();
        parts.sort_by(|a, b| a.1.cmp(&b.1));
        parts
    }

    /// The one before 1.100, the one since, and one for another platform.
    #[test]
    fn both_layouts_of_cargo_can_go_whole_or_by_profile() {
        let folder = Folder::new("caches-layouts");
        let home = &folder.0;
        let old = home.join("old/target");
        text(&old.join("CACHEDIR.TAG"), CARGO_TAG);
        text(&old.join(".rustc_info.json"), "{}");
        text(&old.join("debug/.cargo-lock"), "");
        for inner in [".fingerprint/a", "deps/a", "build/a", "incremental/a/b"] {
            write(&old.join("debug").join(inner), 1_000);
        }
        text(&old.join("doc/index.html"), "x");
        assert_eq!(
            parts(home, "old/target"),
            [
                (Rule::CargoProfile, "debug".into()),
                (Rule::CargoIncremental, "debug/incremental".into()),
            ]
        );

        let new = home.join("new/target");
        text(&new.join("CACHEDIR.TAG"), CARGO_TAG);
        let platform = new.join("x86_64-pc-windows-msvc");
        text(&platform.join("CACHEDIR.TAG"), CARGO_TAG);
        for profile in [new.join("release"), platform.join("debug")] {
            text(&profile.join(".cargo-build-lock"), "");
            text(&profile.join(".cargo-artifact-lock"), "");
            write(&profile.join("build/serde/0f/out/a"), 1_000);
        }
        write(&platform.join("debug/incremental/a"), 1_000);
        // Without `.rustc_info.json`, which is where cargo builds.
        assert_eq!(
            parts(home, "new/target"),
            [
                (Rule::CargoProfile, "release".into()),
                (Rule::CargoProfile, "x86_64-pc-windows-msvc/debug".into()),
                (
                    Rule::CargoIncremental,
                    "x86_64-pc-windows-msvc/debug/incremental".into()
                ),
            ]
        );
        assert_eq!(found(home, &[]).len(), 2, "a platform is not one more");

        // Names alone are nothing.
        text(&home.join("photos/debug/incremental/a.jpg"), "x");
        text(&home.join("photos/debug/.cargo-lock"), "");
        let places = Places::below(home);
        for (rule, path) in [
            (Rule::CargoProfile, "photos/debug"),
            (Rule::CargoIncremental, "photos/debug/incremental"),
            (Rule::CargoProfile, "old/target/doc"),
        ] {
            assert!(!rule.is_proven(&home.join(path), &places), "{path}");
        }
    }

    #[test]
    fn a_build_folder_that_git_follows_is_not_offered() {
        let folder = Folder::new("caches-git");
        let home = &folder.0.canonicalize().unwrap();
        let target = |project: &str| {
            let target = home.join(project).join("target");
            text(&target.join("CACHEDIR.TAG"), CARGO_TAG);
            text(&target.join(".rustc_info.json"), "{}");
            text(&target.join("kept.txt"), "x");
        };
        for project in ["ignored", "forgotten", "followed", "followed below"] {
            let path = home.join(project);
            target(project);
            git::tests::run(&path, &["init", "--quiet"]);
            if project != "forgotten" {
                fs::write(path.join(".gitignore"), "/target\n").unwrap();
            }
        }
        for project in ["followed", "followed below"] {
            git::tests::run(&home.join(project), &["add", "--force", "target/kept.txt"]);
        }
        target("alone");
        let names = || -> Vec<_> { found(home, &[]).into_iter().map(|cache| cache.1).collect() };
        assert_eq!(names(), ["alone/target", "ignored/target"]);

        // A home folder that is a repository for settings minds nothing else.
        git::tests::run(home, &["init", "--quiet"]);
        assert_eq!(names(), ["alone/target", "ignored/target"]);
        git::tests::run(home, &["add", "--force", "alone/target/kept.txt"]);
        assert_eq!(names(), ["ignored/target"]);
    }

    #[test]
    fn what_is_in_a_bin_is_not_offered_again() {
        let folder = Folder::new("caches-bin");
        let home = &folder.0.canonicalize().unwrap();
        for bin in [".local/share/Trash/files", "disk/.Trash-1000/files"] {
            let target = home.join(bin).join("target");
            text(&target.join("CACHEDIR.TAG"), CARGO_TAG);
            text(&target.join(".rustc_info.json"), "{}");
        }
        write(&home.join(".local/share/pnpm/store/v11/files/a"), 100_000);
        write(&home.join(".cache/pip/http-v2/a"), 100_000);
        assert_eq!(
            found(home, &[]),
            [
                (Rule::Pip, ".cache/pip".into(), false),
                (Rule::Pnpm, ".local/share/pnpm/store".into(), false),
            ],
            "neither as protected"
        );
    }

    /// Reading them would never end.
    #[test]
    fn a_pipe_or_a_link_in_the_place_of_the_tag_proves_nothing() {
        let folder = Folder::new("caches-pipe");
        let home = &folder.0;
        for name in ["pipe", "link"] {
            text(&home.join(name).join(".rustc_info.json"), "{}");
        }
        crate::engine::storage::tests::make_pipe(&home.join("pipe/CACHEDIR.TAG"));
        symlink("/dev/zero", home.join("link/CACHEDIR.TAG")).unwrap();

        assert_eq!(found(home, &[]), []);
    }

    #[test]
    fn caches_behind_a_link_to_another_disk_are_found() {
        let folder = Folder::new("caches-links");
        let top = folder.0.canonicalize().unwrap();
        write(&top.join("disk/cache/uv/a"), 300_000);
        write(&top.join("disk/ada/.cargo/registry/a"), 300_000);
        symlink(top.join("disk/cache"), top.join("disk/ada/.cache")).unwrap();
        symlink(top.join("disk/ada"), top.join("home")).unwrap();

        let places = Places::below(&top.join("home")).behind_links();
        let protection = Protection::new(&places, &[]);
        let caches = find(&read(&top.join("disk")), &places, &protection);
        let mut rules: Vec<_> = caches.iter().map(|cache| cache.rule.name_key()).collect();
        rules.sort_unstable();
        assert_eq!(rules, ["cache_cargo_registry", "cache_uv"]);
        assert_eq!(
            protection.reason(&top.join("disk/ada")),
            Some(Reason::Home),
            "the home folder at its real place"
        );
    }

    #[test]
    fn node_modules_needs_a_project_with_a_lock_file() {
        let folder = Folder::new("caches-node");
        let home = &folder.0;
        // The home folder itself has a stray lock file.
        text(&home.join("package-lock.json"), "{}");
        text(&home.join("site/package.json"), "{}");
        text(&home.join("site/package-lock.json"), "{}");
        text(&home.join("site/node_modules/x/node_modules/y/i.js"), "x");
        text(&home.join("site/node_modules/x/package.json"), "{}");
        text(&home.join("mono/pnpm-lock.yaml"), "x");
        text(&home.join("mono/packages/a/package.json"), "{}");
        text(&home.join("mono/packages/a/node_modules/x/i.js"), "x");
        // An installed editor extension, and a folder without a project.
        text(&home.join(".vscode/extensions/e/package.json"), "{}");
        text(&home.join(".vscode/extensions/e/node_modules/x/i.js"), "x");
        text(&home.join("lib/node_modules/x/i.js"), "x");

        assert_eq!(
            found(home, &[]),
            [
                (
                    Rule::NodeModules,
                    "mono/packages/a/node_modules".into(),
                    false
                ),
                (Rule::NodeModules, "site/node_modules".into(), false),
            ]
        );
    }

    #[test]
    fn caches_with_a_fixed_place_are_found_there_only() {
        let folder = Folder::new("caches-places");
        // What an analysis starts from. macOS has a link on the way.
        let home = &folder.0.canonicalize().unwrap();
        write(&home.join(".cache/thumbnails/large/a.png"), 200_000);
        write(&home.join(".cache/uv/wheels/a"), 300_000);
        write(&home.join(".cargo/registry/cache/a.crate"), 100_000);
        write(&home.join("backup/.cache/thumbnails/a.png"), 200_000);
        text(&home.join(".cache/paru/clone/pkg/PKGBUILD"), "x");
        text(&home.join(".cache/paru/clone/not-a-package/file"), "x");
        text(&home.join("Games/steamapps/common/game/file"), "x");
        text(&home.join("Games/steamapps/shadercache/570/file"), "x");
        text(&home.join("Work/shadercache/file"), "x");

        assert_eq!(
            found(home, &[]),
            [
                (Rule::Paru, ".cache/paru/clone/pkg".into(), false),
                (Rule::Thumbnails, ".cache/thumbnails".into(), false),
                (Rule::Uv, ".cache/uv".into(), false),
                (Rule::CargoRegistry, ".cargo/registry".into(), false),
                (
                    Rule::SteamShaders,
                    "Games/steamapps/shadercache/570".into(),
                    false
                ),
            ]
        );

        let scan = read(home);
        let places = Places::below(home);
        let caches = find(&scan, &places, &Protection::new(&places, &[]));
        assert_eq!(caches[0].rule, Rule::Uv, "largest first");
        let cache = scan.tree.find(&home.join(".cache")).unwrap();
        let totals = totals_below(&caches, &scan.tree, cache);
        assert_eq!(totals.len(), 3);
        assert_eq!(totals[0].0, Rule::Uv);
        assert!(totals[0].1 >= 300_000);
    }

    #[test]
    fn every_rule_has_its_texts() {
        use Rule::*;
        for rule in [
            CargoTarget,
            CargoProfile,
            CargoIncremental,
            CargoRegistry,
            NodeModules,
            Npm,
            Pnpm,
            Pip,
            Uv,
            GoBuild,
            Ccache,
            Sccache,
            Paru,
            Yay,
            Thumbnails,
            Mesa,
            Nvidia,
            SteamShaders,
        ] {
            for key in [
                rule.name_key(),
                rule.consequence_key(),
                rule.remade_key(),
                rule.source_key(),
                rule.share_key(),
                rule.proof_key(),
            ] {
                assert_ne!(crate::i18n::t(key), key, "no text for {key}");
            }
        }
    }
}
