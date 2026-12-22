//! How the engine's files are written.

use std::fs;
use std::io::{self, Write};
use std::path::Path;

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
