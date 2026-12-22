//! From the bin to the old place.

use super::journal::{Entry, Journal};
use super::refusal::PutBackError;
use std::path::PathBuf;

/// Under which name an item comes back.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Naming {
    Same,
    /// Next to what took its place: `film (2).mkv`.
    Second,
}

/// Moves `entry` back to where it was, and gives that place. Never replaces
/// anything.
#[cfg(unix)]
pub fn put_back(entry: &Entry, journal: &Journal, naming: Naming) -> Result<PathBuf, PutBackError> {
    use rustix::fs::{CWD, RenameFlags, renameat_with};
    use rustix::io::Errno;
    use std::io;

    let failed = |error: io::Error| PutBackError::Failed(error.into());
    if !entry.is_in_bin() {
        return Err(PutBackError::Gone);
    }
    let folder = entry.original.parent().ok_or(PutBackError::NoPlace)?;
    // The nearest folder that is still there must be the real one: a link in
    // its place could lead anywhere.
    let standing = folder
        .ancestors()
        .find(|above| above.symlink_metadata().is_ok())
        .ok_or(PutBackError::PlaceMoved)?;
    if standing.canonicalize().map_err(failed)? != standing {
        return Err(PutBackError::PlaceMoved);
    }
    // A rename does not leave its disk. Asked now, before a folder is made.
    let disk = |path| super::identity(path).map(|(disk, _)| disk);
    if disk(standing) != disk(&entry.trashed) {
        return Err(PutBackError::OtherDisk);
    }
    std::fs::create_dir_all(folder).map_err(failed)?;
    let mut answer = Err(PutBackError::PlaceTaken);
    for place in places(entry, naming) {
        let moved = renameat_with(CWD, &entry.trashed, CWD, &place, RenameFlags::NOREPLACE);
        answer = match moved {
            Ok(()) => Ok(place),
            Err(Errno::EXIST | Errno::NOTEMPTY) => continue,
            Err(Errno::XDEV) => Err(PutBackError::OtherDisk),
            Err(error) => Err(failed(error.into())),
        };
        break;
    }
    let place = answer?;

    // It is back: what follows only tidies up.
    if let Some(info) = info_file(&entry.trashed)
        && let Err(error) = std::fs::remove_file(&info)
        && error.kind() != io::ErrorKind::NotFound
    {
        tracing::warn!("cannot remove {}: {error}", info.display());
    }
    if let Err(error) = journal.remove(&entry.trashed) {
        tracing::warn!("cannot update the journal: {error}");
    }
    Ok(place)
}

#[cfg(not(unix))]
pub fn put_back(_: &Entry, _: &Journal, _: Naming) -> Result<PathBuf, PutBackError> {
    Err(PutBackError::UseSystemBin)
}

/// Where the item can go, the best place first.
#[cfg(unix)]
fn places(entry: &Entry, naming: Naming) -> Vec<PathBuf> {
    const MOST: u32 = 99;
    let place = &entry.original;
    if naming == Naming::Same {
        return vec![place.clone()];
    }
    let name = place.file_name().unwrap_or_default().as_encoded_bytes();
    // The number goes before the end that says what a file is.
    let dot = if entry.trashed.is_dir() {
        name.len()
    } else {
        let last = name.iter().rposition(|letter| *letter == b'.');
        let last = last.filter(|at| *at > 0).unwrap_or(name.len());
        if name[..last].ends_with(b".tar") {
            last - 4
        } else {
            last
        }
    };
    let numbered = |number: u32| {
        let number = format!(" ({number})");
        let name = [&name[..dot], number.as_bytes(), &name[dot..]].concat();
        place.with_file_name(crate::engine::storage::path_of(&name))
    };
    (2..=MOST).map(numbered).collect()
}

/// The freedesktop bin describes `files/name` in `info/name.trashinfo`.
#[cfg(unix)]
pub(super) fn info_file(trashed: &std::path::Path) -> Option<PathBuf> {
    let files = trashed.parent()?;
    let mut name = trashed.file_name()?.to_os_string();
    name.push(".trashinfo");
    (files.file_name()? == "files").then(|| files.with_file_name("info").join(name))
}
