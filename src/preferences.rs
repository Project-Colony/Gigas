//! What the user chose in Preferences, and where it is kept. The page is in
//! `src/screens/preferences.rs`.

use crate::NAME;
use crate::engine::measure::Place;
use crate::engine::problem::Problem;
use crate::engine::storage::{Held, stored_path};
use crate::i18n::{self, Locale};
use colony_ui::paths;
use colony_ui::preferences::StandardPreferences;
use serde::{Deserialize, Deserializer, Serialize};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// Everything Preferences can change. The Colony keys sit at the top level of
/// the file, under the names every Colony program writes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Prefs {
    #[serde(flatten)]
    pub standard: StandardPreferences,
    #[serde(default, deserialize_with = "lenient")]
    pub language: Language,
    /// What never goes to the bin, as the user typed it. A file that has
    /// something else than a list here is an error: a protection must not
    /// vanish in silence.
    #[serde(default)]
    pub protected: Vec<String>,
    /// The file could not be read once, and the list above went with it. Until
    /// the user says that it is complete again, nothing goes to the bin.
    #[serde(default)]
    pub protection_lost: bool,
    /// The last folder that was picked for an analysis.
    #[serde(default, deserialize_with = "lenient")]
    pub last_folder: Option<PathBuf>,
    #[serde(default, deserialize_with = "lenient")]
    pub growth: Growth,
    #[serde(default, deserialize_with = "those_that_can_be_read")]
    pub left_out: Vec<LeftOut>,
    /// A part of that list could not be read. Its folders are read again, so the
    /// daily measure waits until the user has seen it.
    #[serde(default)]
    pub left_out_lost: bool,
    #[serde(default, deserialize_with = "lenient")]
    pub daily: Daily,
    /// Draws with the processor, for a graphics card that shows nothing or errors.
    /// Read when the program starts.
    #[serde(default, deserialize_with = "lenient")]
    pub software_drawing: bool,
}

/// From when a folder that grew is told as one: it took both of these.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Growth {
    pub minimum: u64,
    /// Of its size.
    pub percent: u64,
}

impl Growth {
    pub const SIZES: [u64; 5] = [100 * MIB, 256 * MIB, 512 * MIB, 1024 * MIB, 5 * 1024 * MIB];
    pub const PERCENTS: [u64; 5] = [1, 2, 5, 10, 25];
}

const MIB: u64 = 1 << 20;

impl Default for Growth {
    /// A few files more every day are not growth, or everything would be orange.
    fn default() -> Self {
        Self {
            minimum: Self::SIZES[2],
            percent: Self::PERCENTS[1],
        }
    }
}

/// A folder that no analysis reads.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LeftOut {
    #[serde(with = "stored_path")]
    pub path: PathBuf,
    /// What it took when it was last read.
    #[serde(default, deserialize_with = "lenient")]
    pub size: u64,
}

/// The measure of every day, and what it may tell.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Daily {
    /// The question is asked once.
    pub asked: bool,
    /// Nothing is measured without one.
    pub places: Vec<Place>,
    /// The switch is off. The places stay for the day it is on again.
    pub stopped: bool,
    pub warns: bool,
    /// Less free space than this is told.
    pub least_free: u64,
}

impl Daily {
    pub const FREE: [u64; 5] = [
        10 * 1024 * MIB,
        20 * 1024 * MIB,
        50 * 1024 * MIB,
        100 * 1024 * MIB,
        200 * 1024 * MIB,
    ];

    pub fn is_on(&self) -> bool {
        !self.stopped && !self.places.is_empty()
    }

    /// The places that are measured now.
    pub fn measured(&self) -> &[Place] {
        if self.stopped { &[] } else { &self.places }
    }
}

impl Default for Daily {
    fn default() -> Self {
        Self {
            asked: false,
            places: Vec::new(),
            stopped: false,
            warns: true,
            least_free: Self::FREE[2],
        }
    }
}

