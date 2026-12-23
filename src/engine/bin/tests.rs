use super::*;
use crate::engine::caches::Rule;
use crate::engine::git::{self, Work};
use crate::engine::places::Places;
use crate::engine::protection::{Protection, Reason};
use crate::engine::scan::tests::{read, write};
use crate::preferences::tests::Folder;
use std::fs;
#[cfg(unix)]
use std::sync::atomic::Ordering;

/// A home folder with a bin of its own next to it.
struct Home {
    folder: Folder,
    guard: Guard,
    journal: Journal,
}

impl Home {
    fn new(test: &str, own: &[&str]) -> Self {
        let mut folder = Folder::new(test);
        if cfg!(unix) {
            // What an analysis starts from. macOS has a link on the way.
            folder.0 = folder.0.canonicalize().unwrap();
        }
        let home = folder.0.join("home");
        fs::create_dir_all(&home).unwrap();
        let places = Places::below(&home);
        let own: Vec<_> = own.iter().map(ToString::to_string).collect();
        Self {
            guard: Guard {
                protection: Protection::new(&places, &own),
                places,
            },
            journal: Journal::new(folder.0.join("data/bin.json")),
            folder,
        }
    }

    fn path(&self, path: &str) -> PathBuf {
        self.folder.0.join("home").join(path)
    }

    /// What the user picks after an analysis of the home folder.
    fn pick(&self, path: &str, rule: Option<Rule>) -> Candidate {
        let tree = read(&self.path("")).tree;
        Candidate::new(&tree, tree.find(&self.path(path)).unwrap(), rule)
    }

    fn check(&self, candidate: &Candidate) -> Result<Review, Refusal> {
        review(candidate, &self.guard, &AtomicBool::new(false))
    }

    fn refusal(&self, path: &str) -> Option<Refusal> {
        self.check(&self.pick(path, None)).err()
    }

    /// What the user agreed to in the question.
    fn agreed(&self, candidate: &Candidate) -> Candidate {
        let mut candidate = candidate.clone();
        candidate.agreed = self
            .check(&candidate)
            .map(|review| review.cautions)
            .unwrap_or_default();
        candidate
    }

    fn put_in_bin(&self, candidate: &Candidate) -> Result<Entry, Refusal> {
        move_with(
            &self.agreed(candidate),
            &self.guard,
            &self.journal,
            &AtomicBool::new(false),
            &mut |_| (),
            |path| self.trash(path),
        )
    }

    /// The same files as a freedesktop bin, in the test's own folder: the real
    /// one belongs to the person who runs the tests.
    fn trash(&self, path: &Path) -> io::Result<PathBuf> {
        let bin = self.folder.0.join("bin");
        fs::create_dir_all(bin.join("files"))?;
        fs::create_dir_all(bin.join("info"))?;
        let mut name = path.file_name().unwrap().to_os_string();
        let place = bin.join("files").join(&name);
        name.push(".trashinfo");
        fs::write(
            bin.join("info").join(name),
            format!("Path={}", path.display()),
        )?;
        fs::rename(path, &place)?;
        Ok(place)
    }
}

#[test]
fn a_folder_goes_to_the_bin_and_comes_back() {
    let home = Home::new("bin-round-trip", &[]);
    write(&home.path("Work/old/deep/file"), 100_000);
    let candidate = home.pick("Work/old", None);

    let entry = home.put_in_bin(&candidate).unwrap();
    assert!(!home.path("Work/old").exists());
    assert_eq!(home.journal.in_bin().unwrap(), std::slice::from_ref(&entry));
    assert_eq!((entry.files, entry.size), (1, candidate.size));
    if !CAN_PUT_BACK {
        return;
    }

    fs::remove_dir(home.path("Work")).unwrap();
    put_back(&entry, &home.journal, Naming::Same).unwrap();
    assert_eq!(
        fs::read(home.path("Work/old/deep/file")).unwrap().len(),
        100_000,
        "its folder is made again"
    );
    assert_eq!(home.journal.in_bin().unwrap(), []);
    let notes = fs::read_dir(home.folder.0.join("bin/info"))
        .unwrap()
        .count();
    assert_eq!(notes, u32::from(cfg!(windows)) as usize);
    assert_eq!(
        put_back(&entry, &home.journal, Naming::Same),
        Err(PutBackError::Gone)
    );
}

#[test]
#[cfg(unix)]
fn putting_back_replaces_nothing_and_follows_no_link() {
    let home = Home::new("bin-put-back", &[]);
    write(&home.path("Work/old/file"), 100_000);
    let entry = home.put_in_bin(&home.pick("Work/old", None)).unwrap();

    write(&home.path("Work/old/new"), 10);
    assert_eq!(
        put_back(&entry, &home.journal, Naming::Same),
        Err(PutBackError::PlaceTaken)
    );
    assert!(home.path("Work/old/new").exists());
    // An empty folder is something too.
    fs::remove_file(home.path("Work/old/new")).unwrap();
    assert_eq!(
        put_back(&entry, &home.journal, Naming::Same),
        Err(PutBackError::PlaceTaken)
    );

    fs::remove_dir_all(home.path("Work")).unwrap();
    fs::create_dir(home.path("Elsewhere")).unwrap();
    std::os::unix::fs::symlink(home.path("Elsewhere"), home.path("Work")).unwrap();
    assert_eq!(
        put_back(&entry, &home.journal, Naming::Same),
        Err(PutBackError::PlaceMoved)
    );
    assert_eq!(home.journal.in_bin().unwrap().len(), 1, "it is still there");
}

