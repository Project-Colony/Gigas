//! What went wrong with a file or a disk, in words that help. The system's own
//! texts are in English and written for programmers.

use crate::i18n::{t, t_with};
use std::io::{self, ErrorKind};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Problem {
    NotAllowed,
    DiskFull,
    ReadOnly,
    Gone,
    PathTooLong,
    /// The disk no longer answers, as after it was unplugged.
    DiskAway,
    /// A file that is not what it should be.
    Damaged,
    /// This kind of disk cannot do it.
    NotSupported,
    /// Anything else, in the system's words.
    Other(String),
}

impl From<&io::Error> for Problem {
    fn from(error: &io::Error) -> Self {
        match error.kind() {
            ErrorKind::PermissionDenied => Self::NotAllowed,
            ErrorKind::StorageFull | ErrorKind::QuotaExceeded => Self::DiskFull,
            ErrorKind::ReadOnlyFilesystem => Self::ReadOnly,
            ErrorKind::NotFound => Self::Gone,
            ErrorKind::InvalidFilename => Self::PathTooLong,
            ErrorKind::StaleNetworkFileHandle | ErrorKind::HostUnreachable => Self::DiskAway,
            ErrorKind::InvalidData | ErrorKind::UnexpectedEof => Self::Damaged,
            ErrorKind::Unsupported | ErrorKind::CrossesDevices | ErrorKind::ResourceBusy => {
                Self::NotSupported
            }
            // EIO, ENXIO and ENODEV, which have no kind of their own.
            _ if cfg!(unix) && matches!(error.raw_os_error(), Some(5 | 6 | 19)) => Self::DiskAway,
            _ => Self::Other(error.to_string()),
        }
    }
}

impl From<io::Error> for Problem {
    fn from(error: io::Error) -> Self {
        Self::from(&error)
    }
}

impl Problem {
    /// The sentence to show, in the active language.
    pub fn message(&self) -> String {
        t(match self {
            Self::NotAllowed => "problem_not_allowed",
            Self::DiskFull => "problem_disk_full",
            Self::ReadOnly => "problem_read_only",
            Self::Gone => "problem_gone",
            Self::PathTooLong => "problem_path_too_long",
            Self::DiskAway => "problem_disk_away",
            Self::Damaged => "problem_damaged",
            Self::NotSupported => "problem_not_supported",
            Self::Other(text) => return t_with("problem_other", &[("error", text)]),
        })
        .to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_usual_failures_are_never_shown_in_the_words_of_the_system() {
        let json = serde_json::from_str::<Vec<u8>>("{").unwrap_err();
        assert_eq!(Problem::from(io::Error::from(json)), Problem::Damaged);
        assert_eq!(
            Problem::from(io::Error::from(ErrorKind::PermissionDenied)),
            Problem::NotAllowed
        );
        #[cfg(unix)]
        for (code, expected) in [
            (13, Problem::NotAllowed),
            (28, Problem::DiskFull),
            (30, Problem::ReadOnly),
            (5, Problem::DiskAway),
        ] {
            assert_eq!(Problem::from(io::Error::from_raw_os_error(code)), expected);
        }

        for problem in [
            Problem::NotAllowed,
            Problem::DiskFull,
            Problem::ReadOnly,
            Problem::Gone,
            Problem::PathTooLong,
            Problem::DiskAway,
            Problem::Damaged,
            Problem::NotSupported,
            Problem::Other("odd".into()),
        ] {
            let message = problem.message();
            assert!(message.contains(' ') && !message.contains('{'), "{message}");
        }
    }
}
