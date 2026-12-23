//! What waits next to the bin. Nothing here has moved: the user puts things
//! aside, looks at the list, and only then asks. It is forgotten when the window
//! closes.

use crate::engine::bin::Candidate;
use crate::engine::tree::NodeId;
use std::collections::HashSet;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq)]
pub struct Item {
    pub candidate: Candidate,
    /// Its place in the analysis on screen. `None` when it comes from another
    /// one.
    pub node: Option<NodeId>,
}

#[derive(Debug, Default)]
pub struct Waiting {
    items: Vec<Item>,
    /// Their paths: a list with thousands of copies asks for each of them.
    paths: HashSet<PathBuf>,
    /// The items, the files that stay in the place of copies, and the folders around both.
    /// What was taken out may still be there: it only says when a look is needed.
    around: HashSet<PathBuf>,
    /// The space that all of it frees at most.
    pub gain: u64,
}

impl Waiting {
    /// In the order they were added.
    pub fn items(&self) -> &[Item] {
        &self.items
    }

    /// Adds an item, which takes in those that it holds. False when it waits
    /// already, alone or with a folder that it is in.
    pub fn add(&mut self, item: Item) -> bool {
        if self.holding(&item.candidate.path).is_some() {
            return false;
        }
        let path = &item.candidate.path;
        if self.around.contains(path) {
            self.items
                .retain(|other| !other.candidate.path.starts_with(path));
            self.paths.retain(|other| !other.starts_with(path));
        }
        self.list(&item.candidate);
        self.items.push(item);
        true
    }

    /// What waits and is `path`, or holds it.
    pub fn holding(&self, path: &Path) -> Option<&Path> {
        let mut around = path.ancestors();
        around.find_map(|folder| self.paths.get(folder).map(PathBuf::as_path))
    }

    fn list(&mut self, candidate: &Candidate) {
        self.paths.insert(candidate.path.clone());
        let original = candidate.copy_of.as_ref().map(|original| &original.path);
        for path in std::iter::once(&candidate.path).chain(original) {
            for folder in path.ancestors() {
                if !self.around.insert(folder.to_path_buf()) {
                    break;
                }
            }
        }
    }

    /// The copy that waits because a file stays that is `path`, or in it.
    pub fn copy_that_needs(&self, path: &Path) -> Option<&Path> {
        if !self.around.contains(path) {
            return None;
        }
        let mut copies = self.items.iter().map(|item| &item.candidate);
        let copy = copies.find(|copy| {
            let original = copy.copy_of.as_ref();
            original.is_some_and(|original| original.path.starts_with(path))
        });
        copy.map(|copy| copy.path.as_path())
    }

    pub fn take_out(&mut self, path: &Path) {
        self.items.retain(|item| item.candidate.path != path);
        self.paths.remove(path);
    }

    pub fn clear(&mut self) {
        *self = Self::default();
    }

    /// Follows the items to a new analysis of `root`. `find` gives an item as it
    /// is there. Returns how many are no longer in it.
    pub fn follow(&mut self, root: &Path, find: impl Fn(&Path) -> Option<Item>) -> usize {
        let before = self.items.len();
        let items = std::mem::take(&mut self.items);
        self.paths.clear();
        self.around.clear();
        let items: Vec<_> = items
            .into_iter()
            .filter_map(|item| {
                if item.candidate.path.starts_with(root) {
                    let mut found = find(&item.candidate.path)?;
                    // The analysis does not know why it goes.
                    found.candidate.copy_of = item.candidate.copy_of;
                    Some(found)
                } else {
                    Some(Item { node: None, ..item })
                }
            })
            .collect();
        items.iter().for_each(|item| self.list(&item.candidate));
        self.items = items;
        before - self.items.len()
    }

    /// The analysis they come from is no longer on screen.
    pub fn detach(&mut self) {
        for item in &mut self.items {
            item.node = None;
        }
    }

    /// The items of the analysis on screen.
    pub fn nodes(&self) -> HashSet<NodeId> {
        self.items.iter().filter_map(|item| item.node).collect()
    }

    /// The sizes of the items that `chosen` accepts.
    pub fn size(&self, chosen: impl Fn(&Item) -> bool) -> u64 {
        self.items
            .iter()
            .filter(|item| chosen(item))
            .map(|item| item.candidate.size)
            .sum()
    }

    pub fn candidates(&self) -> Vec<(Candidate, Option<NodeId>)> {
        self.items
            .iter()
            .map(|item| (item.candidate.clone(), item.node))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::super::demo::{HOME, explorer, report};
    use super::*;

    #[test]
    fn a_folder_takes_in_what_it_holds_and_nothing_waits_twice() {
        let explorer = explorer(report(true));
        let tree = explorer.tree();
        let item = |path: &str| {
            let node = tree.find(&Path::new(HOME).join(path)).unwrap();
            Item {
                candidate: Candidate::new(tree, node, None),
                node: Some(node),
            }
        };
        let paths = |waiting: &Waiting| -> Vec<_> {
            let items = waiting.items().iter();
            items
                .map(|item| item.candidate.path.strip_prefix(HOME).unwrap().to_owned())
                .collect()
        };
        let mut waiting = Waiting::default();
        assert!(waiting.items().is_empty(), "nothing waits at the start");

        assert!(waiting.add(item(".cache/uv")));
        assert!(waiting.add(item("Jeux/Skyrim")));
        assert!(!waiting.add(item(".cache/uv")));
        assert!(waiting.add(item(".cache/colony-builds")));
        assert!(!waiting.add(item(".cache/colony-builds/Gigas-target")));
        assert!(waiting.add(item(".cache")));
        assert_eq!(
            paths(&waiting),
            [PathBuf::from("Jeux/Skyrim"), ".cache".into()]
        );
        assert_eq!(waiting.nodes().len(), 2);

        // The next analysis no longer has one of them.
        let gone = waiting.follow(Path::new(HOME), |path| {
            path.ends_with(".cache").then(|| item(".cache"))
        });
        assert_eq!((gone, waiting.items().len()), (1, 1));
        // The analysis of another disk: it waits all the same.
        assert_eq!(waiting.follow(Path::new("/mnt/Jeux"), |_| None), 0);
        assert_eq!(waiting.items()[0].node, None);
        assert!(waiting.size(|item| item.node.is_none()) > 0);
        assert_eq!(waiting.size(|item| item.node.is_some()), 0);

        waiting.take_out(&Path::new(HOME).join(".cache"));
        assert_eq!(waiting.holding(&Path::new(HOME).join(".cache/uv")), None);
        assert!(waiting.items().is_empty());
    }
}
