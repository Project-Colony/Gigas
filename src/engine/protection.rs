//! What never goes to the bin, by its path. What is recognised by its content
//! (repositories, vaults) is in [`super::bin`], which reads it.

use super::places::Places;
use super::trash::is_top_bin;
use crate::i18n::t;
use std::ffi::{OsStr, OsString};
use std::fs;
use std::io;
use std::path::{Component, Components, Path, PathBuf};

/// Why a path is protected.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reason {
    /// The home folder itself, or one that holds it.
    Home,
    /// A folder that programs expect to find. What it holds can go.
    Base,
    /// One of the user's own folders, such as Documents. What it holds can go.
    Personal,
    /// The files of the Colony programs.
    Colony,
    /// Keys and passwords.
    Secrets,
    /// The notes, settings and keys of a coding assistant. A cleaner that took
    /// them for a cache cost people months of notes.
    Assistant,
    /// The saved games of Steam.
    Saves,
    /// The system's bin.
    Bin,
    /// The user's own list, with the entry as it was typed.
    Own(String),
}

impl Reason {
    /// Whether it is only about the folder: what it holds may go.
    pub fn spares_the_content(&self) -> bool {
        matches!(self, Self::Home | Self::Base | Self::Personal)
    }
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
    /// What is protected inside of it, when it is not the whole.
    inside: PathBuf,
    /// Whether what it holds may go.
    itself_only: bool,
}

impl Rule {
    fn exact(path: &Path) -> Option<Self> {
        Some(Self {
            folder: path.parent()?.to_path_buf(),
            name: path.file_name()?.to_os_string(),
            open_ended: false,
            inside: PathBuf::new(),
            itself_only: false,
        })
    }

    /// The path itself, and not what it holds.
    fn itself(path: &Path) -> Option<Self> {
        Some(Self {
            itself_only: true,
            ..Self::exact(path)?
        })
    }

    /// `inside` in every folder of `folder`.
    fn in_each(folder: PathBuf, inside: &str) -> Self {
        Self {
            folder,
            name: OsString::new(),
            open_ended: true,
            inside: inside.into(),
            itself_only: false,
        }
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
        let Some(mut rest) = below(path, &self.folder) else {
            return false;
        };
        rest.next()
            .is_some_and(|first| self.matches(first.as_os_str()))
            && below(rest.as_path(), &self.inside)
                .is_some_and(|mut deeper| !self.itself_only || deeper.next().is_none())
    }

    /// What the rule protects on this computer now.
    fn targets(&self) -> io::Result<Vec<PathBuf>> {
        if !self.open_ended {
            let target = self.folder.join(&self.name).join(&self.inside);
            return Ok(vec![target]);
        }
        let names = fs::read_dir(&self.folder)?
            .map(|entry| entry.map(|entry| entry.file_name()))
            .collect::<io::Result<Vec<_>>>()?;
        Ok(names
            .into_iter()
            .filter(|name| self.matches(name))
            .map(|name| self.folder.join(name).join(&self.inside))
            .collect())
    }

    /// Whether `path` holds something the rule protects. A folder that cannot
    /// be read may hold it.
    fn is_inside(&self, path: &Path) -> bool {
        let is_above = below(&self.folder, path).is_some();
        if !is_above && below(path, &self.folder).is_none() {
            return false;
        }
        match self.targets() {
            Ok(targets) => targets.iter().any(|target| {
                below(target, path).is_some() && fs::symlink_metadata(target).is_ok()
            }),
            Err(error) => is_above && error.kind() != io::ErrorKind::NotFound,
        }
    }

    /// The same rule at the real places, when a link leads to them.
    fn behind_links(&self) -> Vec<Self> {
        let at_real_place = fs::canonicalize(&self.folder).map(|folder| Self {
            folder,
            ..self.clone()
        });
        let targets = self.targets().unwrap_or_default();
        let real = targets
            .iter()
            .filter(|target| target.is_symlink() || !self.open_ended)
            .filter_map(|target| Self::exact(&fs::canonicalize(target).ok()?))
            .map(|rule| Self {
                itself_only: self.itself_only,
                ..rule
            });
        real.chain(at_real_place.ok())
            .filter(|rule| rule != self)
            .collect()
    }
}

