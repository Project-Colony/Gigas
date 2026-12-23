//! What an analysis found: every folder, and every file of 64 KiB or more.
//!
//! Smaller files are most of the files and a few percent of the space, so each
//! folder only keeps their number and their total. A node is always created
//! after its folder, which lets the passes below run over a flat list.

mod renewal;

use super::links::{Identity, Links, Name};
use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};
use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// Below this allocated size, a file is only counted in its folder.
pub const SMALL_FILE: u64 = 64 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct NodeId(u32);

impl NodeId {
    fn index(self) -> usize {
        self.0 as usize
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Folder,
    File,
    /// A file that has other names (hard links), counted here.
    SharedFile,
    /// Another name of a file that is counted elsewhere: its size is zero.
    CountedElsewhere,
    /// Another file system, seen and not entered.
    Mount,
    /// A btrfs subvolume, seen and not entered.
    Subvolume,
    /// A folder that the user does not want to be read.
    LeftOut,
    /// It was there during the analysis and is not any more.
    Gone,
}

impl Kind {
    /// Whether it is another disk, or a part of one, that was not entered.
    pub fn is_elsewhere(self) -> bool {
        matches!(self, Self::Mount | Self::Subvolume)
    }

    fn is_a_file(self) -> bool {
        matches!(self, Self::File | Self::SharedFile | Self::CountedElsewhere)
    }
}

#[derive(Debug, Clone)]
pub struct Node {
    name: Box<OsStr>,
    parent: NodeId,
    first_child: u32,
    children: u32,
    /// Files in the folder and below it, small ones included. 1 for a file.
    pub files: u32,
    /// Small files directly in the folder.
    pub small_files: u32,
    pub small_size: u64,
    /// The space taken on the disk, everything below included.
    pub size: u64,
    /// The most recent change of anything inside, in nanoseconds since 1970.
    modified: i64,
    /// The same for the entry alone, with the small files of a folder.
    own_modified: i64,
    /// A sum over the name, length and date of everything inside. A second
    /// analysis that finds the same sum found the same files.
    pub seal: u64,
    pub kind: Kind,
}

impl Node {
    pub fn is_folder(&self) -> bool {
        self.kind == Kind::Folder
    }

    /// The date of the entry itself, or of the last of its small files.
    pub fn own_modified(&self) -> i64 {
        self.own_modified
    }

    pub fn modified(&self) -> SystemTime {
        let distance = Duration::from_nanos(self.modified.unsigned_abs());
        let date = if self.modified < 0 {
            UNIX_EPOCH.checked_sub(distance)
        } else {
            UNIX_EPOCH.checked_add(distance)
        };
        date.unwrap_or(UNIX_EPOCH)
    }
}

/// A date as nanoseconds since 1970. Dates outside of what 64 bits hold (the
/// years 1677 to 2262) are damaged ones and stop at the nearest limit.
pub fn nanoseconds(date: SystemTime) -> i64 {
    match date.duration_since(UNIX_EPOCH) {
        Ok(after) => i64::try_from(after.as_nanos()).unwrap_or(i64::MAX),
        Err(before) => i64::try_from(before.duration().as_nanos()).map_or(i64::MIN, |n| -n),
    }
}

/// One entry as the scan hands it over.
pub struct Found<'a> {
    pub name: &'a OsStr,
    pub kind: Kind,
    pub size: u64,
    pub modified: i64,
    pub seal: u64,
}

#[derive(Debug, Clone)]
pub struct Tree {
    nodes: Vec<Node>,
    /// The children of every node, one block per folder, largest first.
    children: Vec<NodeId>,
    links: Links,
}