#[test]
#[cfg(unix)]
fn a_second_name_is_found_when_the_place_is_taken() {
    let home = Home::new("bin-second-name", &[]);
    let back = |path: &str| {
        write(&home.path(path), 100_000);
        let entry = home.put_in_bin(&home.pick(path, None)).unwrap();
        write(&home.path(path), 10);
        let place = put_back(&entry, &home.journal, Naming::Second).unwrap();
        assert_eq!(fs::read(&place).unwrap().len(), 100_000);
        assert_eq!(fs::read(home.path(path)).unwrap().len(), 10, "{path}");
        let place = place.file_name().unwrap().to_str().unwrap().to_string();
        fs::remove_file(home.path(path)).unwrap();
        place
    };
    assert_eq!(back("w/film.mkv"), "film (2).mkv");
    assert_eq!(back("w/film.mkv"), "film (3).mkv");
    assert_eq!(back("w/old.tar.zst"), "old (2).tar.zst");
    assert_eq!(back("w/.hidden"), ".hidden (2)");
    assert_eq!(back("w/README"), "README (2)");

    write(&home.path("w/v1.2/file"), 100_000);
    let entry = home.put_in_bin(&home.pick("w/v1.2", None)).unwrap();
    fs::create_dir(home.path("w/v1.2")).unwrap();
    let place = put_back(&entry, &home.journal, Naming::Second).unwrap();
    assert!(place.ends_with("v1.2 (2)"), "a folder has no extension");
    assert_eq!(home.journal.in_bin().unwrap(), []);
}

/// Another program puts something else under the same name between the last look
/// and the rename.
#[test]
#[cfg(unix)]
fn what_takes_the_place_of_the_item_during_the_move_comes_back() {
    let home = Home::new("bin-swap", &[]);
    write(&home.path("w/a/file"), 100_000);
    let candidate = home.agreed(&home.pick("w/a", None));
    let move_after = |swap: &dyn Fn(), after: &dyn Fn()| {
        let trash = |path: &Path| {
            swap();
            let place = home.trash(path)?;
            after();
            Ok(place)
        };
        let go = AtomicBool::new(false);
        move_with(
            &candidate,
            &home.guard,
            &home.journal,
            &go,
            &mut |_| (),
            trash,
        )
    };
    let swap = || {
        fs::rename(home.path("w/a"), home.path("w/saved")).unwrap();
        write(&home.path("w/a/thesis"), 5_000);
    };

    assert_eq!(move_after(&swap, &|| ()), Err(Refusal::Changed));
    assert!(home.path("w/a/thesis").exists(), "it is back");
    assert!(home.path("w/saved/file").exists());
    assert_eq!(home.journal.in_bin().unwrap(), []);

    // Nothing can come back where something is again: the bin keeps it.
    fs::remove_dir_all(home.path("w/a")).unwrap();
    fs::rename(home.path("w/saved"), home.path("w/a")).unwrap();
    let again = || write(&home.path("w/a/other"), 10);
    assert_eq!(move_after(&swap, &again), Err(Refusal::Swapped));
    let kept = home.journal.in_bin().unwrap();
    assert!(kept[0].trashed.join("thesis").exists());
}

#[test]
#[cfg(target_os = "linux")]
fn an_entry_that_the_system_bin_deleted_leaves_the_list() {
    let home = Home::new("bin-emptied", &[]);
    write(&home.path("a/file"), 100_000);
    write(&home.path("b/file"), 100_000);
    let a = home.put_in_bin(&home.pick("a", None)).unwrap();
    let b = home.put_in_bin(&home.pick("b", None)).unwrap();
    assert_eq!(home.journal.in_bin().unwrap(), [b.clone(), a.clone()]);

    // Another `a` takes its place in the bin.
    let note = put_back::info_file(&a.trashed).unwrap();
    fs::write(note, "Path=/somewhere/else/a").unwrap();
    assert_eq!(home.journal.in_bin().unwrap(), std::slice::from_ref(&b));
    assert_eq!(
        put_back(&a, &home.journal, Naming::Same),
        Err(PutBackError::Gone)
    );

    // The disk of the bin is not plugged in: the entry waits for it.
    let (bin, away) = (home.folder.0.join("bin"), home.folder.0.join("away"));
    fs::rename(&bin, &away).unwrap();
    assert_eq!(home.journal.in_bin().unwrap(), []);
    fs::rename(&away, &bin).unwrap();
    assert_eq!(home.journal.in_bin().unwrap(), [b]);
}

#[test]
fn a_change_between_the_analysis_and_the_move_stops_it() {
    let home = Home::new("bin-changed", &[]);
    write(&home.path("a/deep/file"), 1_000);
    write(&home.path("film"), 100_000);
    let (folder, film) = (home.pick("a", None), home.pick("film", None));
    assert!(home.check(&folder).is_ok());
    assert!(home.check(&film).is_ok());

    write(&home.path("a/deep/file"), 1_001);
    write(&home.path("film"), 100_001);
    assert_eq!(home.put_in_bin(&folder), Err(Refusal::Changed));
    assert_eq!(home.put_in_bin(&film), Err(Refusal::Changed));
    assert!(home.path("a/deep/file").exists());

    // Replaced by a folder with the same name.
    let folder = home.pick("a", None);
    fs::rename(home.path("a"), home.path("b")).unwrap();
    write(&home.path("a/deep/file"), 1_001);
    assert_eq!(home.check(&folder), Err(Refusal::Changed));
    fs::remove_dir_all(home.path("a")).unwrap();
    assert_eq!(home.check(&folder), Err(Refusal::Missing));
}

#[test]
#[cfg(unix)]
fn a_link_in_the_place_of_a_folder_is_refused() {
    let home = Home::new("bin-link", &[]);
    write(&home.path("a/file"), 100_000);
    let candidate = home.pick("a", None);
    fs::rename(home.path("a"), home.path("b")).unwrap();
    std::os::unix::fs::symlink(home.path("b"), home.path("a")).unwrap();

    assert_eq!(home.put_in_bin(&candidate), Err(Refusal::Changed));
    assert!(home.path("b/file").exists());
}

