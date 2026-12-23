//! The command line. No command moves or deletes anything, and only `measure`,
//! which the timer starts, adds to the history.

mod growth;
mod measure;
mod output;
mod scan;
mod status;

pub use scan::request_for;
pub use status::{daily_state, last_run};

use crate::engine::calendar;
use crate::engine::history::History;
use crate::i18n::{self, t, t_with};
use crate::preferences::{self, Prefs};
use crate::{NAME, wording};
use output::Said;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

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
        Command::Measure => return Answer::Done(measure::run().into()),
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
    with_data(|data| {
        let histories = crate::engine::history::every_history(&data.join("history"));
        growth::run(nearest(histories, &path).as_ref(), &path, since, json)
    })
}

/// The history that tells the most about a folder: the one of the folder, or of
/// the nearest place around it. One with a single analysis has nothing to
/// compare. When a place was analysed with and without its other disks, the one
/// that was added to last.
fn nearest(histories: Vec<History>, path: &Path) -> Option<History> {
    let around = histories
        .into_iter()
        .filter(|history| path.starts_with(history.root()));
    around.max_by_key(|history| {
        let columns = history.columns();
        let depth = history.root().components().count();
        let last = columns.last().map(|column| column.date);
        (columns.len() > 1, depth, last)
    })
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
    fn a_folder_has_the_history_of_the_nearest_place_around_it() {
        use crate::engine::history::{Author, Missing, tests::nested};
        use crate::engine::scan::Request;
        let history = |root: &str, analyses: i64| {
            let mut history = History::new(&Request::folder(root));
            for day in 0..analyses {
                let missing = Missing::default();
                history.record(&nested(&[]), day * 86_400, Author::Window, missing);
            }
            history
        };
        let of = |path: &str| {
            let all = vec![
                history("/", 3),
                history("/home/ada", 2),
                history("/home/ada/.cache", 1),
                history("/home/ad", 9),
            ];
            nearest(all, Path::new(path)).unwrap().root().to_path_buf()
        };
        assert_eq!(of("/home/ada"), Path::new("/home/ada"));
        assert_eq!(of("/home/ada/.cache/uv"), Path::new("/home/ada"));
        assert_eq!(of("/var"), Path::new("/"));
        let far = vec![history("/home/ada", 2)];
        assert!(nearest(far, Path::new("/var")).is_none());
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
