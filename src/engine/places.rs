//! The folders of this user that the rules are about.

use crate::NAME;
use colony_ui::paths::locate;
use std::io;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Places {
    pub home: PathBuf,
    /// Where programs keep what they can make again, such as `~/.cache`.
    pub cache: PathBuf,
    /// Where programs keep their data, such as `~/.local/share`.
    pub data: PathBuf,
    /// Cargo's own folder, `~/.cargo` unless `CARGO_HOME` says otherwise.
    pub cargo: PathBuf,
    /// The Colony configuration and data folders, for every Colony program.
    pub colony: Vec<PathBuf>,
}

/// The path as the system knows it, without the links on the way: an analysis
/// gives such paths.
pub fn real(path: &Path) -> io::Result<PathBuf> {
    // On Windows, this form of a path is one that people do not know.
    if cfg!(windows) {
        std::path::absolute(path)
    } else {
        path.canonicalize()
    }
}

impl Places {
    /// `None` when the system gives no home folder.
    pub fn of_user() -> Option<Self> {
        let home = dirs::home_dir()?;
        let colony = [locate::config_dir(NAME), locate::data_dir(NAME)]
            .into_iter()
            .filter_map(|own| own.ok()?.parent().map(Path::to_path_buf))
            .collect();
        let places = Self {
            cache: dirs::cache_dir()?,
            data: dirs::data_local_dir()?,
            cargo: std::env::var_os("CARGO_HOME")
                .map(PathBuf::from)
                .filter(|path| path.is_absolute())
                .unwrap_or_else(|| home.join(".cargo")),
            colony,
            home,
        };
        Some(places.behind_links())
    }

    /// The same folders at their real place: a home folder can be a link to
    /// another disk. The Colony folders keep their names, because the protection
    /// covers a link and what it leads to.
    pub fn behind_links(self) -> Self {
        let real = |path: PathBuf| real(&path).unwrap_or(path);
        Self {
            home: real(self.home),
            cache: real(self.cache),
            data: real(self.data),
            cargo: real(self.cargo),
            colony: self.colony,
        }
    }

    /// The same layout as Linux, below any folder.
    #[cfg(test)]
    pub fn below(home: &Path) -> Self {
        Self {
            home: home.to_path_buf(),
            cache: home.join(".cache"),
            data: home.join(".local/share"),
            cargo: home.join(".cargo"),
            colony: vec![
                home.join(".config/Colony"),
                home.join(".local/share/Colony"),
            ],
        }
    }
}