#[test]
fn nothing_moves_when_the_list_cannot_be_written() {
    let mut home = Home::new("bin-journal", &[]);
    write(&home.path("a/file"), 100_000);
    let candidate = home.pick("a", None);
    write(&home.folder.0.join("data/bin.json"), 10);

    assert!(matches!(
        home.put_in_bin(&candidate),
        Err(Refusal::NoJournal(..))
    ));
    assert!(home.path("a/file").exists());
    assert!(home.journal.in_bin().is_err(), "a damaged list is reported");

    // A file where its folder should be.
    home.journal = Journal::new(home.folder.0.join("data/bin.json/bin.json"));
    assert!(matches!(
        home.put_in_bin(&candidate),
        Err(Refusal::NoJournal(..))
    ));
}

#[test]
fn a_bin_that_refuses_leaves_everything_in_place() {
    let home = Home::new("bin-refuses", &[]);
    write(&home.path("a/file"), 100_000);
    let result = move_with(
        &home.agreed(&home.pick("a", None)),
        &home.guard,
        &home.journal,
        &AtomicBool::new(false),
        &mut |_| (),
        |_| Err(io::Error::from(io::ErrorKind::CrossesDevices)),
    );
    assert!(matches!(result, Err(Refusal::NoBin(_))));
    assert_eq!(home.journal.in_bin().unwrap(), []);
}

#[test]
fn protected_paths_and_what_holds_them_are_refused() {
    let home = Home::new("bin-protected", &["~/.cache/keep-*"]);
    write(&home.path(".cache/keep-one/debug/file"), 100_000);
    write(&home.path(".cache/other/file"), 100_000);
    write(&home.path(".ssh/id"), 100);
    let own = Some(Refusal::Protected(Reason::Own("~/.cache/keep-*".into())));

    assert_eq!(home.refusal(".cache/keep-one/debug"), own);
    assert_eq!(home.refusal(".cache/keep-one"), own);
    assert_eq!(
        home.refusal(".cache"),
        Some(Refusal::Protected(Reason::Base))
    );
    assert_eq!(home.refusal(".cache/other"), None);
    assert_eq!(
        home.refusal(".ssh"),
        Some(Refusal::Protected(Reason::Secrets))
    );
    assert_eq!(home.refusal(""), Some(Refusal::Protected(Reason::Home)));
}

#[test]
fn vaults_and_backups_are_refused_wherever_they_are() {
    let home = Home::new("bin-unique", &[]);
    write(&home.path("Stick/copy/Personal.lily"), 100_000);
    for part in ["data/00", "index", "keys", "snapshots"] {
        write(&home.path("Disk/backup").join(part).join("file"), 100_000);
    }
    write(&home.path("Disk/backup/config"), 100);
    write(&home.path("Photos/snapshots/a.jpg"), 100_000);

    let vault = Some(Refusal::Vault(home.path("Stick/copy")));
    assert_eq!(home.refusal("Stick"), vault);
    assert!(matches!(
        home.refusal("Stick/copy/Personal.lily"),
        Some(Refusal::Vault(_))
    ));
    let backup = Some(Refusal::Backup(home.path("Disk/backup")));
    assert_eq!(home.refusal("Disk"), backup);
    assert_eq!(home.refusal("Disk/backup"), backup);
    assert_eq!(home.refusal("Disk/backup/data/00"), backup);
    assert_eq!(home.refusal("Photos"), None);
}

#[test]
fn a_repository_with_work_is_refused_and_its_build_folder_is_not() {
    let home = Home::new("bin-git", &[]);
    fs::create_dir(home.path("Code")).unwrap();
    let clone = git::tests::pushed_repository(&home.path("Code"));
    fs::write(clone.join(".git/info/exclude"), "/target/\n").unwrap();
    write(&clone.join("target/debug/program"), 100_000);
    assert_eq!(home.refusal("Code/clone"), None);

    write(&clone.join("src/new.rs"), 100_000);
    let work = |path: &str| Some(Refusal::Git(home.path(path), Work::Uncommitted));
    assert_eq!(home.refusal("Code/clone"), work("Code/clone"));
    assert_eq!(home.refusal("Code/clone/src"), work("Code/clone"));
    assert_eq!(home.refusal("Code/clone/target"), None);
    assert_eq!(home.refusal("Code/clone/.git"), Some(Refusal::GitStore));
    // `remote.git` has commits that no remote has.
    assert_eq!(
        home.refusal("Code/remote.git"),
        Some(Refusal::Git(home.path("Code/remote.git"), Work::Unpushed))
    );
    assert_eq!(
        home.refusal("Code/remote.git/objects"),
        Some(Refusal::GitStore)
    );
}

#[test]
fn what_git_ignores_is_named_and_what_it_makes_again_is_not() {
    let home = Home::new("bin-ignored", &[]);
    fs::create_dir_all(home.path("Code/x")).unwrap();
    let clone = git::tests::pushed_repository(&home.path("Code/x"));
    let ignored = "/target/\n.env\nnotes/\n__pycache__/\n*.log\n";
    fs::write(clone.join(".git/info/exclude"), ignored).unwrap();
    let target = clone.join("target");
    write(&target.join("debug/program"), 100_000);
    fs::write(target.join(".rustc_info.json"), "{}").unwrap();
    fs::write(
        target.join("CACHEDIR.TAG"),
        "Signature: 8a477f597d28d172789f06886806bc55\n# created by cargo\n",
    )
    .unwrap();
    write(&clone.join("tools/__pycache__/a.pyc"), 10);
    write(&clone.join("notes/idea.txt"), 10);
    write(&clone.join(".env"), 10);

    let review = |path: &str| home.check(&home.pick(path, None)).unwrap().ignored;
    let found = review("Code/x/clone");
    assert_eq!(found.first, [clone.join(".env"), clone.join("notes")]);
    assert_eq!(found.count, 2);
    assert_eq!(review("Code/x/clone/target").count, 0, "it is what goes");

    for number in 0..20 {
        write(&clone.join(format!("{number}.log")), 10);
    }
    let found = review("Code/x/clone");
    assert_eq!((found.first.len(), found.count), (6, 22));
}

