//! Files that have several names (hard links), so that each counts once.

use super::tree::NodeId;
use std::collections::HashMap;

/// One of the names of a file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Name {
    pub folder: NodeId,
    /// The name's own node. A small file has none.
    pub node: Option<NodeId>,
}

impl Name {
    /// The node whose size holds the file when this name is the counted one.
    pub fn holder(&self) -> NodeId {
        self.node.unwrap_or(self.folder)
    }
}

/// What tells a file from every other one: its disk and its number there.
pub type Identity = (u64, u64);

#[derive(Debug, Clone)]
struct SharedFile {
    /// Kept for a folder that is read again on its own.
    identity: Identity,
    size: u64,
    /// How many names it has, those outside of the analysis included. Some
    /// systems do not say; `finish` then takes the number of names seen.
    total: Option<u32>,
    /// Where its names are in `Links::names`.
    first: u32,
    seen: u32,
    counted: Option<Name>,
}

#[derive(Debug, Clone, Default)]
pub struct Links {
    /// Empty once the analysis is finished.
    known: HashMap<Identity, u32>,
    files: Vec<SharedFile>,
    names: Vec<(u32, Name)>,
}

impl Links {
    /// Returns whether the file was unknown.
    pub fn add(&mut self, identity: Identity, size: u64, total: Option<u32>, name: Name) -> bool {
        let next = self.files.len() as u32;
        let file = *self.known.entry(identity).or_insert(next);
        if file == next {
            self.files.push(SharedFile {
                identity,
                size,
                total,
                first: 0,
                seen: 0,
                counted: None,
            });
        }
        self.names.push((file, name));
        file == next
    }

    pub fn finish(&mut self) {
        self.known = HashMap::new();
        self.index();
    }

    /// Groups the names by file.
    pub fn index(&mut self) {
        self.names.sort_by_key(|(file, _)| *file);
        for file in &mut self.files {
            file.first = 0;
            file.seen = 0;
        }
        for (position, (file, _)) in self.names.iter().enumerate() {
            let file = &mut self.files[*file as usize];
            if file.seen == 0 {
                file.first = position as u32;
            }
            file.seen += 1;
        }
    }

    /// The files, as numbers to give to the functions below.
    pub fn files(&self) -> std::ops::Range<usize> {
        0..self.files.len()
    }

    pub fn identity(&self, file: usize) -> Identity {
        self.files[file].identity
    }

    /// How many names it has that this analysis did not see. `None` where the
    /// system does not say.
    pub fn unseen(&self, file: usize) -> Option<u32> {
        let file = &self.files[file];
        file.total.map(|total| total.saturating_sub(file.seen))
    }

    /// As the system gave it.
    pub fn told(&self, file: usize) -> Option<u32> {
        self.files[file].total
    }

    pub fn size(&self, file: usize) -> u64 {
        self.files[file].size
    }

    /// How many names the file has, seen or not.
    pub fn total(&self, file: usize) -> u32 {
        let file = &self.files[file];
        file.total.unwrap_or(file.seen).max(file.seen)
    }

    pub fn names(&self, file: usize) -> impl Iterator<Item = Name> {
        let file = &self.files[file];
        let first = file.first as usize;
        self.names[first..first + file.seen as usize]
            .iter()
            .map(|(_, name)| *name)
    }

    /// The name under which the file is counted.
    pub fn counted(&self, file: usize) -> Option<Name> {
        self.files[file].counted
    }

    pub fn count_under(&mut self, file: usize, name: Name) {
        self.files[file].counted = Some(name);
    }

    /// Drops every name that `gone` accepts, and returns the files that lost
    /// one.
    pub fn forget(&mut self, gone: impl Fn(Name) -> bool) -> Vec<usize> {
        let mut changed = Vec::new();
        let files = &mut self.files;
        self.names.retain(|(file, name)| {
            let gone = gone(*name);
            if gone {
                let shared = &mut files[*file as usize];
                shared.total = shared.total.map(|total| total.saturating_sub(1));
                if shared.counted == Some(*name) {
                    shared.counted = None;
                }
                changed.push(*file as usize);
            }
            !gone
        });
        changed.dedup();
        self.index();
        changed
    }
}