impl Tree {
    /// Starts a tree at `root`, whose own name is its whole path.
    pub fn new<'a>(root: &'a Path, mut found: Found<'a>) -> Self {
        found.name = root.as_os_str();
        let mut tree = Self {
            nodes: Vec::new(),
            children: Vec::new(),
            links: Links::default(),
        };
        tree.push(NodeId(0), found);
        tree
    }

    fn push(&mut self, parent: NodeId, found: Found) -> NodeId {
        let id = NodeId(u32::try_from(self.nodes.len()).expect("fewer than 4 billion entries"));
        self.nodes.push(Node {
            name: found.name.into(),
            parent,
            first_child: 0,
            children: 0,
            files: u32::from(found.kind.is_a_file()),
            small_files: 0,
            small_size: 0,
            size: found.size,
            modified: found.modified,
            own_modified: found.modified,
            seal: found.seal,
            kind: found.kind,
        });
        id
    }

    /// Adds an entry to `folder`. A small file has no node of its own.
    pub fn add(&mut self, folder: NodeId, found: Found) -> Option<NodeId> {
        if found.kind == Kind::File && found.size < SMALL_FILE {
            self.add_small(folder, &found, found.size);
            return None;
        }
        Some(self.push(folder, found))
    }

    fn add_small(&mut self, folder: NodeId, found: &Found, size: u64) {
        let folder = &mut self.nodes[folder.index()];
        folder.small_files += 1;
        folder.small_size += size;
        folder.files = folder.files.saturating_add(1);
        folder.size += size;
        folder.modified = folder.modified.max(found.modified);
        folder.own_modified = folder.own_modified.max(found.modified);
        folder.seal = folder.seal.wrapping_add(found.seal);
    }

    /// Adds one of the names of a file that may have several. The file is
    /// counted by [`Tree::finish`], once. Returns its node, if it has one, and
    /// whether the file was unknown.
    pub fn add_link(
        &mut self,
        folder: NodeId,
        mut found: Found,
        identity: Identity,
        names: Option<u32>,
    ) -> (Option<NodeId>, bool) {
        let size = std::mem::take(&mut found.size);
        let node = if size < SMALL_FILE {
            self.add_small(folder, &found, 0);
            None
        } else {
            found.kind = Kind::CountedElsewhere;
            Some(self.push(folder, found))
        };
        let is_new = self.links.add(identity, size, names, Name { folder, node });
        (node, is_new)
    }

    /// Counts the shared files, adds every folder up into its parent and sorts
    /// each folder by size. Call it once, after the last entry.
    pub fn finish(&mut self) {
        self.links.finish();
        for file in self.links.files() {
            self.count_shared_file(file);
            self.mark_shared_file(file);
        }

        for index in (1..self.nodes.len()).rev() {
            let (before, rest) = self.nodes.split_at_mut(index);
            let node = &rest[0];
            let parent = &mut before[node.parent.index()];
            parent.size += node.size;
            parent.files = parent.files.saturating_add(node.files);
            parent.modified = parent.modified.max(node.modified);
            parent.seal = parent.seal.wrapping_add(node.seal);
            parent.children += 1;
        }

        let mut next = 0;
        for node in &mut self.nodes {
            node.first_child = next;
            next += node.children;
        }
        self.children = vec![NodeId(0); next as usize];
        let mut filled = vec![0_u32; self.nodes.len()];
        for (index, node) in self.nodes.iter().enumerate().skip(1) {
            let parent = node.parent.index();
            let slot = self.nodes[parent].first_child + filled[parent];
            self.children[slot as usize] = NodeId(index as u32);
            filled[parent] += 1;
        }
        for index in 0..self.nodes.len() {
            self.sort_children(NodeId(index as u32));
        }
        self.nodes.shrink_to_fit();
    }

    /// Counts a file with several names under the first of them in path order,
    /// so that two analyses of the same files agree. Returns the node that got
    /// the size, or `None` when no name is left.
    fn count_shared_file(&mut self, file: usize) -> Option<NodeId> {
        let first = self
            .links
            .names(file)
            .min_by(|a, b| self.path_order(a.holder(), b.holder()))?;
        self.links.count_under(file, first);
        let size = self.links.size(file);
        let holder = &mut self.nodes[first.holder().index()];
        holder.size += size;
        if first.node.is_none() {
            holder.small_size += size;
        }
        Some(first.holder())
    }

    /// Says on the counted name whether the file has others.
    fn mark_shared_file(&mut self, file: usize) {
        if let Some(node) = self.links.counted(file).and_then(|name| name.node) {
            self.nodes[node.index()].kind = if self.links.total(file) > 1 {
                Kind::SharedFile
            } else {
                Kind::File
            };
        }
    }

    fn path_order(&self, a: NodeId, b: NodeId) -> Ordering {
        let depth = |id| self.ancestors(id).count();
        let (depth_a, depth_b) = (depth(a), depth(b));
        let (mut a, mut b) = (a, b);
        for _ in depth_b..depth_a {
            a = self.nodes[a.index()].parent;
        }
        for _ in depth_a..depth_b {
            b = self.nodes[b.index()].parent;
        }
        if a == b {
            return depth_a.cmp(&depth_b);
        }
        while self.nodes[a.index()].parent != self.nodes[b.index()].parent {
            a = self.nodes[a.index()].parent;
            b = self.nodes[b.index()].parent;
        }
        self.name(a).cmp(self.name(b))
    }

    fn block(&self, folder: NodeId) -> std::ops::Range<usize> {
        let node = &self.nodes[folder.index()];
        let first = node.first_child as usize;
        first..first + node.children as usize
    }

    fn sort_children(&mut self, folder: NodeId) {
        let block = self.block(folder);
        let nodes = &self.nodes;
        self.children[block].sort_unstable_by(|a, b| {
            let (a, b) = (&nodes[a.index()], &nodes[b.index()]);
            b.size.cmp(&a.size).then_with(|| a.name.cmp(&b.name))
        });
    }

    /// Whether an entry is on the disk and counts, as far as is known: neither it nor
    /// what holds it was taken out.
    pub fn is_there(&self, id: NodeId) -> bool {
        let is_closed = |above| matches!(self.node(above).kind, Kind::Gone | Kind::LeftOut);
        self.node(id).kind != Kind::Gone && !self.ancestors(id).any(is_closed)
    }

    pub fn root(&self) -> NodeId {
        NodeId(0)
    }

    pub fn node(&self, id: NodeId) -> &Node {
        &self.nodes[id.index()]
    }

    /// The name of an entry, and the whole path for the root.
    pub fn name(&self, id: NodeId) -> &OsStr {
        &self.nodes[id.index()].name
    }

    pub fn parent(&self, id: NodeId) -> Option<NodeId> {
        (id != self.root()).then(|| self.nodes[id.index()].parent)
    }

    /// The folders that hold `id`, from the nearest to the root.
    pub fn ancestors(&self, id: NodeId) -> impl Iterator<Item = NodeId> {
        std::iter::successors(self.parent(id), |id| self.parent(*id))
    }

    /// What a folder holds, largest first, without its small files.
    pub fn children(&self, folder: NodeId) -> &[NodeId] {
        &self.children[self.block(folder)]
    }

    /// `id` and everything below it. A folder comes before what it holds.
    pub fn below(&self, id: NodeId) -> impl Iterator<Item = NodeId> {
        let mut waiting = vec![id];
        std::iter::from_fn(move || {
            let next = waiting.pop()?;
            waiting.extend(self.children(next).iter().rev());
            Some(next)
        })
    }

    pub fn path(&self, id: NodeId) -> PathBuf {
        let mut names: Vec<_> = self.ancestors(id).map(|id| self.name(id)).collect();
        names.reverse();
        names.push(self.name(id));
        names.iter().collect()
    }

    /// The entry at `path`. `None` outside of the tree and for a small file.
    pub fn find(&self, path: &Path) -> Option<NodeId> {
        let below = path.strip_prefix(self.name(self.root())).ok()?;
        below.components().try_fold(self.root(), |folder, part| {
            self.children(folder)
                .iter()
                .copied()
                .find(|child| self.name(*child) == part.as_os_str())
        })
    }

    /// The same for many paths, which can be in folders with thousands of files.
    pub fn find_each<'a>(&self, paths: impl Iterator<Item = &'a Path>) -> Vec<Option<NodeId>> {
        let mut folders: HashMap<&Path, HashMap<&OsStr, NodeId>> = HashMap::new();
        paths
            .map(|path| {
                let (folder, name) = (path.parent()?, path.file_name()?);
                let inside = folders.entry(folder).or_insert_with(|| {
                    let folder = self.find(folder).into_iter();
                    let children = folder.flat_map(|folder| self.children(folder));
                    children.map(|child| (self.name(*child), *child)).collect()
                });
                inside.get(name).copied()
            })
            .collect()
    }

    /// The files of at least `minimum` bytes that have not changed since
    /// `unchanged_since`, largest first.
    pub fn large_files(&self, minimum: u64, unchanged_since: Option<SystemTime>) -> Vec<NodeId> {
        let limit = unchanged_since.map_or(i64::MAX, nanoseconds);
        let mut files: Vec<_> = self
            .below(self.root())
            .filter(|id| {
                let node = self.node(*id);
                matches!(node.kind, Kind::File | Kind::SharedFile)
                    && node.size >= minimum
                    && node.modified <= limit
            })
            .collect();
        files.sort_by_key(|id| std::cmp::Reverse(self.node(*id).size));
        files
    }

    /// The most that can be freed by removing all of `selected`: a file that
    /// keeps a name outside of the selection frees nothing.
    pub fn gain(&self, selected: &[NodeId]) -> u64 {
        let inside = self.inside(selected);
        let tops: HashSet<_> = selected.iter().copied().collect();
        let sizes: u64 = selected
            .iter()
            .filter(|id| !self.ancestors(**id).any(|above| tops.contains(&above)))
            .map(|id| self.node(*id).size)
            .sum();
        let kept: u64 = self
            .links
            .files()
            .filter(|file| {
                let is_inside = |name: Name| inside[name.holder().index()];
                self.links.counted(*file).is_some_and(is_inside)
                    && (self
                        .links
                        .names(*file)
                        .filter(|name| is_inside(*name))
                        .count() as u32)
                        < self.links.total(*file)
            })
            .map(|file| self.links.size(file))
            .sum();
        sizes - kept
    }

    /// For every node, whether it is one of `selected` or below one.
    fn inside(&self, selected: &[NodeId]) -> Vec<bool> {
        let mut inside = vec![false; self.nodes.len()];
        for id in selected {
            inside[id.index()] = true;
        }
        for index in 1..self.nodes.len() {
            inside[index] |= inside[self.nodes[index].parent.index()];
        }
        inside
    }

    /// Takes an entry out after it went to the bin. A shared file whose
    /// counted name leaves is counted under one of the names that stay. Every
    /// other [`NodeId`] stays valid.
    pub fn remove(&mut self, id: NodeId) {
        let Some(parent) = self.parent(id) else {
            return;
        };
        let block = self.block(parent);
        if let Some(position) = self.children(parent).iter().position(|child| *child == id) {
            self.children[block][position..].rotate_left(1);
            self.nodes[parent.index()].children -= 1;
        }
        self.discount(&[id]);
        self.nodes[id.index()].kind = Kind::Gone;
    }

    /// Forgets what a folder holds, as if it had not been read. It stays in its
    /// place with a size of zero.
    pub fn leave_out(&mut self, id: NodeId) {
        if self.node(id).is_folder() && self.parent(id).is_some() {
            self.empty(&[id], Kind::LeftOut);
        }
    }

    /// The same for what is no longer on the disk. None of `ids` is inside another
    /// one, or the start of the tree.
    pub fn mark_gone(&mut self, ids: &[NodeId]) {
        self.empty(ids, Kind::Gone);
    }

    fn empty(&mut self, ids: &[NodeId], kind: Kind) {
        self.discount(ids);
        let mut around = HashSet::new();
        for id in ids {
            let node = &mut self.nodes[id.index()];
            node.kind = kind;
            node.children = 0;
            (node.files, node.size) = (0, 0);
            (node.small_files, node.small_size) = (0, 0);
            around.insert(node.parent);
        }
        for folder in around {
            self.sort_children(folder);
        }
    }

    /// Takes entries and everything below them out of the totals, in one pass over
    /// the tree: the window waits for it.
    fn discount(&mut self, ids: &[NodeId]) {
        let inside = self.inside(ids);
        // Sorted once at the end: thousands of files can share a folder.
        let mut changed = HashSet::new();
        for id in ids {
            let (size, files) = (self.node(*id).size, self.node(*id).files);
            let around: Vec<_> = self.ancestors(*id).collect();
            for folder in around {
                let node = &mut self.nodes[folder.index()];
                node.size -= size;
                node.files = node.files.saturating_sub(files);
                changed.insert(folder);
            }
        }

        for file in self.links.forget(|name| inside[name.holder().index()]) {
            if self.links.counted(file).is_none()
                && let Some(holder) = self.count_shared_file(file)
            {
                let size = self.links.size(file);
                let holders: Vec<_> = self.ancestors(holder).collect();
                for folder in holders {
                    self.nodes[folder.index()].size += size;
                    changed.insert(folder);
                }
            }
            self.mark_shared_file(file);
        }
        for folder in changed {
            self.sort_children(folder);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two backups that share their files, as `rsync --link-dest` makes them.
    /// The window waits while one is taken out.
    #[test]
    fn removing_thousands_of_shared_files_is_quick() {
        fn found(name: &str, kind: Kind, size: u64) -> Found<'_> {
            Found {
                name: name.as_ref(),
                kind,
                size,
                modified: 0,
                seal: 0,
            }
        }
        let mut tree = Tree::new(Path::new("/backups"), found("", Kind::Folder, 0));
        let days = ["monday", "tuesday"]
            .map(|day| tree.add(tree.root(), found(day, Kind::Folder, 0)).unwrap());
        for file in 0..30_000 {
            for day in days {
                let name = format!("photo-{file}");
                let found = found(&name, Kind::File, 100_000 + file * 512);
                tree.add_link(day, found, (1, file), Some(2));
            }
        }
        tree.finish();
        let whole = tree.node(tree.root()).size;
        let start = std::time::Instant::now();
        tree.remove(days[0]);

        assert!(
            start.elapsed() < Duration::from_secs(5),
            "{:?}",
            start.elapsed()
        );
        assert_eq!(tree.node(days[1]).size, whole);
        let sizes: Vec<_> = tree
            .children(days[1])
            .iter()
            .map(|id| tree.node(*id).size)
            .collect();
        assert!(sizes.is_sorted_by(|a, b| a >= b));
    }
}
