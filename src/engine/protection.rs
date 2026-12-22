//! What never goes to the bin, by its path. What is recognised by its content
//! (repositories, vaults) is in [`super::bin`], which reads it.

use super::places::Places;
use crate::i18n::t;
use std::ffi::{OsStr, OsString};
use std::fs;
use std::path::{Component, Path, PathBuf};

/// Why a path is protected.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reason {
    /// The home folder itself, or one that holds it.
    Home,
    /// The files of the Colony programs.
    Colony,
    /// Keys and passwords.
    Secrets,
    /// The system's bin.
    Bin,
    /// The user's own list, with the entry as it was typed.
    Own(String),
}

/// Why an entry cannot join the user's list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BadEntry {
    /// It does not start at the root of a disk or with `~`.
    NotAbsolute,
    /// It is a whole disk, or it goes up with `..`.
    NotAFolder,
    /// The name of a picked folder is not text, or ends with a space.
    Unwritable,
}

impl BadEntry {
    /// The sentence to show, in the active language.
    pub fn message(self) -> &'static str {
        t(match self {
            Self::NotAbsolute => "protection_not_absolute",
            Self::NotAFolder => "protection_not_a_folder",
            Self::Unwritable => "protection_not_writable",
        })
    }
}

/// One protected path, or every path with the same beginning.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Rule {
    /// The folder that holds what is protected.
    folder: PathBuf,
    name: OsString,
    /// Whether `name` is only the beginning of a name.
    open_ended: bool,
}

impl Rule {
    fn exact(path: &Path) -> Option<Self> {
        Some(Self {
            folder: path.parent()?.to_path_buf(),
            name: path.file_name()?.to_os_string(),
            open_ended: false,
        })
    }

    fn matches(&self, name: &OsStr) -> bool {
        let (name, own) = (comparable(name), comparable(&self.name));
        if self.open_ended {
            name.as_encoded_bytes().starts_with(own.as_encoded_bytes())
        } else {
            name == own
        }
    }

    /// Whether `path` is what the rule protects, or inside it.
    fn covers(&self, path: &Path) -> bool {
        below(path, &self.folder)
            .and_then(|mut rest| rest.next())
            .is_some_and(|first| self.matches(first.as_os_str()))
    }

    /// Whether `path` holds something the rule protects. A folder that cannot
    /// be read may hold it.
    fn is_inside(&self, path: &Path) -> bool {
        if below(&self.folder, path).is_none() {
            return false;
        }
        if !self.open_ended {
            return fs::symlink_metadata(self.folder.join(&self.name)).is_ok();
        }
        match fs::read_dir(&self.folder) {
            Ok(mut entries) => {
                entries.any(|entry| entry.is_ok_and(|entry| self.matches(&entry.file_name())))
            }
            Err(error) => error.kind() != std::io::ErrorKind::NotFound,
        }
    }

    /// The same rule at the folder's real place, when a link leads to it.
    fn behind_links(&self) -> Option<Self> {
        let whole = self.folder.join(&self.name);
        let real = if !self.open_ended
            && let Ok(real) = fs::canonicalize(whole)
        {
            Self::exact(&real)?
        } else {
            Self {
                folder: fs::canonicalize(&self.folder).ok()?,
                ..self.clone()
            }
        };
        (real != *self).then_some(real)
    }
}

/// What remains of `path` below `folder`, compared the way the system does.
fn below<'a>(path: &'a Path, folder: &Path) -> Option<impl Iterator<Item = Component<'a>>> {
    let mut rest = path.components();
    for expected in folder.components() {
        let part = rest.next()?;
        if comparable(part.as_os_str()) != comparable(expected.as_os_str()) {
            return None;
        }
    }
    Some(rest)
}

/// Windows and macOS do not tell `Documents` from `documents`.
fn comparable(name: &OsStr) -> OsString {
    if cfg!(any(windows, target_os = "macos")) {
        name.to_string_lossy().to_lowercase().into()
    } else {
        name.to_os_string()
    }
}

#[derive(Debug, Clone)]
pub struct Protection {
    home: PathBuf,
    rules: Vec<(Rule, Reason)>,
}

