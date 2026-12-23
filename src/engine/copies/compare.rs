//! Comparing two files, byte by byte, and knowing that one is still what it was.

use crate::engine::storage::open_normal;
use std::fs::{File, Metadata};
use std::io::{self, Read};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::SystemTime;

/// What is read at a time.
pub const PIECE: usize = 1 << 20;

/// What a file was at one moment. A change of its content changes the date.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stamp {
    /// The disk and the number of the file. Windows gives none.
    pub identity: Option<(u64, u64)>,
    pub length: u64,
    pub modified: Option<SystemTime>,
}

impl Stamp {
    pub fn of(data: &Metadata) -> Self {
        #[cfg(unix)]
        let identity = {
            use std::os::unix::fs::MetadataExt;
            Some((data.dev(), data.ino()))
        };
        #[cfg(not(unix))]
        let identity = None;
        Self {
            identity,
            length: data.len(),
            modified: data.modified().ok(),
        }
    }

    /// Whether the file at `path` is still this one.
    pub fn holds(&self, path: &Path) -> bool {
        path.symlink_metadata()
            .is_ok_and(|data| data.is_file() && Self::of(&data) == *self)
    }

    /// Opens the file at `path` to read it. `None` when it is not this one any more.
    pub fn open(&self, path: &Path) -> io::Result<Option<File>> {
        let file = open_normal(path)?;
        let is_it = Self::of(&file.metadata()?) == *self;
        Ok(is_it.then_some(file))
    }
}

/// Whether both files hold the same bytes. `None` when it was stopped. `tell` gets how
/// many bytes of the two were read.
pub fn are_same(
    mut one: impl Read,
    mut other: impl Read,
    cancelled: &AtomicBool,
    tell: &mut dyn FnMut(u64),
) -> io::Result<Option<bool>> {
    /// A disk that turns goes from one file to the other for each piece.
    const PIECE: usize = 16 << 20;
    let (mut left, mut right) = (vec![0; PIECE], vec![0; PIECE]);
    let mut done = 0;
    loop {
        if cancelled.load(Ordering::Relaxed) {
            return Ok(None);
        }
        let read = fill(&mut one, &mut left)?;
        if fill(&mut other, &mut right)? != read || left[..read] != right[..read] {
            return Ok(Some(false));
        }
        done += 2 * read as u64;
        tell(done);
        if read < PIECE {
            return Ok(Some(true));
        }
    }
}

/// Reads until `piece` is full or the file ends: a read can give less.
pub fn fill(file: &mut impl Read, piece: &mut [u8]) -> io::Result<usize> {
    let mut read = 0;
    while read < piece.len() {
        match file.read(&mut piece[read..]) {
            Ok(0) => break,
            Ok(count) => read += count,
            Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
            Err(error) => return Err(error),
        }
    }
    Ok(read)
}