impl Default for Prefs {
    /// The theme of the design, Lily, until the user picks another one.
    fn default() -> Self {
        Self {
            standard: StandardPreferences {
                selected_theme: "stellar_blade".to_string(),
                selected_variant: "lily".to_string(),
                ..StandardPreferences::default()
            },
            language: Language::default(),
            protected: Vec::new(),
            protection_lost: false,
            last_folder: None,
            growth: Growth::default(),
            left_out: Vec::new(),
            left_out_lost: false,
            daily: Daily::default(),
            software_drawing: false,
        }
    }
}

/// A change of the preferences.
pub type Edit = Box<dyn Fn(&mut Prefs)>;

impl Prefs {
    /// What replaces preferences that cannot be read.
    pub fn after_a_loss() -> Self {
        Self {
            protection_lost: true,
            ..Self::default()
        }
    }

    /// Puts every preference into effect: theme, accent, both text sizes,
    /// fonts, motion, then the language.
    pub fn apply(&self) {
        self.standard.apply();
        i18n::set_locale(self.language.locale());
    }

    /// The folders that no analysis reads.
    pub fn left_out_paths(&self) -> impl Iterator<Item = PathBuf> {
        self.left_out.iter().map(|left_out| left_out.path.clone())
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    /// The system's language, read at each launch.
    #[default]
    Auto,
    En,
    Fr,
}

impl Language {
    pub const ALL: [Self; 3] = [Self::Auto, Self::En, Self::Fr];

    pub fn locale(self) -> Locale {
        match self {
            Self::Auto => i18n::system_locale(),
            Self::En => Locale::En,
            Self::Fr => Locale::Fr,
        }
    }

    pub fn label_key(self) -> &'static str {
        match self {
            Self::Auto => "preferences_language_auto",
            Self::En => "preferences_language_en",
            Self::Fr => "preferences_language_fr",
        }
    }
}

/// A value this build does not know, or of the wrong type, falls back to the
/// default instead of discarding the whole file, as the Colony keys next to it
/// do.
fn lenient<'de, T, D>(deserializer: D) -> Result<T, D::Error>
where
    T: Default + serde::de::DeserializeOwned,
    D: Deserializer<'de>,
{
    let value = serde_json::Value::deserialize(deserializer)?;
    Ok(serde_json::from_value(value).unwrap_or_default())
}

/// One damaged entry does not take the others with it. [`parse`] says that it is
/// missing.
fn those_that_can_be_read<'de, D>(deserializer: D) -> Result<Vec<LeftOut>, D::Error>
where
    D: Deserializer<'de>,
{
    let entries = match serde_json::Value::deserialize(deserializer)? {
        serde_json::Value::Array(entries) => entries,
        _ => Vec::new(),
    };
    let read = entries.into_iter().map(serde_json::from_value);
    Ok(read.filter_map(Result::ok).collect())
}

fn parse(json: &str) -> serde_json::Result<Prefs> {
    let written: serde_json::Value = serde_json::from_str(json)?;
    let list = written.get("left_out").cloned();
    let mut prefs: Prefs = serde_json::from_value(written)?;
    let is_whole = list.is_none_or(|list| {
        let entries = list.as_array();
        entries.is_some_and(|entries| entries.len() == prefs.left_out.len())
    });
    prefs.left_out_lost |= !is_whole;
    Ok(prefs)
}

/// `<config>/Colony/<Program>/preferences/preferences.json`, found without
/// creating anything. `None` on a system with no configuration folder.
pub fn file_path() -> Option<PathBuf> {
    paths::locate::config_dir(NAME)
        .ok()
        .map(|dir| dir.join("preferences").join("preferences.json"))
}

/// The preferences saved at `path`. A missing file is the defaults. A file
/// that cannot be read or parsed is an error for the caller to report; the
/// file itself is left alone until the user changes something.
pub fn load(path: &Path) -> Result<Prefs, Problem> {
    match fs::read_to_string(path) {
        Ok(json) => parse(&json).map_err(|error| {
            tracing::warn!("{}: {error}", path.display());
            Problem::Damaged
        }),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Prefs::default()),
        Err(error) => Err(error.into()),
    }
}

