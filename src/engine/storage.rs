//! How the engine's files are written.

use serde::{Deserialize, Serialize};
use std::ffi::OsString;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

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
        let lock = create_private(&beside(path, ".lock"))?;
        lock.lock()?;
        Ok(Self { path, lock })
    }

    /// Writes the whole file without ever leaving a truncated one: the content
    /// goes to a temporary file in the same folder, reaches the disk, then
    /// replaces the old file in one rename. Its name is used once: some network
    /// disks do not keep the lock. These files hold the names of the user's
    /// folders, so nobody else can read them.
    pub fn replace(&self, content: &[u8]) -> io::Result<()> {
        static NUMBER: AtomicU32 = AtomicU32::new(0);
        let number = NUMBER.fetch_add(1, Ordering::Relaxed);
        let temporary = beside(self.path, &format!(".{}-{number}.tmp", std::process::id()));
        let mut options = private();
        options.write(true).create_new(true);
        let written = (|| {
            let mut file = options.open(&temporary)?;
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

/// To open files that nobody else can read, once they are created.
fn private() -> OpenOptions {
    let mut options = File::options();
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    options
}

/// An empty file that nobody else can read, even one that was there with other
/// rights.
pub fn create_private(path: &Path) -> io::Result<File> {
    let file = private()
        .write(true)
        .create(true)
        .truncate(true)
        .open(path)?;
    #[cfg(unix)]
    file.set_permissions(std::os::unix::fs::PermissionsExt::from_mode(0o600))?;
    Ok(file)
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

/// The same for several paths.
pub mod stored_paths {
    use super::{PathBuf, stored_path};
    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    #[derive(Serialize, Deserialize)]
    struct Stored(#[serde(with = "stored_path")] PathBuf);

    pub fn serialize<S: Serializer>(paths: &[PathBuf], serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_seq(paths.iter().map(|path| Stored(path.clone())))
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<Vec<PathBuf>, D::Error> {
        let paths = Vec::<Stored>::deserialize(deserializer)?;
        Ok(paths.into_iter().map(|Stored(path)| path).collect())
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

    #[test]
    #[cfg(unix)]
    fn nobody_else_reads_these_files() {
        use std::os::unix::fs::PermissionsExt;
        let folder = Folder::new("storage-rights");
        let rights = |name: &str| {
            let data = fs::metadata(folder.0.join(name)).unwrap();
            data.permissions().mode() & 0o777
        };
        // As 0.1.0 made it.
        fs::write(folder.0.join("old.log"), "x").unwrap();
        fs::set_permissions(folder.0.join("old.log"), PermissionsExt::from_mode(0o644)).unwrap();
        create_private(&folder.0.join("old.log")).unwrap();
        let file = folder.0.join("file.json");
        Held::new(&file).unwrap().replace(b"{}").unwrap();
        for name in ["old.log", "file.json", "file.json.lock"] {
            assert_eq!(rights(name), 0o600, "{name}");
        }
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
    fn a_file_is_for_its_user_only_and_nothing_is_left_beside_it() {
        use std::os::unix::fs::PermissionsExt;
        let folder = Folder::new("storage-mode");
        let path = folder.0.join("file.json");
        // As 0.1.0 wrote it.
        fs::write(&path, "old").unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o644)).unwrap();
        Held::new(&path).unwrap().replace(b"new").unwrap();
        let mode = fs::metadata(&path).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
        assert_eq!(fs::read_dir(&folder.0).unwrap().count(), 2, "with its lock");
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
