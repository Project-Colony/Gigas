//! The folders of this user that the rules are about.

use super::storage::path_of;
use crate::NAME;
use colony_ui::paths::locate;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Places {
    pub home: PathBuf,
    /// Where programs keep what they can make again, such as `~/.cache`.
    pub cache: PathBuf,
    /// Where programs keep their data, such as `~/.local/share`.
    pub data: PathBuf,
    /// Where programs keep their settings, such as `~/.config`.
    pub config: PathBuf,
    /// The user's own folders, under the names of their language: `~/Bureau`,
    /// `~/Images`.
    pub personal: Vec<PathBuf>,
    /// Where the browser puts what it downloads. It is one of them.
    pub downloads: Option<PathBuf>,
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
        let config = dirs::config_dir()?;
        let (personal, downloads) = listed_folders(&home, &config)
            .unwrap_or_else(|| (known_folders(), dirs::download_dir()));
        let places = Self {
            cache: dirs::cache_dir()?,
            data: dirs::data_local_dir()?,
            personal,
            downloads,
            config,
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
            config: real(self.config),
            // As for Colony: a link and what it leads to.
            personal: self.personal,
            // It is compared with the paths of an analysis.
            downloads: self.downloads.map(real),
            cargo: real(self.cargo),
            colony: self.colony,
        }
    }

    /// The same layout as Linux, below any folder.
    #[cfg(test)]
    pub fn below(home: &Path) -> Self {
        let (personal, downloads) = listed_folders(home, &home.join(".config")).unwrap_or_default();
        Self {
            home: home.to_path_buf(),
            cache: home.join(".cache"),
            data: home.join(".local/share"),
            config: home.join(".config"),
            personal,
            downloads,
            cargo: home.join(".cargo"),
            colony: vec![
                home.join(".config/Colony"),
                home.join(".local/share/Colony"),
            ],
        }
    }
}

/// The user's folders in `user-dirs.dirs`, where there is one, and which of them
/// takes the downloads.
fn listed_folders(home: &Path, config: &Path) -> Option<(Vec<PathBuf>, Option<PathBuf>)> {
    let list = fs::read(config.join("user-dirs.dirs")).ok()?;
    let lines = list.split(|byte| *byte == b'\n');
    let listed: Vec<_> = lines.filter_map(|line| user_dir(home, line)).collect();
    let mut names = listed.iter();
    let downloads = names.find(|(name, _)| *name == b"DOWNLOAD");
    let downloads = downloads.map(|(_, path)| path.clone());
    Some((
        listed.into_iter().map(|(_, path)| path).collect(),
        downloads,
    ))
}

fn known_folders() -> Vec<PathBuf> {
    [
        dirs::audio_dir(),
        dirs::desktop_dir(),
        dirs::document_dir(),
        dirs::download_dir(),
        dirs::picture_dir(),
        dirs::public_dir(),
        dirs::template_dir(),
        dirs::video_dir(),
    ]
    .into_iter()
    .flatten()
    .collect()
}

/// `DESKTOP` and its path, from a line such as `XDG_DESKTOP_DIR="$HOME/Bureau"`. A
/// folder that was switched off is the home folder itself, which has its own rule.
fn user_dir<'a>(home: &Path, line: &'a [u8]) -> Option<(&'a [u8], PathBuf)> {
    let line = line.trim_ascii().strip_prefix(b"XDG_")?;
    let equals = line.iter().position(|byte| *byte == b'=')?;
    let folder = line[..equals].trim_ascii().strip_suffix(b"_DIR")?;
    let value = line[equals + 1..].trim_ascii();
    let value = value.strip_prefix(b"\"")?.strip_suffix(b"\"")?;
    let (start, rest) = match value.strip_prefix(b"$HOME/") {
        Some(rest) => (home, rest),
        None => (Path::new("/"), value.strip_prefix(b"/")?),
    };
    let mut name = Vec::with_capacity(rest.len());
    let mut letters = rest.iter();
    while let Some(letter) = letters.next() {
        name.push(if *letter == b'\\' {
            *letters.next()?
        } else {
            *letter
        });
    }
    let path = start.join(path_of(&name));
    (path != home).then_some((folder, path))
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    #[test]
    fn the_names_of_the_users_folders_come_from_their_file() {
        let home = Path::new("/home/ada");
        let read = |line: &str| user_dir(home, line.as_bytes()).map(|(_, path)| path);

        assert_eq!(
            read(r#"XDG_DESKTOP_DIR="$HOME/Bureau""#),
            Some(home.join("Bureau"))
        );
        assert_eq!(
            read(r#" XDG_VIDEOS_DIR = "/mnt/Vid\"éos" "#),
            Some("/mnt/Vid\"éos".into())
        );
        for line in [
            r#"XDG_TEMPLATES_DIR="$HOME/""#,
            r#"# XDG_MUSIC_DIR="$HOME/Musique""#,
            "XDG_MUSIC_DIR=$HOME/Musique",
            r#"XDG_MUSIC_DIR="Musique""#,
            "",
        ] {
            assert_eq!(read(line), None, "{line}");
        }
    }
}
