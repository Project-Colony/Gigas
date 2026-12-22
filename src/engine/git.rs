//! Whether a Git repository holds work that exists nowhere else.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Work {
    /// Changes that are in no commit.
    Uncommitted,
    /// Commits that no remote has.
    Unpushed,
    /// Git is missing, or it cannot answer.
    Unknown,
}

/// Runs git in `folder` and gives its output, or `None` if it failed.
fn git<S: AsRef<OsStr>>(folder: &Path, arguments: impl IntoIterator<Item = S>) -> Option<Vec<u8>> {
    let mut command = Command::new("git");
    command
        // Read only: no refreshed index, and no program that the repository
        // names in its own settings.
        .args(["--no-optional-locks", "-c", "core.fsmonitor=false"])
        // A folder named `*` is not a pattern.
        .args(["--literal-pathspecs", "-C"])
        .arg(folder)
        .args(arguments)
        .env("GIT_TERMINAL_PROMPT", "0")
        .stdin(Stdio::null())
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
    let output = command.output().ok()?;
    output.status.success().then_some(output.stdout)
}

/// `git status` may run a filter program that the repository's own settings
/// name. A repository that sets one is not asked.
fn names_a_filter(folder: &Path) -> bool {
    git(
        folder,
        [
            "config",
            "--local",
            "--includes",
            "--get-regexp",
            r"^filter\..*\.(clean|process)$",
        ],
    )
    .is_some()
}

/// The changes that are in no commit, in the whole repository or below `only`,
/// a path from its top. `untracked` gives the `--untracked-files` option, or
/// leaves it to the repository's settings.
fn uncommitted(repository: &Path, untracked: Option<&str>, only: Option<&Path>) -> Option<Work> {
    if names_a_filter(repository) {
        return Some(Work::Unknown);
    }
    let mut arguments: Vec<&OsStr> = vec![
        "status".as_ref(),
        "--porcelain".as_ref(),
        "--ignore-submodules=dirty".as_ref(),
    ];
    let untracked = untracked.map(|value| format!("--untracked-files={value}"));
    arguments.extend(untracked.as_ref().map(OsStr::new));
    if let Some(only) = only {
        arguments.extend([OsStr::new("--"), only.as_os_str()]);
    }
    match git(repository, arguments) {
        Some(changes) if changes.is_empty() => None,
        Some(_) => Some(Work::Uncommitted),
        None => Some(Work::Unknown),
    }
}

fn unpushed(repository: &Path) -> Option<Work> {
    // The branches of a mirror are the remote's, under the same names.
    let mirror = git(
        repository,
        [
            "config",
            "--local",
            "--get-regexp",
            r"^remote\..*\.mirror$",
            "true",
        ],
    );
    if mirror.is_some() {
        return None;
    }
    let commits = git(
        repository,
        [
            "rev-list",
            "--max-count=1",
            "--exclude=refs/tags/*",
            "--all",
            "--not",
            "--remotes",
        ],
    );
    match commits {
        Some(commits) if commits.is_empty() => None,
        Some(_) => Some(Work::Unpushed),
        None => Some(Work::Unknown),
    }
}

/// The work that would leave with `folder`, a repository inside `item`.
/// Stashed changes count as commits.
pub fn work_in(folder: &Path, item: &Path) -> Option<Work> {
    if let Some(work) = uncommitted(folder, Some("normal"), None) {
        return Some(work);
    }
    // The commits of a worktree or submodule can be in a repository that stays
    // where it is.
    let arguments = ["rev-parse", "--path-format=absolute", "--git-common-dir"];
    let Some(store) = git(folder, arguments) else {
        return Some(Work::Unknown);
    };
    let store = String::from_utf8_lossy(&store);
    let real = |path: &Path| path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
    let leaves = real(Path::new(store.trim_end_matches(['\r', '\n']))).starts_with(real(item));
    // A name that is not UTF-8 cannot be compared, so the commits are checked.
    if leaves || store.contains(char::REPLACEMENT_CHARACTER) {
        unpushed(folder)
    } else {
        None
    }
}

/// The work in the clone of a package helper: only changed files that git
/// follows, because the packages it builds there are not followed.
pub fn work_in_package(folder: &Path) -> Option<Work> {
    uncommitted(folder, Some("no"), None).or_else(|| unpushed(folder))
}

/// The commits of a repository without a work folder.
pub fn work_in_bare(folder: &Path) -> Option<Work> {
    unpushed(folder)
}

/// The work that `item` holds for the repository it is inside of. A folder
/// that git ignores, such as `target`, holds none.
pub fn work_around(item: &Path) -> Option<(PathBuf, Work)> {
    let repository = item
        .ancestors()
        .skip(1)
        .find(|folder| std::fs::symlink_metadata(folder.join(".git")).is_ok())?;
    let inside = item.strip_prefix(repository).ok()?;
    uncommitted(repository, None, Some(inside)).map(|work| (repository.to_path_buf(), work))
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
        assert_eq!(work_in_package(&clone), None, "git does not follow it");
        fs::remove_file(clone.join("new.txt")).unwrap();

        fs::write(clone.join("a.txt"), "changed").unwrap();
        assert_eq!(work_in_package(&clone), Some(Work::Uncommitted));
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
        assert_eq!(work_in_bare(&remote), Some(Work::Unpushed));
        assert_eq!(work_in_bare(&mirror), None);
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
