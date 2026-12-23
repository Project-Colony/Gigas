use super::search::{Event, Found, Progress, Step, Wanted, find};
use super::share::{Job, Trouble};
use super::*;
use crate::engine::analysis::Report;
use crate::engine::bin::Guard;
use crate::engine::history::History;
use crate::engine::places::Places;
use crate::engine::protection::Protection;
use crate::engine::scan::Request;
use crate::engine::scan::tests::read;
use crate::preferences::tests::Folder;
use std::fs;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::time::{Duration, SystemTime};

const MIB: usize = 1 << 20;

/// Bytes that look like nothing and depend on `kind`: a disk keeps no place for zeros.
pub fn content(kind: u64, size: usize) -> Vec<u8> {
    let mut state = kind.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
    let mut bytes = Vec::with_capacity(size + 8);
    while bytes.len() < size {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        bytes.extend(state.to_le_bytes());
    }
    bytes.truncate(size);
    bytes
}

fn write(path: &Path, content: &[u8]) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, content).unwrap();
}

/// Makes a file `days` old.
fn age(path: &Path, days: u64) {
    let date = SystemTime::now() - Duration::from_secs(days * 86_400);
    let file = fs::File::options().write(true).open(path).unwrap();
    file.set_modified(date).unwrap();
}

/// A home folder with the names of a French desktop.
struct Home(Folder);

impl Home {
    fn new(test: &str) -> Self {
        let mut folder = Folder::new(test);
        if cfg!(unix) {
            folder.0 = folder.0.canonicalize().unwrap();
        }
        let dirs = "XDG_DOWNLOAD_DIR=\"$HOME/Recus\"\nXDG_PICTURES_DIR=\"$HOME/Images\"\n";
        write(&folder.0.join(".config/user-dirs.dirs"), dirs.as_bytes());
        Self(folder)
    }

    fn path(&self, path: &str) -> PathBuf {
        self.0.0.join(path)
    }

    fn guard(&self) -> Guard {
        let places = Places::below(&self.0.0);
        Guard {
            protection: Protection::new(
                &places,
                &[self.path("Images/a moi").display().to_string()],
            ),
            places,
        }
    }

    fn search(&self, folders: &[&str]) -> Found {
        self.search_with(folders, &AtomicBool::new(false), &mut |_| ())
            .unwrap()
    }

    fn search_with(
        &self,
        folders: &[&str],
        stopped: &AtomicBool,
        tell: &mut dyn FnMut(Progress),
    ) -> Option<Found> {
        self.search_from(&self.0.0, folders, stopped, tell)
    }

    /// In an analysis of this folder alone.
    fn search_below(&self, top: &str, folders: &[&str]) -> Found {
        let go = AtomicBool::new(false);
        let found = self.search_from(&self.path(top), folders, &go, &mut |_| ());
        found.unwrap()
    }

    fn search_from(
        &self,
        top: &Path,
        folders: &[&str],
        stopped: &AtomicBool,
        tell: &mut dyn FnMut(Progress),
    ) -> Option<Found> {
        let guard = self.guard();
        let request = Request::folder(top);
        let past = (History::new(&request), None);
        let report = Report::new(request, read(top), &guard, 0, past);
        let wanted = Wanted {
            folders: folders.iter().map(|path| self.path(path)).collect(),
            minimum: MIB as u64,
        };
        find(Arc::new(report), &guard, &wanted, stopped, tell)
    }

    fn names(&self, group: &Group) -> Vec<String> {
        let name = |twin: &Twin| twin.path.strip_prefix(&self.0.0).unwrap().to_owned();
        let names = group.twins.iter().map(name);
        names
            .map(|name| name.display().to_string().replace('\\', "/"))
            .collect()
    }
}

