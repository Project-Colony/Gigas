//! What the bins of this computer hold: the one of the home folder and those of
//! the other disks, whoever put it there. Where the system has no list that can
//! be read, it is what Gigas put there.

use super::{Entry, Journal};
use crate::engine::background;
use crate::engine::problem::Problem;
use crate::engine::scan::{self, Request};
use iced::futures::Stream;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

/// Whether the bins can be read here, and not only what Gigas put in them.
pub const SEES_ALL: bool = cfg!(target_os = "linux");

/// Something in a bin.
#[derive(Debug, Clone, PartialEq)]
pub struct Binned {
    /// Without an old place when the bin names none that can be trusted.
    pub entry: Entry,
    /// Whether [`Entry::size`] is known. It takes a while for what another
    /// program put there.
    pub measured: bool,
    pub by_gigas: bool,
}

#[derive(Debug, Clone)]
pub enum Event {
    /// Last one first. The problem is about the list that Gigas keeps.
    Listed(Vec<Binned>, Option<Problem>),
    /// The sizes that were missing, by place in the bin.
    Measured(Vec<(PathBuf, u64)>),
}

/// Lists the bins, then measures what has no known size. `known` are the sizes
/// that were already measured.
pub fn read(
    data: PathBuf,
    journal: Journal,
    known: HashMap<PathBuf, u64>,
    cancelled: Arc<AtomicBool>,
) -> impl Stream<Item = Event> {
    /// Sizes are sent together, or the window would be drawn for each.
    const SEND_EVERY: Duration = Duration::from_millis(250);
    background::run(move |send| {
        let (mut items, problem) = list(&bins(&data), &journal);
        for item in items.iter_mut().filter(|item| !item.measured) {
            if let Some(size) = known.get(&item.entry.trashed) {
                item.entry.size = *size;
                item.measured = true;
            }
        }
        let missing: Vec<_> = items
            .iter()
            .filter(|item| !item.measured)
            .map(|item| item.entry.trashed.clone())
            .collect();
        send(Event::Listed(items, problem));

        let mut measured = Vec::new();
        let mut sent = Instant::now();
        for path in missing {
            if cancelled.load(Ordering::Relaxed) {
                return;
            }
            let size = size_of(&path, &cancelled);
            measured.push((path, size));
            if sent.elapsed() >= SEND_EVERY {
                send(Event::Measured(std::mem::take(&mut measured)));
                sent = Instant::now();
            }
        }
        if !measured.is_empty() {
            send(Event::Measured(measured));
        }
    })
}

/// The space that `path` takes. What was emptied in between, or is closed to the
/// user, counts for nothing.
pub(super) fn size_of(path: &Path, cancelled: &AtomicBool) -> u64 {
    // Most of a bin is single files, which need no walk.
    #[cfg(unix)]
    if let Ok(data) = path.symlink_metadata()
        && !data.is_dir()
    {
        use std::os::unix::fs::MetadataExt;
        return data.blocks() * 512;
    }
    scan::scan(&Request::folder(path), cancelled, |_| ())
        .map_or(0, |scan| scan.tree.node(scan.tree.root()).size)
}

/// A bin as the freedesktop rules lay it out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bin {
    folder: PathBuf,
    /// The top of its disk, which the old places start from. `None` for the bin
    /// of the home folder, where they are whole.
    top: Option<PathBuf>,
}

/// Every bin of this user. `data` is the folder of the programs' data.
#[cfg(target_os = "linux")]
pub fn bins(data: &Path) -> Vec<Bin> {
    bins_of(data, crate::engine::disks::local_tops())
}

#[cfg(not(target_os = "linux"))]
pub fn bins(_: &Path) -> Vec<Bin> {
    Vec::new()
}

