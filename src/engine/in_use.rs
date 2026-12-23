//! Whether a running program works inside a folder.

use super::storage::open_normal;
use std::fs::TryLockError;
use std::path::{Path, PathBuf};

/// The files that cargo locks in a profile of its build folder.
pub const CARGO_LOCKS: [&str; 3] = [".cargo-lock", ".cargo-build-lock", ".cargo-artifact-lock"];

/// Whether cargo builds in `target` now: it holds a lock in a profile, or in the
/// folder itself.
pub fn cargo_builds_in(target: &Path) -> bool {
    std::iter::once(target.to_path_buf())
        .chain(profiles_of(target))
        .any(|profile| is_held(&profile))
}

/// The profiles of a build folder: right in it, or in the folder of a platform.
pub fn profiles_of(target: &Path) -> impl Iterator<Item = PathBuf> {
    let folders = |folder: &Path| {
        let entries = std::fs::read_dir(folder).into_iter().flatten().flatten();
        entries
            .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir()))
            .map(|entry| entry.path())
            .collect::<Vec<_>>()
    };
    let has_a_lock = |folder: &PathBuf| CARGO_LOCKS.iter().any(|name| folder.join(name).is_file());
    folders(target).into_iter().flat_map(move |folder| {
        if has_a_lock(&folder) {
            vec![folder]
        } else {
            folders(&folder).into_iter().filter(has_a_lock).collect()
        }
    })
}

fn is_held(profile: &Path) -> bool {
    let files = CARGO_LOCKS.iter().map(|name| profile.join(name));
    files
        .filter_map(|file| open_normal(&file).ok())
        .any(|file| matches!(file.try_lock(), Err(TryLockError::WouldBlock)))
}

/// The name of a program that has its working folder, its own file or an open
/// file in `path`. Only this user's programs can be seen, which are the ones
/// that use this user's files.
#[cfg(target_os = "linux")]
pub fn program_using(path: &Path) -> Option<String> {
    use std::ffi::OsStr;
    use std::fs;
    use std::os::unix::ffi::OsStrExt;

    let own = std::process::id().to_string();
    let inside = |file: &Path| file.starts_with(path);
    let link_inside = |link: &Path| fs::read_link(link).is_ok_and(|file| inside(&file));

    // Gigas starts git and the file manager. For a moment, such a process is a
    // copy of Gigas, with the files that it has open.
    let own_program = fs::read_link("/proc/self/exe").ok();
    let is_a_copy = |process: &Path| {
        own_program.is_some()
            && fs::read_link(process.join("exe")).ok() == own_program
            && fs::read_to_string(process.join("stat")).is_ok_and(|stat| {
                // The name, in brackets, can hold spaces. The state and the
                // number of the parent follow it.
                let after = stat.rsplit(')').next().unwrap_or_default();
                after.split_ascii_whitespace().nth(1) == Some(&own)
            })
    };

    fs::read_dir("/proc")
        .ok()?
        .flatten()
        .filter(|entry| {
            let name = entry.file_name();
            name.as_bytes()[0].is_ascii_digit() && name != OsStr::new(&own)
        })
        .find_map(|entry| {
            let process = entry.path();
            if is_a_copy(&process) {
                return None;
            }
            let uses = link_inside(&process.join("cwd"))
                || link_inside(&process.join("exe"))
                || fs::read_dir(process.join("fd"))
                    .is_ok_and(|mut files| files.any(|file| file.is_ok_and(|f| link_inside(&f.path()))))
                // A loaded library, once its file is closed. The path is the
                // sixth column.
                || fs::read(process.join("maps")).is_ok_and(|maps| {
                    maps.split(|byte| *byte == b'\n').any(|line| {
                        line.iter()
                            .position(|byte| *byte == b'/')
                            .is_some_and(|start| inside(Path::new(OsStr::from_bytes(&line[start..]))))
                    })
                });
            uses.then(|| {
                fs::read_to_string(process.join("comm"))
                    .map(|name| name.trim().to_string())
                    .unwrap_or_default()
            })
        })
}

/// The other systems have no such list. Windows refuses to move an open file,
/// and the locks of cargo are checked everywhere.
#[cfg(not(target_os = "linux"))]
pub fn program_using(_: &Path) -> Option<String> {
    None
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;
    use crate::preferences::tests::Folder;
    use std::process::{Command, Stdio};

    /// For a moment, a program that starts is a copy of this one.
    fn soon(path: &Path) -> Option<String> {
        let start = std::time::Instant::now();
        loop {
            let found = program_using(path);
            if found.is_some() || start.elapsed().as_secs() > 10 {
                return found;
            }
        }
    }

    #[test]
    fn a_program_is_found_by_its_folder_and_by_its_open_files() {
        let folder = Folder::new("in-use");
        let path = folder.0.canonicalize().unwrap();
        std::fs::create_dir(path.join("work")).unwrap();
        assert_eq!(program_using(&path), None);

        let mut inside = Command::new("sleep")
            .arg("60")
            .current_dir(path.join("work"))
            .spawn()
            .unwrap();
        let found = soon(&path);
        inside.kill().unwrap();
        inside.wait().unwrap();
        assert_eq!(found, Some("sleep".to_string()));

        let file = std::fs::File::create(path.join("work/out")).unwrap();
        let mut writer = Command::new("sleep")
            .arg("60")
            .stdout(Stdio::from(file))
            .spawn()
            .unwrap();
        let found = soon(&path.join("work"));
        let elsewhere = program_using(&path.join("wor"));
        writer.kill().unwrap();
        writer.wait().unwrap();
        assert_eq!(found, Some("sleep".to_string()));
        assert_eq!(elsewhere, None);
    }

    /// Such an answer would refuse a move at random.
    #[test]
    fn what_gigas_is_about_to_start_is_not_a_program_that_uses_the_folder() {
        use std::os::unix::process::CommandExt;
        use std::time::{Duration, Instant};
        const MOMENT: Duration = Duration::from_millis(400);
        let folder = Folder::new("in-use-copy");
        let path = folder.0.canonicalize().unwrap();
        let _open = std::fs::File::create(path.join("open")).unwrap();
        let start = Instant::now();
        let found: Vec<_> = std::thread::scope(|scope| {
            scope.spawn(|| {
                let mut slow = Command::new("true");
                // SAFETY: a sleep allocates nothing and takes no lock.
                unsafe {
                    slow.pre_exec(|| {
                        std::thread::sleep(MOMENT);
                        Ok(())
                    });
                }
                slow.status().unwrap();
            });
            std::iter::from_fn(|| (start.elapsed() < MOMENT).then(|| program_using(&path)))
                .flatten()
                .collect()
        });
        assert_eq!(found, Vec::<String>::new());
    }
}
