//! Whether a Git repository holds work that exists nowhere else.

use super::storage::path_of;
use std::ffi::OsStr;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::time::Duration;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Work {
    /// Changes that are in no commit.
    Uncommitted,
    /// Commits that no remote has.
    Unpushed,
    /// Commits that only a tag holds. Git does not note whether a tag came from
    /// a remote.
    Tagged,
    /// Git is missing, or it cannot answer.
    Unknown,
}

/// Runs git in `folder` and gives its output, or `None` if it failed or if
/// `cancelled` was set before the end.
///
/// The repository may come from anybody. Whatever its settings say, git only
/// reads here: no other program, no network.
fn git<S: AsRef<OsStr>>(
    folder: &Path,
    arguments: impl IntoIterator<Item = S>,
    cancelled: &AtomicBool,
) -> Option<Vec<u8>> {
    let mut command = Command::new("git");
    command
        .args(["--no-optional-locks", "-c", "core.fsmonitor=false"])
        // A folder named `*` is not a pattern.
        .args(["--literal-pathspecs", "-C"])
        .arg(folder)
        .args(arguments)
        // A partial clone fetches what it misses, through a program that its
        // settings can name. Older versions of git do not know the first
        // variable. The second one stops their fetch, whatever the settings say.
        .env("GIT_NO_LAZY_FETCH", "1")
        .env("GIT_ALLOW_PROTOCOL", "none")
        .env("GIT_TERMINAL_PROMPT", "0")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    for name in [
        "GIT_DIR",
        "GIT_WORK_TREE",
        "GIT_INDEX_FILE",
        "GIT_COMMON_DIR",
    ] {
        command.env_remove(name);
    }
    // A damaged repository must not make git answer for the one around it.
    if let Some(parent) = folder.parent() {
        command.env("GIT_CEILING_DIRECTORIES", parent);
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }

    let mut child = command.spawn().ok()?;
    let mut output = child.stdout.take()?;
    let (sender, receiver) = mpsc::channel();
    std::thread::spawn(move || {
        let mut content = Vec::new();
        let read = output.read_to_end(&mut content).map(|_| content);
        let _ = sender.send(read);
    });
    let content = loop {
        match receiver.recv_timeout(Duration::from_millis(50)) {
            Ok(content) => break content.ok(),
            Err(RecvTimeoutError::Timeout) if !cancelled.load(Ordering::Relaxed) => {}
            Err(_) => {
                let _ = child.kill();
                break None;
            }
        }
    };
    let status = child.wait().ok()?;
    content.filter(|_| status.success())
}

/// `git status` may run a filter program that the settings name. Those of the
/// user are the user's choice. A repository that names one itself is not asked.
fn names_a_filter(folder: &Path, cancelled: &AtomicBool) -> bool {
    let arguments = ["config", "--show-scope", "--name-only", "--list"];
    let Some(settings) = git(folder, arguments, cancelled) else {
        return true;
    };
    String::from_utf8_lossy(&settings).lines().any(|line| {
        let (scope, name) = line.split_once('\t').unwrap_or(("", line));
        !matches!(scope, "system" | "global")
            && name.starts_with("filter.")
            && [".clean", ".process"].iter().any(|end| name.ends_with(end))
    })
}

/// The changes that are in no commit, in the whole repository or below `only`,
/// a path from its top. `untracked` gives the `--untracked-files` option, or
/// leaves it to the repository's settings.
fn uncommitted(
    repository: &Path,
    untracked: Option<&str>,
    only: Option<&Path>,
    cancelled: &AtomicBool,
) -> Option<Work> {
    // The settings can name another folder than the one that would go.
    const HERE: &str = "--work-tree=.";
    if names_a_filter(repository, cancelled) {
        return Some(Work::Unknown);
    }
    let mut arguments: Vec<&OsStr> = [HERE, "status", "--porcelain", "--ignore-submodules=dirty"]
        .map(OsStr::new)
        .into();
    let untracked = untracked.map(|value| format!("--untracked-files={value}"));
    arguments.extend(untracked.as_ref().map(OsStr::new));
    let mut tracked: Vec<&OsStr> = [HERE, "ls-files", "-v", "-z"].map(OsStr::new).into();
    if let Some(only) = only {
        for arguments in [&mut arguments, &mut tracked] {
            arguments.extend([OsStr::new("--"), only.as_os_str()]);
        }
    }
    match git(repository, arguments, cancelled) {
        Some(changes) if changes.is_empty() => {}
        Some(_) => return Some(Work::Uncommitted),
        None => return Some(Work::Unknown),
    }
    // `git status` is silent about the files that git was told not to look at:
    // a lower-case letter, or an S. A sparse checkout marks those it left out.
    let hidden = git(repository, tracked, cancelled).is_none_or(|files| {
        files.split(|byte| *byte == 0).any(|line| {
            matches!(line, [b'S' | b'a'..=b'z', b' ', name @ ..]
                if std::fs::symlink_metadata(repository.join(path_of(name))).is_ok())
        })
    });
    hidden.then_some(Work::Unknown)
}