/// What is in `bins` and in the list of Gigas, last one first.
fn list(bins: &[Bin], journal: &Journal) -> (Vec<Binned>, Option<Problem>) {
    let (own, problem) = match journal.in_bin() {
        Ok(own) => (own, None),
        Err(error) => (Vec::new(), Some(Problem::from(&error))),
    };
    let mut items: Vec<_> = own
        .into_iter()
        .map(|entry| Binned {
            entry,
            measured: true,
            by_gigas: true,
        })
        .collect();
    #[cfg(target_os = "linux")]
    {
        let known: std::collections::HashSet<_> = items
            .iter()
            .map(|item| item.entry.trashed.clone())
            .collect();
        let others = bins.iter().flat_map(|bin| bin.items());
        items.extend(
            others
                .filter(|entry| !known.contains(&entry.trashed))
                .map(|entry| Binned {
                    entry,
                    measured: false,
                    by_gigas: false,
                }),
        );
    }
    #[cfg(not(target_os = "linux"))]
    let _ = bins;
    items.sort_by_key(|item| std::cmp::Reverse(item.entry.date));
    (items, problem)
}

impl Bin {
    /// How much its disk has free, and what tells this disk from another one.
    #[cfg(target_os = "linux")]
    pub(super) fn free(&self) -> Option<(String, u64)> {
        let space = rustix::fs::statvfs(&self.folder).ok()?;
        let disk = crate::engine::disks::disk_of(&self.folder)?;
        Some((disk, space.f_bfree * space.f_frsize))
    }

    #[cfg(not(target_os = "linux"))]
    pub(super) fn free(&self) -> Option<(String, u64)> {
        None
    }
}

#[cfg(target_os = "linux")]
fn bins_of(data: &Path, tops: impl IntoIterator<Item = PathBuf>) -> Vec<Bin> {
    use std::os::unix::fs::MetadataExt;
    const STICKY: u32 = 0o1000;
    let user = rustix::process::geteuid().as_raw();
    // A link could show the files of another place as thrown away.
    let folder = |path: &Path| path.symlink_metadata().ok().filter(|data| data.is_dir());
    let own = |path: &Path| folder(path).is_some_and(|data| data.uid() == user);

    let home = Bin {
        folder: data.join("Trash"),
        top: None,
    };
    let of_disks = tops.into_iter().flat_map(|top| {
        let shared = top.join(".Trash");
        let is_safe = folder(&shared).is_some_and(|data| data.mode() & STICKY != 0);
        let shared = is_safe.then(|| shared.join(user.to_string()));
        let alone = top.join(format!(".Trash-{user}"));
        shared.into_iter().chain([alone]).map(move |folder| Bin {
            folder,
            top: Some(top.clone()),
        })
    });
    // A disk can be mounted at two places.
    let mut seen = std::collections::HashSet::new();
    std::iter::once(home)
        .chain(of_disks)
        .filter(|bin| own(&bin.folder))
        .filter(|bin| super::identity(&bin.folder).is_none_or(|number| seen.insert(number)))
        .collect()
}

#[cfg(target_os = "linux")]
impl Bin {
    /// What the bin has a note about.
    fn items(&self) -> Vec<Entry> {
        let notes = match std::fs::read_dir(self.folder.join("info")) {
            Ok(notes) => notes,
            Err(error) => {
                if error.kind() != std::io::ErrorKind::NotFound {
                    tracing::warn!("cannot read {}: {error}", self.folder.display());
                }
                return Vec::new();
            }
        };
        notes
            .flatten()
            .filter_map(|note| self.item(&note.path()))
            .collect()
    }

    fn item(&self, note: &Path) -> Option<Entry> {
        use std::io::Read;
        /// Paths have 4,096 letters at most, three signs each when written.
        const LONGEST: u64 = 16 * 1024;
        note.extension().filter(|end| *end == "trashinfo")?;
        let trashed = self.folder.join("files").join(note.file_stem()?);
        trashed.symlink_metadata().ok()?;

        let mut text = Vec::new();
        let file = crate::engine::storage::open_normal(note).ok()?;
        let arrived = file.metadata().and_then(|data| data.modified()).ok();
        file.take(LONGEST).read_to_end(&mut text).ok()?;
        let (path, date) = parse(&text);
        let original = path.and_then(|path| self.place(&path)).unwrap_or_default();
        let date = date.or_else(|| arrived.map(crate::wording::seconds));
        Some(Entry {
            original,
            stamp: super::journal::stamp(&trashed),
            trashed,
            size: 0,
            files: 0,
            date: date.unwrap_or_default(),
            rule: None,
        })
    }

