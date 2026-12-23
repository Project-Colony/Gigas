//! What became of the parts on screen since the analysis: a look at each one, and
//! nothing below it. A folder changes its date when something in it comes, goes or
//! gets another name. What was gone may be back.

use super::background;
use super::presence::Top;
use super::tree::{Kind, NodeId, Tree, nanoseconds};
use iced::futures::Stream;
use std::fs;
use std::io;
use std::path::PathBuf;

/// A part as the analysis saw it.
#[derive(Debug, Clone)]
pub struct Seen {
    pub node: NodeId,
    path: PathBuf,
    is_folder: bool,
    /// An earlier look did not find it.
    was_gone: bool,
    modified: i64,
}

impl Seen {
    pub fn new(tree: &Tree, node: NodeId) -> Self {
        let data = tree.node(node);
        Self {
            node,
            path: tree.path(node),
            is_folder: data.is_folder(),
            was_gone: data.kind == Kind::Gone,
            modified: data.own_modified(),
        }
    }
}

/// The parts that are not what the analysis saw.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct News {
    pub gone: Vec<NodeId>,
    pub changed: Vec<NodeId>,
    /// They were gone and are there again.
    pub back: Vec<NodeId>,
    /// The disks that are no longer where they were read. Nothing is known about the
    /// parts in them.
    pub away: Vec<PathBuf>,
}

/// Looks at each of `parts`, which are in one of `tops`. A disk that was unplugged
/// tells nothing about them.
pub fn look(tops: Vec<Top>, parts: Vec<Seen>) -> impl Stream<Item = News> {
    background::run(move |send| send(look_at(&tops, &parts)))
}

fn look_at(tops: &[Top], parts: &[Seen]) -> News {
    let away = tops.iter().filter(|top| top.is_away());
    let mut news = News {
        away: away.map(|top| top.path.clone()).collect(),
        ..News::default()
    };
    for part in parts {
        if news.away.iter().any(|top| part.path.starts_with(top)) {
            continue;
        }
        match fs::symlink_metadata(&part.path) {
            Ok(_) if part.was_gone => news.back.push(part.node),
            Ok(now) => {
                // Windows brings the date of a folder up to date later in the list
                // that the analysis reads.
                let date = now.modified().map(nanoseconds).ok();
                let has_other_date = if part.is_folder {
                    !cfg!(windows) && date.is_some_and(|date| date > part.modified)
                } else {
                    date.is_some_and(|date| date != part.modified)
                };
                if has_other_date || now.is_dir() != part.is_folder {
                    news.changed.push(part.node);
                }
            }
            Err(_) if part.was_gone => {}
            Err(error) if error.kind() == io::ErrorKind::NotFound => news.gone.push(part.node),
            // Another right, or a disk that does not answer: nothing is known.
            Err(_) => {}
        }
    }
    news
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::scan::tests::{read, write};
    use crate::preferences::tests::Folder;

    #[test]
    fn what_is_gone_and_what_changed_are_told_apart() {
        let folder = Folder::new("changed");
        let top = &folder.0;
        for name in ["same", "gone", "added", "deep/deeper"] {
            write(&top.join(name).join("file"), 100_000);
        }
        write(&top.join("written"), 100_000);
        write(&top.join("replaced"), 100_000);
        // A small file with a later date than its folder is no change.
        write(&top.join("same/small"), 10);
        let tree = read(top).tree;
        let node = |path: &str| tree.find(&top.join(path)).unwrap();
        let names = [
            "same",
            "gone",
            "added",
            "deep",
            "deep/deeper",
            "written",
            "replaced",
        ];
        let parts = || names.map(|name| Seen::new(&tree, node(name))).into();
        let parts: Vec<Seen> = parts();
        let tops = [Top::of(top)];
        assert_eq!(look_at(&tops, &parts), News::default());

        fs::remove_dir_all(top.join("gone")).unwrap();
        write(&top.join("added/new"), 10);
        write(&top.join("deep/deeper/new"), 10);
        write(&top.join("written"), 200_000);
        fs::remove_file(top.join("replaced")).unwrap();
        fs::create_dir(top.join("replaced")).unwrap();
        let news = look_at(&tops, &parts);
        assert_eq!(news.gone, [node("gone")]);
        let changed = if cfg!(windows) {
            vec!["written", "replaced"]
        } else {
            vec!["added", "deep/deeper", "written", "replaced"]
        };
        let changed: Vec<_> = changed.into_iter().map(node).collect();
        assert_eq!(news.changed, changed);

        let mut later = read(top).tree;
        let written = later.find(&top.join("written")).unwrap();
        later.mark_gone(&[written]);
        let news = look_at(&tops, &[Seen::new(&later, written)]);
        assert_eq!((news.back, news.changed), (vec![written], Vec::new()));

        // The disk is unmounted, and its empty folder stays.
        let elsewhere = top.with_extension("elsewhere");
        fs::rename(top, &elsewhere).unwrap();
        for _ in 0..2 {
            let news = look_at(&tops, &parts);
            assert_eq!(news.away, std::slice::from_ref(top));
            assert!(news.gone.is_empty() && news.changed.is_empty());
            let _ = fs::create_dir(top);
        }
        fs::remove_dir(top).unwrap();
        fs::rename(&elsewhere, top).unwrap();
        assert_eq!(look_at(&tops, &parts).away, Vec::<PathBuf>::new());
    }
}
