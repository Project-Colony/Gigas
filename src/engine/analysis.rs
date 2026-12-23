//! One analysis from start to end: the scan, the caches in it, and the growth
//! since the one before.

use super::background;
use super::bin::{Guard, Kept};
use super::caches::{self, Cache};
use super::history::{self, Author, History};
use super::scan::{self, Progress, Request, Scan, ScanError};
use crate::i18n::{t, t_with};
use crate::wording;
use iced::futures::Stream;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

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
    /// The sentence to show when something went wrong with the history.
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
    let request = request.real()?;
    // The daily measure leaves the disk to the window meanwhile.
    let _turn = history::say_analysing(history);
    let scan = scan::scan(&request, cancelled, report)?;
    let caches = caches::find(&scan, &guard.places, &guard.protection);
    let kept = Kept::new(&scan, &guard.places);
    let date = wording::now();
    let by = (date, Author::Window);
    let (past, trouble) = history::add(history, &request, &scan, by, |_| true);
    Ok(Report {
        history: past.unwrap_or_else(|| History::new(&request)),
        history_problem: trouble.map(|trouble| trouble.message()),
        request,
        date,
        scan,
        caches,
        kept,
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
    use crate::engine::history::{Change, Missing};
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
        let since = second.history.baseline(&Missing::default()).unwrap();
        let change = second.history.change(&path, size, &since).unwrap();
        assert!(matches!(change, Change::Grown(by) if by >= 20 * MIB as u64));
        assert_eq!(second.history.points(&path).len(), 2);
    }

    #[test]
    fn a_damaged_history_is_reported_and_put_away() {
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

        let again = report(&run(&home, &history, false));
        let problem = again.history_problem.clone().unwrap();
        let start = file.with_extension("damaged-").display().to_string();
        assert!(problem.contains(&start), "{problem}");
        assert_eq!(again.history.columns().len(), 1, "a new one started");
        assert_ne!(fs::read(&file).unwrap(), b"{");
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
            ScanError::Stopped(crate::engine::problem::Problem::DiskAway),
        ] {
            assert!(error.message().contains(' '));
        }
        let written = fs::read_dir(&history).unwrap().flatten();
        let mut names = written.map(|entry| entry.file_name());
        assert!(names.all(|name| name.to_string_lossy().ends_with(".lock")));
    }
}
