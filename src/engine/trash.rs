//! Which folders are bins of the system, told by their path. What is in them was
//! thrown away: it did not grow, it waits to be emptied.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

/// The name of a bin at the root of a disk: `.Trash-1000` and `.Trash` in the
/// freedesktop rules and on macOS, `$Recycle.Bin` on Windows.
pub fn is_top_bin(name: &OsStr) -> bool {
    let name = name.as_encoded_bytes();
    name == b".Trash" || name.starts_with(b".Trash-") || name.eq_ignore_ascii_case(b"$Recycle.Bin")
}

/// Whether a folder with this name can be a bin. Its path says the rest.
pub fn may_be_bin(name: &OsStr) -> bool {
    name == "Trash" || is_top_bin(name)
}

/// Whether the folder at `path` is a bin, of whoever it is.
pub fn is_bin(path: &Path) -> bool {
    /// Where this user's programs keep their data, when it is somewhere else.
    static OWN: LazyLock<Option<PathBuf>> = LazyLock::new(|| {
        let own = dirs::data_local_dir()?.join("Trash");
        Some(own.canonicalize().unwrap_or(own))
    });
    path.file_name().is_some_and(|name| {
        is_top_bin(name)
            || name == "Trash"
                && (path.ends_with(".local/share/Trash") || OWN.as_deref() == Some(path))
    })
}

/// Whether `path` is a bin or something in it.
pub fn is_thrown_away(path: &Path) -> bool {
    path.ancestors().any(is_bin)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bins_of_the_home_folder_and_of_the_disks_are_known() {
        for path in [
            "/home/ada/.local/share/Trash",
            "/mnt/films/.Trash-1000",
            "/mnt/films/.Trash/1000",
            "/home/ada/.local/share/Trash/files/target/debug",
        ] {
            assert!(is_thrown_away(Path::new(path)), "{path}");
        }
        assert!(!is_bin(Path::new("/home/ada/.local/share/Trash/files")));
        for path in [
            "/home/ada/.local/share",
            "/home/ada/Trash",
            "/home/ada/Documents/Trash/files",
            "/home/ada/.Trashed",
        ] {
            assert!(!is_thrown_away(Path::new(path)), "{path}");
        }
    }
}