#[test]
fn only_the_same_bytes_make_a_group() {
    let home = Home::new("copies-found");
    let film = content(1, 3 * MIB);
    write(&home.path("Images/film.mkv"), &film);
    write(&home.path("Recus/film (1).mkv"), &film);
    write(&home.path("Recus/deep/other name"), &film);
    // The same length, the same first and last bytes, one byte in the middle.
    let mut other = film.clone();
    other[MIB + 7] ^= 1;
    write(&home.path("Images/film.bak"), &other);
    // The same name and length, nothing else.
    write(&home.path("Images/2024/photo.raw"), &content(2, 2 * MIB));
    write(&home.path("Recus/photo.raw"), &content(3, 2 * MIB));
    // Too small, and out of the folders that were chosen.
    write(&home.path("Images/small"), &content(4, MIB - 1));
    write(&home.path("Recus/small"), &content(4, MIB - 1));
    write(&home.path("Ailleurs/film.mkv"), &film);

    let found = home.search(&["Images", "Recus"]);
    assert_eq!(found.groups.len(), 1);
    assert_eq!(
        (found.files, found.unreadable, found.is_partial),
        (6, 0, false)
    );
    let group = &found.groups[0];
    assert_eq!(
        home.names(group),
        [
            "Images/film.mkv",
            "Recus/deep/other name",
            "Recus/film (1).mkv"
        ]
    );
    assert_eq!(group.length, 3 * MIB as u64);
    assert!(group.doubled() >= 2 * group.length, "nothing is shared yet");
    assert!(group.twins.iter().all(|twin| twin.stays.is_none()));
    // A folder that is chosen with the one around it is not read twice.
    let twice = home.search(&["Images", "Recus", "Recus/deep"]);
    assert_eq!(twice.groups[0].twins.len(), 3);
}

#[test]
fn several_names_of_one_file_are_one_file() {
    let home = Home::new("copies-names");
    let film = content(1, 2 * MIB);
    write(&home.path("Images/a/film"), &film);
    fs::hard_link(home.path("Images/a/film"), home.path("Images/b")).unwrap();
    assert_eq!(home.search(&["Images"]).groups, []);

    // The name that counts is in a folder that nobody chose.
    fs::create_dir_all(home.path("Recus")).unwrap();
    fs::hard_link(home.path("Images/b"), home.path("Recus/film")).unwrap();
    write(&home.path("Recus/copy"), &film);
    let found = home.search(&["Recus"]);
    if cfg!(windows) {
        return;
    }
    assert_eq!(home.names(&found.groups[0]), ["Recus/copy", "Recus/film"]);
    let stays = found.groups[0].twins.iter().map(|twin| twin.stays);
    assert_eq!(
        stays.collect::<Vec<_>>(),
        [None, Some(Stays::SeveralNames)],
        "removing one name gives nothing back"
    );
}

#[test]
fn nobody_looks_where_copies_are_normal_or_locked() {
    let home = Home::new("copies-skipped");
    let same = content(1, 2 * MIB);
    for path in [
        "Images/one",
        "Images/a moi/own list",
        "Images/project/.git/objects/pack/one.pack",
        "Images/wine/drive_c/setup",
        "Images/steamapps/compatdata/570/pfx/file",
        "Images/project/node_modules/library",
        "Images/vault.lily",
        ".ssh/key",
        if cfg!(windows) {
            ".cache/uv/cache/archive"
        } else {
            ".cache/uv/archive"
        },
    ] {
        write(&home.path(path), &same);
    }
    write(&home.path("Images/wine/system.reg"), b"WINE REGISTRY");
    write(&home.path("Images/project/package.json"), b"{}");
    write(&home.path("Images/project/package-lock.json"), b"{}");
    let found = home.search(&["Images", ".ssh", ".cache"]);
    let seen: Vec<_> = found.groups.iter().map(|group| home.names(group)).collect();
    assert_eq!((seen, found.files), (Vec::<Vec<String>>::new(), 1));
}

