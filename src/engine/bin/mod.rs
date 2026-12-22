//! To the system's bin and back. The only caller of `dua-trash`, and the only
//! place where Gigas changes the user's files. Nothing is deleted for good.

mod check;
mod journal;
mod refusal;
#[cfg(test)]
mod tests;

pub use check::{Candidate, Guard};
pub use journal::{Entry, Journal};
pub use refusal::{PutBackError, Refusal};

use super::background;
use super::problem::Problem;
use iced::futures::Stream;
use std::collections::HashSet;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::time::SystemTime;

/// Whether Gigas can put back what it moved. Elsewhere, the system's bin does.
pub const CAN_PUT_BACK: bool = cfg!(unix);

/// Leaves out what is inside another candidate, which takes it along.
pub fn outermost(mut candidates: Vec<Candidate>) -> Vec<Candidate> {
    let paths: HashSet<_> = candidates.iter().map(|one| one.path.clone()).collect();
    candidates.retain(|one| {
        !one.path
            .ancestors()
            .skip(1)
            .any(|above| paths.contains(above))
    });
    candidates
}

/// Gives the rules in force each time one is about to be checked: another window
/// may have protected something in between.
pub trait Guards: Fn() -> Result<Guard, Refusal> + Send + 'static {}
impl<F: Fn() -> Result<Guard, Refusal> + Send + 'static> Guards for F {}

/// Checks a candidate for the confirmation, without moving it.
fn review(candidate: &Candidate, guard: &Guard, cancelled: &AtomicBool) -> Result<(), Refusal> {
    check::check(candidate, guard, cancelled).map(|_locks| ())
}

/// Checks each candidate on its own thread. Gives the answers in order, with
/// the position of the candidate.
pub fn review_all(
    candidates: Vec<Candidate>,
    guards: impl Guards,
    cancelled: Arc<AtomicBool>,
) -> impl Stream<Item = (usize, Result<(), Refusal>)> {
    background::run(move |send| {
        for (position, candidate) in candidates.iter().enumerate() {
            let answer = guards().and_then(|guard| review(candidate, &guard, &cancelled));
            send((position, answer));
        }
    })
}

/// Moves each candidate, as [`review_all`] checks them. Cancelling refuses
/// those that have not moved yet.
pub fn move_all(
    candidates: Vec<Candidate>,
    guards: impl Guards,
    journal: Journal,
    cancelled: Arc<AtomicBool>,
) -> impl Stream<Item = (usize, Result<Entry, Refusal>)> {
    background::run(move |send| {
        for (position, candidate) in candidates.iter().enumerate() {
            let answer =
                guards().and_then(|guard| move_to_bin(candidate, &guard, &journal, &cancelled));
            send((position, answer));
        }
    })
}

/// Checks a candidate again, then moves it to the bin at once.
fn move_to_bin(
    candidate: &Candidate,
    guard: &Guard,
    journal: &Journal,
    cancelled: &AtomicBool,
) -> Result<Entry, Refusal> {
    move_with(candidate, guard, journal, cancelled, |path| {
        dua_trash::trash(path).map(|item| item.trashed_path)
    })
}

/// `trash` moves a path to a bin and gives its new place.
fn move_with(
    candidate: &Candidate,
    guard: &Guard,
    journal: &Journal,
    cancelled: &AtomicBool,
    trash: impl FnOnce(&Path) -> io::Result<PathBuf>,
) -> Result<Entry, Refusal> {
    let _locks = check::check(candidate, guard, cancelled)?;
    let no_journal = |error| Refusal::NoJournal(journal.file().into(), Problem::from(&error));
    journal.is_writable().map_err(no_journal)?;
    // Last of all: git can take seconds, in which a file is soon saved.
    check::read_again(candidate, cancelled)?;

    let trashed = trash(&candidate.path).map_err(|error| match error.kind() {
        io::ErrorKind::NotFound => Refusal::Missing,
        _ => Refusal::NoBin(error.into()),
    })?;
    let entry = Entry {
        original: candidate.path.clone(),
        stamp: journal::stamp(&trashed),
        trashed,
        size: candidate.size,
        files: candidate.files,
        date: SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .map_or(0, |since| since.as_secs().cast_signed()),
        rule: candidate.rule,
    };
    if let Err(error) = journal.add(entry.clone()) {
        if put_back(&entry, journal).is_ok() {
            return Err(no_journal(error));
        }
        // The system's bin has it and can still put it back.
        tracing::error!(
            "{} is in the bin but not in the journal: {error}",
            entry.original.display()
        );
    }
    Ok(entry)
}

/// Moves `entry` back to where it was. Never replaces anything.
#[cfg(unix)]
pub fn put_back(entry: &Entry, journal: &Journal) -> Result<(), PutBackError> {
    use rustix::fs::{CWD, RenameFlags, renameat_with};
    use rustix::io::Errno;

    let failed = |error: io::Error| PutBackError::Failed(error.into());
    if !entry.is_in_bin() {
        return Err(PutBackError::Gone);
    }
    let folder = entry.original.parent().ok_or(PutBackError::PlaceMoved)?;
    // The nearest folder that is still there must be the real one: a link in
    // its place could lead anywhere.
    let standing = folder
        .ancestors()
        .find(|above| above.symlink_metadata().is_ok())
        .ok_or(PutBackError::PlaceMoved)?;
    if standing.canonicalize().map_err(failed)? != standing {
        return Err(PutBackError::PlaceMoved);
    }
    std::fs::create_dir_all(folder).map_err(failed)?;
    renameat_with(
        CWD,
        &entry.trashed,
        CWD,
        &entry.original,
        RenameFlags::NOREPLACE,
    )
    .map_err(|error| match error {
        Errno::EXIST | Errno::NOTEMPTY => PutBackError::PlaceTaken,
        error => PutBackError::Failed(io::Error::from(error).into()),
    })?;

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
    Ok(())
}

#[cfg(not(unix))]
pub fn put_back(_: &Entry, _: &Journal) -> Result<(), PutBackError> {
    Err(PutBackError::UseSystemBin)
}

/// The freedesktop bin describes `files/name` in `info/name.trashinfo`.
#[cfg(unix)]
fn info_file(trashed: &Path) -> Option<PathBuf> {
    let files = trashed.parent()?;
    let mut name = trashed.file_name()?.to_os_string();
    name.push(".trashinfo");
    (files.file_name()? == "files").then(|| files.with_file_name("info").join(name))
}
