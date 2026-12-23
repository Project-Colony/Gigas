//! The file of a history, and what happens when two programs want it, or when it
//! cannot be read.

use super::{Author, Column, History, Missing, Series};
use crate::engine::calendar;
use crate::engine::problem::Problem;
use crate::engine::scan::{Request, Scan};
use crate::engine::storage::{Held, create_private, stored_path, stored_paths};
use crate::i18n::{t, t_with};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs::{self, File, TryLockError};
use std::io;
use std::path::{Path, PathBuf};

/// The number of the way the file is written. 0.1.0 wrote none.
const FORMAT: u32 = 2;

#[derive(Serialize, Deserialize)]
struct Stored {
    #[serde(default)]
    format: u32,
    #[serde(with = "stored_path")]
    root: PathBuf,
    #[serde(with = "stored_paths")]
    enter: Vec<PathBuf>,
    #[serde(default)]
    columns: Vec<Column>,
    folders: Vec<StoredSeries>,
    /// Of 0.1.0, in the place of `columns`.
    #[serde(default, skip_serializing)]
    dates: Vec<i64>,
}

#[derive(Serialize, Deserialize)]
struct StoredSeries {
    #[serde(with = "stored_path")]
    path: PathBuf,
    /// Pairs of a column and the size from there on.
    #[serde(default)]
    points: Vec<(u32, Option<u64>)>,
    /// Of 0.1.0, in the place of `points`: one per column, `None` for a folder
    /// that was too small.
    #[serde(default, skip_serializing)]
    sizes: Vec<Option<u64>>,
}

#[derive(Debug)]
pub enum LoadError {
    Damaged,
    /// A later version of Gigas wrote it.
    Newer,
    Io(io::Error),
}

impl LoadError {
    fn problem(&self) -> Problem {
        match self {
            Self::Damaged | Self::Newer => Problem::Damaged,
            Self::Io(error) => error.into(),
        }
    }
}

/// What went wrong with the file, whose path is given.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Trouble {
    /// It could not be understood. It has this name now, and a new one started.
    Restarted(PathBuf),
    Newer(PathBuf),
    Unreadable(PathBuf, Problem),
    NotSaved(PathBuf, Problem),
}

impl Trouble {
    /// The sentence to show, in the active language.
    pub fn message(&self) -> String {
        let with = |key, path: &Path, problem: Option<&Problem>| {
            let error = problem.map_or(String::new(), Problem::message);
            t_with(
                key,
                &[("path", &path.display().to_string()), ("error", &error)],
            )
        };
        match self {
            Self::Restarted(path) => with("history_restarted", path, None),
            Self::Newer(_) => t("history_newer").to_string(),
            Self::Unreadable(path, problem) => with("history_unreadable", path, Some(problem)),
            Self::NotSaved(path, problem) => with("history_not_saved", path, Some(problem)),
        }
    }
}

impl History {
    /// The history of the place that `request` analyses. No file is an empty one.
    pub fn load(folder: &Path, request: &Request) -> Result<Self, LoadError> {
        let new = Self::new(request);
        let saved = match fs::read(new.file(folder)) {
            Ok(json) => Self::parse(&json)?,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(new),
            Err(error) => return Err(LoadError::Io(error)),
        };
        if saved.root != new.root || saved.enter != new.enter {
            return Err(LoadError::Damaged);
        }
        Ok(saved)
    }

    fn parse(json: &[u8]) -> Result<Self, LoadError> {
        #[derive(Deserialize)]
        struct Head {
            #[serde(default)]
            format: u32,
        }
        let stored: Stored = serde_json::from_slice(json).map_err(|error| {
            // Another version may write other things under the same names.
            match serde_json::from_slice(json) {
                Ok(Head { format }) if format > FORMAT => LoadError::Newer,
                _ => {
                    tracing::warn!("history: {error}");
                    LoadError::Damaged
                }
            }
        })?;
        if stored.format > FORMAT {
            return Err(LoadError::Newer);
        }
        let columns = if stored.format < FORMAT {
            let old = stored.dates.iter().map(|date| Column {
                date: *date,
                by: Author::Window,
                missing: None,
            });
            old.collect()
        } else {
            stored.columns
        };
        let mut history = Self {
            root: stored.root,
            enter: stored.enter,
            folders: stored
                .folders
                .into_iter()
                .filter_map(|series| series.checked(columns.len()))
                .collect(),
            columns,
            places: HashMap::new(),
            bins: Vec::new(),
        };
        history.index();
        Ok(history)
    }

    /// `held` is [`History::file`].
    pub(super) fn save(&self, held: &Held) -> io::Result<()> {
        let folders = self.folders.iter().map(|series| StoredSeries {
            path: series.path.clone(),
            points: series.sizes.clone(),
            sizes: Vec::new(),
        });
        let stored = Stored {
            format: FORMAT,
            root: self.root.clone(),
            enter: self.enter.clone(),
            columns: self.columns.clone(),
            folders: folders.collect(),
            dates: Vec::new(),
        };
        held.replace(&serde_json::to_vec(&stored)?)
    }