#[test]
fn the_files_of_programs_and_repositories_stay() {
    let home = Home::new("copies-stay");
    let same = content(1, 2 * MIB);
    let places = [
        ("Images/film", None),
        ("Images/Jeu/Data/film", Some(Stays::Program)),
        ("Images/steamapps/common/Jeu/film", Some(Stays::Steam)),
        ("Images/work/assets/film", Some(Stays::Repository)),
        (".local/share/app/film", Some(Stays::Program)),
        (".jeu/film", Some(Stays::Program)),
        // The libraries are beside, and not around.
        ("Images/Jeu A/Content/Paks/base.pak", Some(Stays::Program)),
        ("Images/Jeu B/Content/Paks/base.pak", Some(Stays::Program)),
        ("Images/Jeu C/data.pck", Some(Stays::Program)),
        (
            "Images/blender-4.5/4.5/datafiles/matcap",
            Some(Stays::Program),
        ),
        ("Images/appli/share/data.bin", Some(Stays::Program)),
        ("Images/outil/share/data", Some(Stays::Program)),
        ("Images/venv/share/model.bin", Some(Stays::Program)),
        (
            "Images/Outil.app/Contents/Resources/film",
            Some(Stays::Program),
        ),
        // A repository, an environment or a cache beside it is about itself.
        ("Images/projet/film", None),
        // A program somewhere below what the user ticked says nothing about the rest.
        ("Divers/film", None),
        ("Divers/Jeu/Data/film", Some(Stays::Program)),
        // Unless that is the folder of the program.
        ("Seul/blender-4.4/4.4/film", Some(Stays::Program)),
        ("Seul/Jeu D/Content/film", Some(Stays::Program)),
        // A library that was downloaded makes no program of the whole folder.
        ("Recus/film", None),
    ];
    for (path, _) in places {
        write(&home.path(path), &same);
    }
    write(&home.path("Images/Jeu/engine.DLL"), &content(8, 100_000));
    write(&home.path("Recus/libfoo.so.1"), &content(9, 100_000));
    write(&home.path("libbar.so"), &content(9, 100_000));
    let program = [b"\x7fELF".to_vec(), content(10, 100_000)].concat();
    for (index, path) in [
        "Images/Jeu A/Binaries/Win64/engine.dll",
        "Images/Jeu B/Engine/Binaries/Linux/libengine.so",
        "Images/Jeu C/Jeu C.x86_64",
        "Images/blender-4.5/lib/libcycles.so.4",
        "Images/appli/lib/libx.so",
        "Images/projet/depot/build/lib.so",
        "Images/projet/env/lib/lib.so",
        "Divers/setup.exe",
        "Divers/Jeu/jeu.exe",
        "Seul/blender-4.4/lib/libcycles.so",
        "Seul/Jeu D/Binaries/jeu.exe",
    ]
    .into_iter()
    .enumerate()
    {
        write(&home.path(path), &content(20 + index as u64, 100_000));
    }
    write(&home.path("Images/outil/bin/outil"), &program);
    // An empty note on the disk, too small for the analysis.
    write(&home.path("Images/venv/pyvenv.cfg"), b"");
    write(&home.path("Images/projet/env/pyvenv.cfg"), b"");
    fs::create_dir_all(home.path("Images/projet/depot/.git")).unwrap();
    fs::create_dir_all(home.path("Images/work/.git")).unwrap();

    let found = home.search(&[
        "Images",
        "Recus",
        ".local/share/app",
        ".jeu",
        "Divers",
        "Seul/blender-4.4",
        // Its libraries are in a folder that nobody ticked.
        "Seul/Jeu D/Content",
    ]);
    let group = &found.groups[0];
    let names = home.names(group);
    assert_eq!(names.len(), places.len());
    for (path, stays) in places {
        let index = names.iter().position(|name| name == path).unwrap();
        assert_eq!(group.twins[index].stays, stays, "{path}");
    }
}

