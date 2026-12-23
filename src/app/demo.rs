//! An invented computer for the tests: the one of the design. Nothing here
//! reads the real one.

use super::explorer::Explorer;
use super::{App, Screen};
use crate::engine::analysis::Report;
use crate::engine::bin::{Binned, Entry, Guard, Kept};
use crate::engine::caches::{Cache, Rule};
use crate::engine::disks::{Disk, Space};
use crate::engine::history::{Author, History, Missing};
use crate::engine::places::Places;
use crate::engine::protection::Protection;
use crate::engine::scan::{Request, Scan};
use crate::engine::tree::{Found, Kind, NodeId, Tree};
use crate::i18n::{Locale, set_locale};
use crate::preferences::Prefs;
use iced::Size;
use std::collections::BTreeMap;
use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

pub const GIB: u64 = 1 << 30;
const DAY: i64 = 86_400;
/// The 22nd of December 2026 at noon.
pub const NOW: i64 = 1_797_940_800;
/// Where the invented home folder is. It does not exist.
pub const HOME: &str = if cfg!(windows) {
    "C:\\nowhere\\ada"
} else {
    "/nowhere/ada"
};

/// Runs `test` with the theme, the texts and the language of a first start.
/// They are shared by the whole process, so such tests go one by one.
pub fn with_globals<T>(test: impl FnOnce() -> T) -> T {
    static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());
    let _lock = ONE_AT_A_TIME.lock().unwrap_or_else(PoisonError::into_inner);
    let reset = || {
        Prefs::default().standard.apply();
        set_locale(Locale::Fr);
    };
    reset();
    let result = test();
    reset();
    result
}

/// A folder or a file of the invented tree. Sizes are in tenths of a GiB.
pub struct Item(&'static str, u64, Vec<Item>);

impl Item {
    pub fn of(name: &'static str, size: u64) -> Self {
        Self(name, size, Vec::new())
    }
}

fn file(name: &'static str, size: u64) -> Item {
    Item(name, size, Vec::new())
}

/// The folder of the design. `cache` is how much `.cache` holds, in GiB: it
/// changes from one analysis to the next.
fn home(cache: u64) -> Vec<Item> {
    // What the packages take does not change.
    let (paru, uv) = (374, 280);
    let builds = cache * 10 - paru - uv - 60;
    vec![
        Item(
            ".cache",
            cache * 10,
            vec![
                Item(
                    "colony-builds",
                    builds,
                    vec![
                        Item("Gigas-target", builds / 2, Vec::new()),
                        Item("Providence-target", builds * 3 / 10, Vec::new()),
                        Item("Levoire-target", builds / 5, Vec::new()),
                    ],
                ),
                Item("paru", paru, vec![Item("clone", paru, Vec::new())]),
                Item("uv", uv, Vec::new()),
            ],
        ),
        Item(
            "Documents",
            960,
            vec![
                Item("Repositories", 450, Vec::new()),
                Item("Photos de famille", 270, Vec::new()),
                Item("Factures", 160, Vec::new()),
                file("notes de réunion.odt", 2),
            ],
        ),
        Item(
            ".local",
            710,
            vec![
                Item("share", 480, vec![Item("Steam", 400, Vec::new())]),
                Item("state", 190, Vec::new()),
            ],
        ),
        Item("Jeux", 440, vec![Item("Skyrim", 370, Vec::new())]),
        Item("Vidéos", 145, vec![file("vacances 2024.mkv", 80)]),
        Item("Musique", 95, Vec::new()),
        file("sauvegarde de l’ancien ordinateur portable.tar.zst", 42),
        Item("Téléchargements", 8, Vec::new()),
        Item(".config", 4, Vec::new()),
    ]
}

/// Builds a tree. What a folder has beyond its items is its own size.
pub fn tree_of(root: &Path, items: &[Item]) -> Tree {
    fn found(name: &OsStr, kind: Kind, size: u64, age: i64) -> Found<'_> {
        Found {
            name,
            kind,
            size,
            modified: (NOW - age * DAY) * 1_000_000_000,
            seal: size,
        }
    }
    fn add(tree: &mut Tree, folder: NodeId, items: &[Item], depth: i64) {
        for (index, Item(name, size, inside)) in items.iter().enumerate() {
            let size = size * GIB / 10;
            let age = depth * 40 + index as i64 * 13;
            let is_file = name.contains('.') && !name.starts_with('.');
            if is_file {
                tree.add(folder, found(name.as_ref(), Kind::File, size, age * 6));
                continue;
            }
            let held: u64 = inside.iter().map(|item| item.1 * GIB / 10).sum();
            let own = size.saturating_sub(held);
            let node = tree.add(folder, found(name.as_ref(), Kind::Folder, own, age));
            for index in 0..40 * (depth + 1) {
                let name = format!("{index}.rs");
                tree.add(node.unwrap(), found(name.as_ref(), Kind::File, 9_000, age));
            }
            add(tree, node.unwrap(), inside, depth + 1);
        }
    }
    let mut tree = Tree::new(root, found(root.as_os_str(), Kind::Folder, 0, 0));
    let top = tree.root();
    add(&mut tree, top, items, 0);
    for index in 0..340_u64 {
        let name = format!("small-{index}");
        tree.add(top, found(name.as_ref(), Kind::File, 9_000, 3));
    }
    tree.finish();
    tree
}