impl Protection {
    /// The fixed rules, then the user's list. An entry that
    /// [`Protection::check_entry`] refuses protects nothing: the window has to
    /// say so.
    pub fn new(places: &Places, own: &[String]) -> Self {
        let secrets = [
            places.home.join(".ssh"),
            places.home.join(".gnupg"),
            places.home.join(".password-store"),
            places.data.join("keyrings"),
            places.data.join("kwalletd"),
            places.home.join("Library/Keychains"),
            // Lilypad's first folder.
            places.home.join(".lilypad"),
        ];
        let fixed = places
            .colony
            .iter()
            .map(|path| (path.clone(), Reason::Colony))
            .chain(secrets.map(|path| (path, Reason::Secrets)))
            .chain([(places.data.join("Trash"), Reason::Bin)])
            .filter_map(|(path, reason)| Some((Rule::exact(&path)?, reason)));
        let own = own.iter().filter_map(|entry| {
            let rule = parse(entry, &places.home).ok()?;
            Some((rule, Reason::Own(entry.trim().to_string())))
        });

        let mut rules: Vec<_> = fixed.chain(own).collect();
        let real: Vec<_> = rules
            .iter()
            .filter_map(|(rule, reason)| Some((rule.behind_links()?, reason.clone())))
            .collect();
        rules.extend(real);
        Self {
            home: places.home.clone(),
            rules,
        }
    }

    /// Whether `entry` can join the user's list.
    pub fn check_entry(entry: &str, home: &Path) -> Result<(), BadEntry> {
        parse(entry, home).map(|_| ())
    }

    /// Why `path` cannot go to the bin, if a rule protects it, something it
    /// holds or a folder it is in.
    pub fn reason(&self, path: &Path) -> Option<Reason> {
        if below(&self.home, path).is_some() {
            return Some(Reason::Home);
        }
        if path.components().any(|part| is_bin(part.as_os_str())) {
            return Some(Reason::Bin);
        }
        self.rules
            .iter()
            .find(|(rule, _)| rule.covers(path) || rule.is_inside(path))
            .map(|(_, reason)| reason.clone())
    }
}

/// The name of a bin at the root of a disk: `.Trash-1000` and `.Trash` in the
/// freedesktop rules and on macOS, `$Recycle.Bin` on Windows.
fn is_bin(name: &OsStr) -> bool {
    let name = name.as_encoded_bytes();
    name == b".Trash" || name.starts_with(b".Trash-") || name.eq_ignore_ascii_case(b"$Recycle.Bin")
}