#[test]
fn the_oldest_one_outside_of_the_downloads_is_proposed() {
    let home = Home::new("copies-kept");
    let same = content(1, 2 * MIB);
    for (path, days) in [("Recus/film", 900), ("Images/new", 10), ("Images/old", 300)] {
        write(&home.path(path), &same);
        age(&home.path(path), days);
    }
    let mut group = home.search(&["Images", "Recus"]).groups.remove(0);
    let kept = |group: &Group| home.names(group)[group.kept].clone();
    assert_eq!(kept(&group), "Images/old");

    let new = home.path("Images/new");
    group.keep(&new);
    assert_eq!(kept(&group), "Images/new");
    // The choice of the user holds as long as the file is there.
    assert!(group.clone().forget(|twin| twin.path.ends_with("old")));
    assert!(group.forget(|twin| twin.path == new));
    assert_eq!(kept(&group), "Images/old");
    assert!(!group.forget(|twin| twin.is_downloaded), "one is no group");
}

/// Keeping it is the only way to let the other one go.
#[test]
fn a_file_that_cannot_go_is_proposed_first() {
    let home = Home::new("copies-kept-locked");
    let same = content(1, 2 * MIB);
    for (path, days) in [("Images/old", 300), ("Images/work/film", 10)] {
        write(&home.path(path), &same);
        age(&home.path(path), days);
    }
    fs::create_dir_all(home.path("Images/work/.git")).unwrap();
    let group = home.search(&["Images"]).groups.remove(0);
    assert_eq!(home.names(&group)[group.kept], "Images/work/film");
    assert!(group.others().all(|twin| twin.stays.is_none()));
}

/// An analysis of the folders of a game, started inside of it.
#[test]
fn the_folders_around_the_analysis_can_be_those_of_a_program() {
    let home = Home::new("copies-inside");
    let same = content(1, 2 * MIB);
    write(&home.path("Jeu/Content/a"), &same);
    write(&home.path("Jeu/Content/b"), &same);
    write(&home.path("Jeu/Binaries/Linux/jeu"), b"");
    let found = home.search_below("Jeu/Content", &["Jeu/Content"]);
    let mut twins = found.groups[0].twins.iter();
    assert!(twins.all(|twin| twin.stays == Some(Stays::Program)));
}

/// The files of a group by their blocks.
fn group(blocks: &[usize]) -> Group {
    let twins = blocks.iter().enumerate().map(|(index, blocks)| Twin {
        path: format!("/ada/{index}").into(),
        node: None,
        stamp: Stamp {
            identity: None,
            length: 100,
            modified: Some(SystemTime::UNIX_EPOCH + Duration::from_secs(index as u64)),
        },
        seal: 0,
        taken: 100,
        disk: Disk {
            name: Some("0:30".into()),
            format: "btrfs".into(),
        },
        blocks: *blocks,
        stays: None,
        is_downloaded: false,
    });
    Group::new(1, 100, twins.collect())
}

#[test]
fn blocks_that_are_shared_already_give_nothing_back() {
    let goes = |numbers: &'static [usize]| {
        move |twin: &Twin| {
            numbers
                .iter()
                .any(|number| twin.path == Path::new(&format!("/ada/{number}")))
        }
    };
    // 0 and 1 are one, 2 and 3 are one, 4 is alone.
    let mixed = group(&[0, 0, 1, 1, 2]);
    assert_eq!(mixed.gain_of_sharing(), 200);
    assert_eq!(mixed.gain_of_removing(goes(&[1])), 0);
    assert_eq!(mixed.gain_of_removing(goes(&[2])), 0);
    assert_eq!(mixed.gain_of_removing(goes(&[2, 3, 4])), 200);
    assert!(!mixed.is_shared());

    let whole = group(&[0, 0]);
    assert!(whole.is_shared());
    assert_eq!((whole.gain_of_sharing(), whole.doubled()), (0, 0));
    assert_eq!(Job::new(&whole), None);

    // Another disk, or one that cannot.
    let mut apart = group(&[0, 1, 2]);
    apart.twins[1].disk.name = Some("8:1".into());
    assert_eq!((apart.gain_of_sharing(), apart.doubled()), (100, 200));
    for twin in &mut apart.twins {
        twin.disk.format = "ext4".into();
    }
    assert_eq!(apart.gain_of_sharing(), 0);
}

