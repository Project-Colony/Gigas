//! To the system's bin and back. The only caller of `dua-trash`, and the only
//! place where Gigas changes the user's files. Nothing is deleted for good.

mod caution;
mod check;
pub mod contents;
pub mod emptying;
mod journal;
mod kept;
mod put_back;
mod refusal;
#[cfg(test)]
mod tests;

#[cfg(test)]
pub use caution::Caution;
pub use check::{Candidate, Guard, Ignored, Original, Review};
pub use contents::Binned;
pub use journal::{Entry, Journal};
pub use kept::Kept;
pub use put_back::{Naming, put_back};
pub use refusal::{PutBackError, Refusal};

use super::background;
use super::problem::Problem;
use iced::futures::Stream;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::time::SystemTime;

/// Whether Gigas can put back what it moved. Elsewhere, the system's bin does.
pub const CAN_PUT_BACK: bool = cfg!(unix);

/// Gives the rules in force each time one is about to be checked: another window
/// may have protected something in between.
pub trait Guards: Fn() -> Result<Guard, Refusal> + Send + 'static {}
impl<F: Fn() -> Result<Guard, Refusal> + Send + 'static> Guards for F {}

/// Checks a candidate for the confirmation, without moving it.
fn review(candidate: &Candidate, guard: &Guard, cancelled: &AtomicBool) -> Result<Review, Refusal> {
    check::check(candidate, guard, cancelled).map(|checked| checked.review)
}

/// Refuses what is needed because a copy goes: the file that stays in its place, and
/// the folders around it. Of the same files, one always stays.
fn is_free(candidate: &Candidate, all: &[Candidate]) -> Result<(), Refusal> {
    let copy = all.iter().find(|other| {
        let original = other.copy_of.as_ref();
        original.is_some_and(|original| original.path.starts_with(&candidate.path))
    });
    copy.map_or(Ok(()), |copy| Err(Refusal::KeptFor(copy.path.clone())))
}

/// Checks each candidate on its own thread. Gives the answers in order, with
/// the position of the candidate.
pub fn review_all(
    candidates: Vec<Candidate>,
    guards: impl Guards,
    cancelled: Arc<AtomicBool>,
) -> impl Stream<Item = (usize, Result<Review, Refusal>)> {
    background::run(move |send| {
        for (position, candidate) in candidates.iter().enumerate() {
            let answer = is_free(candidate, &candidates)
                .and_then(|()| guards())
                .and_then(|guard| review(candidate, &guard, &cancelled));
            send((position, answer));
        }
    })
}

/// What happens during the moves.
#[derive(Debug)]
pub enum Step {
    /// The bytes of the copies and of the files that stay that were compared, and all of
    /// them.
    Compared { done: u64, total: u64 },
    /// The candidate at this position is in the bin, or is refused.
    Answer(usize, Result<Entry, Refusal>),
}

/// Moves each candidate, as [`review_all`] checks them. Cancelling refuses
/// those that have not moved yet.
pub fn move_all(
    candidates: Vec<Candidate>,
    guards: impl Guards,
    journal: Journal,
    cancelled: Arc<AtomicBool>,
) -> impl Stream<Item = Step> {
    background::run(move |send| {
        let bytes = |candidate: &Candidate| {
            let original = candidate.copy_of.as_ref();
            original.map_or(0, Original::bytes_to_compare)
        };
        let total = candidates.iter().map(bytes).sum();
        let mut before = 0;
        for (position, candidate) in candidates.iter().enumerate() {
            let mut tell = |read| {
                let done = before + read;
                send(Step::Compared { done, total });
            };
            let answer = is_free(candidate, &candidates)
                .and_then(|()| guards())
                .and_then(|guard| move_to_bin(candidate, &guard, &journal, &cancelled, &mut tell));
            before += bytes(candidate);
            send(Step::Answer(position, answer));
        }
    })
}

/// Checks a candidate again, then moves it to the bin at once.
fn move_to_bin(
    candidate: &Candidate,
    guard: &Guard,
    journal: &Journal,
    cancelled: &AtomicBool,
    compared: &mut dyn FnMut(u64),
) -> Result<Entry, Refusal> {
    move_with(candidate, guard, journal, cancelled, compared, |path| {
        dua_trash::trash(path).map(|item| item.trashed_path)
    })
}

/// `trash` moves a path to a bin and gives its new place. `compared` gets the bytes that
/// were read to compare a copy.
fn move_with(
    candidate: &Candidate,
    guard: &Guard,
    journal: &Journal,
    cancelled: &AtomicBool,
    compared: &mut dyn FnMut(u64),
    trash: impl FnOnce(&Path) -> io::Result<PathBuf>,
) -> Result<Entry, Refusal> {
    // The folder that is checked, to compare with the one that moves.
    let identity = identity(&candidate.path);
    let checked = check::check(candidate, guard, cancelled)?;
    // Both lists are sorted.
    let is_agreed = |caution| candidate.agreed.binary_search(caution).is_ok();
    if !checked.review.cautions.iter().all(is_agreed) {
        return Err(Refusal::Changed);
    }
    let no_journal = |error| Refusal::NoJournal(journal.file().into(), Problem::from(&error));
    journal.is_writable().map_err(no_journal)?;
    if let Some(original) = &candidate.copy_of {
        original.compare(&candidate.path, cancelled, compared)?;
    }
    // Last of all: git and the comparison can take seconds, in which a file is soon
    // saved.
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
    if self::identity(&entry.trashed) != identity {
        // Nobody looked at this one: it goes back at once.
        tracing::warn!("{} was replaced during the move", entry.original.display());
        return Err(match put_back(&entry, journal, Naming::Same) {
            Ok(_) => Refusal::Changed,
            Err(_) => {
                let _ = journal.add(entry);
                Refusal::Swapped
            }
        });
    }
    // One file can be seen at two places that look like two disks, and another window can
    // move the one that was to stay.
    if let Some(original) = &candidate.copy_of
        && !original.stamp.holds(&original.path)
    {
        let path = original.path.clone();
        tracing::warn!("{} is gone too: its copy goes back", path.display());
        return Err(match put_back(&entry, journal, Naming::Same) {
            Ok(_) if original.stamp.holds(&path) => Refusal::OneFile(path),
            Ok(_) => Refusal::NoOriginal(path),
            Err(_) => {
                let _ = journal.add(entry);
                Refusal::BothGone(path)
            }
        });
    }
    if let Err(error) = journal.add(entry.clone()) {
        if put_back(&entry, journal, Naming::Same).is_ok() {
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

/// What a rename keeps: the disk and the number of a file or a folder. Windows
/// gives none.
fn identity(path: &Path) -> Option<(u64, u64)> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        let data = path.symlink_metadata().ok()?;
        Some((data.dev(), data.ino()))
    }
    #[cfg(not(unix))]
    {
        let _ = path;
        None
    }
}
