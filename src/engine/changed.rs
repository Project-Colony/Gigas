//! What became of the parts on screen since the analysis: a look at each one, and
//! nothing below it. A folder changes its date when something in it comes, goes or
//! gets another name.

use super::background;
use super::tree::{NodeId, Tree, nanoseconds};
use iced::futures::Stream;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// A part as the analysis saw it.
#[derive(Debug, Clone)]
pub struct Seen {
    pub node: NodeId,
    path: PathBuf,
    is_folder: bool,
    modified: i64,
}

impl Seen {
    pub fn new(tree: &Tree, node: NodeId) -> Self {
        let data = tree.node(node);
        Self {
            node,
            path: tree.path(node),
            is_folder: data.is_folder(),
            modified: data.own_modified(),
        }
    }
}

/// The parts that are not what the analysis saw.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct News {
    pub gone: Vec<NodeId>,
    pub changed: Vec<NodeId>,
}

/// Looks at each of `parts`, which are in `root`. A disk that was unplugged tells
/// nothing about them.
pub fn look(root: PathBuf, parts: Vec<Seen>) -> impl Stream<Item = News> {
    background::run(move |send| send(look_at(&root, &parts)))
}

fn look_at(root: &Path, parts: &[Seen]) -> News {
    let mut news = News::default();
    for part in parts {
        match fs::symlink_metadata(&part.path) {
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
            Err(error) if error.kind() == io::ErrorKind::NotFound => news.gone.push(part.node),
            // Another right, or a disk that does not answer: nothing is known.
            Err(_) => {}
        }
    }
    if !news.gone.is_empty() && !root.is_dir() {
        return News::default();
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
        assert_eq!(look_at(top, &parts), News::default());

        fs::remove_dir_all(top.join("gone")).unwrap();
        write(&top.join("added/new"), 10);
        write(&top.join("deep/deeper/new"), 10);
        write(&top.join("written"), 200_000);
        fs::remove_file(top.join("replaced")).unwrap();
        fs::create_dir(top.join("replaced")).unwrap();
        let news = look_at(top, &parts);
        assert_eq!(news.gone, [node("gone")]);
        let changed = if cfg!(windows) {
            vec!["written", "replaced"]
        } else {
            vec!["added", "deep/deeper", "written", "replaced"]
        };
        let changed: Vec<_> = changed.into_iter().map(node).collect();
        assert_eq!(news.changed, changed);

        assert_eq!(
            look_at(Path::new("/nowhere/gigas"), &parts),
            News::default(),
            "a disk that is away"
        );
    }
}
