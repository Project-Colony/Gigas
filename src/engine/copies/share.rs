//! Makes identical files use the same blocks. The kernel compares the bytes itself
//! right before it does, so no content can change, and every file stays where it is
//! with its date. btrfs and XFS can do it, for the owner of the files.

use super::compare::Stamp;
use super::{Disk, Group, blocks};
use crate::engine::background;
use crate::engine::problem::Problem;
use crate::i18n::t;
use iced::futures::Stream;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

/// Whether this program knows how to ask for it on this system.
pub const IS_KNOWN: bool = cfg!(target_os = "linux");

/// What the kernel compares at a time. It takes no more on btrfs.
const PIECE: u64 = 16 << 20;

/// The files that take the blocks of another one.
#[derive(Debug, Clone, PartialEq)]
pub struct Job {
    group: u32,
    length: u64,
    from: (PathBuf, Stamp),
    to: Vec<(PathBuf, Stamp)>,
    /// All the files of the group, to see afterwards which blocks they use.
    all: Vec<(PathBuf, Disk)>,
}

impl Job {
    /// `None` when there is nothing to share.
    pub fn new(group: &Group) -> Option<Self> {
        let named = |twin: &super::Twin| (twin.path.clone(), twin.stamp.clone());
        let on_its_disk = |twin: &super::Twin| (twin.path.clone(), twin.disk.clone());
        let to: Vec<_> = group.to_share().map(named).collect();
        (!to.is_empty()).then(|| Self {
            group: group.number,
            length: group.length,
            from: named(group.kept()),
            to,
            all: group.twins.iter().map(on_its_disk).collect(),
        })
    }

    fn bytes(&self) -> u64 {
        self.length * self.to.len() as u64
    }
}

/// Why a file kept its own blocks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Trouble {
    /// One of the two is not what the search saw.
    Changed,
    Failed(Problem),
}

impl Trouble {
    /// The sentence to show, in the active language.
    pub fn message(&self) -> String {
        match self {
            Self::Changed => t("share_changed").to_string(),
            Self::Failed(Problem::NotSupported) => t("share_not_supported").to_string(),
            Self::Failed(problem) => problem.message(),
        }
    }
}

/// What became of a group.
#[derive(Debug, Clone, PartialEq)]
pub struct Shared {
    pub group: u32,
    pub troubles: Vec<(PathBuf, Trouble)>,
    /// The number of the blocks of each file, as in [`super::Twin`].
    pub blocks: Vec<(PathBuf, usize)>,
}

#[derive(Debug, Clone)]
pub enum Event {
    /// In bytes.
    Progress {
        done: u64,
        total: u64,
    },
    Group(Shared),
}

/// Does the jobs one after the other, on a thread of its own. Stopping it leaves whole
/// files: a part of them already shares its blocks.
pub fn start(jobs: Vec<Job>, stopped: Arc<AtomicBool>) -> impl Stream<Item = Event> {
    background::run(move |send| {
        let total = jobs.iter().map(Job::bytes).sum();
        let mut before = 0;
        for job in jobs {
            if stopped.load(Ordering::Relaxed) {
                return;
            }
            let mut troubles = Vec::new();
            for (index, (path, stamp)) in job.to.iter().enumerate() {
                let start = before + job.length * index as u64;
                let answer = share(
                    (&job.from.0, &job.from.1),
                    (path, stamp),
                    &stopped,
                    |done| {
                        let done = start + done;
                        send(Event::Progress { done, total });
                    },
                );
                if let Err(trouble) = answer {
                    troubles.push((path.clone(), trouble));
                }
            }
            before += job.bytes();
            let all = job.all.iter();
            let numbers = blocks::numbers(all.map(|(path, disk)| (disk, blocks::pieces(path))));
            let paths = job.all.into_iter().map(|(path, _)| path);
            send(Event::Group(Shared {
                group: job.group,
                troubles,
                blocks: paths.zip(numbers).collect(),
            }));
        }
    })
}

#[cfg(not(target_os = "linux"))]
pub(super) fn share(
    _: (&Path, &Stamp),
    _: (&Path, &Stamp),
    _: &AtomicBool,
    _: impl FnMut(u64),
) -> Result<(), Trouble> {
    Err(Trouble::Failed(Problem::NotSupported))
}

