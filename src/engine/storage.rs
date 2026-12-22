//! How the engine's files are written.

use serde::{Deserialize, Serialize};
use std::ffi::OsString;
use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

/// One of the engine's files, held by this window until it is dropped. A second
/// window waits, so what was read here is still true when it is written.
#[derive(Debug)]
pub struct Held<'a> {
    path: &'a Path,
    #[expect(dead_code, reason = "released when dropped")]
    lock: File,
}

impl<'a> Held<'a> {
    pub fn new(path: &'a Path) -> io::Result<Self> {
        if let Some(folder) = path.parent() {
            fs::create_dir_all(folder)?;
        }
        let lock = File::create(beside(path, ".lock"))?;
        lock.lock()?;
        Ok(Self { path, lock })
    }

    /// Writes the whole file without ever leaving a truncated one: the content
    /// goes to a temporary file in the same folder, reaches the disk, then
    /// replaces the old file in one rename. Only the holder uses that name.
    pub fn replace(&self, content: &[u8]) -> io::Result<()> {
        let temporary = beside(self.path, ".tmp");
        let written = (|| {
            let mut file = File::create(&temporary)?;
            file.write_all(content)?;
            file.sync_all()
        })()
        .and_then(|()| fs::rename(&temporary, self.path));

        if written.is_err() {
            let _ = fs::remove_file(&temporary);
        }
        written
    }
}

fn beside(path: &Path, end: &str) -> PathBuf {
    let mut name = path.as_os_str().to_os_string();
    name.push(end);
    name.into()
}

/// Opens a normal file of the user. A pipe under the same name would block for
/// ever and a link could lead to anything, so both are errors.
pub fn open_normal(path: &Path) -> io::Result<File> {
    let mut options = File::options();
    options.read(true);
    #[cfg(unix)]
    {
        use rustix::fs::OFlags;
        use std::os::unix::fs::OpenOptionsExt;
        let flags = OFlags::NONBLOCK | OFlags::NOFOLLOW;
        options.custom_flags(flags.bits().cast_signed());
    }
    let file = options.open(path)?;
    if file.metadata()?.is_file() {
        Ok(file)
    } else {
        Err(io::ErrorKind::InvalidInput.into())
    }
}

/// A path that another program wrote as bytes.
#[cfg(unix)]
pub fn path_of(bytes: &[u8]) -> PathBuf {
    use std::os::unix::ffi::OsStringExt;
    OsString::from_vec(bytes.to_vec()).into()
}

#[cfg(not(unix))]
pub fn path_of(bytes: &[u8]) -> PathBuf {
    String::from_utf8_lossy(bytes).into_owned().into()
}

/// A path in a JSON file. JSON holds text only, so a name that is not valid
/// text is written as its numbers.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(untagged)]
enum StoredPath {
    Text(String),
    Raw(OsString),
}

/// For `#[serde(with = "stored_path")]`.
pub mod stored_path {
    use super::{Path, PathBuf, StoredPath};
    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    pub fn serialize<S: Serializer>(path: &Path, serializer: S) -> Result<S::Ok, S::Error> {
        match path.to_str() {
            Some(text) => StoredPath::Text(text.to_string()),
            None => StoredPath::Raw(path.as_os_str().to_os_string()),
        }
        .serialize(serializer)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<PathBuf, D::Error> {
        Ok(match StoredPath::deserialize(deserializer)? {
            StoredPath::Text(text) => text.into(),
            StoredPath::Raw(name) => name.into(),
        })
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::preferences::tests::Folder;

    #[cfg(unix)]
    pub fn make_pipe(path: &Path) {
        let made = std::process::Command::new("mkfifo").arg(path).status();
        assert!(made.unwrap().success());
    }

    /// Two windows that save at the same time.
    #[test]
    fn a_file_is_always_one_of_the_versions_written() {
        let folder = Folder::new("storage-race");
        let path = folder.0.join("file.json");
        std::thread::scope(|scope| {
            for (letter, size) in [(b'a', 400_000), (b'b', 200_000)] {
                let path = &path;
                scope.spawn(move || {
                    for _ in 0..40 {
                        let held = Held::new(path).unwrap();
                        held.replace(&vec![letter; size]).unwrap();
                        let read = fs::read(path).unwrap();
                        assert!(read.len() == size && read.iter().all(|byte| *byte == letter));
                    }
                });
            }
        });
    }

    #[test]
    #[cfg(unix)]
    fn a_pipe_and_a_link_are_not_opened() {
        let folder = Folder::new("storage-pipe");
        let (file, pipe, link) = (
            folder.0.join("file"),
            folder.0.join("pipe"),
            folder.0.join("link"),
        );
        fs::write(&file, "x").unwrap();
        make_pipe(&pipe);
        std::os::unix::fs::symlink(&file, &link).unwrap();

        assert!(open_normal(&file).is_ok());
        assert!(open_normal(&pipe).is_err());
        assert!(open_normal(&link).is_err());
    }
}
