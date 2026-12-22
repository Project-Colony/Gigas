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

    fn check(&self, candidate: &Candidate) -> Result<(), Refusal> {
        review(candidate, &self.guard, &AtomicBool::new(false))
    }

    fn refusal(&self, path: &str) -> Option<Refusal> {
        self.check(&self.pick(path, None)).err()
    }

    fn put_in_bin(&self, candidate: &Candidate) -> Result<Entry, Refusal> {
        move_with(
            candidate,
            &self.guard,
            &self.journal,
            &AtomicBool::new(false),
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
    put_back(&entry, &home.journal).unwrap();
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
    assert_eq!(put_back(&entry, &home.journal), Err(PutBackError::Gone));
}

#[test]
#[cfg(unix)]
fn putting_back_replaces_nothing_and_follows_no_link() {
    let home = Home::new("bin-put-back", &[]);
    write(&home.path("Work/old/file"), 100_000);
    let entry = home.put_in_bin(&home.pick("Work/old", None)).unwrap();

    write(&home.path("Work/old/new"), 10);
    assert_eq!(
        put_back(&entry, &home.journal),
        Err(PutBackError::PlaceTaken)
    );
    assert!(home.path("Work/old/new").exists());
    // An empty folder is something too.
    fs::remove_file(home.path("Work/old/new")).unwrap();
    assert_eq!(
        put_back(&entry, &home.journal),
        Err(PutBackError::PlaceTaken)
    );

    fs::remove_dir_all(home.path("Work")).unwrap();
    fs::create_dir(home.path("Elsewhere")).unwrap();
    std::os::unix::fs::symlink(home.path("Elsewhere"), home.path("Work")).unwrap();
    assert_eq!(
        put_back(&entry, &home.journal),
        Err(PutBackError::PlaceMoved)
    );
    assert_eq!(home.journal.in_bin().unwrap().len(), 1, "it is still there");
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
    let note = info_file(&a.trashed).unwrap();
    fs::write(note, "Path=/somewhere/else/a").unwrap();
    assert_eq!(home.journal.in_bin().unwrap(), std::slice::from_ref(&b));
    assert_eq!(put_back(&a, &home.journal), Err(PutBackError::Gone));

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
    assert_eq!(home.check(&folder), Ok(()));
    assert_eq!(home.check(&film), Ok(()));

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
        &home.pick("a", None),
        &home.guard,
        &home.journal,
        &AtomicBool::new(false),
        |_| Err(io::Error::from(io::ErrorKind::CrossesDevices)),
    );
    assert!(matches!(result, Err(Refusal::NoBin(_))));
    assert_eq!(home.journal.in_bin().unwrap(), []);
}

#[test]
fn protected_paths_and_what_holds_them_are_refused() {
    let home = Home::new("bin-protected", &["~/.cache/sbo-*"]);
    write(&home.path(".cache/sbo-eidos/debug/file"), 100_000);
    write(&home.path(".cache/other/file"), 100_000);
    write(&home.path(".ssh/id"), 100);
    let own = Some(Refusal::Protected(Reason::Own("~/.cache/sbo-*".into())));

    assert_eq!(home.refusal(".cache/sbo-eidos/debug"), own);
    assert_eq!(home.refusal(".cache/sbo-eidos"), own);
    assert_eq!(home.refusal(".cache"), own);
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
    assert_eq!(home.check(&pick()), Ok(()));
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
    assert_eq!(home.check(&candidate), Ok(()));

    let build = fs::File::open(target.join("debug/.cargo-lock")).unwrap();
    build.lock().unwrap();
    assert_eq!(
        home.check(&candidate),
        Err(Refusal::InUse("cargo".to_string()))
    );
    drop(build);
    assert_eq!(home.check(&candidate), Ok(()));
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
fn a_selection_inside_another_goes_with_it() {
    let home = Home::new("bin-outermost", &[]);
    write(&home.path("a/b/file"), 100_000);
    write(&home.path("ab/file"), 100_000);
    let all = ["a/b/file", "a", "ab", "a/b"].map(|path| home.pick(path, None));

    let kept: Vec<_> = outermost(all.to_vec())
        .into_iter()
        .map(|one| one.path)
        .collect();
    assert_eq!(kept, [home.path("a"), home.path("ab")]);
}

#[test]
fn a_whole_selection_is_answered_in_order_and_can_be_cancelled() {
    use iced::futures::{StreamExt, executor};
    let home = Home::new("bin-stream", &["~/b"]);
    write(&home.path("a/file"), 100_000);
    write(&home.path("b/file"), 100_000);
    let all = vec![home.pick("a", None), home.pick("b", None)];
    let review = |cancelled| -> Vec<_> {
        executor::block_on(
            review_all(
                all.clone(),
                {
                    let guard = home.guard.clone();
                    move || Ok(guard.clone())
                },
                Arc::new(AtomicBool::new(cancelled)),
            )
            .collect(),
        )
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
        let candidate = home.pick("Work", None);
        std::thread::scope(|scope| {
            scope.spawn(|| {
                // Opens once git reads, and lets it go on when it is closed.
                let _open = fs::File::options().write(true).open(&pipe).unwrap();
                change();
            });
            let trash = |path: &Path| home.trash(path);
            move_with(&candidate, &home.guard, &home.journal, &cancelled, trash)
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
    assert_eq!(answers, [(0, Ok(())), (1, refused)]);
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
        &candidate,
        &home.guard,
        &home.journal,
        &AtomicBool::new(false),
    )
    .unwrap();
    assert!(!home.path("a").exists());
    assert_eq!(home.journal.in_bin().unwrap(), std::slice::from_ref(&entry));

    if CAN_PUT_BACK {
        put_back(&entry, &home.journal).unwrap();
        assert!(home.path("a/deep/file").exists());
        assert!(!entry.trashed.exists());
        assert_eq!(home.journal.in_bin().unwrap(), []);
    }
}
