//! What today is compared with.

use super::{Author, Change, History, Missing, RECORDED_SIZE};
use crate::engine::calendar::day;
use crate::engine::trash;
use std::collections::HashSet;
use std::path::{Path, PathBuf};

/// Two analyses closer than this are about the same state: the growth is told
/// from before both, so that analysing again does not erase it.
const SAME_SITTING: i64 = 60 * 60;

/// An analysis of the past, and what makes it unlike the one of today.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Baseline {
    pub column: usize,
    /// In seconds since 1970.
    pub date: i64,
    /// What only one of the two counted, and what was large there.
    uneven: Vec<(PathBuf, Why)>,
}

/// Why something was not counted on one of the dates.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Why {
    LeftOut,
    Unreadable,
}

impl Baseline {
    /// What keeps the folder at `path` from being compared.
    pub fn uneven_for(&self, path: &Path) -> Option<&(PathBuf, Why)> {
        self.uneven
            .iter()
            .find(|(uneven, _)| uneven.starts_with(path) || path.starts_with(uneven))
    }
}

impl History {
    /// The last analysis that somebody looked at on an earlier day than the
    /// last one. Without one, the first analysis of this sitting, or the one
    /// before it. Never a daily measure: nobody saw it, and it would hide the
    /// growth. `now` is what the analysis on screen does not count.
    pub fn baseline(&self, now: &Missing) -> Option<Baseline> {
        let (last, before) = self.columns.split_last()?;
        let find = |fits: &dyn Fn(i64) -> bool| {
            before
                .iter()
                .rposition(|column| column.by == Author::Window && fits(column.date))
        };
        let is_earlier = |date: i64| last.date - date >= SAME_SITTING;
        let today = day(last.date);
        let column = find(&|date| is_earlier(date) && day(date) < today)
            .or_else(|| find(&is_earlier))
            // They all are of the same sitting: the first one says the most.
            .or_else(|| before.iter().position(|column| column.by == Author::Window))?;
        Some(self.compared_with(column, now))
    }

    /// The same for an analysis that the user chose.
    pub fn compared_with(&self, column: usize, now: &Missing) -> Baseline {
        let then = &self.columns[column];
        let mut uneven = Vec::new();
        // 0.1.0 did not say what it could not read: nothing tells the two apart.
        if let Some(missing) = &then.missing {
            let last = self.columns.len() - 1;
            for (why, then, now) in [
                (Why::LeftOut, &missing.left_out, &now.left_out),
                (Why::Unreadable, &missing.unreadable, &now.unreadable),
            ] {
                // Each with the date when it was counted.
                for (these, those, counted) in [(now, then, column), (then, now, last)] {
                    let those: HashSet<_> = those.iter().collect();
                    let only = these.iter().filter(|path| !those.contains(path));
                    let only = only.filter(|path| self.was_large(path, counted));
                    uneven.extend(only.map(|path| (path.clone(), why)));
                }
            }
        }
        Baseline {
            column,
            date: then.date,
            uneven,
        }
    }

    /// Whether a folder weighed on the totals of an analysis that counted it.
    /// Without a size there, it did not exist or it was small: missing from the
    /// other date, it makes no difference. Services leave folders for root alone
    /// in `/var/tmp`, under other names after each start.
    fn was_large(&self, path: &Path, column: usize) -> bool {
        self.size_at(path, column)
            .is_some_and(|size| size >= RECORDED_SIZE)
    }

    /// The change of a folder that takes `size` now, without what was thrown away:
    /// the bins in it do not count. `path` is whole. `None` for a folder that is too
    /// small to have been kept on either date, and for what is in a bin.
    pub fn change(&self, path: &Path, size: u64, since: &Baseline) -> Option<Change> {
        if trash::is_thrown_away(path) {
            return None;
        }
        let last = self.columns.len().checked_sub(1)?;
        let size = size.saturating_sub(self.in_bins(path, last));
        let series = self.series_of(path);
        if series.is_none() && size < RECORDED_SIZE {
            return None;
        }
        if since.uneven_for(path).is_some() {
            return Some(Change::NotCompared);
        }
        let known = series.and_then(|series| series.at(since.column));
        let known = known.map(|known| known.saturating_sub(self.in_bins(path, since.column)));
        match known {
            Some(0) | None if size >= RECORDED_SIZE => Some(Change::Appeared(size)),
            Some(known) if size > known => Some(Change::Grown(size - known)),
            Some(known) if size < known => Some(Change::Shrunk(known - size)),
            Some(_) => Some(Change::Same),
            None => None,
        }
    }

    /// Where the folder at `path` may come from, when it `gained` this much, or
    /// where it may have gone: another one that lost or gained as much.
    pub fn moved(&self, path: &Path, gained: i64, since: &Baseline) -> Option<PathBuf> {
        let last = self.columns.len().checked_sub(1)?;
        let amount = gained.unsigned_abs();
        let name = path.file_name();
        self.sizes_at(since.column, last)
            .filter(|(other, ..)| !other.starts_with(path) && !path.starts_with(other))
            .filter(|(other, ..)| since.uneven_for(other).is_none())
            .filter_map(|(other, before, after)| {
                let change = after?.cast_signed() - before.unwrap_or(0).cast_signed();
                let is_opposite = change.signum() == -gained.signum();
                let far = change.unsigned_abs().abs_diff(amount);
                (is_opposite && far <= amount / 50).then_some((other, far))
            })
            // The folders above it lost as much: the deepest one says the most.
            .max_by_key(|(other, far)| {
                let has_the_name = other.file_name() == name;
                let depth = other.components().count();
                (has_the_name, depth, std::cmp::Reverse(*far))
            })
            .map(|(other, _)| other)
    }
}
