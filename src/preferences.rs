//! What the user chose in Preferences, and where it is kept. The page is in
//! `src/screens/preferences.rs`.

use crate::NAME;
use crate::engine::storage;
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
    /// The last folder that was picked for an analysis.
    #[serde(default, deserialize_with = "lenient")]
    pub last_folder: Option<PathBuf>,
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
            last_folder: None,
        }
    }
}

impl Prefs {
    /// Puts every preference into effect: theme, accent, both text sizes,
    /// fonts, motion, then the language.
    pub fn apply(&self) {
        self.standard.apply();
        i18n::set_locale(self.language.locale());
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
pub fn load(path: &Path) -> Result<Prefs, String> {
    match fs::read_to_string(path) {
        Ok(json) => serde_json::from_str(&json).map_err(|error| error.to_string()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Prefs::default()),
        Err(error) => Err(error.to_string()),
    }
}

/// Saves `prefs` to `path`, never leaving a truncated file.
pub fn save(path: &Path, prefs: &Prefs) -> io::Result<()> {
    storage::replace(path, &serde_json::to_vec_pretty(prefs)?)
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
        prefs
    }

    #[test]
    fn preferences_round_trip_and_leave_no_temporary_file() {
        let folder = Folder::new("prefs-round-trip");
        let path = folder.0.join("preferences").join("preferences.json");

        assert_eq!(load(&path), Ok(Prefs::default()), "no file is the defaults");
        save(&path, &Prefs::default()).unwrap();
        save(&path, &custom()).unwrap();

        assert_eq!(load(&path), Ok(custom()));
        let files: Vec<_> = fs::read_dir(path.parent().unwrap())
            .unwrap()
            .map(|entry| entry.unwrap().file_name())
            .collect();
        assert_eq!(files, ["preferences.json"]);
    }

    #[test]
    fn a_corrupt_file_is_an_error_and_is_kept() {
        let folder = Folder::new("prefs-corrupt");
        let path = folder.0.join("preferences.json");
        fs::write(&path, "{ not json").unwrap();

        assert!(load(&path).is_err());
        assert_eq!(fs::read_to_string(&path).unwrap(), "{ not json");
    }

    #[test]
    fn a_bad_value_falls_back_and_keeps_the_rest() {
        let folder = Folder::new("prefs-lenient");
        let path = folder.0.join("preferences.json");
        fs::write(
            &path,
            r#"{"language": 42, "last_folder": [], "selected_theme": "nord", "font_size": "huge", "unknown": true}"#,
        )
        .unwrap();

        let prefs = load(&path).unwrap();

        assert_eq!(prefs.language, Language::Auto);
        assert_eq!(prefs.standard.selected_theme, "nord");
        assert_eq!(prefs.standard.font_size, FontSize::Default);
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
