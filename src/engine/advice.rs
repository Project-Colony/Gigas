//! What another program cleans better than Gigas can: it knows what is in use, or
//! it needs the administrator. Gigas shows the command and never runs it.

use super::caches;
use super::places::{Places, real};
use super::protection::Protection;
use super::storage::open_normal;
use super::tree::{NodeId, Tree};
use std::io::Read;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum What {
    Uv,
    /// Its store. Programs that it installed may run from there, and it stays then.
    Pnpm {
        holds_programs: bool,
    },
    /// A version of Rust. The one that is used by default says so, and comes
    /// without a command.
    Toolchain {
        name: String,
        is_default: bool,
    },
    Pacman,
    Journal,
    CrashReports,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Advice {
    pub what: What,
    pub node: NodeId,
    pub command: Option<String>,
}

/// Where the system keeps what only the administrator can clean.
const PACMAN: &str = "/var/cache/pacman/pkg";
const JOURNAL: &str = "/var/log/journal";
const CRASH_REPORTS: &str = "/var/lib/systemd/coredump";

/// What there is to say about this analysis, largest first. `has` tells whether a
/// program is installed.
pub fn find(
    tree: &Tree,
    places: &Places,
    protection: &Protection,
    has: impl Fn(&str) -> bool,
) -> Vec<Advice> {
    let mut all = Vec::new();
    let mut add = |what, path: &Path, command: Option<String>| {
        let node = tree.find(path).filter(|node| tree.node(*node).is_folder());
        if let Some(node) = node.filter(|_| protection.reason(path).is_none()) {
            all.push(Advice {
                what,
                node,
                command,
            });
        }
    };
    let command = |text: &str| Some(text.to_string());
    let uv = if cfg!(windows) {
        places.cache.join("uv").join("cache")
    } else {
        places.home.join(".cache/uv")
    };
    if has("uv") {
        add(
            What::Uv,
            &real(&uv).unwrap_or(uv),
            command("uv cache prune"),
        );
    }
    for store in caches::pnpm_stores(places) {
        let holds_programs = caches::holds_programs(&store);
        let command = has("pnpm").then(|| "pnpm store prune".to_string());
        if holds_programs || command.is_some() {
            add(What::Pnpm { holds_programs }, &store, command);
        }
    }
    if has("rustup") {
        let rustup = std::env::var_os("RUSTUP_HOME").filter(|_| !cfg!(test));
        let rustup = rustup.map_or_else(|| places.home.join(".rustup"), PathBuf::from);
        let default = default_toolchain(&rustup.join("settings.toml"));
        for (name, path) in toolchains(&rustup.join("toolchains")) {
            let is_default = default.as_ref() == Some(&name);
            let command = (!is_default).then(|| format!("rustup toolchain uninstall {name}"));
            add(What::Toolchain { name, is_default }, &path, command);
        }
    }
    if cfg!(target_os = "linux") {
        // It keeps the last versions, to go back to one. pacman alone keeps those
        // that are installed.
        let pacman = if has("paccache") {
            "sudo paccache -r"
        } else {
            "sudo pacman -Sc"
        };
        if has("pacman") {
            add(What::Pacman, Path::new(PACMAN), command(pacman));
        }
        if has("journalctl") {
            let vacuum = "sudo journalctl --vacuum-size=500M";
            add(What::Journal, Path::new(JOURNAL), command(vacuum));
        }
        let old = format!("sudo find {CRASH_REPORTS} -name 'core.*' -delete");
        add(What::CrashReports, Path::new(CRASH_REPORTS), Some(old));
    }
    all.sort_by_key(|advice| std::cmp::Reverse(tree.node(advice.node).size));
    all
}

/// The names that rustup gives, which are safe in a command: the others are not
/// from rustup. A linked toolchain is somebody's own folder.
fn toolchains(folder: &Path) -> Vec<(String, PathBuf)> {
    let is_plain = |name: &str| {
        !name.starts_with('-')
            && name
                .chars()
                .all(|letter| letter.is_ascii_alphanumeric() || "-_.".contains(letter))
    };
    let entries = std::fs::read_dir(folder).into_iter().flatten().flatten();
    entries
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir()))
        .filter_map(|entry| {
            let name = entry.file_name().into_string().ok()?;
            let path = entry.path();
            is_plain(&name).then(|| (name, real(&path).unwrap_or(path)))
        })
        .collect()
}

/// `default_toolchain = "stable-x86_64-unknown-linux-gnu"`.
fn default_toolchain(settings: &Path) -> Option<String> {
    let mut text = String::new();
    let file = open_normal(settings).ok()?;
    file.take(1 << 20).read_to_string(&mut text).ok()?;
    text.lines().find_map(|line| {
        let (key, value) = line.split_once('=')?;
        let value = value.trim().trim_matches('"');
        (key.trim() == "default_toolchain").then(|| value.to_string())
    })
}

