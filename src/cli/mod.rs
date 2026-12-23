//! The command line. No command moves or deletes anything, and only `measure`,
//! which the timer starts, adds to the history.

mod growth;
mod output;
mod scan;
mod status;

pub use scan::request_for;
pub use status::{daily_state, last_run};

use crate::engine::history::History;
use crate::engine::measure::{self, Log, Outcome};
use crate::engine::{calendar, warning};
use crate::i18n::{self, t, t_with};
use crate::preferences::{self, Prefs};
use crate::{NAME, logging, wording};
use output::Said;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Instant;

/// Exactly `<binary> X.Y.Z`: the release workflow smoke-tests it.
pub const VERSION_LINE: &str = concat!(env!("CARGO_PKG_NAME"), " ", env!("CARGO_PKG_VERSION"));

/// The number of the way the JSON is written. A key that is added does not
/// change it.
const JSON_VERSION: u32 = 1;

/// How a command ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum End {
    Done = 0,
    Failed = 1,
    WrongUse = 2,
    /// Done, without the folders that could not be read.
    Partly = 3,
}

/// What the window shows first.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Opening {
    /// The place to analyse.
    pub path: PathBuf,
    /// The folder of it to go to.
    pub show: Option<PathBuf>,
}

#[derive(Debug, PartialEq)]
enum Command {
    Window(Option<Opening>),
    Scan {
        path: PathBuf,
        json: bool,
    },
    Growth {
        /// The home folder without one.
        path: Option<PathBuf>,
        /// As it was written.
        since: Option<String>,
        json: bool,
    },
    Status {
        json: bool,
    },
    Measure,
    Version,
    Help,
    /// Why it makes no sense.
    Wrong(String),
}

pub enum Answer {
    Window(Option<Opening>),
    Done(ExitCode),
}

/// What may follow a command.
#[derive(Default)]
struct Rest {
    paths: Vec<PathBuf>,
    json: bool,
    since: Option<String>,
    show: Option<PathBuf>,
}

fn parse(arguments: impl Iterator<Item = OsString>) -> Command {
    let mut arguments = arguments.peekable();
    let command = arguments
        .next_if(|first| {
            ["scan", "growth", "status", "measure"]
                .iter()
                .any(|name| first == name)
        })
        .map(|name| name.to_string_lossy().into_owned());
    let command = command.as_deref().unwrap_or("window");

    let mut rest = Rest::default();
    let mut options_end = false;
    while let Some(argument) = arguments.next() {
        let unknown = |argument: &OsString| {
            let argument = wording::visible(argument);
            Command::Wrong(t_with("unknown_argument", &[("arg", &argument)]))
        };
        let missing =
            |option: &str| Command::Wrong(t_with("option_needs_value", &[("option", option)]));
        let is_option = argument.as_encoded_bytes().starts_with(b"-") && !options_end;
        match (argument.to_str().filter(|_| is_option), command) {
            (Some("--"), _) => options_end = true,
            (Some("-h" | "--help"), _) => return Command::Help,
            (Some("-V" | "--version"), "window") => return Command::Version,
            (Some("--json"), "scan" | "growth" | "status") => rest.json = true,
            (Some("--since"), "growth") => match arguments.next() {
                Some(since) => rest.since = Some(since.to_string_lossy().into_owned()),
                None => return missing("--since"),
            },
            (Some("--show"), "window") => match arguments.next() {
                Some(folder) => rest.show = Some(folder.into()),
                None => return missing("--show"),
            },
            _ if is_option || argument.is_empty() => return unknown(&argument),
            _ => {
                let most = usize::from(["scan", "growth", "window"].contains(&command));
                if rest.paths.len() == most {
                    return unknown(&argument);
                }
                rest.paths.push(argument.into());
            }
        }
    }
    let path = rest.paths.pop();
    match (command, path) {
        ("scan", Some(path)) => Command::Scan {
            path,
            json: rest.json,
        },
        ("scan", None) => Command::Wrong(t("scan_needs_folder").to_string()),
        ("growth", path) => Command::Growth {
            path,
            since: rest.since,
            json: rest.json,
        },
        ("status", _) => Command::Status { json: rest.json },
        ("measure", _) => Command::Measure,
        (_, Some(path)) => Command::Window(Some(Opening {
            path,
            show: rest.show,
        })),
        (_, None) if rest.show.is_some() => {
            Command::Wrong(t_with("option_needs_folder", &[("option", "--show")]))
        }
        (_, None) => Command::Window(None),
    }
}

