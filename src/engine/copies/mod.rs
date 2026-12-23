//! Files with the same content at several places, in the folders that the user picked.
//!
//! [`search`] finds them by their whole content. [`share`] makes them use the same
//! blocks of the disk, and removes nothing. Sending one to the bin goes through
//! [`super::bin`], which compares both files once more right before the move.

mod blocks;
pub mod compare;
mod rules;
pub mod search;
pub mod share;
#[cfg(test)]
pub mod tests;

pub use compare::Stamp;
pub use rules::Stays;

use super::scan::seal_of_file;
use super::tree::NodeId;
use std::cmp::Reverse;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

/// One of the files that have the same content.
#[derive(Debug, Clone, PartialEq)]
pub struct Twin {
    pub path: PathBuf,
    /// Its place in the analysis on screen.
    pub node: Option<NodeId>,
    /// What it was when it was read.
    pub stamp: Stamp,
    /// The seal of its node then. The analysis can be older than the search.
    pub seal: u64,
    /// The space it takes when it shares nothing.
    pub taken: u64,
    pub disk: Disk,
    /// Two files of a group with the same number use the same blocks.
    pub blocks: usize,
    /// Why it does not go to the bin.
    pub stays: Option<Stays>,
    pub is_downloaded: bool,
}

/// The disk of a file, as far as sharing goes.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Disk {
    /// What tells it from the others. `None` where the system does not say.
    pub name: Option<String>,
    /// `btrfs`, `ext4`.
    pub format: String,
}

impl Twin {
    /// Whether an analysis with this seal saw the file that was compared.
    pub fn is_sealed(&self, seal: u64) -> bool {
        let name = self.path.file_name().unwrap_or_default();
        let own = self.stamp.modified;
        let own = own.map(|date| seal_of_file(name, self.stamp.length, date));
        seal == self.seal || own == Some(seal)
    }
}

impl Disk {
    /// Whether two of its files can use the same blocks. XFS can refuse later: old
    /// disks were made without it.
    pub fn can_share(&self) -> bool {
        self.name.is_some() && matches!(self.format.as_str(), "btrfs" | "xfs" | "bcachefs")
    }
}

/// Files with the same content.
#[derive(Debug, Clone, PartialEq)]
pub struct Group {
    /// Stays the same when other groups go.
    pub number: u32,
    pub length: u64,
    /// In path order, at least two.
    pub twins: Vec<Twin>,
    /// The one that stays whatever happens.
    pub kept: usize,
}

impl Group {
    pub fn new(number: u32, length: u64, mut twins: Vec<Twin>) -> Self {
        twins.sort_by(|a, b| a.path.cmp(&b.path));
        let kept = proposed(&twins);
        Self {
            number,
            length,
            twins,
            kept,
        }
    }

    pub fn kept(&self) -> &Twin {
        &self.twins[self.kept]
    }

    /// All but the one that stays.
    pub fn others(&self) -> impl Iterator<Item = &Twin> {
        let twins = self.twins.iter().enumerate();
        twins
            .filter(|(index, _)| *index != self.kept)
            .map(|(_, twin)| twin)
    }

    /// Those that can use the blocks of the kept one and do not yet.
    pub fn to_share(&self) -> impl Iterator<Item = &Twin> {
        let kept = self.kept();
        self.twins.iter().filter(|twin| {
            twin.blocks != kept.blocks && kept.disk.can_share() && twin.disk == kept.disk
        })
    }

    /// The space that sharing gives back at most: files that already share theirs
    /// free it once.
    pub fn gain_of_sharing(&self) -> u64 {
        space_of(self.to_share())
    }

    /// The space that comes back at most when the files that `goes` accepts are gone.
    /// Blocks that a file uses that stays do not.
    pub fn gain_of_removing(&self, goes: impl Fn(&Twin) -> bool) -> u64 {
        let stay = self.twins.iter().filter(|twin| !goes(twin));
        let used: HashSet<_> = stay.map(|twin| twin.blocks).collect();
        let free = self.twins.iter().filter(|twin| goes(twin));
        space_of(free.filter(|twin| !used.contains(&twin.blocks)))
    }

    /// The space that one file would not take.
    pub fn doubled(&self) -> u64 {
        let kept = self.kept().blocks;
        space_of(self.twins.iter().filter(|twin| twin.blocks != kept))
    }

    /// Whether all of them use the same blocks.
    pub fn is_shared(&self) -> bool {
        let kept = self.kept().blocks;
        self.twins.iter().all(|twin| twin.blocks == kept)
    }

    /// Another file stays instead.
    pub fn keep(&mut self, path: &Path) {
        if let Some(index) = self.twins.iter().position(|twin| twin.path == path) {
            self.kept = index;
        }
    }

    /// Takes out what `is_gone` accepts. False when a single file is left: nothing is
    /// double any more.
    pub fn forget(&mut self, is_gone: impl Fn(&Twin) -> bool) -> bool {
        let kept = self.kept().path.clone();
        self.twins.retain(|twin| !is_gone(twin));
        if self.twins.len() < 2 {
            return false;
        }
        self.kept = proposed(&self.twins);
        self.keep(&kept);
        true
    }
}

fn space_of<'a>(twins: impl Iterator<Item = &'a Twin>) -> u64 {
    let mut sizes: HashMap<usize, u64> = HashMap::new();
    for twin in twins {
        let size = sizes.entry(twin.blocks).or_default();
        *size = twin.taken.max(*size);
    }
    sizes.values().sum()
}

/// One that cannot go anyway, so that the others can. Then the oldest one that is not in
/// the downloads, then the one with the shortest way.
fn proposed(twins: &[Twin]) -> usize {
    let order = |twin: &Twin| {
        let depth = twin.path.components().count();
        let (is_free, modified) = (twin.stays.is_none(), twin.stamp.modified);
        (is_free, twin.is_downloaded, modified, depth)
    };
    let indices = 0..twins.len();
    indices
        .min_by_key(|index| order(&twins[*index]))
        .unwrap_or(0)
}

/// Those that take the most space for nothing first.
fn sort(groups: &mut [Group]) {
    groups.sort_by_key(|group| (Reverse(group.doubled()), group.number));
}