#[test]
fn a_search_that_is_stopped_gives_what_is_sure() {
    let home = Home::new("copies-stopped");
    for (index, size) in [8, 2, 2].into_iter().enumerate() {
        let same = content(index as u64, size * MIB);
        write(&home.path(&format!("Images/{index}")), &same);
        write(&home.path(&format!("Recus/{index}")), &same);
    }
    let folders = ["Images", "Recus"];
    let stopped = AtomicBool::new(true);
    assert_eq!(home.search_with(&folders, &stopped, &mut |_| ()), None);

    // Once the files are being read to the end.
    let go = AtomicBool::new(false);
    let mut steps = Vec::new();
    let found = home.search_with(&folders, &go, &mut |progress| {
        steps.push(progress);
        if progress.step == Step::Contents {
            go.store(true, std::sync::atomic::Ordering::Relaxed);
        }
    });
    for group in found.iter().flat_map(|found| &found.groups) {
        assert_eq!(
            group.twins.len(),
            2,
            "no group with a file that was not read"
        );
    }
    let last = steps.last().unwrap();
    assert_eq!((last.step, last.total), (Step::Contents, 24 * MIB as u64));
    assert!(last.done <= last.total);
    assert!(
        steps
            .iter()
            .any(|one| one.step == Step::Lengths && one.total == 0)
    );
}

#[test]
fn the_stream_ends_with_what_was_found() {
    use iced::futures::{StreamExt, executor};
    let home = Home::new("copies-stream");
    write(&home.path("Images/a"), &content(1, 2 * MIB));
    write(&home.path("Images/b"), &content(1, 2 * MIB));
    let guard = home.guard();
    let request = Request::folder(&home.0.0);
    let past = (History::new(&request), None);
    let report = Arc::new(Report::new(request, read(&home.0.0), &guard, 0, past));
    let wanted = Wanted {
        folders: vec![home.path("Images")],
        minimum: 1,
    };
    let events = search::start(Arc::clone(&report), guard, wanted, Arc::default());
    let events: Vec<_> = executor::block_on(events.collect());
    assert!(matches!(events.last(), Some(Event::Found(found)) if found.groups.len() == 1));
    assert_eq!(Arc::strong_count(&report), 1, "nothing holds the analysis");
}

/// `cargo test --release -- --ignored many_small_files --nocapture`
#[test]
#[ignore = "writes 6 GiB, for a measure"]
fn many_small_files_end_at_the_first_step() {
    let home = Home::new("copies-small");
    for folder in 0..300 {
        let folder = home.path(&format!("Images/{folder}/deep/below"));
        fs::create_dir_all(&folder).unwrap();
        let bytes = content(1, 70_000);
        for file in 0..300 {
            fs::write(folder.join(format!("{file}.jpg")), &bytes).unwrap();
        }
    }
    let start = std::time::Instant::now();
    assert_eq!(home.search(&["Images"]).files, 0);
    println!("90,000 files, with their analysis: {:?}", start.elapsed());
}

/// `cargo test --release -- --ignored a_large_search --nocapture`
#[test]
#[ignore = "writes 3 GiB, for a measure"]
fn a_large_search() {
    let home = Home::new("copies-large");
    for index in 0..150 {
        let same = content(index, 8 * MIB);
        write(&home.path(&format!("Images/{index}")), &same);
        write(&home.path(&format!("Recus/{index}")), &same);
    }
    // Alike by their length only.
    for index in 0..500 {
        write(
            &home.path(&format!("Images/alone/{index}")),
            &content(1000 + index, MIB),
        );
    }
    let start = std::time::Instant::now();
    let found = home.search(&["Images", "Recus"]);
    let took = start.elapsed();
    assert_eq!((found.groups.len(), found.files), (150, 800));
    println!("2.3 GiB in 300 files, among 800: {took:?}");
}

/// Next to the tests, on a disk that may be able to share: a temporary folder is often
/// in memory.
#[cfg(target_os = "linux")]
mod on_a_real_disk {
    use super::*;
    use crate::engine::copies::share::{self, Shared};
    use iced::futures::{StreamExt, executor};