#[test]
fn a_repository_that_another_folder_works_with_stays() {
    let home = Home::new("bin-worktree", &[]);
    fs::create_dir_all(home.path("Code/x")).unwrap();
    let clone = git::tests::pushed_repository(&home.path("Code/x"));
    git::tests::run(&clone, &["worktree", "add", "--quiet", "-d", "../../side"]);
    let side = home.path("Code/side");

    let Some(Refusal::Worktree(repository, worktree)) = home.refusal("Code/x/clone") else {
        panic!("it goes");
    };
    // Git writes paths its own way on Windows.
    let real = |path: &Path| path.canonicalize().unwrap();
    assert_eq!(real(&repository), real(&clone));
    assert_eq!(real(&worktree), real(&side));
    assert_eq!(home.refusal("Code/side"), None, "a worktree can go");
    fs::remove_dir_all(side).unwrap();
    assert_eq!(home.refusal("Code/x/clone"), None);
}

/// What asks for its name, and what does not.
#[test]
fn whole_folders_prefixes_and_virtual_disks_ask_for_their_name() {
    let home = Home::new("bin-caution", &[]);
    for path in [
        "Projects/one/file",
        "archive.iso",
        ".app/file",
        ".config/app/file",
        ".local/share/app/file",
        ".local/share/app/logs/file",
        ".claude/plugins/file",
        ".cache/app/file",
        "Projects/vm/disk.QCOW2",
        "Projects/wine/system.reg",
        "Projects/wine/drive_c/game/file",
        "Projects/reg/system.reg",
        "Games/steamapps/compatdata/42/file",
        "Games/steamapps/common/One/file",
    ] {
        write(&home.path(path), 100_000);
    }
    let caution = |path: &str| home.check(&home.pick(path, None)).unwrap().cautions;

    for path in ["Projects/one", "archive.iso", ".cache/app", "Projects/reg"] {
        assert_eq!(caution(path), [], "{path}");
    }
    assert_eq!(caution(".local/share/app/logs"), []);
    assert_eq!(caution("Games/steamapps/common/One"), []);
    for path in [".app", ".config/app", ".local/share/app"] {
        assert_eq!(caution(path), [Caution::WholeFolder], "{path}");
    }
    assert_eq!(caution(".claude/plugins"), [Caution::Assistant]);
    let disk = home.path("Projects/vm/disk.QCOW2");
    assert_eq!(caution("Projects/vm"), [Caution::VirtualDisk(disk.clone())]);
    assert_eq!(
        caution("Projects/vm/disk.QCOW2"),
        [Caution::VirtualDisk(disk.clone())]
    );
    fs::hard_link(&disk, home.path("Projects/vm-link.qcow2")).unwrap();
    let linked = home.check(&home.pick("Projects/vm-link.qcow2", None));
    assert!(!linked.unwrap().cautions.is_empty());
    assert!(!caution("Projects/vm").is_empty(), "a file with two names");
    let prefix = [Caution::WinePrefix(home.path("Projects/wine"))];
    assert_eq!(caution("Projects/wine"), prefix);
    assert_eq!(caution("Projects/wine/drive_c/game"), prefix);
    let steam = [Caution::WinePrefix(home.path("Games/steamapps/compatdata"))];
    assert_eq!(caution("Games/steamapps/compatdata/42"), steam);
    assert_eq!(caution("Games"), steam, "what it holds is said first");

    let mut large = home.pick("Projects/one", None);
    large.files = 100_000;
    assert_eq!(home.check(&large).unwrap().cautions, [Caution::Large]);
    large.files = 1;
    large.size = 50 << 30;
    assert_eq!(home.check(&large).unwrap().cautions, [Caution::Large]);
}

/// The threads of a scan find things in another order each time. A folder that
/// did not change is no reason to refuse what was just agreed to.
#[test]
fn everything_that_asks_for_a_name_is_told_and_agreed_to_at_once() {
    let home = Home::new("bin-cautions", &[]);
    for number in 0..12 {
        let prefix = home
            .path("Work/Games")
            .join(format!("game-{number:02}/pfx"));
        write(&prefix.join("system.reg"), 10);
        write(&prefix.join("drive_c/file"), 10);
    }
    let disk = home.path("Work/Games/old/pc.vdi");
    write(&disk, 100_000);

    let candidate = home.agreed(&home.pick("Work/Games", None));
    assert_eq!(candidate.agreed.len(), 13, "{:?}", candidate.agreed);
    assert_eq!(candidate.agreed.last(), Some(&Caution::VirtualDisk(disk)));
    for _ in 0..200 {
        let again = home.check(&candidate).unwrap();
        assert_eq!(again.cautions, candidate.agreed);
    }
    let warnings = home.check(&candidate).unwrap().warnings();
    assert_eq!(warnings.len(), 2, "one sentence for each kind");
    assert!(warnings[0].contains("game-02") && !warnings[0].contains("game-03"));
    assert!(warnings[0].contains('9'), "{}", warnings[0]);

    // One danger that was not told is one too many.
    let mut partly = candidate.clone();
    partly.agreed.remove(3);
    let go = AtomicBool::new(false);
    let move_it = |candidate: &Candidate| {
        let trash = |path: &Path| home.trash(path);
        move_with(
            candidate,
            &home.guard,
            &home.journal,
            &go,
            &mut |_| (),
            trash,
        )
    };
    assert_eq!(move_it(&partly), Err(Refusal::Changed));
    assert!(move_it(&candidate).is_ok());
}

