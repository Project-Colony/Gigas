//! What comes back while the user empties the bin in the file manager. Gigas
//! deletes nothing itself: it looks at what leaves the bins and at the space of
//! their disks.

use super::contents::{Binned, bins};
use crate::engine::background;
use crate::engine::storage::Held;
use iced::futures::Stream;
use serde::{Deserialize, Serialize};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

const LOOK_EVERY: Duration = Duration::from_secs(2);
/// How many times: 10 minutes for the user to begin.
const LOOKS_BEFORE: u32 = 300;
/// Then one minute for the disk, which gives the space back little by little.
const LOOKS_AFTER: u32 = 30;
/// Nothing more has come back for 10 seconds: it is over.
const QUIET_LOOKS: u32 = 5;

/// What was emptied, and what the disks gave back.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Returned {
    /// The size of what left the bins.
    pub announced: u64,
    pub returned: u64,
}

impl Returned {
    /// The one that was saved last. A file that cannot be read counts for none:
    /// it is only there to compare.
    pub fn load(file: &Path) -> Option<Self> {
        let json = fs::read(file).ok()?;
        serde_json::from_slice(&json).ok()
    }

    pub fn save(self, file: &Path) -> io::Result<()> {
        Held::new(file)?.replace(&serde_json::to_vec(&self)?)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Event {
    /// So far.
    Returning(Returned),
    /// The end. `None` when nothing left the bins.
    Over(Option<Returned>),
}

/// Follows `items`, which are in the bins now.
pub fn follow(
    items: Vec<Binned>,
    data: PathBuf,
    cancelled: Arc<AtomicBool>,
) -> impl Stream<Item = Event> {
    background::run(move |send| {
        let bins = bins(&data);
        let free = || {
            let mut disks: Vec<_> = bins.iter().filter_map(super::contents::Bin::free).collect();
            disks.sort_unstable();
            disks.dedup_by_key(|(disk, _)| *disk);
            disks.iter().map(|(_, free)| free).sum()
        };
        let pause = || {
            std::thread::sleep(LOOK_EVERY);
            !cancelled.load(Ordering::Relaxed)
        };
        watch(&items, free, pause, send);
    })
}

/// `free` gives the free space of the disks, and `pause` waits, or says that
/// nobody wants to know any more.
fn watch(
    items: &[Binned],
    free: impl Fn() -> u64,
    mut pause: impl FnMut() -> bool,
    send: &mut dyn FnMut(Event),
) {
    // What went back to its place freed nothing.
    let is_emptied = |item: &&Binned| item.entry.is_gone() && !item.entry.original.exists();
    let mut before = free();
    let mut looks = 0;
    while !items.iter().any(|item| is_emptied(&item)) {
        if looks == LOOKS_BEFORE {
            return send(Event::Over(None));
        }
        looks += 1;
        before = free();
        if !pause() {
            return;
        }
    }

    let look = || Returned {
        announced: items
            .iter()
            .filter(is_emptied)
            .map(|item| item.entry.size)
            .sum(),
        returned: free().saturating_sub(before),
    };
    let mut last = look();
    let mut quiet = 0;
    for _ in 0..LOOKS_AFTER {
        send(Event::Returning(last));
        if quiet == QUIET_LOOKS && last.returned > 0 {
            break;
        }
        if !pause() {
            return;
        }
        let now = look();
        quiet = if now == last { quiet + 1 } else { 0 };
        last = now;
    }
    send(Event::Over(Some(last)));
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;
    use crate::engine::bin::Entry;
    use crate::engine::scan::tests::write;
    use crate::preferences::tests::Folder;
    use std::cell::Cell;

    const GIB: u64 = 1 << 30;

    fn item(folder: &Folder, name: &str, size: u64) -> Binned {
        let trashed = folder.0.join("bin/files").join(name);
        write(&trashed, 10);
        write(
            &folder.0.join("bin/info").join(format!("{name}.trashinfo")),
            10,
        );
        let entry = Entry {
            original: folder.0.join("home").join(name),
            stamp: crate::engine::bin::journal::stamp(&trashed),
            trashed,
            size,
            files: 1,
            date: 0,
            rule: None,
        };
        Binned {
            entry,
            measured: true,
            by_gigas: true,
        }
    }

    /// Runs a watch where `step` changes the computer at each pause, and gives
    /// the free space after it.
    fn run(items: &[Binned], step: impl Fn(u32) -> Option<u64>) -> Vec<Event> {
        let (looks, space) = (Cell::new(0), Cell::new(100 * GIB));
        let mut events = Vec::new();
        let pause = || {
            looks.set(looks.get() + 1);
            step(looks.get()).map(|free| space.set(free)).is_some()
        };
        watch(items, || space.get(), pause, &mut |event| {
            events.push(event)
        });
        events
    }

    #[test]
    fn the_space_is_counted_from_right_before_the_bin_was_emptied() {
        let folder = Folder::new("emptying-count");
        let items = [item(&folder, "a", 62 * GIB), item(&folder, "b", 5 * GIB)];
        let events = run(&items, |look| {
            Some(match look {
                // Something else wrote 10 GiB while the user was looking.
                ..5 => 90 * GIB,
                5 => {
                    fs::remove_file(&items[0].entry.trashed).unwrap();
                    100 * GIB
                }
                6 => 110 * GIB,
                _ => 118 * GIB,
            })
        });
        let last = Returned {
            announced: 62 * GIB,
            returned: 28 * GIB,
        };
        assert_eq!(events.last(), Some(&Event::Over(Some(last))));
        assert!(events.len() < 15, "it stops once nothing changes");
        let first = Returned {
            returned: 10 * GIB,
            ..last
        };
        assert_eq!(events[0], Event::Returning(first));
    }

    #[test]
    fn nothing_is_told_when_nothing_was_emptied() {
        let folder = Folder::new("emptying-none");
        let items = [item(&folder, "a", GIB)];
        assert_eq!(run(&items, |_| Some(0)), [Event::Over(None)]);
        assert_eq!(run(&items, |_| None), [], "the user went on");

        // Taken out by another program.
        write(&items[0].entry.original, 10);
        fs::remove_file(&items[0].entry.trashed).unwrap();
        assert_eq!(run(&items, |_| Some(0)), [Event::Over(None)]);
    }

    #[test]
    fn the_last_result_is_kept_for_the_next_question() {
        let folder = Folder::new("emptying-saved");
        let file = folder.0.join("returned.json");
        assert_eq!(Returned::load(&file), None);
        let returned = Returned {
            announced: 5,
            returned: 3,
        };
        returned.save(&file).unwrap();
        assert_eq!(Returned::load(&file), Some(returned));
        fs::write(&file, "{").unwrap();
        assert_eq!(Returned::load(&file), None);
    }
}