    struct Beside(PathBuf);

    impl Beside {
        fn new(test: &str) -> Self {
            let program = std::env::current_exe().unwrap();
            Self(program.with_file_name(format!("{test}-{}", std::process::id())))
        }
    }

    impl Drop for Beside {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    /// A group of files as the search gives it.
    fn found(paths: &[PathBuf]) -> Group {
        let mounts = crate::engine::disks::Mounts::now();
        let disks = paths.iter().map(|path| {
            let (name, format) = mounts.disk(path).unwrap();
            let name = Some(name);
            Disk { name, format }
        });
        let disks: Vec<_> = disks.collect();
        let pieces = paths.iter().map(|path| blocks::pieces(path));
        let numbers = blocks::numbers(disks.iter().zip(pieces));
        let twins = paths.iter().zip(numbers).zip(&disks);
        let twins = twins.map(|((path, blocks), disk)| {
            let data = path.symlink_metadata().unwrap();
            Twin {
                path: path.clone(),
                node: None,
                stamp: Stamp::of(&data),
                taken: data.len(),
                seal: 0,
                disk: disk.clone(),
                blocks,
                stays: None,
                is_downloaded: false,
            }
        });
        Group::new(
            3,
            paths[0].symlink_metadata().unwrap().len(),
            twins.collect(),
        )
    }

    fn run(group: &Group) -> Shared {
        let jobs = Job::new(group).into_iter().collect();
        let events = share::start(jobs, Arc::default());
        let events: Vec<_> = executor::block_on(events.collect());
        match events.into_iter().last() {
            Some(share::Event::Group(shared)) => shared,
            other => panic!("no answer in {other:?}"),
        }
    }

    /// The answer of a disk that cannot, if this one is.
    fn is_refused(shared: &Shared) -> bool {
        let cannot = Trouble::Failed(crate::engine::problem::Problem::NotSupported);
        let refused = shared
            .troubles
            .iter()
            .any(|(_, trouble)| *trouble == cannot);
        if refused {
            eprintln!("skipped: this disk cannot share");
        }
        refused
    }

    #[test]
    fn sharing_changes_neither_the_content_nor_the_dates() {
        let folder = Beside::new("copies-share");
        // More than one piece, and an end in the middle of a block.
        let bytes = content(5, 17 * MIB + 1234);
        let paths = ["a", "b", "c"].map(|name| folder.0.join(name));
        for (days, path) in paths.iter().enumerate() {
            write(path, &bytes);
            age(path, 100 - days as u64);
        }
        // Its owner needs no right to write in it.
        let mut only_read = fs::metadata(&paths[2]).unwrap().permissions();
        only_read.set_readonly(true);
        fs::set_permissions(&paths[2], only_read).unwrap();
        let mut group = found(&paths);
        assert!(!group.is_shared());
        if !group.kept().disk.can_share() {
            assert_eq!(Job::new(&group), None);
            eprintln!("skipped: {} cannot share", group.kept().disk.format);
            return;
        }
        let shared = run(&group);
        if is_refused(&shared) {
            return;
        }
        assert_eq!((shared.group, shared.troubles.len()), (3, 0));
        for (twin, (path, number)) in group.twins.iter_mut().zip(&shared.blocks) {
            assert_eq!(twin.path, *path);
            assert!(twin.stamp.holds(path), "the date and the length stay");
            assert_eq!(fs::read(path).unwrap(), bytes);
            twin.blocks = *number;
        }
        assert!(group.is_shared(), "{:?}", shared.blocks);
        assert!(found(&paths).is_shared(), "a new search sees it");

        // Writing in one leaves the other as it was.
        let mut changed = bytes.clone();
        changed[0] ^= 1;
        fs::write(&paths[1], &changed).unwrap();
        assert_eq!(fs::read(&paths[0]).unwrap(), bytes);
        assert!(!found(&paths).is_shared());
    }