/// Debian, Snap and others put Steam in places of their own.
#[test]
fn the_saves_of_steam_are_known_by_what_is_next_to_them() {
    let home = Home::new("bin-steam", &[]);
    let debian = ".steam/debian-installation";
    let snap = "snap/steam/common/.local/share/Steam";
    write(&home.path(debian).join("steamapps/common/One/file"), 10);
    write(&home.path(snap).join("config/loginusers.vdf"), 10);
    for steam in [debian, snap] {
        write(&home.path(steam).join("userdata/42/save"), 100_000);
        write(&home.path(steam).join("logs/log"), 100_000);
    }
    write(&home.path("Work/app/userdata/file"), 100_000);

    let locked = Some(Refusal::Protected(Reason::Saves));
    let scan = read(&home.path(""));
    let kept = Kept::new(&scan, &home.guard.places);
    let told = |path: &str| {
        let node = scan.tree.find(&home.path(path)).unwrap();
        kept.refusal(&scan.tree, node).cloned()
    };
    for path in [
        ".steam",
        debian,
        "snap/steam",
        ".steam/debian-installation/userdata",
        ".steam/debian-installation/userdata/42",
    ] {
        assert_eq!(home.refusal(path), locked, "{path}");
        assert_eq!(told(path), locked, "{path}");
    }
    for free in ["Work/app/userdata", ".steam/debian-installation/logs"] {
        assert_eq!(home.refusal(free), None, "{free}");
        assert_eq!(told(free), None, "{free}");
    }

    // An old copy on another disk is not in use, and may be the only one.
    let copy = home.folder.0.join("disk/Steam");
    write(&copy.join("steamapps/file"), 10);
    write(&copy.join("userdata/42/save"), 100_000);
    let tree = read(&home.folder.0.join("disk")).tree;
    for path in [copy.clone(), copy.join("userdata")] {
        let candidate = Candidate::new(&tree, tree.find(&path).unwrap(), None);
        let cautions = home.check(&candidate).unwrap().cautions;
        assert_eq!(cautions, [Caution::Saves(copy.join("userdata"))]);
    }
}

#[test]
#[cfg(unix)] // Elsewhere, a file with holes takes its whole length.
fn a_disk_image_is_known_by_its_length_or_its_folder() {
    let home = Home::new("bin-images", &[]);
    let make = |path: &str, length: u64| {
        write(&home.path(path), 100_000);
        let file = fs::File::options().write(true).open(home.path(path));
        file.unwrap().set_len(length).unwrap();
    };
    make("a/vm.img", 20 << 30);
    make("a/photo.raw", 40 << 20);
    make("a/libvirt/images/small.raw", 1 << 30);
    let cautions = |path: &str| home.check(&home.pick(path, None)).unwrap().cautions;

    let vm = Caution::VirtualDisk(home.path("a/vm.img"));
    let small = Caution::VirtualDisk(home.path("a/libvirt/images/small.raw"));
    assert_eq!(cautions("a/vm.img"), std::slice::from_ref(&vm));
    assert_eq!(cautions("a/libvirt"), std::slice::from_ref(&small));
    assert_eq!(cautions("a/photo.raw"), []);
    assert_eq!(cautions("a"), [small, vm]);
}

#[test]
fn a_known_cache_needs_no_name_whatever_its_size() {
    let home = Home::new("bin-large-cache", &[]);
    write(&home.path(".cache/go-build/00/file"), 100_000);
    let mut cache = home.pick(".cache/go-build", Some(Rule::GoBuild));
    cache.size = 80 << 30;
    assert_eq!(home.check(&cache).unwrap().cautions, []);
    cache.rule = None;
    assert_eq!(home.check(&cache).unwrap().cautions, [Caution::Large]);
}

/// The window asks for the name, and the move checks that it did.
#[test]
fn nothing_that_asks_for_its_name_moves_without_it() {
    let home = Home::new("bin-unnamed", &[]);
    write(&home.path("a/file"), 100_000);
    let candidate = home.pick("a", None);
    let move_it = |candidate: &Candidate| {
        let go = AtomicBool::new(false);
        let trash = |path: &Path| home.trash(path);
        move_with(
            candidate,
            &home.guard,
            &home.journal,
            &go,
            &mut |_| (),
            trash,
        )
    };
    assert_eq!(move_it(&candidate), Err(Refusal::Changed));
    assert!(home.path("a/file").exists());
    assert!(move_it(&home.agreed(&candidate)).is_ok());
}

#[test]
fn the_profile_of_a_browser_stays_and_an_old_copy_asks_for_its_name() {
    let home = Home::new("bin-browser", &[]);
    write(
        &home.path(".mozilla/firefox/ab.default/places.sqlite"),
        100_000,
    );
    write(
        &home.path(".mozilla/firefox/ab.default/storage/file"),
        100_000,
    );
    write(&home.path(".var/app/x/config/Default/Login Data"), 100_000);
    let profile = home.path(".mozilla/firefox/ab.default");
    let locked = Some(Refusal::Browser(profile));
    assert_eq!(home.refusal(".mozilla"), locked);
    assert_eq!(home.refusal(".mozilla/firefox/ab.default/storage"), locked);
    assert!(matches!(
        home.refusal(".var/app/x"),
        Some(Refusal::Browser(_))
    ));

    // The same answer before anybody asks, from the analysis alone.
    let scan = read(&home.path(""));
    let kept = Kept::new(&scan, &home.guard.places);
    let told = |path: &str| {
        let node = scan.tree.find(&home.path(path)).unwrap();
        kept.refusal(&scan.tree, node).cloned()
    };
    assert_eq!(told(".mozilla"), locked);
    assert_eq!(told(".mozilla/firefox/ab.default/storage"), locked);
    assert!(told("").is_some());

    let copy = home.folder.0.join("disk/copy");
    write(&copy.join("places.sqlite"), 100_000);
    let tree = read(&home.folder.0.join("disk")).tree;
    let candidate = Candidate::new(&tree, tree.find(&copy).unwrap(), None);
    let caution = home.check(&candidate).unwrap().cautions;
    assert_eq!(caution, [Caution::Browser(copy)]);
}