/// What remains of `path` below `folder`, compared the way the system does.
fn below<'a>(path: &'a Path, folder: &Path) -> Option<Components<'a>> {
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
        let Places {
            home, data, config, ..
        } = places;
        // First, because their reason says what can be done instead.
        let base = [
            config.clone(),
            home.join(".local"),
            data.clone(),
            home.join(".local/state"),
            places.cache.clone(),
            places.cargo.clone(),
            home.join(".claude"),
            home.join(".codex"),
        ];
        let itself = base
            .iter()
            .map(|path| (path, Reason::Base))
            .chain(places.personal.iter().map(|path| (path, Reason::Personal)))
            .filter_map(|(path, reason)| Some((Rule::itself(path)?, reason)));

        let secrets = [
            home.join(".ssh"),
            home.join(".gnupg"),
            home.join(".password-store"),
            data.join("keyrings"),
            data.join("kwalletd"),
            home.join("Library/Keychains"),
            // Lilypad's first folder.
            home.join(".lilypad"),
        ];
        let assistants = [
            home.join(".claude/CLAUDE.md"),
            home.join(".claude/settings.json"),
            home.join(".claude/settings.local.json"),
            home.join(".claude/.credentials.json"),
            home.join(".claude.json"),
            home.join(".codex/AGENTS.md"),
            home.join(".codex/auth.json"),
            home.join(".codex/config.toml"),
        ];
        let saves = [
            data.join("Steam/userdata"),
            home.join(".var/app/com.valvesoftware.Steam/.local/share/Steam/userdata"),
            home.join("Library/Application Support/Steam/userdata"),
        ];
        let whole = places
            .colony
            .iter()
            .map(|path| (path.clone(), Reason::Colony))
            .chain(secrets.map(|path| (path, Reason::Secrets)))
            .chain(assistants.map(|path| (path, Reason::Assistant)))
            .chain(saves.map(|path| (path, Reason::Saves)))
            .chain([(data.join("Trash"), Reason::Bin)])
            .filter_map(|(path, reason)| Some((Rule::exact(&path)?, reason)));
        let notes = Rule::in_each(home.join(".claude/projects"), "memory");
        let own = own.iter().filter_map(|entry| {
            let rule = parse(entry, home).ok()?;
            Some((rule, Reason::Own(entry.trim().to_string())))
        });

        let mut rules: Vec<_> = itself
            .chain(whole)
            .chain([(notes, Reason::Assistant)])
            .chain(own)
            .collect();
        let real: Vec<_> = rules
            .iter()
            .flat_map(|(rule, reason)| {
                let real = rule.behind_links().into_iter();
                real.map(move |rule| (rule, reason.clone()))
            })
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

    /// Whether `entry` of the user's list names `path` itself: no star, no folder
    /// around it. Only then can taking the entry away be offered for this path.
    pub fn names_exactly(entry: &str, home: &Path, path: &Path) -> bool {
        let entry = entry.trim();
        if entry.ends_with('*') || parse(entry, home).is_err() {
            return false;
        }
        let named = match entry.strip_prefix('~') {
            Some("") => home.to_path_buf(),
            Some(rest) if rest.starts_with(['/', '\\']) => home.join(&rest[1..]),
            _ => PathBuf::from(entry),
        };
        named.components().eq(path.components())
    }

    /// Whether `path` is protected with everything in it: nobody looks in there. A
    /// folder that is only protected itself, such as Documents, is not.
    pub fn keeps_all_of(&self, path: &Path) -> bool {
        path.components().any(|part| is_top_bin(part.as_os_str()))
            || self
                .rules
                .iter()
                .any(|(rule, _)| !rule.itself_only && rule.covers(path))
    }

    /// Why `path` cannot go to the bin, if a rule protects it, something it
    /// holds or a folder it is in.
    pub fn reason(&self, path: &Path) -> Option<Reason> {
        if below(&self.home, path).is_some() {
            return Some(Reason::Home);
        }
        if path.components().any(|part| is_top_bin(part.as_os_str())) {
            return Some(Reason::Bin);
        }
        self.rules
            .iter()
            .find(|(rule, _)| rule.covers(path) || rule.is_inside(path))
            .map(|(_, reason)| reason.clone())
    }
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
        return Ok(Rule::in_each(path, ""));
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
        let home = folder.0.join("home/ada");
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
        make(&home.join(".cache/keep-one/target"));
        make(&home.join(".cache/thumbnails"));
        make(&home.join("Work/a/keep-two"));
        let protection = protection(home, &["~/.cache/keep-*", "~/Games/*", "~/Work/a/keep-*"]);
        let reason = |path: &str| protection.reason(&home.join(path));
        let own = Some(Reason::Own("~/.cache/keep-*".into()));

        assert_eq!(reason(".cache/keep-one"), own);
        assert_eq!(reason(".cache/keep-one/target"), own);
        assert_eq!(protection.reason(home), Some(Reason::Home));
        assert_eq!(reason(".cache"), Some(Reason::Base));
        assert_eq!(reason(".cache/thumbnails"), None);
        assert_eq!(reason(".cache/ke"), None);
        assert_eq!(reason("Games/One"), Some(Reason::Own("~/Games/*".into())));
        assert!(reason("Work").is_some(), "it holds a protected folder");

        fs::remove_dir_all(home.join("Work/a/keep-two")).unwrap();
        assert_eq!(reason("Work"), None, "nothing protected is left in it");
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
        assert_eq!(reason(".local/share/Colony"), Some(Reason::Colony));
        assert_eq!(reason(".local/share/Trash/files/a"), Some(Reason::Bin));
        assert_eq!(
            protection.reason(Path::new("/mnt/Games/.Trash-1000/files/a")),
            Some(Reason::Bin)
        );
    }

    /// What it is, its content, and what holds it: the content of a folder that
    /// is only protected itself stays free.
    #[test]
    fn folders_that_programs_expect_are_locked_and_not_what_they_hold() {
        let folder = Folder::new("protect-base");
        let home = &folder.0.join("home/ada");
        for path in [
            ".config/app",
            ".local/share/app",
            ".local/state/app",
            ".cache/app",
            ".cargo/registry",
            ".claude/plugins",
            ".codex/sessions",
        ] {
            make(&home.join(path));
        }
        let protection = protection(home, &[]);
        let reason = |path: &str| protection.reason(&home.join(path));

        for path in [
            ".config",
            ".local",
            ".local/share",
            ".local/state",
            ".cache",
            ".cargo",
            ".claude",
            ".codex",
        ] {
            assert_eq!(reason(path), Some(Reason::Base), "{path}");
            assert_eq!(reason(&format!("{path}/app")), None, "{path}/app");
        }
        assert!(Reason::Base.spares_the_content() && !Reason::Bin.spares_the_content());
    }

    #[test]
    fn the_users_own_folders_are_locked_under_their_french_names() {
        let folder = Folder::new("protect-french");
        let home = &folder.0;
        make(&home.join(".config"));
        make(&home.join("Documents/Vidéos/Été"));
        make(&home.join("Bureau/a"));
        fs::write(
            home.join(".config/user-dirs.dirs"),
            "XDG_DESKTOP_DIR=\"$HOME/Bureau\"\nXDG_VIDEOS_DIR=\"$HOME/Documents/Vidéos\"\n",
        )
        .unwrap();
        let protection = protection(home, &[]);
        let reason = |path: &str| protection.reason(&home.join(path));

        assert_eq!(reason("Bureau"), Some(Reason::Personal));
        assert_eq!(reason("Bureau/a"), None);
        assert_eq!(reason("Documents/Vidéos"), Some(Reason::Personal));
        assert_eq!(reason("Documents/Vidéos/Été"), None);
        assert_eq!(reason("Documents"), Some(Reason::Personal), "it holds one");
        assert_eq!(reason("Desktop"), None);
    }

    #[test]
    fn the_notes_of_an_assistant_are_locked_and_its_transcripts_are_not() {
        let folder = Folder::new("protect-assistant");
        let home = folder.0.join("home");
        make(&home.join(".claude/projects/one/memory"));
        make(&home.join(".claude/projects/two/logs"));
        make(&folder.0.join("notes/three"));
        make(&home.join(".claude/projects/three"));
        std::os::unix::fs::symlink(
            folder.0.join("notes/three"),
            home.join(".claude/projects/three/memory"),
        )
        .unwrap();
        let protection = protection(&home, &[]);
        let reason = |path: &str| protection.reason(&home.join(path));
        let locked = Some(Reason::Assistant);

        assert_eq!(reason(".claude/projects/one/memory"), locked);
        assert_eq!(reason(".claude/projects/one/memory/a.md"), locked);
        assert_eq!(reason(".claude/projects/one"), locked);
        assert_eq!(reason(".claude/projects"), locked);
        assert_eq!(reason(".claude/projects/two"), None);
        assert_eq!(reason(".claude/projects/one/a.jsonl"), None);
        assert_eq!(reason(".claude/settings.json"), locked);
        assert_eq!(reason(".codex/auth.json"), locked);
        let real = fs::canonicalize(folder.0.join("notes")).unwrap();
        assert_eq!(protection.reason(&real.join("three")), locked);
        assert_eq!(protection.reason(&real), locked);
    }

    #[test]
    fn the_saves_of_steam_are_locked_with_what_holds_them() {
        let folder = Folder::new("protect-saves");
        let home = &folder.0;
        make(&home.join(".local/share/Steam/userdata/1"));
        make(&home.join(".local/share/Steam/steamapps/common/Game"));
        let protection = protection(home, &[]);
        let reason = |path: &str| protection.reason(&home.join(path));

        assert_eq!(reason(".local/share/Steam"), Some(Reason::Saves));
        assert_eq!(reason(".local/share/Steam/userdata/1"), Some(Reason::Saves));
        assert_eq!(reason(".local/share/Steam/steamapps/common/Game"), None);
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
        let home = Path::new("/home/ada");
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
