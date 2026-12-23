//! A part of a tree that was read again takes the place of the old one.
//!
//! The totals of a finished tree are taken apart, the new part joins, and
//! [`Tree::finish`] adds everything up as after a whole analysis. So a file with
//! names on both sides counts once, under the same name.

use super::{Kind, Node, NodeId, Tree};
use crate::engine::links::{Identity, Links, Name};
use std::collections::HashMap;

/// The tree with its new parts.
#[derive(Debug)]
pub struct Renewed {
    pub tree: Tree,
    /// Where each node of the old tree is now. `None` for what was replaced.
    kept: Vec<Option<NodeId>>,
    /// The same for each new part.
    fresh: Vec<Vec<Option<NodeId>>>,
}

impl Renewed {
    pub fn kept(&self, old: NodeId) -> Option<NodeId> {
        self.kept[old.index()]
    }

    /// Where `node` of the part `part` is now.
    pub fn fresh(&self, part: usize, node: NodeId) -> Option<NodeId> {
        self.fresh[part][node.index()]
    }
}

/// The names that a file has in what stays and in what was read again.
#[derive(Default)]
struct Shared {
    /// Of each side: the size and the number of names that the system gave.
    old: Option<(u64, Option<u32>)>,
    new: Option<(u64, Option<u32>)>,
    /// The names that the old analysis had not seen.
    unseen: u32,
    /// The names that were in the parts that go.
    replaced: u32,
    stay: Vec<Name>,
    come: Vec<Name>,
}

impl Shared {
    /// Whether another name of this file may be in what was not read again,
    /// where it was a file like the others: its size would count twice.
    fn is_unsure(&self) -> bool {
        let Some((size, total)) = self.new else {
            return false;
        };
        let known = (self.stay.len() + self.come.len()) as u32;
        let is_changed = !self.stay.is_empty() && self.old.is_some_and(|(old, _)| old != size);
        is_changed || total.is_some_and(|total| total.saturating_sub(known) > self.unseen)
    }

    fn size_and_total(&self) -> Option<(u64, Option<u32>)> {
        self.new.or_else(|| {
            let (size, total) = self.old?;
            Some((size, total.map(|total| total.saturating_sub(self.replaced))))
        })
    }
}

impl Tree {
    /// Puts each tree in the place of the node that comes with it. No node may be
    /// inside another one. `None` when only a whole analysis can tell which files
    /// count twice.
    pub fn renewed(&self, parts: &[(NodeId, Self)]) -> Option<Renewed> {
        let roots: Vec<_> = parts.iter().map(|(node, _)| *node).collect();
        let replaced = self.inside(&roots);
        let mut tree = Self {
            nodes: Vec::with_capacity(self.nodes.len()),
            children: Vec::new(),
            links: Links::default(),
        };
        let kept = tree.take_apart(self, |id| !replaced[id.index()], None);
        let mut fresh = Vec::new();
        for (node, part) in parts {
            let place = match self.parent(*node) {
                Some(parent) => (kept[parent.index()]?, self.name(*node)),
                None => (NodeId(0), self.name(*node)),
            };
            fresh.push(tree.take_apart(part, |_| true, Some(place)));
        }
        tree.links = self.links_with(parts, &kept, &fresh)?;
        tree.links.index();
        for file in tree.links.files() {
            for node in tree.links.names(file).filter_map(|name| name.node) {
                // Until one of them is counted.
                tree.nodes[node.index()].kind = Kind::CountedElsewhere;
            }
        }
        tree.finish();
        Some(Renewed { tree, kept, fresh })
    }

    /// Adds the entries of `other` that `keeps` accepts, as they were before its
    /// totals were added up. Its root goes to `place`, a folder and a name.
    fn take_apart(
        &mut self,
        other: &Self,
        keeps: impl Fn(NodeId) -> bool,
        place: Option<(NodeId, &std::ffi::OsStr)>,
    ) -> Vec<Option<NodeId>> {
        // What was taken out is still in the list of nodes.
        let mut is_there = vec![false; other.nodes.len()];
        for id in other.below(other.root()) {
            is_there[id.index()] = true;
        }
        let mut own: Vec<_> = other
            .nodes
            .iter()
            .map(|node| (node.size, node.small_size, node.seal))
            .collect();
        for (index, node) in other.nodes.iter().enumerate().skip(1) {
            if is_there[index] {
                let folder = &mut own[node.parent.index()];
                folder.0 -= node.size;
                folder.2 = folder.2.wrapping_sub(node.seal);
            }
        }
        for file in other.links.files() {
            if let Some(name) = other.links.counted(file) {
                let holder = &mut own[name.holder().index()];
                holder.0 -= other.links.size(file);
                if name.node.is_none() {
                    holder.1 -= other.links.size(file);
                }
            }
        }

        let mut places = vec![None; other.nodes.len()];
        for (index, node) in other.nodes.iter().enumerate() {
            let old = NodeId(index as u32);
            if !is_there[index] || !keeps(old) {
                continue;
            }
            let is_root = index == 0;
            let id = NodeId(u32::try_from(self.nodes.len()).expect("fewer than 4 billion entries"));
            let (parent, name) = match place.filter(|_| is_root) {
                Some((folder, name)) => (folder, name.into()),
                // A folder comes before what it holds.
                None if is_root => (id, node.name.clone()),
                None => (places[node.parent.index()].unwrap_or(id), node.name.clone()),
            };
            let (size, small_size, seal) = own[index];
            self.nodes.push(Node {
                name,
                parent,
                first_child: 0,
                children: 0,
                files: if node.is_folder() {
                    node.small_files
                } else {
                    node.files
                },
                small_files: node.small_files,
                small_size,
                size,
                modified: node.own_modified,
                own_modified: node.own_modified,
                seal,
                kind: node.kind,
            });
            places[index] = Some(id);
        }
        places
    }

    /// The files with several names of both sides.
    fn links_with(
        &self,
        parts: &[(NodeId, Self)],
        kept: &[Option<NodeId>],
        fresh: &[Vec<Option<NodeId>>],
    ) -> Option<Links> {
        let mut all: HashMap<Identity, Shared> = HashMap::new();
        let moved = |name: Name, places: &[Option<NodeId>]| {
            Some(Name {
                folder: places[name.folder.index()]?,
                node: match name.node {
                    Some(node) => Some(places[node.index()]?),
                    None => None,
                },
            })
        };
        let links = &self.links;
        for file in links.files() {
            let shared = all.entry(links.identity(file)).or_default();
            shared.old = Some((links.size(file), links.told(file)));
            shared.unseen = links.unseen(file).unwrap_or(0);
            for name in links.names(file) {
                match moved(name, kept) {
                    Some(name) => shared.stay.push(name),
                    None => shared.replaced += 1,
                }
            }
        }
        for ((_, part), places) in parts.iter().zip(fresh) {
            let links = &part.links;
            for file in links.files() {
                let shared = all.entry(links.identity(file)).or_default();
                shared.new = Some((links.size(file), links.told(file)));
                let names = links.names(file).filter_map(|name| moved(name, places));
                shared.come.extend(names);
            }
        }
        if all.values().any(Shared::is_unsure) {
            return None;
        }
        let mut links = Links::default();
        for (identity, shared) in &all {
            if let Some((size, total)) = shared.size_and_total() {
                for name in shared.stay.iter().chain(&shared.come) {
                    links.add(*identity, size, total, *name);
                }
            }
        }
        Some(links)
    }
}