    /// Where an item was, by the path in its note. Anybody can have written the
    /// notes of a disk that was plugged in: they stay on that disk, and lead
    /// through no link. Those of the home folder come from the user's programs,
    /// which write a path as the user followed it.
    fn place(&self, path: &Path) -> Option<PathBuf> {
        use std::path::Component;
        let is_plain = |path: &Path| {
            path.file_name().is_some()
                && path
                    .components()
                    .all(|part| matches!(part, Component::Normal(_)))
        };
        match &self.top {
            Some(top) => is_plain(path).then(|| top.join(path)),
            None => is_plain(path.strip_prefix("/").ok()?).then(|| behind_links(path)),
        }
    }
}

/// The same place without the links on the way to it. The item itself can have
/// been one: its name stays.
#[cfg(target_os = "linux")]
fn behind_links(path: &Path) -> PathBuf {
    let folders = path.ancestors().skip(1);
    folders
        .filter_map(|folder| Some((folder.canonicalize().ok()?, path.strip_prefix(folder).ok()?)))
        .map(|(real, rest)| real.join(rest))
        .next()
        .unwrap_or_else(|| path.to_path_buf())
}

/// The old path and the date in a note: the first ones after its title.
#[cfg(target_os = "linux")]
fn parse(note: &[u8]) -> (Option<PathBuf>, Option<i64>) {
    let mut lines = note
        .split(|byte| *byte == b'\n')
        .map(<[u8]>::trim_ascii_end);
    if lines.next() != Some(b"[Trash Info]") {
        return (None, None);
    }
    let lines: Vec<_> = lines.take_while(|line| !line.starts_with(b"[")).collect();
    let value = |key: &[u8]| lines.iter().find_map(|line| line.strip_prefix(key));
    let path = value(b"Path=").map(|path| {
        let path: Vec<u8> = percent_encoding::percent_decode(path).collect();
        crate::engine::storage::path_of(&path)
    });
    let date = value(b"DeletionDate=")
        .and_then(|date| std::str::from_utf8(date).ok())
        .and_then(|date| date.parse::<jiff::civil::DateTime>().ok())
        .and_then(|date| date.to_zoned_datetime(jiff::tz::TimeZone::system()).ok())
        .map(|date| date.timestamp().as_second());
    (path, date)
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::super::{Naming, PutBackError, put_back};
    use super::*;
    use crate::engine::scan::tests::write;
    use crate::preferences::tests::Folder;
    use std::fs;
    use std::os::unix::fs::{PermissionsExt, symlink};

    /// A home folder and a stick, each with its bin.
    struct Disks {
        folder: Folder,
        journal: Journal,
        bins: Vec<Bin>,
    }

    impl Disks {
        fn new(test: &str) -> Self {
            let mut folder = Folder::new(test);
            folder.0 = folder.0.canonicalize().unwrap();
            let user = rustix::process::geteuid().as_raw();
            let stick = folder.0.join("stick");
            for bin in [
                folder.0.join("home/data/Trash"),
                stick.join(format!(".Trash-{user}")),
            ] {
                fs::create_dir_all(bin.join("files")).unwrap();
                fs::create_dir_all(bin.join("info")).unwrap();
            }
            Self {
                bins: bins_of(&folder.0.join("home/data"), [stick]),
                journal: Journal::new(folder.0.join("bin.json")),
                folder,
            }
        }

        fn path(&self, path: &str) -> PathBuf {
            self.folder.0.join(path)
        }

        /// Writes an item and its note in the bin of this rank.
        fn throw(&self, bin: usize, name: &str, path: &str) {
            let folder = &self.bins[bin].folder;
            write(&folder.join("files").join(name), 1_000);
            let note = format!(
                "[Trash Info]\nPath={path}\nDeletionDate=2026-12-0{}T10:00:00\n",
                bin + 1
            );
            fs::write(folder.join("info").join(format!("{name}.trashinfo")), note).unwrap();
        }

        fn list(&self) -> Vec<Binned> {
            list(&self.bins, &self.journal).0
        }
    }

    #[test]
    fn what_other_programs_threw_away_comes_back_from_every_bin() {
        let disks = Disks::new("contents-two");
        let film = disks.path("home/Films/Été.mkv");
        let written = film.display().to_string().replace('É', "%C3%89");
        disks.throw(0, "film", &written);
        disks.throw(1, "old", "Photos/2019");
        let list = disks.list();
        assert_eq!(list.len(), 2);
        assert!(list.iter().all(|item| !item.by_gigas && !item.measured));
        assert_eq!(list[0].entry.original, disks.path("stick/Photos/2019"));
        assert_eq!(list[1].entry.original, film, "the oldest comes last");
        assert!(list[0].entry.date > list[1].entry.date);

        for item in &list {
            let place = put_back(&item.entry, &disks.journal, Naming::Same).unwrap();
            assert_eq!(place, item.entry.original);
            assert!(place.is_file());
        }
        assert!(disks.list().is_empty());
        let notes = fs::read_dir(disks.bins[1].folder.join("info")).unwrap();
        assert_eq!(notes.count(), 0, "the note goes with its item");
        // Both folders are on one disk, which has one free space.
        let [Some((home, _)), Some((stick, _))] = [0, 1].map(|bin| disks.bins[bin].free()) else {
            panic!("a disk does not say what it has free");
        };
        assert_eq!(home, stick);
    }

    /// A stick can come from anybody.
    #[test]
    fn a_forged_note_never_names_a_place() {
        let disks = Disks::new("contents-forged");
        let outside = disks.path("home/.bashrc");
        let forged = [
            outside.to_str().unwrap(),
            "../home/.bashrc",
            "a/../../home/.bashrc",
            "a/%2E%2E/%2E%2E/home/.bashrc",
            "%2Fetc/passwd",
            "",
            ".",
        ];
        for (number, path) in forged.iter().enumerate() {
            disks.throw(1, &format!("forged-{number}"), path);
        }
        disks.throw(0, "relative", "home/.bashrc");
        disks.throw(0, "climbing", "/home/../etc/a");
        let list = disks.list();
        assert_eq!(list.len(), forged.len() + 2, "they are listed");
        for item in list {
            assert_eq!(item.entry.original, PathBuf::new());
            let answer = put_back(&item.entry, &disks.journal, Naming::Same);
            assert_eq!(answer, Err(PutBackError::NoPlace));
        }

        // A path that stays on the stick, through a link that does not.
        symlink(disks.path("home"), disks.path("stick/door")).unwrap();
        disks.throw(1, "door", "door/new/file");
        let door = disks
            .list()
            .into_iter()
            .find(|item| item.entry.original != PathBuf::new());
        let answer = put_back(&door.unwrap().entry, &disks.journal, Naming::Same);
        assert_eq!(answer, Err(PutBackError::PlaceMoved));
        assert!(!disks.path("home/new").exists());
    }

    /// Pictures on another disk, as many people have them, and what a file
    /// manager threw away from there.
    #[test]
    fn a_link_of_the_user_leads_back_to_the_real_folder() {
        let disks = Disks::new("contents-linked");
        let real = disks.path("large/Pictures");
        fs::create_dir_all(&real).unwrap();
        symlink(&real, disks.path("home/Pictures")).unwrap();
        let written = disks.path("home/Pictures/2019/a.jpg");
        disks.throw(0, "a.jpg", written.to_str().unwrap());
        // The link itself was thrown away: its name is not followed.
        let link = disks.path("home/Pictures");
        disks.throw(0, "link", link.to_str().unwrap());

        let list = disks.list();
        let of = |name: &str| {
            let mut items = list.iter();
            let item = items.find(|item| item.entry.trashed.ends_with(name));
            &item.unwrap().entry
        };
        assert_eq!(of("a.jpg").original, real.join("2019/a.jpg"));
        assert_eq!(of("link").original, link);
        let place = put_back(of("a.jpg"), &disks.journal, Naming::Same).unwrap();
        assert!(place.is_file() && written.is_file());
    }

    #[test]
    fn a_note_that_is_not_one_is_left_out() {
        let disks = Disks::new("contents-notes");
        let info = disks.bins[1].folder.join("info");
        disks.throw(1, "good", "a");
        disks.throw(1, "untitled", "b");
        fs::write(info.join("untitled.trashinfo"), "Path=b\n").unwrap();
        fs::write(info.join("gone.trashinfo"), "[Trash Info]\nPath=c\n").unwrap();
        fs::write(info.join("good.txt"), "[Trash Info]\nPath=d\n").unwrap();
        disks.throw(1, "pipe", "e");
        fs::remove_file(info.join("pipe.trashinfo")).unwrap();
        crate::engine::storage::tests::make_pipe(&info.join("pipe.trashinfo"));

        let mut names: Vec<_> = disks
            .list()
            .into_iter()
            .map(|item| item.entry.trashed.file_name().unwrap().to_owned())
            .collect();
        names.sort();
        assert_eq!(names, ["good", "untitled"]);
        assert_eq!(
            parse(b"[Trash Info]\nPath=a\n[Other]\nDeletionDate=2026-12-01T10:00:00"),
            (Some("a".into()), None)
        );
    }

    #[test]
    fn a_bin_behind_a_link_or_open_to_all_is_not_read() {
        let disks = Disks::new("contents-links");
        let user = rustix::process::geteuid().as_raw().to_string();
        let (home, stick) = (disks.path("home/data"), disks.path("stick"));
        assert_eq!(disks.bins.len(), 2);
        assert_eq!(bins_of(&home, [stick.clone(), stick.clone()]).len(), 2);

        // Without its sticky bit, anybody can replace what is in it.
        let shared = stick.join(".Trash");
        fs::create_dir_all(shared.join(&user)).unwrap();
        assert_eq!(bins_of(&home, [stick.clone()]).len(), 2);
        fs::set_permissions(&shared, fs::Permissions::from_mode(0o1777)).unwrap();
        assert_eq!(bins_of(&home, [stick]).len(), 3);

        let other = disks.path("other");
        fs::create_dir(&other).unwrap();
        symlink(&disks.bins[1].folder, other.join(format!(".Trash-{user}"))).unwrap();
        assert_eq!(bins_of(&home, [other]).len(), 1);
    }

    #[test]
    fn what_gigas_moved_keeps_its_size_and_the_rest_is_measured() {
        use iced::futures::{StreamExt, executor};
        let disks = Disks::new("contents-sizes");
        disks.throw(0, "mine", "/nowhere/mine");
        disks.throw(0, "theirs", "/nowhere/theirs");
        let mine = disks
            .list()
            .into_iter()
            .find(|item| item.entry.trashed.ends_with("mine"));
        let mut mine = mine.unwrap().entry;
        mine.size = 12_345;
        disks.journal.add(mine).unwrap();

        let data = disks.path("home/data");
        let run = |known| -> Vec<_> {
            let stream = read(data.clone(), disks.journal.clone(), known, Arc::default());
            executor::block_on(stream.collect())
        };
        let events = run(HashMap::new());
        // The disks of this computer have bins too.
        let [Event::Listed(items, None), .., Event::Measured(sizes)] = events.as_slice() else {
            panic!("{events:?}");
        };
        let of = |name: &str| {
            let mut items = items.iter();
            items
                .find(|item| item.entry.trashed.ends_with(name))
                .unwrap()
        };
        assert!(of("mine").by_gigas && of("mine").measured);
        assert_eq!(of("mine").entry.size, 12_345);
        let theirs = of("theirs").entry.trashed.clone();
        let size = sizes.iter().find(|(path, _)| *path == theirs).unwrap().1;
        assert!(size >= 1_000);

        let events = run(HashMap::from([(theirs, 7)]));
        let Some(Event::Listed(items, _)) = events.first() else {
            panic!("{events:?}");
        };
        assert!(
            items
                .iter()
                .any(|item| item.measured && item.entry.size == 7)
        );
    }

    #[test]
    fn a_damaged_list_of_gigas_does_not_hide_the_bins() {
        let disks = Disks::new("contents-damaged");
        disks.throw(0, "a", "/nowhere/a");
        fs::write(disks.journal.file(), "{").unwrap();
        let (items, problem) = list(&disks.bins, &disks.journal);
        assert_eq!((items.len(), problem), (1, Some(Problem::Damaged)));
    }
}