    /// The file that keeps it in `folder`.
    pub fn file(&self, folder: &Path) -> PathBuf {
        let paths = std::iter::once(&self.root).chain(&self.enter);
        let mut sum = 0xcbf2_9ce4_8422_2325_u64;
        // FNV-1a: the standard library's hash may change with its version.
        for path in paths {
            for byte in path.as_os_str().as_encoded_bytes().iter().chain(&[0]) {
                sum = (sum ^ u64::from(*byte)).wrapping_mul(0x0100_0000_01b3);
            }
        }
        folder.join(format!("{sum:016x}.json"))
    }
}

impl StoredSeries {
    /// `None` when it does not agree with the number of columns.
    fn checked(self, columns: usize) -> Option<Series> {
        let mut series = Series {
            path: self.path,
            sizes: self.points,
        };
        if !self.sizes.is_empty() {
            if self.sizes.len() != columns {
                return None;
            }
            for (column, size) in self.sizes.into_iter().enumerate() {
                series.push(column, size);
            }
        }
        let is_in_order = series.sizes.is_sorted_by(|(a, _), (b, _)| a < b);
        let is_inside = series
            .sizes
            .last()
            .is_some_and(|(column, _)| (*column as usize) < columns);
        (is_in_order && is_inside).then_some(series)
    }
}

/// Adds an analysis to the history in `folder`, and gives it as it then is. The
/// file is held from the reading to the writing, so that what another window or
/// the daily measure adds at the same time is not lost. Nothing is added unless
/// `is_wanted` says so of the history that is there.
pub fn add(
    folder: &Path,
    request: &Request,
    scan: &Scan,
    (date, by): (i64, Author),
    is_wanted: impl FnOnce(&History) -> bool,
) -> (Option<History>, Option<Trouble>) {
    let new = History::new(request);
    let file = new.file(folder);
    let held = Held::new(&file);
    let mut trouble = None;
    let mut can_save = true;
    let mut history = History::load(folder, request).unwrap_or_else(|error| {
        let moved = match (&error, &held) {
            (LoadError::Damaged, Ok(_)) => put_away(&file),
            _ => Err(io::ErrorKind::Other.into()),
        };
        trouble = Some(match (moved, error) {
            (Ok(away), _) => Trouble::Restarted(away),
            (Err(_), error) => {
                can_save = false;
                match error {
                    LoadError::Newer => Trouble::Newer(file.clone()),
                    error => Trouble::Unreadable(file.clone(), error.problem()),
                }
            }
        });
        new
    });
    if !is_wanted(&history) {
        return (None, trouble);
    }
    history.record(&scan.tree, date, by, Missing::of(request, scan));
    if can_save && let Err(error) = held.and_then(|held| history.save(&held)) {
        trouble = Some(Trouble::NotSaved(file, error.into()));
    }
    if let Some(trouble) = &trouble {
        tracing::warn!("history: {trouble:?}");
    }
    (Some(history), trouble)
}

/// Gives a file that nobody understands another name, with the day it was last
/// written.
fn put_away(file: &Path) -> io::Result<PathBuf> {
    let written = fs::metadata(file)?.modified()?;
    let written = written
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |since| since.as_secs().cast_signed());
    let day = calendar::date(written).map_or(String::new(), |day| day.to_string());
    let names = (1..1000).map(|number| match number {
        1 => format!("damaged-{day}.json"),
        _ => format!("damaged-{day}-{number}.json"),
    });
    let away = names
        .map(|name| file.with_extension(name))
        .find(|away| !away.exists())
        .ok_or(io::ErrorKind::AlreadyExists)?;
    fs::rename(file, &away)?;
    Ok(away)
}

/// Every history in `folder` that can be read. Nothing is written.
pub fn every_history(folder: &Path) -> Vec<History> {
    let files = fs::read_dir(folder).into_iter().flatten().flatten();
    let mut histories: Vec<_> = files
        .map(|entry| entry.path())
        .filter(|path| {
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            // Not those that were put away.
            path.extension().is_some_and(|end| end == "json") && !name.contains(".damaged-")
        })
        .filter_map(|path| History::parse(&fs::read(path).ok()?).ok())
        .collect();
    histories.sort_by(|a, b| (&a.root, &a.enter).cmp(&(&b.root, &b.enter)));
    histories
}

const ANALYSING: &str = "analysing.lock";

/// Says that a window analyses, as long as the answer lives. Several windows can
/// say it together.
pub fn say_analysing(folder: &Path) -> io::Result<File> {
    fs::create_dir_all(folder)?;
    let file = create_private(&folder.join(ANALYSING))?;
    file.lock_shared()?;
    Ok(file)
}

/// Whether a window analyses now.
pub fn is_analysing(folder: &Path) -> bool {
    File::open(folder.join(ANALYSING))
        .is_ok_and(|file| matches!(file.try_lock(), Err(TryLockError::WouldBlock)))
}
