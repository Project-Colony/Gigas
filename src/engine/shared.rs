//! How much of some files is shared with others: copies made by btrfs or XFS
//! without writing the content twice. The space of such a part comes back only
//! when the last copy goes.

use super::background;
use iced::futures::Stream;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

/// Adds up the shared parts of `paths` and of what they hold, on its own
/// thread. Gives one answer: `None` when the disk does not say.
pub fn count(paths: Vec<PathBuf>, cancelled: Arc<AtomicBool>) -> impl Stream<Item = Option<u64>> {
    background::run(move |send| send(shared(paths, &cancelled)))
}

#[cfg(not(target_os = "linux"))]
fn shared(_: Vec<PathBuf>, _: &AtomicBool) -> Option<u64> {
    None
}

#[cfg(target_os = "linux")]
fn shared(paths: Vec<PathBuf>, cancelled: &AtomicBool) -> Option<u64> {
    use std::collections::HashSet;
    use std::os::unix::fs::MetadataExt;
    use std::sync::atomic::Ordering;

    let mut total = 0;
    // A file with several names is one file.
    let mut seen = HashSet::new();
    let mut waiting = paths;
    while let Some(path) = waiting.pop() {
        if cancelled.load(Ordering::Relaxed) {
            return None;
        }
        // What disappears meanwhile, or is closed, shares nothing here: the
        // check before the move is the one that refuses it.
        let Ok(data) = path.symlink_metadata() else {
            continue;
        };
        if data.is_dir() {
            let entries = std::fs::read_dir(&path).into_iter().flatten().flatten();
            waiting.extend(entries.map(|entry| entry.path()));
            continue;
        }
        let taken = data.blocks() * 512;
        let is_new = data.nlink() == 1 || seen.insert((data.dev(), data.ino()));
        if !data.is_file() || taken == 0 || !is_new {
            continue;
        }
        let Ok(file) = super::storage::open_normal(&path) else {
            continue;
        };
        match shared_part(file) {
            Ok(part) => total += part.min(taken),
            // This disk cannot tell, for this file or any other.
            Err(error) if error.kind() == std::io::ErrorKind::Unsupported => return None,
            Err(error) => tracing::debug!("{}: {error}", path.display()),
        }
    }
    Some(total)
}

/// The kernel gives the pieces of a file, and which of them have another owner.
#[cfg(target_os = "linux")]
fn shared_part(file: std::fs::File) -> std::io::Result<u64> {
    use fiemap::{Fiemap, FiemapExtentFlags};
    let mut part = 0;
    for piece in Fiemap::new(file) {
        let piece = piece?;
        if piece.fe_flags.contains(FiemapExtentFlags::SHARED) {
            part += piece.fe_length;
        }
    }
    Ok(part)
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;
    use crate::engine::scan::tests::write;
    use std::fs;

    /// Next to the tests, on a disk that may be able to share: a temporary folder
    /// is often in memory.
    #[test]
    fn a_copy_that_shares_its_content_is_counted_once_per_file() {
        let program = std::env::current_exe().unwrap();
        let folder = program.with_file_name(format!("shared-{}", std::process::id()));
        write(&folder.join("a/one"), 1 << 20);
        fs::hard_link(folder.join("a/one"), folder.join("a/two")).unwrap();
        fs::File::open(folder.join("a/one"))
            .unwrap()
            .sync_all()
            .unwrap();
        let count = || shared(vec![folder.join("a")], &AtomicBool::new(false));

        let alone = count();
        let copied = std::process::Command::new("cp")
            .arg("--reflink=always")
            .args([folder.join("a/one"), folder.join("copy")])
            .stderr(std::process::Stdio::null())
            .status()
            .is_ok_and(|status| status.success());
        let with_copy = count();
        let cancelled = shared(vec![folder.join("a")], &AtomicBool::new(true));
        fs::remove_dir_all(&folder).unwrap();

        assert!(matches!(alone, None | Some(0)), "{alone:?}");
        assert_eq!(cancelled, None);
        if copied {
            assert_eq!(with_copy, Some(1 << 20));
        } else {
            eprintln!("skipped: this disk cannot share");
        }
    }
}
