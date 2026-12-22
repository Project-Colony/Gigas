//! How the engine's files are written.

use serde::{Deserialize, Serialize};
use std::ffi::OsString;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

/// Writes `content` to `path` without ever leaving a truncated file: it goes
/// to a temporary file in the same folder, reaches the disk, then replaces the
/// old file in one rename.
pub fn replace(path: &Path, content: &[u8]) -> io::Result<()> {
    let folder = path
        .parent()
        .ok_or_else(|| io::Error::from(io::ErrorKind::InvalidInput))?;
    fs::create_dir_all(folder)?;

    let mut temporary = path.as_os_str().to_os_string();
    temporary.push(".tmp");
    let written = (|| {
        let mut file = fs::File::create(&temporary)?;
        file.write_all(content)?;
        file.sync_all()
    })()
    .and_then(|()| fs::rename(&temporary, path));

    if written.is_err() {
        let _ = fs::remove_file(&temporary);
    }
    written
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