/// Where a file that could not be read is kept.
pub fn damaged_path(path: &Path) -> PathBuf {
    path.with_extension("damaged.json")
}

/// Makes `edits` in the file at `path`, and gives everything it then holds.
/// Another window may have written in it since it was read here, so only what
/// was changed is changed.
pub fn edit(path: &Path, edits: &[Edit]) -> io::Result<Prefs> {
    let held = Held::new(path)?;
    let mut prefs = if let Ok(prefs) = load(path) {
        prefs
    } else {
        // A copy: without its file, the next start would know of no loss.
        fs::copy(path, damaged_path(path))?;
        Prefs::after_a_loss()
    };
    for edit in edits {
        edit(&mut prefs);
    }
    held.replace(&serde_json::to_vec_pretty(&prefs)?)?;
    Ok(prefs)
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use colony_ui::{FontSize, TextSize};

    /// A temporary folder, removed when the test ends.
    pub struct Folder(pub PathBuf);

    impl Folder {
        pub fn new(test: &str) -> Self {
            let path = std::env::temp_dir().join(format!(
                "{}-{test}-{}",
                env!("CARGO_PKG_NAME"),
                std::process::id()
            ));
            fs::create_dir_all(&path).unwrap();
            Self(path)
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn custom() -> Prefs {
        let mut prefs = Prefs {
            language: Language::Fr,
            ..Prefs::default()
        };
        prefs.standard.selected_theme = "nord".to_string();
        prefs.standard.selected_variant = "dark".to_string();
        prefs.standard.selected_accent = Some("violet".to_string());
        prefs.standard.font_size = FontSize::Large;
        prefs.standard.text_size_a11y = TextSize::XLarge;
        prefs.standard.dyslexia_font = true;
        prefs.protected = vec!["~/.cache/keep-*".to_string()];
        prefs.last_folder = Some(PathBuf::from("/mnt/Games"));
        prefs.growth.minimum = Growth::SIZES[4];
        prefs.left_out = vec![LeftOut {
            path: "/home/ada/Films".into(),
            size: 12,
        }];
        prefs.daily = Daily {
            asked: true,
            places: vec![Place {
                root: "/".into(),
                enter: vec!["/home".into()],
            }],
            stopped: true,
            warns: false,
            least_free: Daily::FREE[0],
        };
        prefs
    }

    #[test]
    fn preferences_round_trip_and_leave_no_temporary_file() {
        let folder = Folder::new("prefs-round-trip");
        let path = folder.0.join("preferences").join("preferences.json");

        assert_eq!(load(&path), Ok(Prefs::default()), "no file is the defaults");
        edit(&path, &[]).unwrap();
        let set: Edit = Box::new(|prefs| *prefs = custom());
        assert_eq!(edit(&path, &[set]).unwrap(), custom());

        assert_eq!(load(&path), Ok(custom()));
        let files: Vec<_> = fs::read_dir(path.parent().unwrap())
            .unwrap()
            .map(|entry| entry.unwrap().file_name())
            .collect();
        assert_eq!(files.len(), 2, "the file and its lock: {files:?}");
    }

    #[test]
    fn a_corrupt_file_is_an_error_and_is_kept() {
        let folder = Folder::new("prefs-corrupt");
        let path = folder.0.join("preferences.json");
        fs::write(&path, "{ not json").unwrap();

        assert!(load(&path).is_err());
        assert_eq!(fs::read_to_string(&path).unwrap(), "{ not json");
    }

    /// Whatever the first change is, the loss is not forgotten with it.
    #[test]
    fn what_replaces_a_corrupt_file_says_that_the_list_was_lost() {
        let folder = Folder::new("prefs-lost");
        let path = folder.0.join("preferences.json");
        fs::write(&path, r#"{"protected": ["~/keep"], "language": "#).unwrap();
        let edits: [Edit; 1] = [Box::new(|prefs| prefs.language = Language::En)];

        assert!(edit(&path, &edits).unwrap().protection_lost);
        assert!(load(&path).unwrap().protection_lost);
        let kept = fs::read_to_string(damaged_path(&path)).unwrap();
        assert!(kept.contains("~/keep"));
        assert!(edit(&path, &edits).unwrap().protection_lost);
    }

    #[test]
    fn a_bad_value_falls_back_and_keeps_the_rest() {
        let folder = Folder::new("prefs-lenient");
        let path = folder.0.join("preferences.json");
        fs::write(
            &path,
            r#"{"language": 42, "last_folder": [], "growth": {"minimum": "big"}, "daily": {"asked": true}, "selected_theme": "nord", "font_size": "huge", "unknown": true}"#,
        )
        .unwrap();

        let prefs = load(&path).unwrap();

        assert_eq!(prefs.language, Language::Auto);
        assert_eq!(prefs.standard.selected_theme, "nord");
        assert_eq!(prefs.standard.font_size, FontSize::Default);
        assert_eq!(prefs.growth, Growth::default());
        // What a later version adds to a part does not undo the rest of it.
        assert!(prefs.daily.asked && prefs.daily.warns);
    }

    /// The folders would be read again without a word.
    #[test]
    fn a_damaged_list_of_folders_to_leave_out_is_told() {
        let folder = Folder::new("prefs-left-out");
        let path = folder.0.join("preferences.json");
        let written = |list: &str| {
            fs::write(
                &path,
                format!(r#"{{"protected": ["~/keep"], "left_out": {list}}}"#),
            )
            .unwrap();
            load(&path).unwrap()
        };
        let films = r#"{"path": "/home/ada/Films", "size": 12}"#;
        assert!(!written(&format!("[{films}]")).left_out_lost);
        assert!(!written(r#"[{"path": "/a", "size": "big"}]"#).left_out_lost);
        for (list, kept) in [
            (format!("[{films}, 7]"), 1),
            (r#""/home/ada/Films""#.to_string(), 0),
        ] {
            let prefs = written(&list);
            assert!(prefs.left_out_lost, "{list}");
            assert_eq!(prefs.left_out.len(), kept);
            assert_eq!(prefs.protected, ["~/keep"]);
        }
        // Whatever the next change is, and until the user says so.
        edit(&path, &[Box::new(|prefs| prefs.language = Language::En)]).unwrap();
        assert!(load(&path).unwrap().left_out_lost);
    }

    /// The file of 0.1.0 has none of the keys that came later.
    #[test]
    fn a_file_of_0_1_0_keeps_everything() {
        let folder = Folder::new("prefs-old");
        let path = folder.0.join("preferences.json");
        fs::write(
            &path,
            r#"{"language": "fr", "protected": ["~/keep"], "protection_lost": false, "last_folder": "/mnt/Games"}"#,
        )
        .unwrap();
        let prefs = load(&path).unwrap();
        assert_eq!(prefs.protected, ["~/keep"]);
        assert_eq!(prefs.last_folder, Some("/mnt/Games".into()));
        assert_eq!(prefs.growth, Growth::default());
        assert!(!prefs.daily.asked && prefs.daily.places.is_empty());
    }

    /// Without its list, Gigas would offer what the user wanted to keep.
    #[test]
    fn a_damaged_list_of_protected_folders_is_an_error() {
        let folder = Folder::new("prefs-protected");
        let path = folder.0.join("preferences.json");
        fs::write(&path, r#"{"protected": "~/keep"}"#).unwrap();

        assert!(load(&path).is_err());
    }

    #[test]
    fn files_sit_in_the_colony_layout() {
        let program = Path::new("Colony").join(NAME);
        let log = concat!(env!("CARGO_PKG_NAME"), ".log");

        assert!(
            file_path()
                .unwrap()
                .ends_with(program.join("preferences").join("preferences.json"))
        );
        let file = crate::logging::file_path().unwrap();
        assert!(file.ends_with(program.join(log)));
    }
}