/// With the names that a French desktop gives to the user's folders.
pub fn places() -> Places {
    let home = Path::new(HOME);
    let personal = ["Documents", "Vidéos", "Musique", "Téléchargements"];
    Places {
        personal: personal.map(|name| home.join(name)).into(),
        ..Places::below(home)
    }
}

pub fn guard() -> Guard {
    let places = places();
    Guard {
        protection: Protection::new(&places, &[]),
        places,
    }
}

/// The analysis of the design, after nine others when it has a past.
pub fn report(with_past: bool) -> Report {
    // Days before now, and the size of `.cache` then. The last one before now
    // is three weeks old in the design.
    let past = [
        (75, 118),
        (68, 121),
        (60, 124),
        (52, 122),
        (45, 126),
        (38, 124),
        (30, 127),
        (21, 125),
    ];
    report_after(if with_past { &past } else { &[] })
}

/// The same after these analyses.
pub fn report_after(past: &[(i64, u64)]) -> Report {
    let past = past.iter().map(|(days, cache)| (*days, home(*cache)));
    report_of(past.collect(), &home(187))
}

/// After an analysis with folders that are gone now.
pub fn report_with_gone() -> Report {
    let mut then = home(90);
    then.truncate(4);
    then.push(Item(
        "Machines virtuelles",
        900,
        vec![Item::of("Essais", 700), Item::of("Windows", 200)],
    ));
    then.push(Item::of("Ancien projet", 300));
    report_of(
        vec![(120, then), (60, home(120)), (21, home(125))],
        &home(187),
    )
}

/// A build that explains most of the growth, and films that changed place.
pub fn report_with_culprit() -> Report {
    let mut then = home(125);
    then.push(Item(
        "Téléchargements 2025",
        400,
        vec![Item::of("films", 400)],
    ));
    let mut now = home(125);
    now[0].1 += 580;
    now[0].2[0].1 += 580;
    now[0].2[0].2[0].1 += 580;
    now[4].1 += 400;
    now[4].2.push(Item::of("films", 400));
    let past = [(40, home(118)), (30, home(121)), (21, then)];
    report_of(past.into(), &now)
}