#[test]
fn a_package_folder_goes_with_what_was_built_in_it() {
    let home = Home::new("bin-package", &[]);
    let clones = home.path(".cache/paru/clone");
    fs::create_dir_all(&clones).unwrap();
    let clone = git::tests::pushed_repository(&clones);
    let recipe = clone.join("PKGBUILD");
    fs::write(&recipe, "pkgname=x").unwrap();
    git::tests::run(&clone, &["add", "."]);
    git::tests::run(&clone, &["commit", "--quiet", "-m", "x"]);
    git::tests::run(&clone, &["push", "--quiet", "origin", "HEAD"]);
    write(&clone.join("x-1.pkg.tar.zst"), 100_000);
    git::tests::run(&clone, &["init", "--quiet", "src"]);
    write(&clone.join("src/new"), 100_000);

    let pick = || home.pick(".cache/paru/clone/clone", Some(Rule::Paru));
    assert!(home.check(&pick()).is_ok());
    assert!(home.refusal(".cache/paru/clone/clone").is_some());

    fs::write(&recipe, "pkgname=mine").unwrap();
    assert_eq!(
        home.check(&pick()),
        Err(Refusal::Git(clone, Work::Uncommitted))
    );
}

#[test]
fn a_cache_must_still_prove_what_it_is_and_must_be_idle() {
    let home = Home::new("bin-cargo", &[]);
    let target = home.path("app/target");
    fs::create_dir_all(target.join("debug")).unwrap();
    fs::write(target.join(".rustc_info.json"), "{}").unwrap();
    fs::write(target.join("debug/.cargo-lock"), "").unwrap();
    let candidate = home.pick("app/target", Some(Rule::CargoTarget));
    assert_eq!(home.check(&candidate), Err(Refusal::NotACache));

    fs::write(
        target.join("CACHEDIR.TAG"),
        "Signature: 8a477f597d28d172789f06886806bc55\n# created by cargo\n",
    )
    .unwrap();
    let candidate = home.pick("app/target", Some(Rule::CargoTarget));
    assert!(home.check(&candidate).is_ok());

    let build = fs::File::open(target.join("debug/.cargo-lock")).unwrap();
    build.lock().unwrap();
    assert_eq!(
        home.check(&candidate),
        Err(Refusal::InUse("cargo".to_string()))
    );
    drop(build);
    assert!(home.check(&candidate).is_ok());
}

#[test]
fn a_part_of_a_build_folder_goes_when_nothing_builds() {
    let home = Home::new("bin-cargo-part", &[]);
    let target = home.path("app/target");
    write(&target.join("debug/incremental/a"), 100_000);
    write(&target.join("debug/deps/a"), 100_000);
    fs::write(target.join("debug/.cargo-lock"), "").unwrap();
    let tag = "Signature: 8a477f597d28d172789f06886806bc55\n# created by cargo\n";
    fs::write(target.join("CACHEDIR.TAG"), tag).unwrap();
    let incremental = home.pick("app/target/debug/incremental", Some(Rule::CargoIncremental));
    let profile = home.pick("app/target/debug", Some(Rule::CargoProfile));
    let deps = home.pick("app/target/debug/deps", Some(Rule::CargoProfile));
    assert_eq!(
        home.check(&deps),
        Err(Refusal::NotACache),
        "never a unit of it"
    );
    for part in [&incremental, &profile] {
        assert_eq!(home.check(part), Ok(Review::default()));
    }
    // Its lock is next to the part, and not in it.
    let build = fs::File::open(target.join("debug/.cargo-lock")).unwrap();
    build.lock().unwrap();
    for part in [&incremental, &profile] {
        assert_eq!(home.check(part), Err(Refusal::InUse("cargo".into())));
    }
    drop(build);

    // Somebody put it in git since the analysis.
    let app = home.path("app");
    git::tests::run(&app, &["init", "--quiet"]);
    fs::write(app.join(".gitignore"), "/target\n").unwrap();
    assert_eq!(home.check(&incremental), Ok(Review::default()));
    git::tests::run(&app, &["add", "--force", "target/debug/incremental/a"]);
    assert_eq!(home.check(&incremental), Err(Refusal::NotACache));
}

#[test]
#[cfg(unix)]
fn a_folder_that_cannot_be_read_or_left_is_refused() {
    use std::os::unix::fs::PermissionsExt;
    let home = Home::new("bin-rights", &[]);
    write(&home.path("a/closed/file"), 100_000);
    write(&home.path("fixed/b/file"), 100_000);
    let mode = |path: &str, mode| {
        fs::set_permissions(home.path(path), fs::Permissions::from_mode(mode)).unwrap();
    };
    mode("a/closed", 0o000);
    mode("fixed", 0o555);
    let is_root = fs::read_dir(home.path("a/closed")).is_ok();
    let (closed, fixed) = (home.refusal("a"), home.refusal("fixed/b"));
    mode("a/closed", 0o755);
    mode("fixed", 0o755);

    if !is_root {
        assert_eq!(closed, Some(Refusal::Unreadable(home.path("a/closed"))));
        assert_eq!(fixed, Some(Refusal::NotAllowed));
    }
}