/// Whether the repository was made by `git clone --mirror`: its branches are the
/// remote's, under the same names. `git remote add --mirror=push` also sets
/// `mirror`, on a repository whose branches are its own.
fn is_a_mirror(repository: &Path, cancelled: &AtomicBool) -> bool {
    let pattern = r"^remote\..*\.(mirror|fetch)$";
    let arguments = ["config", "--local", "--get-regexp", pattern];
    let Some(settings) = git(repository, arguments, cancelled) else {
        return false;
    };
    let settings = String::from_utf8_lossy(&settings);
    let settings: Vec<_> = settings.lines().collect();
    settings
        .iter()
        .filter_map(|line| line.strip_suffix(".mirror true"))
        .any(|remote| settings.contains(&format!("{remote}.fetch +refs/*:refs/*").as_str()))
}

fn unpushed(repository: &Path, cancelled: &AtomicBool) -> Option<Work> {
    if is_a_mirror(repository, cancelled) {
        return None;
    }
    let branches = ["--exclude=refs/tags/*", "--all"];
    for (names, work) in [
        (&branches[..], Work::Unpushed),
        (&["--tags"][..], Work::Tagged),
    ] {
        let start = ["rev-list", "--max-count=1"].iter();
        let arguments = start.chain(names).chain(&["--not", "--remotes"]);
        match git(repository, arguments, cancelled) {
            Some(commits) if commits.is_empty() => {}
            Some(_) => return Some(work),
            None => return Some(Work::Unknown),
        }
    }
    None
}

/// The work that would leave with `folder`, a repository inside `item`.
/// Stashed changes count as commits.
pub fn work_in(folder: &Path, item: &Path, cancelled: &AtomicBool) -> Option<Work> {
    if let Some(work) = uncommitted(folder, Some("normal"), None, cancelled) {
        return Some(work);
    }
    // The commits of a worktree or submodule can be in a repository that stays
    // where it is.
    let arguments = ["rev-parse", "--path-format=absolute", "--git-common-dir"];
    let Some(store) = git(folder, arguments, cancelled) else {
        return Some(Work::Unknown);
    };
    let store = String::from_utf8_lossy(&store);
    let real = |path: &Path| path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
    let leaves = real(Path::new(store.trim_end_matches(['\r', '\n']))).starts_with(real(item));
    // A name that is not UTF-8 cannot be compared, so the commits are checked.
    if leaves || store.contains(char::REPLACEMENT_CHARACTER) {
        unpushed(folder, cancelled)
    } else {
        None
    }
}

/// The work in the clone of a package helper: only changed files that git
/// follows, because the packages it builds there are not followed.
pub fn work_in_package(folder: &Path, cancelled: &AtomicBool) -> Option<Work> {
    uncommitted(folder, Some("no"), None, cancelled).or_else(|| unpushed(folder, cancelled))
}

/// The commits of a repository without a work folder.
pub fn work_in_bare(folder: &Path, cancelled: &AtomicBool) -> Option<Work> {
    unpushed(folder, cancelled)
}

/// The repository that `item` is inside of.
pub fn repository_around(item: &Path) -> Option<&Path> {
    item.ancestors()
        .skip(1)
        .find(|folder| std::fs::symlink_metadata(folder.join(".git")).is_ok())
}

/// The work that `item` holds for the repository it is inside of. A folder
/// that git ignores, such as `target`, holds none.
pub fn work_around(item: &Path, home: &Path, cancelled: &AtomicBool) -> Option<(PathBuf, Work)> {
    let repository = repository_around(item)?;
    let inside = item.strip_prefix(repository).ok()?;
    // Some keep their settings in a repository that is the home folder itself,
    // and tell git not to mind the rest. Elsewhere, a new file is work.
    let untracked = (!home.starts_with(repository)).then_some("normal");
    uncommitted(repository, untracked, Some(inside), cancelled)
        .map(|work| (repository.to_path_buf(), work))
}