/// The analysis of `now`, after those that were made that many days before.
fn report_of(past: Vec<(i64, Vec<Item>)>, now: &[Item]) -> Report {
    let root = PathBuf::from(HOME);
    let request = Request::folder(&root);
    let mut history = History::new(&request);
    for (days, items) in past {
        let missing = Missing::default();
        let date = NOW - days * DAY;
        history.record(&tree_of(&root, &items), date, Author::Window, missing);
    }
    let tree = tree_of(&root, now);
    history.record(&tree, NOW, Author::Window, Missing::default());

    let cache = |rule, path: &str| {
        let path = root.join(path);
        Cache {
            rule,
            node: tree.find(&path).unwrap(),
            path,
            protected: None,
            busy: false,
        }
    };
    let caches = vec![
        cache(Rule::CargoTarget, ".cache/colony-builds/Gigas-target"),
        cache(Rule::CargoTarget, ".cache/colony-builds/Providence-target"),
        cache(Rule::CargoTarget, ".cache/colony-builds/Levoire-target"),
        cache(Rule::Uv, ".cache/uv"),
        cache(Rule::Paru, ".cache/paru/clone"),
    ];
    Report {
        request,
        date: NOW,
        scan: Scan {
            tree,
            unreadable: BTreeMap::new(),
            marks: Vec::new(),
        },
        caches,
        kept: Kept::default(),
        history,
        history_problem: None,
    }
}

pub fn explorer(report: Report) -> Explorer {
    Explorer::new(Arc::new(report), guard().protection, &Prefs::default())
}

pub fn disks() -> Vec<Disk> {
    let disk = |name: &str, format: &str, root: &str, total: u64, used: u64| Disk {
        name: name.to_string(),
        format: format.to_string(),
        root: root.into(),
        parts: Vec::new(),
        compressed: format == "btrfs",
        space: Some(Space {
            total: total * GIB,
            used: used * GIB,
            free: (total - used) * GIB,
        }),
    };
    vec![
        disk("/dev/nvme1n1p2", "btrfs", "/", 930, 654),
        disk("/dev/nvme0n1p1", "ext4", "/mnt/Jeux", 1832, 1701),
        disk("/dev/sda1", "exfat", "/run/media/ada/Sauvegardes", 465, 121),
    ]
}

pub fn entries() -> Vec<Entry> {
    let entry = |name: &str, size: u64, days: i64| {
        let json = serde_json::json!({
            "original": Path::new(HOME).join(name),
            "trashed": Path::new(HOME).join("bin").join(name),
            "size": size * GIB / 10,
            "files": 1200,
            "date": NOW - days * DAY,
            "stamp": null,
        });
        serde_json::from_value(json).unwrap()
    };
    vec![
        entry("Documents/Repositories/Shift/target", 31, 0),
        entry("Téléchargements/archlinux-2026.03.01-x86_64.iso", 9, 6),
    ]
}

/// The same in the bin, after what another program threw away.
pub fn binned() -> Vec<Binned> {
    let own = entries().into_iter().map(|entry| Binned {
        entry,
        measured: true,
        by_gigas: true,
    });
    own.collect()
}

/// With what other programs threw away: one that is still measured, one that
/// comes from another disk and does not say where it was.
pub fn binned_by_others() -> Vec<Binned> {
    let mut items = binned();
    for (name, size) in [("Images/Captures", 0), ("bin/files/sans adresse.zip", 3)] {
        let mut entry = entries().remove(1);
        entry.original = Path::new(HOME).join(name);
        entry.trashed = Path::new(HOME).join("bin/files").join(name);
        entry.size = size * GIB / 10;
        entry.date -= 12 * DAY;
        items.push(Binned {
            entry,
            measured: size > 0,
            by_gigas: false,
        });
    }
    items[3].entry.original = PathBuf::new();
    items
}

/// The window of the design, before any analysis.
pub fn app() -> App {
    let mut app = App::new(Prefs::default(), None, Some(places()), None);
    app.now = NOW;
    app.window = Size::new(1160.0, 560.0);
    app.disks = Some(disks());
    app
}

/// The window of the design.
pub fn app_with(report: Report) -> App {
    let mut app = app();
    app.bin.items = binned();
    app.screen = Screen::Ready(Box::new(explorer(report)));
    app
}