/// Whether `program` can be started, from the folders of the session or from
/// those where people install such programs.
pub fn is_installed(program: &str, places: &Places) -> bool {
    let own = [
        places.home.join(".local/bin"),
        places.cargo.join("bin"),
        places.data.join("pnpm"),
        places.data.join("pnpm/bin"),
    ];
    let path = std::env::var_os("PATH").unwrap_or_default();
    let mut names = vec![format!("{program}{}", std::env::consts::EXE_SUFFIX)];
    if cfg!(windows) {
        // What npm installs is a script.
        names.push(format!("{program}.cmd"));
    }
    std::env::split_paths(&path)
        .chain(own)
        .any(|folder| names.iter().any(|name| folder.join(name).is_file()))
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use crate::engine::scan::tests::{read, write};
    use crate::preferences::tests::Folder;
    use std::fs;

    #[test]
    fn each_rust_has_its_command_except_the_one_in_use() {
        let folder = Folder::new("advice-rust");
        let home = &folder.0.canonicalize().unwrap();
        let rustup = home.join(".rustup");
        write(
            &rustup.join("toolchains/1.99.1-x86_64-unknown-linux-gnu/lib"),
            200_000,
        );
        write(
            &rustup.join("toolchains/stable-x86_64-unknown-linux-gnu/lib"),
            300_000,
        );
        write(&rustup.join("toolchains/$(touch x)/lib"), 100_000);
        std::os::unix::fs::symlink(home, rustup.join("toolchains/mine")).unwrap();
        let settings = "version = \"12\"\ndefault_toolchain = \"stable-x86_64-unknown-linux-gnu\"\n[overrides]\n";
        fs::write(rustup.join("settings.toml"), settings).unwrap();
        write(&home.join(".cache/uv/file"), 400_000);

        let places = Places::below(home);
        let find = |own: &[String], has: &dyn Fn(&str) -> bool| {
            let protection = Protection::new(&places, own);
            super::find(&read(home).tree, &places, &protection, has)
        };
        let commands =
            |all: &[Advice]| -> Vec<_> { all.iter().map(|one| one.command.clone()).collect() };
        let all = find(&[], &|_| true);
        assert_eq!(
            commands(&all),
            [
                Some("uv cache prune".to_string()),
                None,
                Some("rustup toolchain uninstall 1.99.1-x86_64-unknown-linux-gnu".to_string()),
            ],
            "largest first, and nothing for a name that a shell would run"
        );
        assert!(matches!(
            &all[1].what,
            What::Toolchain {
                is_default: true,
                ..
            }
        ));
        let without = find(&[], &|program| program == "uv");
        assert_eq!(without.len(), 1, "a command that is not there helps nobody");
        assert_eq!(
            find(&["~/.cache/uv".into()], &|program| program == "uv"),
            []
        );
    }

    /// Since pnpm 11, the programs it installs run from its store.
    #[test]
    fn a_store_of_pnpm_that_programs_run_from_is_never_a_cache() {
        use crate::engine::caches::{self, Rule};
        let folder = Folder::new("advice-pnpm");
        let home = &folder.0.canonicalize().unwrap();
        let places = Places::below(home);
        let store = places.data.join("pnpm/store");
        write(&store.join("v11/files/00/ab"), 200_000);
        let protection = Protection::new(&places, &[]);
        let look = |has_pnpm: bool| {
            let scan = read(home);
            let advice = super::find(&scan.tree, &places, &protection, |program| {
                has_pnpm && program == "pnpm"
            });
            let boxes = caches::find(&scan, &places, &protection);
            (advice, boxes.len())
        };
        let (advice, boxes) = look(false);
        assert_eq!((advice.len(), boxes), (0, 1), "nobody else can clean it");
        let (advice, _) = look(true);
        assert_eq!(advice[0].command.as_deref(), Some("pnpm store prune"));

        write(&store.join("v11/links/@/typescript/5.9.0/tsc.js"), 90_000);
        assert!(
            !Rule::Pnpm.is_proven(&store, &places),
            "at the last check too"
        );
        let holds_programs = true;
        let (advice, boxes) = look(false);
        assert_eq!(boxes, 0);
        assert_eq!(advice[0].what, What::Pnpm { holds_programs });
        assert_eq!(advice[0].command, None);
        let (advice, boxes) = look(true);
        assert_eq!(boxes, 0);
        assert_eq!(advice[0].command.as_deref(), Some("pnpm store prune"));
    }

    #[test]
    #[cfg(target_os = "linux")]
    fn the_folders_of_the_system_are_told_in_the_view_of_the_disk() {
        use crate::engine::tree::{Found, Kind};
        let folder = |name: &'static str| Found {
            name: name.as_ref(),
            kind: Kind::Folder,
            size: 4096,
            modified: 0,
            seal: 0,
        };
        let mut tree = Tree::new(Path::new("/"), folder("/"));
        let mut known = std::collections::HashMap::new();
        for path in [PACMAN, JOURNAL, CRASH_REPORTS] {
            let mut at = tree.root();
            for part in Path::new(path)
                .ancestors()
                .collect::<Vec<_>>()
                .into_iter()
                .rev()
                .skip(1)
            {
                let name = part.file_name().unwrap().to_str().unwrap();
                at = *known
                    .entry(part)
                    .or_insert_with(|| tree.add(at, folder(Box::leak(name.into()))).unwrap());
            }
        }
        tree.finish();
        let places = Places::below(Path::new("/nowhere/ada"));
        let protection = Protection::new(&places, &[]);
        let all = find(&tree, &places, &protection, |program| program != "paccache");
        assert_eq!(all.len(), 3);
        assert!(
            all.iter()
                .any(|one| one.command.as_deref() == Some("sudo pacman -Sc"))
        );
    }
}