fn usage() -> String {
    t_with("usage", &[("bin", env!("CARGO_PKG_NAME")), ("name", NAME)])
}

/// Does what the arguments ask, unless they ask for the window.
pub fn answer(arguments: impl Iterator<Item = OsString>) -> Answer {
    let command = parse(arguments);
    #[cfg(windows)]
    if !matches!(command, Command::Window(_)) {
        attach_parent_console();
    }
    let said = match command {
        Command::Window(None) => return Answer::Window(None),
        Command::Window(Some(Opening { path, show })) => {
            // The current folder is not the one of the window later.
            let whole = |path: PathBuf| std::path::absolute(&path).unwrap_or(path);
            let path = whole(path);
            if path.is_dir() {
                return Answer::Window(Some(Opening {
                    path,
                    show: show.map(whole),
                }));
            }
            not_a_folder(&path)
        }
        Command::Scan { path, json } => scan::run(&path, &preferences(), json),
        Command::Growth { path, since, json } => growth_of(path, since.as_deref(), json),
        Command::Status { json } => with_data(|data| status::run(data, &preferences(), json)),
        Command::Measure => return Answer::Done(measure().into()),
        Command::Version => Said::done(VERSION_LINE),
        Command::Help => Said::done(format!("{VERSION_LINE}\n\n{}", usage())),
        Command::Wrong(why) => Said::error(End::WrongUse, format!("{why}\n\n{}", usage())),
    };
    Answer::Done(said.print().into())
}

impl From<End> for ExitCode {
    fn from(end: End) -> Self {
        Self::from(end as u8)
    }
}

fn not_a_folder(path: &Path) -> Said {
    let path = wording::visible(path);
    Said::error(
        End::WrongUse,
        t_with("path_not_a_folder", &[("path", &path)]),
    )
}

/// The language and the lists of Preferences, or the defaults without a word:
/// the window is the one that tells about a damaged file.
fn preferences() -> Prefs {
    let prefs = preferences::file_path().and_then(|path| preferences::load(&path).ok());
    let prefs = prefs.unwrap_or_default();
    i18n::set_locale(prefs.language.locale());
    prefs
}

fn data() -> Option<PathBuf> {
    colony_ui::paths::locate::data_dir(NAME).ok()
}

fn with_data(command: impl FnOnce(&Path) -> Said) -> Said {
    match data() {
        Some(data) => command(&data),
        None => Said::error(End::Failed, t("no_home").to_string()),
    }
}

fn growth_of(path: Option<PathBuf>, since: Option<&str>, json: bool) -> Said {
    preferences();
    let now = wording::now();
    let Some(since) = calendar::since(since.unwrap_or("7d"), now) else {
        let why = t_with("wrong_since", &[("since", since.unwrap_or_default())]);
        return Said::error(End::WrongUse, why);
    };
    let Some(path) = path.or_else(dirs::home_dir) else {
        return Said::error(End::Failed, t("no_home").to_string());
    };
    let path = crate::engine::places::real(&path).unwrap_or(path);
    with_data(|data| growth::run(&latest_of(data, &path), &path, since, json))
}

/// The history of a place. When it was analysed with and without its other
/// disks, the one that was added to last.
fn latest_of(data: &Path, root: &Path) -> Option<History> {
    crate::engine::history::every_history(&data.join("history"))
        .into_iter()
        .filter(|history| history.root() == root)
        .max_by_key(|history| history.columns().last().map(|column| column.date))
}

