//! Why something does not go to the bin, or does not come back.

use crate::engine::git::Work;
use crate::engine::problem::Problem;
use crate::engine::protection::Reason;
use crate::i18n::{t, t_with};
use crate::wording;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refusal {
    Protected(Reason),
    /// A Lilypad vault is in this folder.
    Vault(PathBuf),
    /// This folder is a restic repository, or is in one.
    Backup(PathBuf),
    /// This Git repository has work that exists nowhere else.
    Git(PathBuf, Work),
    /// It is inside the `.git` folder of a repository.
    GitStore,
    /// Another disk or a subvolume starts here.
    OtherDisk(PathBuf),
    /// This folder cannot be read, so what it holds is not known.
    Unreadable(PathBuf),
    /// It is no longer there.
    Missing,
    /// It is not what the analysis saw.
    Changed,
    /// It no longer has the files that prove it is a cache.
    NotACache,
    /// This program uses it.
    InUse(String),
    /// The user has no right to take it out of its folder.
    #[cfg_attr(not(unix), allow(dead_code, reason = "Windows says so when it moves"))]
    NotAllowed,
    /// The disk has no bin, or its bin cannot be used.
    NoBin(Problem),
    /// The list of what is in the bin, in this file, cannot be read or written:
    /// putting back would not work.
    NoJournal(PathBuf, Problem),
    /// The user's list of protected folders cannot be read.
    ListLost,
    Cancelled,
    /// The program stopped before it had an answer.
    Stopped,
}

impl Refusal {
    /// The sentence to show, in the active language.
    pub fn message(&self) -> String {
        let with_path = |key, path: &Path| t_with(key, &[("path", &wording::short(path))]);
        match self {
            Self::Protected(Reason::Home) => t("refusal_home").to_string(),
            Self::Protected(Reason::Colony) => t("refusal_colony").to_string(),
            Self::Protected(Reason::Secrets) => t("refusal_secrets").to_string(),
            Self::Protected(Reason::Bin) => t("refusal_bin").to_string(),
            Self::Protected(Reason::Own(entry)) => t_with("refusal_own", &[("entry", entry)]),
            Self::Vault(path) => with_path("refusal_vault", path),
            Self::Backup(path) => with_path("refusal_backup", path),
            Self::Git(path, Work::Uncommitted) => with_path("refusal_git_uncommitted", path),
            Self::Git(path, Work::Unpushed) => with_path("refusal_git_unpushed", path),
            Self::Git(path, Work::Tagged) => with_path("refusal_git_tagged", path),
            Self::Git(path, Work::Unknown) => with_path("refusal_git_unknown", path),
            Self::GitStore => t("refusal_git_store").to_string(),
            Self::OtherDisk(path) => with_path("refusal_other_disk", path),
            Self::Unreadable(path) => with_path("refusal_unreadable", path),
            Self::Missing => t("refusal_missing").to_string(),
            Self::Changed => t("refusal_changed").to_string(),
            Self::NotACache => t("refusal_not_a_cache").to_string(),
            Self::InUse(program) => t_with("refusal_in_use", &[("program", program)]),
            Self::NotAllowed => t("refusal_not_allowed").to_string(),
            Self::NoBin(problem) => t_with("refusal_no_bin", &[("error", &problem.message())]),
            Self::NoJournal(path, Problem::Damaged) => with_path("refusal_journal_damaged", path),
            Self::NoJournal(_, problem) => {
                t_with("refusal_no_journal", &[("error", &problem.message())])
            }
            Self::ListLost => t("protection_lost").to_string(),
            Self::Cancelled => t("refusal_cancelled").to_string(),
            Self::Stopped => t("basket_stopped").to_string(),
        }
    }

    /// Whether a new analysis can change the answer.
    pub fn is_outdated(&self) -> bool {
        matches!(
            self,
            Self::Missing | Self::Changed | Self::NotACache | Self::Stopped
        )
    }
}

/// Why something stays in the bin.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(
    not(unix),
    allow(dead_code, reason = "this system puts back from its own bin")
)]
pub enum PutBackError {
    /// It left the bin, or the bin has something else under its name.
    Gone,
    /// Something is at its old place again.
    PlaceTaken,
    /// Its old folder is now behind a link that leads elsewhere.
    PlaceMoved,
    /// This system puts back from its own bin.
    #[cfg(not(unix))]
    UseSystemBin,
    Failed(Problem),
}

impl PutBackError {
    /// The sentence to show, in the active language.
    pub fn message(&self) -> String {
        match self {
            Self::Gone => t("put_back_gone").to_string(),
            Self::PlaceTaken => t("put_back_place_taken").to_string(),
            Self::PlaceMoved => t("put_back_place_moved").to_string(),
            #[cfg(not(unix))]
            Self::UseSystemBin => t("put_back_use_system_bin").to_string(),
            Self::Failed(problem) => t_with("put_back_failed", &[("error", &problem.message())]),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A missing string shows its key, and a missing placeholder its braces.
    #[test]
    fn every_refusal_has_its_sentence() {
        let path = PathBuf::from("/home/lin/a");
        let refusals = [
            Refusal::Protected(Reason::Home),
            Refusal::Protected(Reason::Colony),
            Refusal::Protected(Reason::Secrets),
            Refusal::Protected(Reason::Bin),
            Refusal::Protected(Reason::Own("~/a*".into())),
            Refusal::Vault(path.clone()),
            Refusal::Backup(path.clone()),
            Refusal::Git(path.clone(), Work::Uncommitted),
            Refusal::Git(path.clone(), Work::Unpushed),
            Refusal::Git(path.clone(), Work::Tagged),
            Refusal::Git(path.clone(), Work::Unknown),
            Refusal::GitStore,
            Refusal::OtherDisk(path.clone()),
            Refusal::Unreadable(path.clone()),
            Refusal::Missing,
            Refusal::Changed,
            Refusal::NotACache,
            Refusal::InUse("cargo".into()),
            Refusal::NotAllowed,
            Refusal::NoBin(Problem::NotSupported),
            Refusal::NoJournal(path.clone(), Problem::DiskFull),
            Refusal::NoJournal(path, Problem::Damaged),
            Refusal::ListLost,
            Refusal::Cancelled,
            Refusal::Stopped,
        ]
        .map(|refusal| refusal.message());
        let put_back = [
            PutBackError::Gone,
            PutBackError::PlaceTaken,
            PutBackError::PlaceMoved,
            PutBackError::Failed(Problem::DiskFull),
        ]
        .map(|error| error.message());

        for sentence in refusals.iter().chain(&put_back) {
            assert!(sentence.contains(' '), "{sentence} is a key");
            assert!(!sentence.contains('{'), "{sentence} has a gap");
        }
    }
}
