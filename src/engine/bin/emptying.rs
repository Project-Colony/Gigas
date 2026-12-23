//! What comes back while the user empties the bin in the file manager. Gigas
//! deletes nothing itself: it looks at what leaves the bins and at the space of
//! their disks.

use super::contents::{Binned, bins, size_of};
use crate::engine::background;
use crate::engine::storage::Held;
use iced::futures::Stream;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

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
    /// The space that came back so far.
    Returning(u64),
    Over {
        /// The size of what left the bins, when all of it was known.
        announced: Option<u64>,
        returned: u64,
    },
    /// The end, and nothing left the bins.
    Nothing,
}

/// Follows `items`, which are in the bins now.
pub fn follow(
    mut items: Vec<Binned>,
    data: PathBuf,
    cancelled: Arc<AtomicBool>,
) -> impl Stream<Item = Event> {
    background::run(move |send| {
        let bins = bins(&data);
        let free = || {
            // Two bins can be on one disk.
            let disks: HashMap<_, _> = bins.iter().filter_map(super::contents::Bin::free).collect();
            disks.values().sum()
        };
        let pause = |items: &mut [Binned]| {
            let next = Instant::now() + LOOK_EVERY;
            measure(items, next, &cancelled);
            std::thread::sleep(next.saturating_duration_since(Instant::now()));
            !cancelled.load(Ordering::Relaxed)
        };
        watch(&mut items, free, pause, send);
    })
}

/// Works out the sizes that are missing until `end`, while the items are there.
fn measure(items: &mut [Binned], end: Instant, cancelled: &AtomicBool) {
    for item in items.iter_mut().filter(|item| !item.measured) {
        if Instant::now() >= end || cancelled.load(Ordering::Relaxed) {
            return;
        }
        let size = size_of(&item.entry.trashed, cancelled);
        // It may have been emptied halfway.
        if item.entry.is_in_bin() {
            item.entry.size = size;
            item.measured = true;
        }
    }
}

/// `free` gives the free space of the disks. `pause` waits, and may learn the
/// size of an item meanwhile. It says whether somebody still wants to know.
fn watch(
    items: &mut [Binned],
    free: impl Fn() -> u64,
    mut pause: impl FnMut(&mut [Binned]) -> bool,
    send: &mut dyn FnMut(Event),
) {
    // What went back to its place freed nothing.
    let is_emptied = |item: &Binned| item.entry.is_gone() && !item.entry.original.exists();
    let mut before = free();
    let mut looks = 0;
    while !items.iter().any(is_emptied) {
        if looks == LOOKS_BEFORE {
            return send(Event::Nothing);
        }
        looks += 1;
        before = free();
        if !pause(items) {
            return;
        }
    }

    // What has left, and what the disks have.
    let look = |items: &[Binned]| {
        let emptied = items.iter().filter(|item| is_emptied(item));
        let sizes = emptied.map(|item| item.measured.then_some(item.entry.size));
        let announced: Option<u64> = sizes.sum();
        (announced, free().saturating_sub(before))
    };
    let mut last = look(items);
    let mut quiet = 0;
    for _ in 0..LOOKS_AFTER {
        send(Event::Returning(last.1));
        if quiet == QUIET_LOOKS && last.1 > 0 {
            break;
        }
        if !pause(items) {
            return;
        }
        let now = look(items);
        quiet = if now == last { quiet + 1 } else { 0 };
        last = now;
    }
    let (announced, returned) = last;
    send(Event::Over {
        announced,
        returned,
    });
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
    fn run(items: &mut [Binned], step: impl Fn(u32) -> Option<u64>) -> Vec<Event> {
        let (looks, space) = (Cell::new(0), Cell::new(100 * GIB));
        let mut events = Vec::new();
        let pause = |_: &mut [Binned]| {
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
        let mut items = [item(&folder, "a", 62 * GIB), item(&folder, "b", 5 * GIB)];
        let gone = items[0].entry.trashed.clone();
        let events = run(&mut items, |look| {
            Some(match look {
                // Something else wrote 10 GiB while the user was looking.
                ..5 => 90 * GIB,
                5 => {
                    fs::remove_file(&gone).unwrap();
                    100 * GIB
                }
                6 => 110 * GIB,
                _ => 118 * GIB,
            })
        });
        let last = Event::Over {
            announced: Some(62 * GIB),
            returned: 28 * GIB,
        };
        assert_eq!(events.last(), Some(&last));
        assert!(events.len() < 15, "it stops once nothing changes");
        assert_eq!(events[0], Event::Returning(10 * GIB));
    }

    /// The bin can be opened and emptied before every size in it is known.
    #[test]
    fn a_size_that_nobody_knew_is_not_announced() {
        let folder = Folder::new("emptying-unknown");
        let unknown = |name| Binned {
            measured: false,
            ..item(&folder, name, 0)
        };
        let mut items = [item(&folder, "a", GIB), unknown("b")];
        let gone = items[1].entry.trashed.clone();
        let events = run(&mut items, |_| {
            let _ = fs::remove_file(&gone);
            Some(101 * GIB)
        });
        let last = Event::Over {
            announced: None,
            returned: GIB,
        };
        assert_eq!(events.last(), Some(&last));

        // With time, it is measured first. What left meanwhile is not.
        let mut items = [unknown("b"), unknown("c")];
        write(&gone, 100_000);
        fs::remove_file(&items[1].entry.trashed).unwrap();
        let go = AtomicBool::new(false);
        measure(&mut items, Instant::now() + Duration::from_secs(60), &go);
        assert!(items[0].measured && items[0].entry.size >= 100_000);
        assert!(!items[1].measured);
    }

    #[test]
    fn nothing_is_told_when_nothing_was_emptied() {
        let folder = Folder::new("emptying-none");
        let mut items = [item(&folder, "a", GIB)];
        assert_eq!(run(&mut items, |_| Some(0)), [Event::Nothing]);
        assert_eq!(run(&mut items, |_| None), [], "the user went on");

        // Taken out by another program.
        write(&items[0].entry.original, 10);
        fs::remove_file(&items[0].entry.trashed).unwrap();
        assert_eq!(run(&mut items, |_| Some(0)), [Event::Nothing]);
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
