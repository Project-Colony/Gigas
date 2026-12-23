//! A folder as it was at an analysis of the past.

use super::History;
use crate::engine::tree::{Kind, NodeId, Tree};
use std::collections::HashMap;
use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};

/// What a folder held then, as far as it was kept.
#[derive(Debug, Clone, PartialEq)]
pub struct Past {
    /// In seconds since 1970.
    pub date: i64,
    pub size: u64,
    pub parts: Vec<PastPart>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PastPart {
    pub path: PathBuf,
    /// The same folder today. `None` when it is gone.
    pub node: Option<NodeId>,
    pub size: u64,
    /// What it held itself. Empty below the second ring.
    pub inside: Vec<Self>,
}

impl PastPart {
    pub fn name(&self) -> &OsStr {
        self.path.file_name().unwrap_or(self.path.as_os_str())
    }
}

impl History {
    /// The folder `node` of `tree`, as it was at the analysis `column`. Its parts
    /// are in the order of today, so that they stay in their place; those that
    /// are gone come last. `None` when its size was not kept.
    pub fn past(&self, tree: &Tree, node: NodeId, column: usize) -> Option<Past> {
        let path = tree.path(node);
        let size = self.series_of(&path)?.at(column)?;
        // The folders of each folder, for the two rings.
        let top = path.strip_prefix(&self.root).ok()?;
        let mut held: HashMap<&Path, Vec<(&Path, u64)>> = HashMap::new();
        for series in &self.folders {
            let below = series.path.strip_prefix(top).ok();
            if below.is_none_or(|below| !(1..=2).contains(&below.components().count())) {
                continue;
            }
            if let (Some(parent), Some(size)) = (series.path.parent(), series.at(column))
                && size > 0
            {
                held.entry(parent).or_default().push((&series.path, size));
            }
        }
        Some(Past {
            date: self.columns[column].date,
            size,
            parts: self.parts(tree, Some(node), top, &held),
        })
    }

    fn parts(
        &self,
        tree: &Tree,
        today: Option<NodeId>,
        folder: &Path,
        held: &HashMap<&Path, Vec<(&Path, u64)>>,
    ) -> Vec<PastPart> {
        let ranks: HashMap<OsString, (usize, NodeId)> = today
            .into_iter()
            .flat_map(|node| tree.children(node).iter().enumerate())
            .filter(|(_, node)| matches!(tree.node(**node).kind, Kind::Folder | Kind::LeftOut))
            .map(|(rank, node)| (tree.name(*node).to_owned(), (rank, *node)))
            .collect();
        let known = held.get(folder).map(Vec::as_slice).unwrap_or_default();
        let mut parts: Vec<_> = known
            .iter()
            .map(|(path, size)| {
                let today = path.file_name().and_then(|name| ranks.get(name));
                let node = today.map(|(_, node)| *node);
                let part = PastPart {
                    path: self.root.join(path),
                    node,
                    size: *size,
                    inside: self.parts(tree, node, path, held),
                };
                (today.map_or(usize::MAX, |(rank, _)| *rank), part)
            })
            .collect();
        parts.sort_by_key(|(rank, part)| (*rank, std::cmp::Reverse(part.size)));
        parts.into_iter().map(|(_, part)| part).collect()
    }
}
