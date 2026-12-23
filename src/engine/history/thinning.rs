//! Which analyses are kept: one a day for two months, one a week for a year,
//! then one a month.

use super::{Author, History};
use crate::engine::calendar::{day, month, week};
use std::collections::HashMap;

const DAYS_ONE_BY_ONE: i64 = 60;
const DAYS_BY_WEEK: i64 = 365;

impl History {
    /// Takes out what is too close to another one. An analysis that somebody
    /// looked at is kept before a daily measure: today is compared with it.
    pub(super) fn thin(&mut self) {
        let Some(last) = self.columns.last() else {
            return;
        };
        let count = self.columns.len();
        let newest = day(last.date);
        // The day before the newest one, when that is earlier: a clock that jumps
        // ahead for a day would make a whole past look old, and it would not come
        // back with the right date.
        let mut days = self.columns.iter().rev().map(|column| day(column.date));
        let before = days.find(|day| *day != newest);
        let today = before.map_or(newest, |before| before.min(newest));
        let mut best: HashMap<(u8, i64), usize> = HashMap::new();
        for (index, column) in self.columns.iter().enumerate() {
            let date = day(column.date);
            let age = today - date;
            let period = if date == newest {
                // Several of today are looked at below.
                continue;
            } else if age <= DAYS_ONE_BY_ONE {
                (0, date)
            } else if age <= DAYS_BY_WEEK {
                (1, week(column.date))
            } else {
                (2, month(column.date))
            };
            let kept = best.entry(period).or_insert(index);
            if column.by == Author::Window || self.columns[*kept].by == Author::Timer {
                *kept = index;
            }
        }
        let mut keep = vec![false; count];
        for index in best.into_values() {
            keep[index] = true;
        }
        let recent = count.saturating_sub(2)..count;
        let compared = self.baseline(&super::Missing::default());
        for index in recent.chain(compared.map(|baseline| baseline.column)) {
            keep[index] = true;
        }
        if keep.iter().any(|kept| !kept) {
            self.retain(&keep);
        }
    }

    fn retain(&mut self, keep: &[bool]) {
        let kept: Vec<_> = (0..keep.len()).filter(|index| keep[*index]).collect();
        for series in &mut self.folders {
            let old = series.clone();
            series.sizes.clear();
            for (new, column) in kept.iter().enumerate() {
                series.push(new, old.at(*column));
            }
        }
        let mut index = 0;
        self.columns.retain(|_| {
            index += 1;
            keep[index - 1]
        });
        // Those of which nothing is left to tell.
        let has_a_size = |(_, size): &(u32, Option<u64>)| size.is_some_and(|size| size > 0);
        self.folders
            .retain(|series| series.sizes.iter().any(has_a_size));
        self.index();
    }
}