/// Reads an entry of the user's list: a path that may start with `~` and end
/// with `*`. A star elsewhere is part of a name.
fn parse(entry: &str, home: &Path) -> Result<Rule, BadEntry> {
    let entry = entry.trim();
    let (text, open_ended) = match entry.strip_suffix('*') {
        Some(beginning) => (beginning, true),
        None => (entry, false),
    };
    let path = match text.strip_prefix('~') {
        Some("") if !open_ended => home.to_path_buf(),
        Some(rest) if rest.starts_with(std::path::is_separator) => home.join(&rest[1..]),
        _ => PathBuf::from(text),
    };
    if !path.is_absolute() {
        return Err(BadEntry::NotAbsolute);
    }
    if path.components().any(|part| part == Component::ParentDir) {
        return Err(BadEntry::NotAFolder);
    }
    if open_ended && text.ends_with(std::path::is_separator) {
        return Ok(Rule {
            folder: path,
            name: OsString::new(),
            open_ended,
        });
    }
    Rule::exact(&path)
        .map(|rule| Rule { open_ended, ..rule })
        .ok_or(BadEntry::NotAFolder)
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use crate::preferences::tests::Folder;

    fn protection(home: &Path, own: &[&str]) -> Protection {
        let own: Vec<_> = own.iter().map(ToString::to_string).collect();
        Protection::new(&Places::below(home), &own)
    }

    fn make(path: &Path) {
        fs::create_dir_all(path).unwrap();
    }

    #[test]
    fn a_protected_folder_its_content_and_its_parents_are_refused() {
        let folder = Folder::new("protect-parents");
        let home = folder.0.join("home/lin");
        make(&home.join(".ssh/keys"));
        make(&home.join("Work/Client/2026"));
        make(&home.join("Work/Other"));
        let protection = protection(&home, &["~/Work/Client"]);
        let reason = |path: &str| protection.reason(&home.join(path));
        let own = Some(Reason::Own("~/Work/Client".into()));

        assert_eq!(reason("Work/Client"), own);
        assert_eq!(reason("Work/Client/2026/bill.pdf"), own);
        assert_eq!(reason("Work"), own);
        assert_eq!(reason("Work/Other"), None);
        assert_eq!(reason("Work/Client 2"), None);
        assert_eq!(reason(".ssh"), Some(Reason::Secrets));
        assert_eq!(reason(".ssh/keys"), Some(Reason::Secrets));
        assert_eq!(protection.reason(&home), Some(Reason::Home));
        assert_eq!(protection.reason(&folder.0), Some(Reason::Home));
        assert_eq!(protection.reason(Path::new("/")), Some(Reason::Home));
    }

    #[test]
    fn a_trailing_star_protects_every_name_with_that_beginning() {
        let folder = Folder::new("protect-star");
        let home = &folder.0;
        make(&home.join(".cache/sbo-eidos/target"));
        make(&home.join(".cache/thumbnails"));
        let protection = protection(home, &["~/.cache/sbo-*", "~/Games/*"]);
        let reason = |path: &str| protection.reason(&home.join(path));
        let own = Some(Reason::Own("~/.cache/sbo-*".into()));

        assert_eq!(reason(".cache/sbo-eidos"), own);
        assert_eq!(reason(".cache/sbo-eidos/target"), own);
        assert_eq!(reason(".cache"), own, "it holds a protected folder");
        assert_eq!(reason(".cache/thumbnails"), None);
        assert_eq!(reason(".cache/sb"), None);
        assert_eq!(reason("Games/One"), Some(Reason::Own("~/Games/*".into())));

        fs::remove_dir_all(home.join(".cache/sbo-eidos")).unwrap();
        assert_eq!(reason(".cache"), None, "nothing protected is left in it");
    }

    #[test]
    fn colony_data_and_every_bin_are_refused() {
        let folder = Folder::new("protect-colony");
        let home = &folder.0;
        make(&home.join(".local/share/Colony/Lilypad"));
        make(&home.join(".local/share/Trash/files"));
        let protection = protection(home, &[]);
        let reason = |path: &str| protection.reason(&home.join(path));

        assert_eq!(reason(".local/share/Colony/Lilypad"), Some(Reason::Colony));
        assert_eq!(reason(".local"), Some(Reason::Colony));
        assert_eq!(reason(".local/share/Trash/files/a"), Some(Reason::Bin));
        assert_eq!(
            protection.reason(Path::new("/mnt/Games/.Trash-1000/files/a")),
            Some(Reason::Bin)
        );
        assert_eq!(reason(".config"), None, "there is no Colony folder in it");
    }

    #[test]
    fn a_link_does_not_hide_a_protected_folder() {
        let folder = Folder::new("protect-link");
        let home = folder.0.join("home");
        make(&home);
        make(&folder.0.join("disk/keys"));
        make(&folder.0.join("disk/other"));
        std::os::unix::fs::symlink(folder.0.join("disk/keys"), home.join(".ssh")).unwrap();
        std::os::unix::fs::symlink(folder.0.join("disk"), home.join("Disk")).unwrap();
        let protection = protection(&home, &["~/Disk/ot*"]);

        let real = fs::canonicalize(folder.0.join("disk")).unwrap();
        assert_eq!(protection.reason(&real.join("keys")), Some(Reason::Secrets));
        assert!(protection.reason(&real.join("other")).is_some());
        assert!(protection.reason(&real).is_some());
    }

    #[test]
    fn an_entry_that_would_protect_something_else_is_refused() {
        let home = Path::new("/home/lin");
        let check = |entry| Protection::check_entry(entry, home);

        assert_eq!(check("~/Work"), Ok(()));
        assert_eq!(check(" /mnt/Games/* "), Ok(()));
        assert_eq!(check("~/a*b"), Ok(()), "a star inside is part of the name");
        assert_eq!(check(""), Err(BadEntry::NotAbsolute));
        assert_eq!(check("*"), Err(BadEntry::NotAbsolute));
        assert_eq!(check("Work"), Err(BadEntry::NotAbsolute));
        assert_eq!(check("~other/Work"), Err(BadEntry::NotAbsolute));
        assert_eq!(check("/"), Err(BadEntry::NotAFolder));
        assert_eq!(check("~/Work/../.."), Err(BadEntry::NotAFolder));
        for error in [
            BadEntry::NotAbsolute,
            BadEntry::NotAFolder,
            BadEntry::Unwritable,
        ] {
            assert!(error.message().contains(' '));
        }
    }
}
