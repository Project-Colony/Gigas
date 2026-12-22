//! One analysis from start to end: the scan, the caches in it, and the growth
//! since the one before.

use super::background;
use super::bin::{Guard, Kept};
use super::caches::{self, Cache};
use super::history::History;
use super::places;
use super::problem::Problem;
use super::scan::{self, Progress, Request, Scan, ScanError};
use super::storage::Held;
use crate::i18n::{t, t_with};
use iced::futures::Stream;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone)]
pub enum Event {
    Progress(Progress),
    Finished(Arc<Report>),
    Failed(ScanError),
}

/// Everything an analysis found.
#[derive(Debug, Clone)]
pub struct Report {
    pub request: Request,
    /// When it ended, in seconds since 1970.
    pub date: i64,
    pub scan: Scan,
    pub caches: Vec<Cache>,
    pub kept: Kept,
    pub history: History,
    /// The sentence to show when the history could not be read or saved.
    pub history_problem: Option<String>,
}

/// Starts an analysis on its own thread. `history` is the folder that keeps
/// the past sizes. The stream ends after `Finished` or `Failed`.
pub fn start(
    request: Request,
    guard: Guard,
    history: PathBuf,
    cancelled: Arc<AtomicBool>,
) -> impl Stream<Item = Event> {
    background::run(move |send| {
        let result = analyse(request, &guard, &history, &cancelled, |progress| {
            send(Event::Progress(progress));
        });
        send(match result {
            Ok(report) => Event::Finished(Arc::new(report)),
            Err(error) => Event::Failed(error),
        });
    })
}

fn analyse(
    request: Request,
    guard: &Guard,
    history: &Path,
    cancelled: &AtomicBool,
    report: impl FnMut(Progress),
) -> Result<Report, ScanError> {
    let request = real(request)?;
    let scan = scan::scan(&request, cancelled, report)?;
    let caches = caches::find(&scan, &guard.places, &guard.protection);
    let kept = Kept::new(&scan, &guard.places);
    let date = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_secs().cast_signed());

    let file = History::new(&request).file(history);
    // From the reading to the writing, so that a second window adds to it.
    let held = Held::new(&file);
    let (mut past, mut problem) = match History::load(history, &request) {
        Ok(past) => (past, None),
        Err(error) => (History::new(&request), Some(("history_unreadable", error))),
    };
    past.record(&scan.tree, date);
    // A file that cannot be read stays as it is.
    if problem.is_none()
        && let Err(error) = held.and_then(|held| past.save(&held))
    {
        problem = Some(("history_not_saved", error));
    }

    Ok(Report {
        history_problem: problem.map(|(key, error)| {
            tracing::warn!("history in {}: {error}", file.display());
            t_with(
                key,
                &[
                    ("path", &file.display().to_string()),
                    ("error", &Problem::from(&error).message()),
                ],
            )
        }),
        request,
        date,
        scan,
        caches,
        kept,
        history: past,
    })
}

/// The request with its paths as the system knows them. The user may start
/// from a link; below the start, none is followed.
fn real(request: Request) -> Result<Request, ScanError> {
    let unreadable = |error: std::io::Error| ScanError::Root(error.into());
    let root = places::real(&request.root).map_err(unreadable)?;
    if !root.metadata().map_err(unreadable)?.is_dir() {
        return Err(ScanError::NotAFolder);
    }
    Ok(Request {
        root,
        enter: request
            .enter
            .into_iter()
            .filter_map(|path| places::real(&path).ok())
            .collect(),
    })
}

impl ScanError {
    /// The sentence to show, in the active language.
    pub fn message(&self) -> String {
        match self {
            Self::Cancelled => t("scan_cancelled").to_string(),
            Self::NotAFolder => t("scan_not_a_folder").to_string(),
            Self::Root(problem) => t_with("scan_root_unreadable", &[("error", &problem.message())]),
            Self::Stopped(problem) => t_with("scan_stopped", &[("error", &problem.message())]),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::history::Change;
    use crate::engine::places::Places;
    use crate::engine::protection::Protection;
    use crate::engine::scan::tests::write;
    use crate::preferences::tests::Folder;
    use iced::futures::{StreamExt, executor};
    use std::fs;

    const MIB: usize = 1024 * 1024;

    fn run(root: &Path, history: &Path, cancelled: bool) -> Vec<Event> {
        let places = Places::below(root);
        let guard = Guard {
            protection: Protection::new(&places, &[]),
            places,
        };
        let cancelled = Arc::new(AtomicBool::new(cancelled));
        executor::block_on(start(Request::folder(root), guard, history.into(), cancelled).collect())
    }

    fn report(events: &[Event]) -> Arc<Report> {
        match events {
            [Event::Progress(_), .., Event::Finished(report)] => Arc::clone(report),
            other => panic!("no report in {other:?}"),
        }
    }

    #[test]
    fn a_second_analysis_shows_what_has_grown() {
        let folder = Folder::new("analysis-growth");
        let (home, history) = (folder.0.join("home"), folder.0.join("history"));
        write(&home.join("a/one"), 110 * MIB);
        let first = report(&run(&home, &history, false));
        assert_eq!(first.history_problem, None);

        write(&home.join("a/two"), 20 * MIB);
        let second = report(&run(&home, &history, false));
        let tree = &second.scan.tree;
        // The report has the real path: macOS keeps its temporary folders
        // behind a link.
        let path = second.request.root.join("a");
        let size = tree.node(tree.find(&path).unwrap()).size;
        let change = second.history.change(&path, size).unwrap();
        assert!(matches!(change, Change::Grown(by) if by >= 20 * MIB as u64));
        assert_eq!(second.history.points(&path).len(), 2);
    }

    #[test]
    fn a_damaged_history_is_reported_and_kept() {
        let folder = Folder::new("analysis-damaged");
        let (home, history) = (folder.0.join("home"), folder.0.join("history"));
        write(&home.join("a"), 10);
        run(&home, &history, false);
        // Next to its lock.
        let file = fs::read_dir(&history)
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .find(|path| path.extension().is_some_and(|end| end == "json"))
            .unwrap();
        fs::write(&file, "{").unwrap();

        let problem = report(&run(&home, &history, false)).history_problem.clone();
        assert!(problem.unwrap().contains(&file.display().to_string()));
        assert_eq!(fs::read(&file).unwrap(), b"{");
    }

    #[test]
    fn an_analysis_that_cannot_end_says_why_and_records_nothing() {
        let folder = Folder::new("analysis-failed");
        let history = folder.0.join("history");
        write(&folder.0.join("file"), 10);
        let error = |events: Vec<Event>| match events.as_slice() {
            [Event::Failed(error)] => error.clone(),
            other => panic!("no failure in {other:?}"),
        };

        assert_eq!(error(run(&folder.0, &history, true)), ScanError::Cancelled);
        let file = error(run(&folder.0.join("file"), &history, false));
        assert_eq!(file, ScanError::NotAFolder);
        let missing = error(run(&folder.0.join("nowhere"), &history, false));
        assert!(matches!(missing, ScanError::Root(_)));
        for error in [
            file,
            missing,
            ScanError::Cancelled,
            ScanError::Stopped(Problem::DiskAway),
        ] {
            assert!(error.message().contains(' '));
        }
        assert!(!history.exists());
    }
}