/// Whether git has nothing to do with `item`, a folder inside of `repository`: it
/// ignores it, and follows no file in it. False when git cannot answer. A home
/// folder that is a repository is told not to mind the rest: there, only what it
/// follows counts.
pub fn leaves_alone(repository: &Path, item: &Path, home: &Path, cancelled: &AtomicBool) -> bool {
    let Ok(inside) = item.strip_prefix(repository) else {
        return false;
    };
    let follows = ["--work-tree=.", "ls-files", "-z", "--"].map(OsStr::new);
    let followed = git(
        repository,
        follows.into_iter().chain([inside.as_os_str()]),
        cancelled,
    );
    if followed.is_none_or(|files| !files.is_empty()) {
        return false;
    }
    // This command refuses the option that takes names as they are, and only the
    // start of one can mean something else.
    let inside = Path::new(".").join(inside);
    let ignores = ["--no-literal-pathspecs", "check-ignore", "--quiet", "--"].map(OsStr::new);
    home.starts_with(repository)
        || git(
            repository,
            ignores.into_iter().chain([inside.as_os_str()]),
            cancelled,
        )
        .is_some()
}

/// What git ignores in `item`, which is `repository` or inside of it: no commit
/// has it, so no server does. A whole folder that is ignored is one path. `None`
/// when git cannot answer.
pub fn ignored(repository: &Path, item: &Path, cancelled: &AtomicBool) -> Option<Vec<PathBuf>> {
    // A folder that git does not ignore is never given for what it holds.
    let mut arguments: Vec<&OsStr> = [
        "--work-tree=.",
        "status",
        "--porcelain",
        "-z",
        "--ignored=matching",
        "--untracked-files=all",
        "--ignore-submodules=dirty",
    ]
    .map(OsStr::new)
    .into();
    let inside = item.strip_prefix(repository).ok()?;
    if !inside.as_os_str().is_empty() {
        arguments.extend([OsStr::new("--"), inside.as_os_str()]);
    }
    let names = git(repository, arguments, cancelled)?;
    Some(
        names
            .split(|byte| *byte == 0)
            .filter_map(|line| line.strip_prefix(b"!! "))
            .map(|name| name.strip_suffix(b"/").unwrap_or(name))
            .map(|name| repository.join(path_of(name)))
            // The item itself is ignored, and the user sees it.
            .filter(|path| !item.starts_with(path))
            .collect(),
    )
}

/// A worktree outside of `item` that works with the repository `folder`, which
/// is in `item`: without it, git no longer knows its commits. An error when git
/// cannot answer.
pub fn worktree_outside(
    folder: &Path,
    item: &Path,
    cancelled: &AtomicBool,
) -> Result<Option<PathBuf>, Work> {
    // Without a list of its own, the folder is a worktree or has none.
    let own = [folder.join(".git/worktrees"), folder.join("worktrees")];
    if !own.iter().any(|list| list.is_dir()) {
        return Ok(None);
    }
    let arguments = ["worktree", "list", "--porcelain", "-z"];
    let list = git(folder, arguments, cancelled).ok_or(Work::Unknown)?;
    let real = |path: &Path| path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
    let item = real(item);
    let lines: Vec<_> = list.split(|byte| *byte == 0).collect();
    // An empty line ends each one. The first is the repository.
    let worktrees = lines.split(|line| line.is_empty()).skip(1);
    Ok(worktrees
        .filter_map(|lines| {
            let name = lines
                .iter()
                .find_map(|line| line.strip_prefix(b"worktree "))?;
            let path = path_of(name);
            // A locked one may be on a disk that is not plugged in.
            let is_locked = lines.iter().any(|line| line.starts_with(b"locked"));
            (is_locked || path.is_dir()).then_some(path)
        })
        .find(|path| !real(path).starts_with(&item)))
}

