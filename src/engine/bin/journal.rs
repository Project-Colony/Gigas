//! The list of what Gigas put in the bin, which is what it can put back.

use crate::engine::caches::Rule;
use crate::engine::storage::{self, stored_path};
use serde::{Deserialize, Serialize};
use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Entry {
    /// Where it was.
    #[serde(with = "stored_path")]
    pub original: PathBuf,
    /// Where it is in the bin.
    #[serde(with = "stored_path")]
    pub trashed: PathBuf,
    pub size: u64,
    pub files: u32,
    /// In seconds since 1970.
    pub date: i64,
    #[serde(default)]
    pub rule: Option<Rule>,
    /// What [`stamp`] gave when it arrived in the bin.
    pub(super) stamp: Option<String>,
}

impl Entry {
    /// Whether the bin still has it.
    pub fn is_in_bin(&self) -> bool {
        fs::symlink_metadata(&self.trashed).is_ok()
            && (self.stamp.is_none() || self.stamp == stamp(&self.trashed))
    }

    /// Whether it left the bin for good, as opposed to being on a disk that is
    /// not plugged in.
    fn is_gone(&self) -> bool {
        self.trashed.parent().is_some_and(Path::is_dir) && !self.is_in_bin()
    }
}

/// What tells an entry of the bin from a later one under the same name. On
/// Linux, the note that the bin keeps about it, with its old place and its
/// date. The number of the file would not do: btrfs and FAT disks can give
/// other device and file numbers after a restart.
#[cfg(target_os = "linux")]
pub(super) fn stamp(trashed: &Path) -> Option<String> {
    let note = fs::read(super::info_file(trashed)?).ok()?;
    Some(String::from_utf8_lossy(&note).into_owned())
}

#[cfg(target_os = "macos")]
pub(super) fn stamp(trashed: &Path) -> Option<String> {
    use std::os::unix::fs::MetadataExt;
    Some(fs::symlink_metadata(trashed).ok()?.ino().to_string())
}

#[cfg(not(any(target_os = "linux", target_os = "macos")))]
pub(super) fn stamp(_: &Path) -> Option<String> {
    None
}

/// The file that keeps the list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Journal {
    file: PathBuf,
}

impl Journal {
    pub fn new(file: impl Into<PathBuf>) -> Self {
        Self { file: file.into() }
    }

    fn read(&self) -> io::Result<Vec<Entry>> {
        match fs::read(&self.file) {
            Ok(json) => Ok(serde_json::from_slice(&json)?),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Vec::new()),
            Err(error) => Err(error),
        }
    }

    /// Reads the list, changes it and writes it back. The lock keeps a second
    /// Gigas from writing an old list over the new one.
    fn change<T>(&self, change: impl FnOnce(&mut Vec<Entry>) -> T) -> io::Result<T> {
        if let Some(folder) = self.file.parent() {
            fs::create_dir_all(folder)?;
        }
        let lock = File::create(self.file.with_extension("lock"))?;
        lock.lock()?;
        let mut entries = self.read()?;
        let result = change(&mut entries);
        storage::replace(&self.file, &serde_json::to_vec_pretty(&entries)?)?;
        Ok(result)
    }

    /// What Gigas put in the bin and can still put back, last one first. Drops
    /// from the list what the system's bin has deleted or put back.
    pub fn in_bin(&self) -> io::Result<Vec<Entry>> {
        let mut entries = self.read()?;
        if entries.iter().any(Entry::is_gone) {
            entries = self.change(|entries| {
                entries.retain(|entry| !entry.is_gone());
                entries.clone()
            })?;
        }
        entries.retain(Entry::is_in_bin);
        entries.reverse();
        Ok(entries)
    }

    /// Makes sure that the list can be written before anything moves.
    pub(super) fn is_writable(&self) -> io::Result<()> {
        self.change(|_| ())
    }

    pub(super) fn add(&self, entry: Entry) -> io::Result<()> {
        self.change(|entries| entries.push(entry))
    }

    #[cfg(unix)] // Elsewhere, the system's bin puts back.
    pub(super) fn remove(&self, trashed: &Path) -> io::Result<()> {
        self.change(|entries| entries.retain(|entry| entry.trashed != trashed))
    }
}
