//! An invented computer for the tests: the one of the design. Nothing here
//! reads the real one.

use super::explorer::Explorer;
use super::{App, Screen};
use crate::engine::advice::{Advice, What};
use crate::engine::analysis::Report;
use crate::engine::bin::{Binned, Entry, Guard, Kept};
use crate::engine::btrfs::Allocation;
use crate::engine::caches::{Cache, CachePart, Rule};
use crate::engine::copies::search::Found as Copies;
use crate::engine::copies::{Group, Stamp, Stays, Twin};
use crate::engine::disks::{Disk, Space};
use crate::engine::history::{Author, History, Missing};
use crate::engine::live::LivePart;
use crate::engine::places::Places;
use crate::engine::problem::Problem;
use crate::engine::protection::Protection;
use crate::engine::rest::{Held, Rest};
use crate::engine::scan::{Request, Scan};
use crate::engine::steam::Steam;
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

    /// With these in it, which its size counts.
    pub fn with(name: &'static str, size: u64, inside: Vec<Self>) -> Self {
        Self(name, size, inside)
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
            // Damaged dates are not the subject, with thousands of files.
            let age = depth * 40 + (index as i64 % 1000) * 13;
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
        downloads: Some(home.join("Téléchargements")),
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

/// After a cleaning of 40 GiB that still waits in the bin, with a folder that cannot
/// be read.
pub fn report_after_cleaning() -> Report {
    let mut now = home(85);
    let bin = Item(
        "Trash",
        400,
        vec![Item("files", 400, vec![Item::of("target", 400)])],
    );
    now[2].1 += 400;
    now[2].2[0].1 += 400;
    now[2].2[0].2.push(bin);
    let past = [(40, home(118)), (30, home(121)), (21, home(125))];
    let mut report = report_of(past.into(), &now);
    let closed = PathBuf::from(HOME).join("Documents/secret");
    report.scan.unreadable = [(closed, Problem::NotAllowed)].into();
    report
}

/// With what the design does not have: a build in parts, games of Steam, versions of
/// Rust.
pub fn rich_report() -> Report {
    let mut now = home(187);
    let part = |name, size, incremental| {
        let inside = vec![
            Item::of("incremental", incremental),
            Item::of("deps", size / 2),
        ];
        Item(name, size, inside)
    };
    now[0].2[0].2[0].2 = vec![part("debug", 420, 130), part("release", 130, 0)];
    let steamapps = vec![
        Item("common", 300, vec![Item::of("dota 2 beta", 280)]),
        Item(
            "compatdata",
            60,
            vec![Item::of("1091500", 40), Item::of("570", 20)],
        ),
        Item(
            "shadercache",
            70,
            vec![Item::of("1091500", 45), Item::of("999", 15)],
        ),
    ];
    now[3] = Item("Jeux", 440, vec![Item("steamapps", 430, steamapps)]);
    let rusts = [
        "stable-x86_64-unknown-linux-gnu",
        "1.99.1-x86_64-unknown-linux-gnu",
    ];
    let rusts = rusts.map(|name| Item::of(name, 14)).into();
    now.push(Item(".rustup", 30, vec![Item("toolchains", 28, rusts)]));

    let past = [(75, home(118)), (45, home(126)), (21, home(125))];
    let mut report = report_of(past.into(), &now);
    let tree = &report.scan.tree;
    let root = PathBuf::from(HOME);
    let node = |path: &str| tree.find(&root.join(path)).unwrap();
    let target = ".cache/colony-builds/Gigas-target";
    let parts = [
        ("debug", Rule::CargoProfile),
        ("debug/incremental", Rule::CargoIncremental),
        ("release", Rule::CargoProfile),
    ];
    let parts = parts.map(|(path, rule)| CachePart {
        rule,
        node: node(&format!("{target}/{path}")),
    });
    report.caches[0].parts = parts.into();
    let games = root.join("Jeux/steamapps");
    for game in ["1091500", "999"] {
        let path = games.join("shadercache").join(game);
        report.caches.push(Cache {
            rule: Rule::SteamShaders,
            node: tree.find(&path).unwrap(),
            path,
            protected: None,
            busy: false,
            parts: Vec::new(),
        });
    }
    let rust = |name: &str, is_default: bool| Advice {
        what: What::Toolchain {
            name: name.into(),
            is_default,
        },
        node: node(&format!(".rustup/toolchains/{name}")),
        command: (!is_default).then(|| format!("rustup toolchain uninstall {name}")),
    };
    report.advice = vec![
        Advice {
            what: What::Uv,
            node: node(".cache/uv"),
            command: Some("uv cache prune".into()),
        },
        rust("stable-x86_64-unknown-linux-gnu", true),
        rust("1.99.1-x86_64-unknown-linux-gnu", false),
    ];
    report.steam = Steam::invented(
        &[(570, "Dota 2"), (1_091_500, "Cyberpunk 2077")],
        &[(games.join("common/dota 2 beta"), 570)],
    );
    report
}

/// The same as a whole disk, which uses `used` GiB.
pub fn disk_report(used: u64, is_tight: bool) -> Report {
    let mut report = rich_report();
    report.scan.unreadable = [("lost+found", Problem::NotAllowed)]
        .map(|(path, why)| (PathBuf::from(HOME).join(path), why))
        .into();
    let held = |program: &str, size: u64| Held {
        program: program.into(),
        size: size * GIB / 10,
    };
    report.rest = Some(Rest {
        root: HOME.into(),
        space: Space {
            total: 930 * GIB,
            used: used * GIB,
            free: (930 - used) * GIB,
        },
        compressed: true,
        held: vec![held("firefox", 8), held("code", 4)],
        btrfs: Some(Allocation {
            size: 930 * GIB,
            given: if is_tight { 927 } else { 700 } * GIB,
            metadata: 13 * GIB,
            metadata_used: if is_tight { 11 } else { 7 } * GIB,
        }),
        found: report.scan.tree.node(report.scan.tree.root()).size,
    });
    report
}

/// The places of each group of files with the same content, its size, and the disk.
const COPIES: [(u64, &[&str]); 7] = [
    (
        62,
        &[
            "Documents/Photos de famille/mariage.mkv",
            "Téléchargements/mariage (1).mkv",
            "Vidéos/mariage.mkv",
        ],
    ),
    (
        48,
        &[
            "Documents/Archives/disque de l’ancien ordinateur.img.zst",
            "Vidéos/À trier/disque de l’ancien ordinateur.img.zst",
        ],
    ),
    (
        9,
        &[
            "Documents/Photos de famille/2019.zip",
            "Musique/2019.zip",
            "Téléchargements/2019.zip",
            "Vidéos/2019.zip",
            "Vidéos/À trier/2019 (copie).zip",
        ],
    ),
    (
        24,
        &[
            "Documents/Repositories/film/rushes.mov",
            "Vidéos/À trier/rushes.mov",
        ],
    ),
    (
        18,
        &[
            "Jeux/Skyrim/Data/textures.bsa",
            "Téléchargements/textures.bsa",
        ],
    ),
    (6, &["Musique/concert.flac", "Téléchargements/concert.flac"]),
    (5, &["Musique/live 2021.flac", "Vidéos/live 2021.flac"]),
];

/// A home folder with files that are there several times.
pub fn report_with_copies() -> Report {
    /// Puts a file in the list of its folder, which grows with it.
    fn put(items: &mut Vec<Item>, path: &'static str, size: u64) {
        let (name, rest) = path.split_once('/').unwrap_or((path, ""));
        let index = items.iter().position(|item| item.0 == name);
        let index = index.unwrap_or_else(|| {
            items.push(Item::of(name, 0));
            items.len() - 1
        });
        items[index].1 += size;
        if !rest.is_empty() {
            put(&mut items[index].2, rest, size);
        }
    }
    let mut now = home(125);
    // Beside what they already hold.
    for item in &mut now[1..] {
        item.1 /= 2;
        item.2.iter_mut().for_each(|inside| inside.1 /= 2);
    }
    for (size, paths) in COPIES {
        paths.iter().for_each(|path| put(&mut now, path, size));
    }
    report_of(vec![(21, home(120))], &now)
}

/// What a search finds there, on a disk with this format. The last group shares its
/// space already.
pub fn copies(format: &str) -> Copies {
    let disk = crate::engine::copies::Disk {
        name: Some("0:30".into()),
        format: format.into(),
    };
    let groups = COPIES.iter().enumerate().map(|(number, (size, paths))| {
        let length = size * GIB / 10;
        let twins = paths.iter().enumerate().map(|(index, path)| Twin {
            path: Path::new(HOME).join(path),
            node: None,
            stamp: Stamp {
                identity: Some((1, (number * 10 + index) as u64)),
                length,
                modified: Some(
                    std::time::UNIX_EPOCH
                        + std::time::Duration::from_secs(
                            (NOW - (900 - 200 * index as i64 - number as i64) * DAY).unsigned_abs(),
                        ),
                ),
            },
            seal: length,
            taken: length,
            disk: disk.clone(),
            blocks: if number + 1 == COPIES.len() { 0 } else { index },
            stays: match path.split('/').nth(1) {
                Some("Repositories") => Some(Stays::Repository),
                Some("Skyrim") => Some(Stays::Program),
                _ => None,
            },
            is_downloaded: path.starts_with("Téléchargements"),
        });
        Group::new(number as u32, length, twins.collect())
    });
    Copies {
        groups: groups.collect(),
        files: 1204,
        unreadable: 0,
        is_partial: false,
    }
}

/// An analysis that was stopped.
pub fn partial_report() -> Report {
    let mut report = report(false);
    report.history = History::new(&report.request);
    report.scan.is_partial = true;
    report.caches.clear();
    report
}

/// The circle in the middle of an analysis.
pub fn growing(part: u64) -> Vec<LivePart> {
    let mut number = 0;
    let mut live = |name: &str, size: u64, inside: Vec<LivePart>| {
        number += 1;
        LivePart {
            what: number,
            name: OsStr::new(name).into(),
            size: size * part * GIB / 100,
            inside,
        }
    };
    let cache = vec![
        live("colony-builds", 90, Vec::new()),
        live("uv", 28, Vec::new()),
    ];
    let documents = vec![live("Repositories", 45, Vec::new())];
    vec![
        live(".cache", 130, cache),
        live("Documents", 60, documents),
        live("Jeux", 22, Vec::new()),
        live("lost+found", 1, Vec::new()),
    ]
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
            parts: Vec::new(),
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
        tops: Vec::new(),
        date: NOW,
        scan: Scan {
            tree,
            unreadable: BTreeMap::new(),
            marks: Vec::new(),
            is_partial: false,
        },
        caches,
        advice: Vec::new(),
        steam: Steam::default(),
        rest: None,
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

/// The home folder of the cadran's mock-ups, with `.cache` at `cache` GiB: .cache
/// (colony-builds, paru and thin things), Documents, .local, Jeux, Vidéos, Musique and
/// thin folders at the top. 427 GiB when `.cache` is at 187.
///
/// `lists`: the same with the files of list.png and large.png, the eight largest from
/// 1 GiB in their folders and an old backup at the top. The mock-ups do not agree with
/// each other there: main.png draws Vidéos without a part inside, bin.png with one.
fn cadran_home(cache: u64, lists: bool) -> Vec<Item> {
    fn thin(name: &'static str, count: usize, size: u64) -> Vec<Item> {
        let names = (0..count).map(|index| &*format!("{name}-{index}").leak());
        names.map(|name| Item(name, size, Vec::new())).collect()
    }
    let paru = 370;
    let builds = (cache * 10).saturating_sub(paru + 340);
    let mut inside = vec![
        Item(
            "colony-builds",
            builds,
            vec![
                Item("Gigas-target", builds / 2, Vec::new()),
                Item("Providence-target", builds * 35 / 116, Vec::new()),
                Item(
                    "Levoire-target",
                    builds - builds / 2 - builds * 35 / 116,
                    Vec::new(),
                ),
            ],
        ),
        Item("paru", paru, vec![Item("clone", paru, Vec::new())]),
    ];
    inside.extend(thin("cache", 34, 10));
    let photos = if lists {
        vec![file("photos 2019.zip", 26)]
    } else {
        Vec::new()
    };
    let mut documents = vec![
        Item("Repositories", 580, Vec::new()),
        Item("Photos", 260, photos),
    ];
    documents.extend(thin("archive", 10, 12));
    let shaders = vec![Item(
        "steamapps",
        60,
        vec![Item("shadercache", 60, vec![Item::of("1091500", 60)])],
    )];
    let data = if lists {
        vec![Item(
            "Data",
            71,
            vec![file("textures.bsa", 52), file("meshes.bsa", 19)],
        )]
    } else {
        Vec::new()
    };
    let mut games = vec![Item("Skyrim", 370, data)];
    games.extend(thin("save", 5, 14));
    let mut share = vec![Item("Steam", 60, shaders)];
    if lists {
        share.push(Item("images", 64, vec![file("machine de test.qcow2", 64)]));
    }
    let named = |name: &str, count: usize| -> Vec<&'static str> {
        (0..count)
            .map(|index| &*format!("{name} {index}").leak())
            .collect()
    };
    let (clips, songs) = if lists {
        let mut clips = vec![file("vacances 2024.mkv", 80), file("mariage.mkv", 41)];
        clips.extend(
            named("clip", 7)
                .into_iter()
                .map(|name| file(&*format!("{name}.mkv").leak(), 4)),
        );
        let mut songs = vec![file("concert.flac", 12)];
        songs.extend(
            named("piste", 9)
                .into_iter()
                .map(|name| file(&*format!("{name}.flac").leak(), 9)),
        );
        (clips, songs)
    } else {
        let clips = named("clip", 10)
            .into_iter()
            .map(|name| file(&*format!("{name}.mkv").leak(), 15));
        let songs = named("piste", 10)
            .into_iter()
            .map(|name| file(&*format!("{name}.flac").leak(), 9));
        (clips.collect(), songs.collect())
    };
    let mut home = vec![
        Item(".cache", cache * 10, inside),
        Item("Documents", 960, documents),
        Item(
            ".local",
            710,
            vec![Item("share", 600, share), Item("lib", 110, Vec::new())],
        ),
        Item("Jeux", 440, games),
        Item("Vidéos", 150, clips),
        Item("Musique", 95, songs),
    ];
    if lists {
        home.extend([
            file("sauvegarde de l’ancien portable.tar.zst", 32),
            Item("Téléchargements", 8, Vec::new()),
            Item(".config", 4, Vec::new()),
        ]);
    } else {
        home.extend([
            Item("Téléchargements", 15, Vec::new()),
            Item("Images", 12, Vec::new()),
            Item(".config", 8, Vec::new()),
            Item(".mozilla", 6, Vec::new()),
            Item("Bureau", 4, Vec::new()),
        ]);
    }
    home
}

/// The curve of the mock-up's chart: days since the first analysis, and `.cache`
/// then. The last one is today, the ones after the 55th are daily measures.
const CURVE: [(i64, u64); 17] = [
    (0, 118),
    (5, 119),
    (11, 121),
    (17, 120),
    (23, 121),
    (30, 121),
    (37, 123),
    (43, 122),
    (49, 124),
    (55, 125),
    (58, 127),
    (61, 136),
    (64, 139),
    (67, 157),
    (70, 161),
    (73, 180),
    (76, 187),
];

/// The computer of the cadran's mock-ups (cadran.py): the disk of 930 GiB with 654
/// used, the home folder of 427 GiB, its history, its caches, two folders that could
/// not be read and the bin with 4 GiB. Only for the pictures that are put next to
/// the mock-ups; the other tests keep the computer of the first design.
pub fn cadran() -> App {
    cadran_of(false)
}

/// The same computer with the files of list.png and large.png.
pub fn cadran_lists() -> App {
    cadran_of(true)
}

fn cadran_of(lists: bool) -> App {
    let root = PathBuf::from(HOME);
    let request = Request::folder(&root);
    let mut history = History::new(&request);
    let (today, _) = CURVE[CURVE.len() - 1];
    for (day, cache) in &CURVE[..CURVE.len() - 1] {
        let date = NOW - (today - day) * DAY;
        let by = if *day > 55 {
            Author::Timer
        } else {
            Author::Window
        };
        let tree = tree_of(&root, &cadran_home(*cache, lists));
        history.record(&tree, date, by, Missing::default());
    }
    let tree = tree_of(&root, &cadran_home(187, lists));
    history.record(&tree, NOW, Author::Window, Missing::default());
    let cache = |rule, path: &str| {
        let path = root.join(path);
        Cache {
            rule,
            node: tree.find(&path).unwrap(),
            path,
            protected: None,
            busy: false,
            parts: Vec::new(),
        }
    };
    let caches = vec![
        cache(Rule::CargoTarget, ".cache/colony-builds/Gigas-target"),
        cache(Rule::CargoTarget, ".cache/colony-builds/Providence-target"),
        cache(Rule::CargoTarget, ".cache/colony-builds/Levoire-target"),
        cache(Rule::Paru, ".cache/paru/clone"),
        cache(
            Rule::SteamShaders,
            ".local/share/Steam/steamapps/shadercache/1091500",
        ),
    ];
    let unreadable = [
        (root.join(".local/share/containers"), Problem::NotAllowed),
        (root.join("Documents/coffre"), Problem::NotAllowed),
    ];
    let report = Report {
        request,
        tops: Vec::new(),
        date: NOW,
        scan: Scan {
            tree,
            unreadable: unreadable.into(),
            marks: Vec::new(),
            is_partial: false,
        },
        caches,
        advice: Vec::new(),
        steam: Steam::default(),
        rest: None,
        kept: Kept::default(),
        history,
        history_problem: None,
    };
    let mut app = app_with(report);
    let entry = |name: &str, size: u64, days: i64| {
        let json = serde_json::json!({
            "original": Path::new(HOME).join(name),
            "trashed": Path::new(HOME).join("bin").join(name),
            "size": size * GIB / 10,
            "files": 1200,
            "date": NOW - days * DAY,
            "stamp": null,
        });
        Binned {
            entry: serde_json::from_value(json).unwrap(),
            measured: true,
            by_gigas: true,
        }
    };
    app.bin.items = vec![
        entry("Documents/Repositories/Shift/target", 28, 0),
        entry("Téléchargements/archlinux-2026.03.01-x86_64.iso", 9, 6),
        entry("Images/Captures", 3, 18),
    ];
    // The system disk holds the home folder, whatever the system names its root.
    if let (Some(disk), Some(root)) = (
        app.disks.as_mut().and_then(|disks| disks.first_mut()),
        Path::new(HOME).ancestors().last(),
    ) {
        disk.root = root.into();
    }
    app.window = Size::new(2540.0, 1400.0);
    app
}
