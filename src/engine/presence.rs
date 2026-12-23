//! Whether the folders that were read are still where they were. A disk that is
//! unmounted often leaves its empty folder behind, which must not look like a disk
//! that lost everything.

use std::fs::{self, Metadata};
use std::path::{Path, PathBuf};

/// The start of an analysis, or another disk or subvolume that it entered.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Top {
    pub path: PathBuf,
    /// Its disk and its number there, where the system tells them.
    identity: Option<(u64, u64)>,
}

impl Top {
    pub fn of(path: &Path) -> Self {
        Self {
            path: path.to_path_buf(),
            identity: fs::metadata(path).ok().as_ref().and_then(identity),
        }
    }

    /// Whether another folder, or none, is in its place now.
    pub fn is_away(&self) -> bool {
        let Some(now) = fs::metadata(&self.path).ok().filter(Metadata::is_dir) else {
            return true;
        };
        match (self.identity, identity(&now)) {
            (Some(then), Some(now)) if then == now => false,
            // The system can give another number to a disk that is plugged in again.
            // The top of the disk keeps its own.
            (Some((_, then)), Some((_, now))) if then != now => true,
            _ => fs::read_dir(&self.path).is_ok_and(|mut entries| entries.next().is_none()),
        }
    }
}

#[cfg(unix)]
fn identity(data: &Metadata) -> Option<(u64, u64)> {
    use std::os::unix::fs::MetadataExt;
    Some((data.dev(), data.ino()))
}

#[cfg(not(unix))]
fn identity(_: &Metadata) -> Option<(u64, u64)> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::preferences::tests::Folder;

    #[test]
    fn a_folder_that_was_emptied_is_there_and_an_unmounted_disk_is_not() {
        let folder = Folder::new("presence");
        let disk = folder.0.join("disk");
        fs::create_dir(&disk).unwrap();
        fs::write(disk.join("file"), "x").unwrap();
        let top = Top::of(&disk);
        assert!(!top.is_away());
        if cfg!(unix) {
            fs::remove_file(disk.join("file")).unwrap();
            assert!(!top.is_away(), "the user emptied it");
        }

        let elsewhere = folder.0.join("elsewhere");
        fs::rename(&disk, &elsewhere).unwrap();
        assert!(top.is_away());
        fs::create_dir(&disk).unwrap();
        assert!(top.is_away(), "the folder under the disk");
        fs::remove_dir(&disk).unwrap();
        fs::rename(&elsewhere, &disk).unwrap();
        fs::write(disk.join("file"), "x").unwrap();
        assert!(!top.is_away(), "it is mounted again");

        // With another number for the disk, as after it was plugged in again.
        if let Some((device, number)) = top.identity {
            let identity = Some((device + 1, number));
            let again = Top { identity, ..top };
            assert!(!again.is_away());
            fs::remove_file(disk.join("file")).unwrap();
            assert!(again.is_away(), "nothing says that it is the same");
        }
    }
}