    /// A subvolume has numbers of its own for its files, and a snapshot holds the blocks of
    /// before.
    #[test]
    #[ignore = "makes subvolumes with the program of btrfs, on a disk that has them"]
    fn two_subvolumes_share_and_a_snapshot_shares_already() {
        let folder = Beside::new("copies-subvolumes");
        fs::create_dir_all(&folder.0).unwrap();
        let btrfs = |arguments: &[&str]| {
            let mut command = std::process::Command::new("btrfs");
            let command = command.arg("subvolume").args(arguments);
            assert!(command.current_dir(&folder.0).status().unwrap().success());
        };
        btrfs(&["create", "one"]);
        btrfs(&["create", "two"]);
        let paths = ["one/film", "two/film"].map(|name| folder.0.join(name));
        let bytes = content(11, 17 * MIB);
        paths.iter().for_each(|path| write(path, &bytes));
        // On the disk first: a snapshot has what is there.
        let sync = |path: &PathBuf| fs::File::open(path).unwrap().sync_all().unwrap();
        paths.iter().for_each(sync);
        btrfs(&["snapshot", "one", "before"]);

        let number = |path: &PathBuf| Stamp::of(&path.metadata().unwrap()).identity.unwrap().0;
        assert_ne!(
            number(&paths[0]),
            number(&paths[1]),
            "two disks for the kernel"
        );
        let group = found(&paths);
        assert_eq!(group.twins[0].disk, group.twins[1].disk, "one for Gigas");
        assert!(!group.is_shared());
        let shared = run(&group);
        assert_eq!(shared.troubles, []);
        assert!(found(&paths).is_shared());
        assert_eq!(fs::read(&paths[1]).unwrap(), bytes);
        let snapshot = [folder.0.join("before/film"), paths[0].clone()];
        assert!(found(&snapshot).is_shared());
    }

    #[test]
    fn a_file_that_changed_since_the_search_shares_nothing() {
        let folder = Beside::new("copies-changed");
        let bytes = content(6, 2 * MIB);
        let paths = ["a", "b"].map(|name| folder.0.join(name));
        for path in &paths {
            write(path, &bytes);
            age(path, 10);
        }
        let group = found(&paths);
        let mut other = bytes.clone();
        other[MIB] ^= 1;
        fs::write(&paths[1], &other).unwrap();
        if group.kept().disk.can_share() {
            let shared = run(&group);
            assert_eq!(shared.troubles, [(paths[1].clone(), Trouble::Changed)]);
        }

        // Even with the date of before, the kernel looks at the bytes.
        age(&paths[1], 10);
        let forged = found(&paths);
        let twin = |index: usize| {
            (
                forged.twins[index].path.as_path(),
                &forged.twins[index].stamp,
            )
        };
        let answer = share::share(twin(0), twin(1), &AtomicBool::new(false), |_| ());
        let is_refused = matches!(answer, Err(Trouble::Changed | Trouble::Failed(_)));
        assert!(is_refused, "{answer:?}");
        assert_eq!(fs::read(&paths[1]).unwrap(), other);
        let missing = folder.0.join("missing");
        let gone = (missing.as_path(), &forged.twins[1].stamp);
        let answer = share::share(twin(0), gone, &AtomicBool::new(false), |_| ());
        assert_eq!(answer, Err(Trouble::Changed));
    }

    /// The work is done away from the window, and stopping it says nothing more.
    #[test]
    fn a_stopped_job_ends_the_stream() {
        let folder = Beside::new("copies-stop");
        let paths = ["a", "b"].map(|name| folder.0.join(name));
        paths.iter().for_each(|path| write(path, &content(7, MIB)));
        let mut group = found(&paths);
        for twin in &mut group.twins {
            twin.disk.format = "btrfs".into();
        }
        let jobs = vec![Job::new(&group).unwrap()];
        let events = share::start(jobs, Arc::new(AtomicBool::new(true)));
        assert_eq!(executor::block_on(events.count()), 0);
    }
}