#[test]
fn a_whole_selection_is_answered_in_order_and_can_be_cancelled() {
    use iced::futures::{StreamExt, executor};
    let home = Home::new("bin-stream", &["~/b"]);
    write(&home.path("a/file"), 100_000);
    write(&home.path("b/file"), 100_000);
    let all = vec![home.pick("a", None), home.pick("b", None)];
    let review = |cancelled| -> Vec<_> {
        let answers: Vec<_> = executor::block_on(
            review_all(
                all.clone(),
                {
                    let guard = home.guard.clone();
                    move || Ok(guard.clone())
                },
                Arc::new(AtomicBool::new(cancelled)),
            )
            .collect(),
        );
        let without_review =
            |(position, answer): (usize, Result<Review, _>)| (position, answer.map(|_| ()));
        answers.into_iter().map(without_review).collect()
    };

    let refused = Err(Refusal::Protected(Reason::Own("~/b".into())));
    assert_eq!(review(false), [(0, Ok(())), (1, refused)]);
    let cancelled = [0, 1].map(|position| (position, Err(Refusal::Cancelled)));
    assert_eq!(review(true), cancelled);
}

/// A pushed clone in `Work`, on which git waits: it reads the list of ignored
/// files from a pipe.
#[cfg(unix)]
fn slow_repository(home: &Home) -> PathBuf {
    fs::create_dir(home.path("Work")).unwrap();
    let clone = git::tests::pushed_repository(&home.path("Work"));
    fs::rename(home.path("Work/remote.git"), home.path("remote.git")).unwrap();
    let pipe = clone.join(".git/info/exclude");
    fs::remove_file(&pipe).unwrap();
    crate::engine::storage::tests::make_pipe(&pipe);
    pipe
}

#[test]
#[cfg(unix)]
fn what_happens_while_git_works_stops_the_move() {
    let home = Home::new("bin-slow", &[]);
    let pipe = slow_repository(&home);
    let cancelled = AtomicBool::new(false);
    let move_during = |change: &(dyn Fn() + Sync)| {
        let mut candidate = home.pick("Work", None);
        candidate.agreed = vec![Caution::WholeFolder];
        let is_over = AtomicBool::new(false);
        std::thread::scope(|scope| {
            scope.spawn(|| {
                // Opens once git reads, and lets it go on when it is closed.
                let open = fs::File::options().write(true).open(&pipe).unwrap();
                change();
                drop(open);
                // Git reads the list again for the next questions.
                while !is_over.load(Ordering::Relaxed) {
                    use std::os::unix::fs::OpenOptionsExt;
                    let nonblock = rustix::fs::OFlags::NONBLOCK.bits().cast_signed();
                    let _ = fs::File::options()
                        .write(true)
                        .custom_flags(nonblock)
                        .open(&pipe);
                    std::thread::sleep(std::time::Duration::from_millis(2));
                }
            });
            let trash = |path: &Path| home.trash(path);
            let answer = move_with(
                &candidate,
                &home.guard,
                &home.journal,
                &cancelled,
                &mut |_| (),
                trash,
            );
            is_over.store(true, Ordering::Relaxed);
            answer
        })
    };

    let saved = move_during(&|| write(&home.path("Work/notes.txt"), 10));
    assert_eq!(saved, Err(Refusal::Changed));
    let stopped = move_during(&|| cancelled.store(true, Ordering::Relaxed));
    assert_eq!(stopped, Err(Refusal::Cancelled));
    assert!(home.path("Work/notes.txt").exists());
}

#[test]
#[cfg(unix)]
fn a_git_that_never_ends_can_be_cancelled() {
    let home = Home::new("bin-hangs", &[]);
    slow_repository(&home);
    let candidate = home.pick("Work", None);
    let cancelled = AtomicBool::new(false);
    std::thread::scope(|scope| {
        scope.spawn(|| {
            std::thread::sleep(std::time::Duration::from_millis(300));
            cancelled.store(true, Ordering::Relaxed);
        });
        let answer = review(&candidate, &home.guard, &cancelled);
        assert_eq!(answer, Err(Refusal::Cancelled));
    });
}

#[test]
#[cfg(unix)]
fn a_pipe_in_the_place_of_the_lock_of_cargo_does_not_block() {
    let home = Home::new("bin-lock-pipe", &[]);
    write(&home.path("a/file"), 100_000);
    crate::engine::storage::tests::make_pipe(&home.path("a/.cargo-lock"));
    assert_eq!(home.refusal("a"), None);
}

/// A window protects something while another one moves.
#[test]
fn the_rules_are_read_again_before_each_item() {
    use iced::futures::{StreamExt, executor};
    let home = Home::new("bin-guards", &[]);
    write(&home.path("a/file"), 100_000);
    write(&home.path("b/file"), 100_000);
    let all = vec![home.pick("a", None), home.pick("b", None)];
    let places = home.guard.places.clone();
    let asked = std::cell::Cell::new(0);
    let guards = move || {
        asked.set(asked.get() + 1);
        let own = ["~/b".to_string()];
        let protection = Protection::new(&places, &own[..asked.get() - 1]);
        let places = places.clone();
        Ok(Guard { places, protection })
    };
    let answers: Vec<_> = executor::block_on(review_all(all, guards, Arc::default()).collect());
    let refused = Err(Refusal::Protected(Reason::Own("~/b".into())));
    assert!(answers[0].1.is_ok());
    assert_eq!(answers[1], (1, refused));
}