/// Whether `folder` has the files of a repository without a work folder.
pub fn is_bare(folder: &Path) -> bool {
    folder.file_name() != Some(OsStr::new(".git"))
        && folder.join("HEAD").is_file()
        && folder.join("objects").is_dir()
        && folder.join("refs").is_dir()
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::preferences::tests::Folder;
    use std::fs;

    static GO: AtomicBool = AtomicBool::new(false);

    fn work_in(folder: &Path, item: &Path) -> Option<Work> {
        super::work_in(folder, item, &GO)
    }

    fn work_around(item: &Path) -> Option<(PathBuf, Work)> {
        super::work_around(item, Path::new("/nowhere/ada"), &GO)
    }

    /// Runs git for a test, with an identity and without the user's settings.
    pub fn run(folder: &Path, arguments: &[&str]) {
        let status = Command::new("git")
            .arg("-C")
            .arg(folder)
            .args(["-c", "user.name=Test", "-c", "user.email=test@example.org"])
            .args([
                "-c",
                "protocol.file.allow=always",
                "-c",
                "init.defaultBranch=main",
            ])
            .args(arguments)
            .env(
                "GIT_CONFIG_GLOBAL",
                if cfg!(windows) { "NUL" } else { "/dev/null" },
            )
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .expect("the tests need git");
        assert!(status.success(), "git {arguments:?} failed");
    }

    /// A repository whose only commit is on its remote.
    pub fn pushed_repository(folder: &Path) -> PathBuf {
        let (remote, clone) = (folder.join("remote.git"), folder.join("clone"));
        fs::create_dir_all(&remote).unwrap();
        run(&remote, &["init", "--quiet", "--bare"]);
        run(folder, &["clone", "--quiet", "remote.git", "clone"]);
        commit(&clone, "a.txt");
        run(&clone, &["push", "--quiet", "origin", "HEAD"]);
        clone
    }

    fn commit(repository: &Path, name: &str) {
        fs::write(repository.join(name), name).unwrap();
        run(repository, &["add", "."]);
        run(repository, &["commit", "--quiet", "-m", name]);
    }

    #[test]
    fn work_that_exists_nowhere_else_is_found() {
        let folder = Folder::new("git-work");
        let clone = pushed_repository(&folder.0);
        assert_eq!(work_in(&clone, &clone), None);

        fs::write(clone.join("new.txt"), "new").unwrap();
        assert_eq!(work_in(&clone, &clone), Some(Work::Uncommitted));
        assert_eq!(work_in_package(&clone, &GO), None, "git does not follow it");
        fs::remove_file(clone.join("new.txt")).unwrap();

        fs::write(clone.join("a.txt"), "changed").unwrap();
        assert_eq!(work_in_package(&clone, &GO), Some(Work::Uncommitted));
        run(&clone, &["stash", "--quiet"]);
        assert_eq!(work_in(&clone, &clone), Some(Work::Unpushed), "a stash");
        run(&clone, &["stash", "drop", "--quiet"]);
        assert_eq!(work_in(&clone, &clone), None);

        run(&clone, &["switch", "--quiet", "-c", "side"]);
        commit(&clone, "b.txt");
        run(&clone, &["switch", "--quiet", "-"]);
        assert_eq!(
            work_in(&clone, &clone),
            Some(Work::Unpushed),
            "a side branch"
        );
    }

    #[test]
    fn a_repository_without_a_remote_is_all_work_and_an_empty_one_is_none() {
        let folder = Folder::new("git-local");
        run(&folder.0, &["init", "--quiet"]);
        assert_eq!(work_in(&folder.0, &folder.0), None);
        commit(&folder.0, "a.txt");
        assert_eq!(work_in(&folder.0, &folder.0), Some(Work::Unpushed));
    }

    #[test]
    fn a_bare_repository_is_work_unless_it_mirrors_a_remote() {
        let folder = Folder::new("git-bare");
        pushed_repository(&folder.0);
        let remote = folder.0.join("remote.git");
        run(
            &folder.0,
            &["clone", "--quiet", "--mirror", "remote.git", "mirror"],
        );
        let mirror = folder.0.join("mirror");

        assert!(is_bare(&remote) && is_bare(&mirror));
        assert!(!is_bare(&folder.0.join("clone/.git")));
        assert_eq!(work_in_bare(&remote, &GO), Some(Work::Unpushed));
        assert_eq!(work_in_bare(&mirror, &GO), None);
    }

    #[test]
    fn the_commits_of_a_worktree_stay_in_its_repository() {
        let folder = Folder::new("git-worktree");
        let clone = pushed_repository(&folder.0);
        run(&clone, &["worktree", "add", "--quiet", "../side"]);
        let side = folder.0.join("side");
        commit(&side, "b.txt");

        assert_eq!(work_in(&side, &side), None);
        assert_eq!(work_in(&clone, &clone), Some(Work::Unpushed));
        fs::write(side.join("c.txt"), "c").unwrap();
        assert_eq!(work_in(&side, &side), Some(Work::Uncommitted));
    }

    #[test]
    fn a_repository_that_a_worktree_elsewhere_needs_is_told() {
        let folder = Folder::new("git-dependants");
        let top = folder.0.canonicalize().unwrap();
        let clone = pushed_repository(&top);
        let outside = |item: &Path| {
            let found = worktree_outside(&clone, item, &GO);
            found.map(|path| path.map(|path| path.file_name().unwrap().to_owned()))
        };
        assert_eq!(outside(&clone), Ok(None));

        run(&clone, &["worktree", "add", "--quiet", "-d", "inner"]);
        assert_eq!(outside(&clone), Ok(None), "it goes with the repository");
        run(&clone, &["worktree", "add", "--quiet", "-d", "../side"]);
        let side = top.join("side");
        assert_eq!(outside(&clone), Ok(Some("side".into())));
        assert_eq!(outside(&top), Ok(None), "both go");
        assert_eq!(worktree_outside(&side, &side, &GO), Ok(None));

        fs::remove_dir_all(&side).unwrap();
        assert_eq!(outside(&clone), Ok(None), "nobody works there any more");
        run(&clone, &["worktree", "lock", "../side"]);
        assert_eq!(outside(&clone), Ok(Some("side".into())), "it is away");
    }

    #[test]
    fn what_git_ignores_is_named_once_for_a_whole_folder() {
        let folder = Folder::new("git-ignored");
        let clone = pushed_repository(&folder.0);
        fs::write(clone.join(".git/info/exclude"), ".env\nbuild/\nnotes*\n").unwrap();
        for path in ["build/deep", "src"] {
            fs::create_dir_all(clone.join(path)).unwrap();
        }
        for path in [".env", "build/deep/a", "build/b", "src/notes é.txt"] {
            fs::write(clone.join(path), "x").unwrap();
        }
        let ignored = |item: &str| {
            let mut paths = ignored(&clone, &clone.join(item), &GO).unwrap();
            paths.sort();
            paths
        };
        let paths = [".env", "build", "src/notes é.txt"].map(|path| clone.join(path));
        assert_eq!(super::ignored(&clone, &clone, &GO).unwrap().len(), 3);
        assert_eq!(ignored(""), paths);
        assert_eq!(ignored("src"), paths[2..]);
        assert!(ignored("build").is_empty(), "the item itself");
        assert!(ignored("build/deep").is_empty());
    }

    #[test]
    fn a_damaged_repository_does_not_answer_for_the_one_around_it() {
        let folder = Folder::new("git-damaged");
        let clone = pushed_repository(&folder.0);
        let inner = clone.join("inner");
        fs::create_dir(&inner).unwrap();
        fs::write(inner.join(".git"), "gitdir: /nowhere").unwrap();

        assert_eq!(work_in(&inner, &inner), Some(Work::Unknown));
    }

    #[test]
    fn a_filter_named_by_the_repository_is_never_run() {
        let folder = Folder::new("git-filter");
        let clone = pushed_repository(&folder.0);
        run(&clone, &["config", "filter.bad.clean", "touch ran; cat"]);
        fs::write(clone.join(".git/info/attributes"), "* filter=bad").unwrap();
        fs::write(clone.join("a.txt"), "A.txt").unwrap();

        assert_eq!(work_in(&clone, &clone), Some(Work::Unknown));
        assert!(!clone.join("ran").exists());
    }

    #[test]
    fn a_filter_named_for_one_worktree_is_never_run_either() {
        let folder = Folder::new("git-filter-worktree");
        let clone = pushed_repository(&folder.0);
        run(&clone, &["config", "extensions.worktreeConfig", "true"]);
        let filter = ["config", "--worktree", "filter.bad.clean", "touch ran; cat"];
        run(&clone, &filter);
        fs::write(clone.join(".git/info/attributes"), "* filter=bad").unwrap();
        fs::write(clone.join("a.txt"), "A.txt").unwrap();

        assert_eq!(work_in(&clone, &clone), Some(Work::Unknown));
        assert!(!clone.join("ran").exists());
    }

    /// Makes `folder` a partial clone that misses the files of its last commit.
    fn lose_an_object(folder: &Path, store: &Path) {
        for (name, value) in [
            ("core.repositoryformatversion", "1"),
            ("extensions.partialClone", "origin"),
            ("remote.origin.url", "ssh://host.invalid/x"),
            ("remote.origin.promisor", "true"),
            ("protocol.ssh.allow", "always"),
            ("core.sshCommand", "touch ran; false"),
        ] {
            run(folder, &["config", name, value]);
        }
        for entry in fs::read_dir(store.join("objects")).unwrap() {
            let entry = entry.unwrap();
            if entry.file_name().len() == 2 {
                fs::remove_dir_all(entry.path()).unwrap();
            }
        }
    }

    #[test]
    fn a_partial_clone_is_never_completed() {
        let folder = Folder::new("git-partial");
        let clone = pushed_repository(&folder.0);
        fs::remove_file(clone.join(".git/index")).unwrap();
        lose_an_object(&clone, &clone.join(".git"));
        assert_eq!(work_in(&clone, &clone), Some(Work::Unknown));

        let remote = folder.0.join("remote.git");
        lose_an_object(&remote, &remote);
        assert_eq!(work_in_bare(&remote, &GO), Some(Work::Unknown));
        for place in [&folder.0, &clone, &remote] {
            assert!(!place.join("ran").exists(), "{}", place.display());
        }
    }

    #[test]
    fn a_remote_to_push_to_does_not_make_a_mirror() {
        let folder = Folder::new("git-push-mirror");
        run(&folder.0, &["init", "--quiet"]);
        commit(&folder.0, "a.txt");
        let remote = ["remote", "add", "--mirror=push", "nas", "ssh://nas/x"];
        run(&folder.0, &remote);
        assert_eq!(work_in(&folder.0, &folder.0), Some(Work::Unpushed));
    }

    #[test]
    fn a_commit_that_only_a_tag_holds_is_found() {
        let folder = Folder::new("git-tag");
        let clone = pushed_repository(&folder.0);
        run(&clone, &["tag", "sent"]);
        assert_eq!(work_in(&clone, &clone), None);
        run(&clone, &["switch", "--quiet", "--detach"]);
        commit(&clone, "thesis.txt");
        run(&clone, &["tag", "thesis"]);
        run(&clone, &["switch", "--quiet", "-"]);
        assert_eq!(work_in(&clone, &clone), Some(Work::Tagged));
    }

    #[test]
    fn changes_that_git_was_told_not_to_see_are_not_taken_for_none() {
        let folder = Folder::new("git-hidden");
        let clone = pushed_repository(&folder.0);
        for (hide, show) in [
            ("--skip-worktree", "--no-skip-worktree"),
            ("--assume-unchanged", "--no-assume-unchanged"),
        ] {
            run(&clone, &["update-index", hide, "a.txt"]);
            fs::write(clone.join("a.txt"), "work").unwrap();
            assert_eq!(work_in(&clone, &clone), Some(Work::Unknown), "{hide}");
            // A sparse checkout marks what it did not write.
            fs::remove_file(clone.join("a.txt")).unwrap();
            assert_eq!(work_in(&clone, &clone), None, "{hide}");
            run(&clone, &["update-index", show, "a.txt"]);
            run(&clone, &["checkout", "--quiet", "a.txt"]);
        }

        fs::create_dir(clone.join("new")).unwrap();
        fs::write(clone.join("new/file"), "work").unwrap();
        run(&clone, &["config", "status.showUntrackedFiles", "no"]);
        assert_eq!(
            work_around(&clone.join("new")),
            Some((clone.clone(), Work::Uncommitted))
        );
        assert_eq!(
            super::work_around(&clone.join("new"), &clone, &GO),
            None,
            "a home folder that is a repository"
        );
        fs::remove_dir_all(clone.join("new")).unwrap();

        let other = folder.0.join("other");
        fs::create_dir(&other).unwrap();
        fs::copy(clone.join("a.txt"), other.join("a.txt")).unwrap();
        run(&clone, &["config", "core.worktree", "../../other"]);
        fs::write(clone.join("a.txt"), "work").unwrap();
        assert_eq!(work_in(&clone, &clone), Some(Work::Uncommitted));
    }

    #[test]
    fn an_ignored_folder_can_leave_a_repository_and_new_work_cannot() {
        let folder = Folder::new("git-around");
        let clone = pushed_repository(&folder.0);
        for name in ["target", "src", "[s]rc"] {
            fs::create_dir(clone.join(name)).unwrap();
            fs::write(clone.join(name).join("file"), "x").unwrap();
        }
        fs::write(clone.join(".git/info/exclude"), "/target/\n/\\[s\\]rc/").unwrap();

        assert_eq!(work_around(&clone.join("target")), None);
        assert_eq!(
            work_around(&clone.join("[s]rc")),
            None,
            "a name, not a pattern"
        );
        assert_eq!(
            work_around(&clone.join("src")),
            Some((clone.clone(), Work::Uncommitted))
        );
    }
}
