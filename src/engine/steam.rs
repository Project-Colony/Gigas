//! The names of the games that Steam numbers, from its own files. Nothing is
//! asked of Steam or of the network.

use super::places::{Places, real};
use super::scan::{Mark, Scan};
use super::storage::open_normal;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

/// The letters of a name that are kept. Anybody can write one of these files.
const LONGEST: usize = 120;

/// The folders of Steam where each game has its number for a name.
const SHADERS: &str = "shadercache";
const PREFIXES: &str = "compatdata";

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Steam {
    names: HashMap<u32, String>,
    /// The folders that hold an installed game.
    games: HashMap<PathBuf, u32>,
}

/// What a folder of Steam is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum About {
    Shaders(u32),
    /// The Windows of a game, often with its saves.
    Prefix(u32),
}

impl Steam {
    /// Every library that Steam lists, then those that the analysis met: an old copy
    /// somewhere does not give another name to a game.
    pub fn of(scan: &Scan, places: &Places) -> Self {
        let mut listed = Vec::new();
        for steam in installations(places) {
            let list = steam.join("steamapps/libraryfolders.vdf");
            let others = read(&list).map(|text| libraries_in(&text));
            let own = std::iter::once(steam).chain(others.unwrap_or_default());
            listed.extend(own.map(|library| library.join("steamapps")));
        }
        let mut met = BTreeSet::new();
        for (mark, node) in &scan.marks {
            if matches!(mark, Mark::SteamShaders | Mark::SteamPrefixes)
                && let Some(library) = scan.tree.parent(*node)
                && scan.tree.name(library) == "steamapps"
            {
                met.insert(scan.tree.path(library));
            }
        }
        let mut found = Self::default();
        let mut read = HashSet::new();
        for library in listed.into_iter().chain(met) {
            // An analysis gives real paths, and `~/.steam` is made of links.
            if let Ok(library) = real(&library)
                && read.insert(library.clone())
            {
                found.add(&library);
            }
        }
        found
    }

    fn add(&mut self, library: &Path) {
        let files = fs::read_dir(library).into_iter().flatten().flatten();
        for file in files {
            let name = file.file_name();
            let is_a_game = name.to_str().is_some_and(|name| {
                name.starts_with("appmanifest_")
                    && Path::new(name).extension().is_some_and(|end| end == "acf")
            });
            let Some(text) = is_a_game.then(|| read(&file.path())).flatten() else {
                continue;
            };
            let values = pairs(&text);
            let value = |key: &str| {
                let found = values
                    .iter()
                    .find(|(name, _)| name.eq_ignore_ascii_case(key));
                found.map(|(_, value)| value.as_str())
            };
            let Some(number) = value("appid").and_then(|id| id.parse().ok()) else {
                continue;
            };
            if let Some(name) = value("name").filter(|name| !name.trim().is_empty()) {
                let name = name.trim().chars().take(LONGEST).collect();
                self.names.entry(number).or_insert(name);
            }
            // A name, and never a way out of the library.
            let folder = value("installdir").map(Path::new);
            if let Some(folder) = folder.filter(|folder| folder.components().count() == 1)
                && let Some(folder) = folder.file_name()
            {
                self.games
                    .entry(library.join("common").join(folder))
                    .or_insert(number);
            }
        }
    }

    /// What a folder of Steam is about, by its place alone.
    pub fn about(path: &Path) -> Option<About> {
        let number = path.file_name()?.to_str()?.parse().ok()?;
        let kind = path.parent()?;
        if kind.parent()?.file_name()? != "steamapps" {
            return None;
        }
        match kind.file_name()?.to_str()? {
            SHADERS => Some(About::Shaders(number)),
            PREFIXES => Some(About::Prefix(number)),
            _ => None,
        }
    }

    pub fn name(&self, number: u32) -> Option<&str> {
        self.names.get(&number).map(String::as_str)
    }

    /// The number of the game that is installed in this folder.
    pub fn game_in(&self, path: &Path) -> Option<u32> {
        self.games.get(path).copied()
    }

    #[cfg(test)]
    pub fn invented(names: &[(u32, &str)], games: &[(PathBuf, u32)]) -> Self {
        Self {
            names: names
                .iter()
                .map(|(number, name)| (*number, (*name).to_string()))
                .collect(),
            games: games.iter().cloned().collect(),
        }
    }
}

/// The places where Steam installs itself, by package.
fn installations(places: &Places) -> Vec<PathBuf> {
    let Places { home, data, .. } = places;
    let mut all = vec![
        data.join("Steam"),
        home.join(".local/share/Steam"),
        home.join(".steam/steam"),
        home.join(".steam/debian-installation"),
        home.join(".var/app/com.valvesoftware.Steam/.local/share/Steam"),
        home.join(".var/app/com.valvesoftware.Steam/data/Steam"),
        home.join("snap/steam/common/.local/share/Steam"),
        home.join("Library/Application Support/Steam"),
    ];
    if cfg!(windows) {
        all.push("C:\\Program Files (x86)\\Steam".into());
    }
    all
}

fn read(path: &Path) -> Option<String> {
    /// These files take a few kilobytes.
    const MOST: u64 = 4 << 20;
    let mut bytes = Vec::new();
    open_normal(path)
        .ok()?
        .take(MOST)
        .read_to_end(&mut bytes)
        .ok()?;
    Some(String::from_utf8_lossy(&bytes).into_owned())
}

/// The folders that `libraryfolders.vdf` lists. Older ones have a number in the
/// place of `path`.
fn libraries_in(text: &str) -> Vec<PathBuf> {
    pairs(text)
        .into_iter()
        .filter(|(key, _)| key.eq_ignore_ascii_case("path") || key.parse::<u32>().is_ok())
        .map(|(_, value)| PathBuf::from(value))
        .filter(|path| path.is_absolute())
        .collect()
}