/// What the timer starts.
fn measure() -> End {
    logging::init_without_a_file();
    let Some(path) = preferences::file_path() else {
        tracing::error!("{}", t("no_home"));
        return End::Failed;
    };
    let prefs = match preferences::load(&path) {
        Ok(prefs) => prefs,
        // The folders to leave out would be read.
        Err(problem) => {
            tracing::error!("{}: {}", path.display(), problem.message());
            return End::Failed;
        }
    };
    i18n::set_locale(prefs.language.locale());
    let Some(data) = data() else {
        tracing::error!("{}", t("no_home"));
        return End::Failed;
    };
    if prefs.daily.places.is_empty() {
        tracing::info!("no place is measured");
        return End::Done;
    }

    let (now, started) = (wording::now(), Instant::now());
    let left_out: Vec<_> = prefs.left_out_paths().collect();
    let outcomes = measure::all(&prefs.daily.places, &left_out, &data, now);
    for (place, outcome) in &outcomes {
        tracing::info!("{}: {outcome:?}", place.display());
    }
    let mut log = Log::load(&data);
    measure::write_down(&mut log, &outcomes, now, started);
    let news: Vec<_> = outcomes
        .into_iter()
        .filter_map(|(_, outcome)| match outcome {
            Outcome::Measured(news, _) => Some(news),
            _ => None,
        })
        .collect();
    let warning = warning::decide(&news, prefs.daily.least_free, log.warned, now);
    let warning = warning.filter(|_| prefs.daily.warns);
    if warning.is_some() {
        log.warned = Some(now);
    }
    // Before the notification, which waits for its button.
    if let Err(error) = log.save(&data) {
        tracing::warn!("cannot write down what the measure did: {error}");
    }
    if let Some(warning) = warning {
        #[cfg(target_os = "linux")]
        if let Err(error) = crate::engine::notification::show(&warning) {
            tracing::warn!("no notification: {error}");
        }
        #[cfg(not(target_os = "linux"))]
        tracing::warn!(
            "{}: {} ({}, {:?})",
            warning.title,
            warning.body,
            warning.place.display(),
            warning.folder
        );
    }
    let has_failed = log
        .last
        .is_some_and(|last| last.date == now && !last.failed.is_empty());
    if has_failed { End::Failed } else { End::Done }
}

/// A windowed build starts with no console, so the text of `--version`,
/// `--help` or an error would show nowhere even when a terminal started it.
/// This borrows that terminal's console. Output redirected to a file or a pipe
/// still goes there. Not for a normal launch: a process attached to a console
/// ends with it.
#[cfg(windows)]
fn attach_parent_console() {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn AttachConsole(process_id: u32) -> i32;
    }
    const ATTACH_PARENT_PROCESS: u32 = u32::MAX;

    // SAFETY: AttachConsole takes a process ID and touches nothing in this
    // process's memory. Its only failure, no console to attach to, is ignored
    // on purpose.
    unsafe {
        AttachConsole(ATTACH_PARENT_PROCESS);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn command(line: &str) -> Command {
        parse(line.split_whitespace().map(OsString::from))
    }

    #[test]
    fn each_command_takes_its_own_options_only() {
        assert_eq!(command(""), Command::Window(None));
        assert_eq!(command("--version"), Command::Version);
        assert_eq!(command("-V"), Command::Version);
        assert_eq!(command("--help"), Command::Help);
        assert_eq!(command("scan -h"), Command::Help);
        assert_eq!(command("measure"), Command::Measure);
        assert_eq!(command("status --json"), Command::Status { json: true });
        assert_eq!(
            command("scan --json /mnt"),
            Command::Scan {
                path: "/mnt".into(),
                json: true
            }
        );
        assert_eq!(
            command("growth --since 7d"),
            Command::Growth {
                path: None,
                since: Some("7d".into()),
                json: false
            }
        );
        let opening = |path: &str, show: Option<&str>| {
            Command::Window(Some(Opening {
                path: path.into(),
                show: show.map(Into::into),
            }))
        };
        assert_eq!(command("/mnt"), opening("/mnt", None));
        assert_eq!(
            command("/mnt --show /mnt/a"),
            opening("/mnt", Some("/mnt/a"))
        );
        assert_eq!(command("-- -odd"), opening("-odd", None));
        assert_eq!(command("./scan"), opening("./scan", None));

        for wrong in [
            "--nope",
            "scan",
            "scan a b",
            "scan --since 7d a",
            "scan --version",
            "growth --since",
            "status here",
            "measure --json",
            "a b",
            "--show a",
            "a --show",
            "a --json",
        ] {
            assert!(matches!(command(wrong), Command::Wrong(_)), "{wrong}");
        }
        let empty = parse(std::iter::once(OsString::new()));
        assert!(matches!(empty, Command::Wrong(_)));
    }
}