/// The whole way through the system's own bin. In the sandbox or on a test
/// machine only: `cargo test -- --ignored the_real_bin`.
#[test]
#[ignore = "puts a folder in the bin of whoever runs it"]
fn the_real_bin_takes_a_folder_and_gives_it_back() {
    let home = Home::new("bin-real", &[]);
    write(&home.path("a/deep/file"), 100_000);
    let candidate = home.pick("a", None);

    let entry = move_to_bin(
        &home.agreed(&candidate),
        &home.guard,
        &home.journal,
        &AtomicBool::new(false),
        &mut |_| (),
    )
    .unwrap();
    assert!(!home.path("a").exists());
    assert_eq!(home.journal.in_bin().unwrap(), std::slice::from_ref(&entry));

    if CAN_PUT_BACK {
        put_back(&entry, &home.journal, Naming::Same).unwrap();
        assert!(home.path("a/deep/file").exists());
        assert!(!entry.trashed.exists());
        assert_eq!(home.journal.in_bin().unwrap(), []);
    }
}

/// Two files with one content, and the candidate that says so.
fn a_copy(home: &Home) -> Candidate {
    write(&home.path("Documents/film"), 300_000);
    write(&home.path("Recus/film"), 300_000);
    let original = home.path("Documents/film");
    let stamp = crate::engine::copies::Stamp::of(&original.symlink_metadata().unwrap());
    home.pick("Recus/film", None).in_place_of(Original {
        path: original,
        stamp,
    })
}

#[test]
fn a_copy_goes_once_both_files_were_compared_again() {
    let home = Home::new("bin-copy", &[]);
    let candidate = a_copy(&home);
    assert!(home.check(&candidate).is_ok());
    let (go, mut read) = (AtomicBool::new(false), 0);
    let (candidate, trash) = (home.agreed(&candidate), |path: &Path| home.trash(path));
    let compared = &mut |bytes| read = bytes;
    let entry = move_with(&candidate, &home.guard, &home.journal, &go, compared, trash);
    let entry = entry.unwrap();
    assert_eq!(read, candidate.copy_of.unwrap().bytes_to_compare());
    assert!(home.path("Documents/film").exists() && !home.path("Recus/film").exists());
    assert_eq!(entry.original, home.path("Recus/film"));
}

#[test]
fn a_copy_stays_when_the_other_file_is_not_the_same_any_more() {
    let home = Home::new("bin-not-a-copy", &[]);
    let candidate = a_copy(&home);
    let original = home.path("Documents/film");
    let date = original.metadata().unwrap().modified().unwrap();
    let refused = |refusal: fn(PathBuf) -> Refusal| {
        assert_eq!(home.put_in_bin(&candidate), Err(refusal(original.clone())));
        assert!(home.path("Recus/film").exists());
    };

    // One byte in the middle, with the length and the date of before.
    let mut bytes = fs::read(&original).unwrap();
    bytes[150_000] = b'y';
    fs::write(&original, &bytes).unwrap();
    let file = fs::File::options().write(true).open(&original).unwrap();
    file.set_modified(date).unwrap();
    drop(file);
    refused(Refusal::NotACopy);

    fs::write(&original, b"short").unwrap();
    refused(Refusal::NoOriginal);
    fs::remove_file(&original).unwrap();
    refused(Refusal::NoOriginal);
}

/// The worst mistake would be to throw the only file away as its own copy.
#[test]
fn a_file_is_no_copy_of_itself() {
    let home = Home::new("bin-own-copy", &[]);
    let copy = a_copy(&home);
    let own = home.pick("Documents/film", None);
    let own = own.in_place_of(copy.copy_of.unwrap());
    let refused = Err(Refusal::NoOriginal(home.path("Documents/film")));
    assert_eq!(home.put_in_bin(&own), refused);
    assert!(home.path("Documents/film").exists());
}

/// One file that is seen at two places, as with mergerfs or the view of a mod manager,
/// has two numbers. Two windows can also each keep what the other one moves.
#[test]
#[cfg(unix)]
fn a_copy_comes_back_when_the_file_that_stays_went_with_it() {
    let home = Home::new("bin-both-gone", &[]);
    let candidate = home.agreed(&a_copy(&home));
    let original = home.path("Documents/film");
    let move_and = |then: &dyn Fn()| {
        let trash = |path: &Path| {
            let place = home.trash(path)?;
            fs::rename(&original, home.path("Documents/elsewhere"))?;
            then();
            Ok(place)
        };
        let go = AtomicBool::new(false);
        move_with(
            &candidate,
            &home.guard,
            &home.journal,
            &go,
            &mut |_| (),
            trash,
        )
    };
    assert_eq!(move_and(&|| ()), Err(Refusal::NoOriginal(original.clone())));
    assert!(home.path("Recus/film").exists(), "it is back");
    assert_eq!(home.journal.in_bin().unwrap(), []);

    // Its place is taken: the bin keeps it, and Gigas can put it back later.
    fs::rename(home.path("Documents/elsewhere"), &original).unwrap();
    let taken = || write(&home.path("Recus/film"), 10);
    assert_eq!(move_and(&taken), Err(Refusal::BothGone(original.clone())));
    assert_eq!(home.journal.in_bin().unwrap().len(), 1);
}

/// The kept file, or the folder around it, waits next to the bin too.
#[test]
fn of_the_same_files_one_always_stays() {
    let home = Home::new("bin-all-copies", &[]);
    let copy = a_copy(&home);
    for path in ["Documents/film", "Documents"] {
        let kept = home.pick(path, None);
        let all = [copy.clone(), kept.clone()];
        assert_eq!(is_free(&copy, &all), Ok(()));
        assert_eq!(
            is_free(&kept, &all),
            Err(Refusal::KeptFor(home.path("Recus/film")))
        );
        assert_eq!(is_free(&kept, &all[1..]), Ok(()), "alone, it is free to go");
    }
}