/// Every key that has a text for a value, whatever block it is in.
fn pairs(text: &str) -> Vec<(String, String)> {
    let mut pairs = Vec::new();
    let mut key: Option<String> = None;
    let mut letters = text.chars();
    while let Some(letter) = letters.next() {
        match letter {
            '{' | '}' => key = None,
            '"' => {
                let mut word = String::new();
                while let Some(letter) = letters.next().filter(|letter| *letter != '"') {
                    word.push(if letter == '\\' {
                        letters.next().unwrap_or(letter)
                    } else {
                        letter
                    });
                }
                match key.take() {
                    Some(key) => pairs.push((key, word)),
                    None => key = Some(word),
                }
            }
            _ => {}
        }
    }
    pairs
}

#[cfg(all(test, unix))]
pub mod tests {
    use super::*;
    use crate::engine::scan::tests::{read as scan, write};
    use crate::preferences::tests::Folder;

    /// A library with one installed game, Dota 2.
    pub fn library(folder: &Path) -> PathBuf {
        let library = folder.join("steamapps");
        write(&library.join("common/dota 2 beta/game"), 300_000);
        write(&library.join("shadercache/570/cache"), 200_000);
        write(&library.join("shadercache/999/cache"), 100_000);
        write(&library.join("compatdata/570/pfx/file"), 100_000);
        let manifest = "\"AppState\"\n{\n\t\"appid\"\t\t\"570\"\n\t\"name\"\t\t\"Dota 2\"\n\
            \t\"installdir\"\t\t\"dota 2 beta\"\n\t\"UserConfig\"\n\t{\n\t\t\"name\"\t\"no\"\n\t}\n}\n";
        fs::write(library.join("appmanifest_570.acf"), manifest).unwrap();
        library
    }

    #[test]
    fn numbers_get_the_names_of_every_library() {
        let folder = Folder::new("steam-names");
        let top = folder.0.canonicalize().unwrap();
        let home = top.join("home");
        let games = library(&top.join("disk/Steam Games"));
        let listed = top.join("disk/Steam Games");
        write(&home.join("file"), 10);
        let steam = home.join(".local/share/Steam/steamapps");
        fs::create_dir_all(&steam).unwrap();
        let list = format!(
            "\"libraryfolders\"\n{{\n\t\"0\"\n\t{{\n\t\t\"path\"\t\t\"{}\"\n\t\t\"apps\"\n\t\t{{\n\
             \t\t\t\"570\"\t\t\"123\"\n\t\t}}\n\t}}\n}}\n",
            listed.display()
        );
        fs::write(steam.join("libraryfolders.vdf"), list).unwrap();

        // The library is on another disk: only the list leads to it.
        let found = Steam::of(&scan(&home), &Places::below(&home));
        assert_eq!(found.name(570), Some("Dota 2"));
        assert_eq!(found.name(999), None);
        assert_eq!(found.game_in(&games.join("common/dota 2 beta")), Some(570));
        assert_eq!(found.game_in(&games.join("common")), None);
        assert_eq!(
            Steam::about(&games.join("shadercache/570")),
            Some(About::Shaders(570))
        );
        assert_eq!(
            Steam::about(&games.join("compatdata/570")),
            Some(About::Prefix(570))
        );
        assert_eq!(
            Steam::about(&games.join("compatdata/0")),
            Some(About::Prefix(0))
        );
        for other in ["common/570", "compatdata/570/570", "compatdata/pfx"] {
            assert_eq!(Steam::about(&games.join(other)), None, "{other}");
        }

        // A folder that only looks like a library gives no other name to a game.
        let copy = library(&home.join("copy"));
        let another = format!("\"appid\" \"570\" \"name\" \"{}\"", "x".repeat(5000));
        fs::write(copy.join("appmanifest_570.acf"), &another).unwrap();
        let found = Steam::of(&scan(&home), &Places::below(&home));
        assert_eq!(found.name(570), Some("Dota 2"));
        let alone = Steam::of(&scan(&home), &Places::below(&top.join("nobody")));
        assert_eq!(alone.name(570).unwrap().len(), LONGEST);

        // An old copy that no Steam lists is known from the analysis.
        let elsewhere = Places::below(&top.join("nobody"));
        assert_eq!(Steam::of(&scan(&top), &elsewhere).name(570), Some("Dota 2"));
    }

    #[test]
    fn a_damaged_file_gives_what_can_be_read_and_never_a_way_out() {
        assert_eq!(pairs("\"a\" \"b"), [("a".into(), "b".into())]);
        assert_eq!(
            pairs("\"a\" { \"b\" } \"c\" \"d\\\"\\\\\""),
            [("c".into(), "d\"\\".into())]
        );
        assert_eq!(
            libraries_in("\"1\" \"/old/library\" \"path\" \"relative\""),
            [PathBuf::from("/old/library")]
        );

        let folder = Folder::new("steam-damaged");
        for (number, installed) in [(1, "../../.."), (2, "/etc"), (3, ".."), (4, "a/b")] {
            let text = format!("\"appid\" \"{number}\" \"installdir\" \"{installed}\"");
            fs::write(folder.0.join(format!("appmanifest_{number}.acf")), text).unwrap();
        }
        crate::engine::storage::tests::make_pipe(&folder.0.join("appmanifest_5.acf"));
        let mut steam = Steam::default();
        steam.add(&folder.0);
        assert_eq!(steam, Steam::default());
    }
}