/// Gives the blocks of the file `from` to the file `to`.
#[cfg(target_os = "linux")]
pub(super) fn share(
    (from, from_stamp): (&Path, &Stamp),
    (to, to_stamp): (&Path, &Stamp),
    stopped: &AtomicBool,
    mut tell: impl FnMut(u64),
) -> Result<(), Trouble> {
    let open = |path: &Path, stamp: &Stamp| match stamp.open(path) {
        Ok(Some(file)) => Ok(file),
        Ok(None) => Err(Trouble::Changed),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Err(Trouble::Changed),
        Err(error) => Err(Trouble::Failed(error.into())),
    };
    // Both are only read: the owner of a file needs no right to write in it.
    let (from, to) = (open(from, from_stamp)?, open(to, to_stamp)?);
    let mut done = 0;
    while done < from_stamp.length && !stopped.load(Ordering::Relaxed) {
        let length = PIECE.min(from_stamp.length - done);
        match kernel::share(&from, &to, done, length) {
            // Nothing at all would go on for ever.
            Ok(Some(0)) => return Err(Trouble::Failed(Problem::NotSupported)),
            Ok(Some(shared)) => done += shared,
            Ok(None) => return Err(Trouble::Changed),
            Err(error) => return Err(Trouble::Failed(kernel::problem(&error))),
        }
        tell(done.min(from_stamp.length));
    }
    Ok(())
}

/// `FIDEDUPERANGE`, described in ioctl_fideduperange(2). The crate for btrfs that has
/// it needs clang to be built, for this one call.
#[cfg(target_os = "linux")]
mod kernel {
    use crate::engine::problem::Problem;
    use rustix::io::Errno;
    use rustix::ioctl::{Opcode, Updater, ioctl, opcode};
    use std::fs::File;
    use std::io;
    use std::os::fd::AsRawFd;

    #[repr(C)]
    struct Head {
        start: u64,
        length: u64,
        count: u16,
        reserved: [u16; 3],
    }

    #[repr(C)]
    struct Target {
        file: i64,
        start: u64,
        shared: u64,
        status: i32,
        reserved: u32,
    }

    /// The head, then as many targets as it says.
    #[repr(C)]
    struct Request {
        head: Head,
        target: Target,
    }

    /// The number only counts the head.
    const SHARE: Opcode = opcode::read_write::<Head>(0x94, 54);
    const DIFFERENT: i32 = 1;

    /// Asks for one piece at the same place of both files. Gives the bytes that are now
    /// shared, or `None` when they are not the same.
    pub fn share(from: &File, to: &File, start: u64, length: u64) -> io::Result<Option<u64>> {
        let mut request = Request {
            head: Head {
                start,
                length,
                count: 1,
                reserved: [0; 3],
            },
            target: Target {
                file: i64::from(to.as_raw_fd()),
                start,
                shared: 0,
                status: 0,
                reserved: 0,
            },
        };
        // SAFETY: the request has the layout that the kernel documents, with one
        // target as its head says, and both files stay open during the call.
        unsafe { ioctl(from, Updater::<SHARE, Request>::new(&mut request)) }?;
        match request.target.status {
            0 => Ok(Some(request.target.shared)),
            DIFFERENT => Ok(None),
            error => Err(io::Error::from_raw_os_error(error.saturating_neg())),
        }
    }

    /// The kernel says in many ways that these two files cannot.
    pub fn problem(error: &io::Error) -> Problem {
        let cannot = [
            Errno::INVAL,
            Errno::NOTTY,
            Errno::OPNOTSUPP,
            Errno::XDEV,
            Errno::NOSYS,
            // A swap file.
            Errno::TXTBSY,
        ];
        match error.raw_os_error() {
            Some(code) if cannot.iter().any(|one| one.raw_os_error() == code) => {
                Problem::NotSupported
            }
            Some(code) if code == Errno::PERM.raw_os_error() => Problem::NotAllowed,
            _ => error.into(),
        }
    }

    #[cfg(test)]
    #[test]
    fn the_request_is_laid_out_as_the_kernel_reads_it() {
        assert_eq!((size_of::<Head>(), size_of::<Target>()), (24, 32));
        assert_eq!(std::mem::offset_of!(Request, target), 24);
        // The one of linux/fs.h.
        assert_eq!(SHARE, 0xC018_9436);
    }
}
