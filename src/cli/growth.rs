//! `gigas growth`: what took space since a day, from the analyses that were
//! kept. The disk is not read.

use super::output::{self, Said, about, date, sized};
use super::{End, JSON_VERSION};
use crate::engine::history::{History, RECORDED_SIZE};
use crate::engine::trash;
use crate::i18n::{t, t_with};
use crate::wording;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// The sizes of a folder on the two dates.
struct Line {
    path: PathBuf,
    /// `None` when it was not there, or under 100 MiB.
    before: Option<u64>,
    after: u64,
}

impl Line {
    fn change(&self) -> i64 {
        self.after.cast_signed() - self.before.unwrap_or(0).cast_signed()
    }
}

/// `history` is of `folder`, or of a place around it.
pub fn run(history: Option<&History>, folder: &Path, since: i64, json: bool) -> Said {
    let place = wording::visible(folder);
    let Some(history) = history else {
        let why = t_with("growth_no_history", &[("path", &place)]);
        return Said::error(End::Failed, why);
    };
    let columns = history.columns();
    let Some((last, before)) = columns
        .split_last()
        .filter(|(_, before)| !before.is_empty())
    else {
        let why = t_with("growth_one_analysis", &[("path", &place)]);
        return Said::error(End::Failed, why);
    };
    let analysed = history.root();
    if folder != analysed && !history.knows(folder) {
        let analysed = wording::visible(analysed);
        let names = [("path", &*place), ("place", &*analysed)];
        return Said::error(End::Failed, t_with("growth_unknown", &names));
    }
    // The last one of that time or older; without one, the oldest.
    let by_date = |column: &usize| before[*column].date;
    let from = (0..before.len())
        .filter(|column| before[*column].date <= since)
        .max_by_key(by_date)
        .or_else(|| (0..before.len()).min_by_key(by_date))
        .unwrap_or(0);

    let missing = last.missing.clone().unwrap_or_default();
    let baseline = history.compared_with(from, &missing);
    let mut uneven = Vec::new();
    let mut lines = Vec::new();
    for (path, then, now) in history.sizes_at(from, before.len()) {
        if !path.starts_with(folder) || trash::is_thrown_away(&path) {
            continue;
        }
        let without_bins = |size: Option<u64>, column| {
            size.map(|size| size.saturating_sub(history.in_bins(&path, column)))
        };
        let (then, now) = (without_bins(then, from), without_bins(now, before.len()));
        if baseline.uneven_for(&path).is_some() {
            uneven.push(path);
        } else if let Some(after) = now {
            lines.push(Line {
                path,
                before: then,
                after,
            });
        }
    }
    // Once the bin is out of it, what is left can be small on both dates.
    let is_large = |line: &Line| line.before.unwrap_or(0).max(line.after) >= RECORDED_SIZE;
    lines.retain(|line| line.change() != 0 && is_large(line));
    lines.sort_by(|a, b| {
        let order = b.change().cmp(&a.change());
        order.then_with(|| a.path.cmp(&b.path))
    });
    let dates = (before[from].date, last.date);
    let in_bins = history.in_bins(folder, before.len());
    if json {
        let folders = lines.iter().map(|line| {
            let numbers = json!({
                "before": line.before,
                "after": line.after,
                "change": line.change(),
            });
            about(&line.path, numbers)
        });
        let value = json!({
            "version": JSON_VERSION,
            "analysed": about(analysed, Value::Null),
            "from": date(dates.0),
            "to": date(dates.1),
            "folders": folders.collect::<Vec<_>>(),
            "in_the_bin": in_bins,
            "not_compared": output::paths(uneven.iter().map(AsRef::as_ref)),
        });
        return Said::json(&about(folder, value), End::Done);
    }
    let lines = that_explain(lines, folder);
    let mut text = as_text(&place, dates, &lines, uneven.len());
    if in_bins > 0 {
        let told = t_with("growth_in_bin", &[("size", &output::size(in_bins))]);
        text = format!("{text}\n{told}");
    }
    if folder != analysed {
        let analysed = wording::visible(analysed);
        text = format!("{text}\n{}", t_with("growth_from", &[("place", &analysed)]));
    }
    Said::done(text)
}

/// Without the folders whose change is, for 70% at least, the one of a folder in them:
/// the same gigabyte is told once. `whole` stays.
fn that_explain(mut lines: Vec<Line>, whole: &Path) -> Vec<Line> {
    // The largest gain and the largest loss below each folder.
    let mut below: HashMap<PathBuf, [u64; 2]> = HashMap::new();
    for line in &lines {
        let change = line.change();
        for above in line.path.ancestors().skip(1) {
            if !above.starts_with(whole) {
                break;
            }
            let most = &mut below.entry(above.to_path_buf()).or_default()[usize::from(change < 0)];
            *most = change.unsigned_abs().max(*most);
        }
    }
    lines.retain(|line| {
        let change = line.change();
        let below = below
            .get(&line.path)
            .map(|most| most[usize::from(change < 0)]);
        let most = below.unwrap_or(0);
        line.path == whole || u128::from(most) * 10 < u128::from(change.unsigned_abs()) * 7
    });
    lines
}

fn as_text(place: &str, (from, to): (i64, i64), lines: &[Line], uneven: usize) -> String {
    const MOST: usize = 25;
    let head = t_with(
        "growth_head",
        &[
            ("path", place),
            ("from", &wording::whole_day(from)),
            ("to", &wording::whole_day(to)),
        ],
    );
    let mut text = vec![head];
    if lines.is_empty() {
        text.push(t("growth_nothing").to_string());
    }
    let shown: Vec<_> = lines
        .iter()
        .take(MOST)
        .map(|line| {
            let change = line.change();
            let sign = if change < 0 { '-' } else { '+' };
            let size = format!("{sign}{}", output::size(change.unsigned_abs()));
            let name = wording::visible(&line.path);
            let is_new = line.before.is_none_or(|before| before == 0);
            let name = if is_new {
                format!("{name} ({})", t("new"))
            } else {
                name
            };
            (size, name)
        })
        .collect();
    if !shown.is_empty() {
        text.push(sized(&shown));
    }
    if lines.len() > MOST {
        let more = (lines.len() - MOST) as u64;
        text.push(wording::count("and_more", more));
    }
    if uneven > 0 {
        text.push(wording::count("growth_uneven", uneven as u64));
    }
    text.join("\n").replace('\u{a0}', " ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::demo::with_globals;
    use crate::engine::history::{Author, Missing, tests::nested};
    use crate::engine::scan::Request;

    const GIB: u64 = 1 << 30;
    const DAY: i64 = 86_400;
    const NOW: i64 = 1_797_940_800;

    fn history() -> History {
        let mut history = History::new(&Request::folder("/home/ada"));
        for (days, sizes) in [
            (30, vec![("a", GIB), ("b", 5 * GIB)]),
            (8, vec![("a", 2 * GIB), ("b", 5 * GIB)]),
            (0, vec![("a", 4 * GIB), ("b", GIB), ("c\nd", GIB)]),
        ] {
            let date = NOW - days * DAY;
            history.record(&nested(&sizes), date, Author::Timer, Missing::default());
        }
        history
    }

    /// A folder of the home folder, as this system writes it.
    fn shown(name: &str) -> String {
        let mut path = PathBuf::from("/home/ada");
        path.extend(Path::new(name).components());
        path.display().to_string()
    }

    fn json(history: History, days: i64) -> Value {
        let home = Path::new("/home/ada");
        let said = run(Some(&history), home, NOW - days * DAY, true);
        assert_eq!(said.end, End::Done);
        serde_json::from_str(&said.output).unwrap()
    }

    #[test]
    fn growth_is_told_since_the_last_analysis_of_that_day_or_older() {
        let since = |days| {
            let json = json(history(), days);
            let folders = json["folders"].as_array().unwrap().clone();
            let of = |name: &str| {
                let mut found = folders.iter();
                let found = found.find(|one| one["path"] == shown(name));
                found.map(|one| one["change"].as_i64().unwrap() / GIB.cast_signed())
            };
            let from = json["from"].as_str().unwrap()[..10].to_string();
            (from, of("a"), of("b"), of("c\nd"))
        };
        assert_eq!(since(7), ("2026-12-14".into(), Some(2), Some(-4), Some(1)));
        assert_eq!(since(10), ("2026-11-22".into(), Some(3), Some(-4), Some(1)));
        let (from, ..) = since(300);
        assert_eq!(from, "2026-11-22", "the oldest there is");
        assert!(json(history(), 7)["folders"][0]["before"].is_u64());
    }

    #[test]
    fn a_text_has_one_line_for_each_folder() {
        with_globals(|| {
            let home = Path::new("/home/ada");
            let said = run(Some(&history()), home, NOW - 7 * DAY, false);
            let lines: Vec<_> = said.output.lines().collect();
            assert_eq!(lines.len(), 5, "{}", said.output);
            assert!(lines[0].contains("14 décembre 2026"), "{}", lines[0]);
            assert_eq!(lines[1], format!("  +2 Gio  {}", shown("a")));
            let new = format!("  +1 Gio  {} (nouveau)", shown("c‹000A›d"));
            assert_eq!(lines[2], new);
            assert_eq!(lines[3], "  -1 Gio  /home/ada", "the whole of it");
            assert_eq!(lines[4], format!("  -4 Gio  {}", shown("b")));
        });
    }

    #[test]
    fn the_same_gain_is_told_once_and_the_bin_apart() {
        with_globals(|| {
            let mut history = History::new(&Request::folder("/home/ada"));
            let build = "code/app/target/debug/deps";
            let bin = ".local/share/Trash/files/old/debug";
            for (days, sizes) in [
                (
                    8,
                    vec![(build, GIB), ("films/one", 2 * GIB), ("films/two", 2 * GIB)],
                ),
                (
                    0,
                    vec![
                        (build, 5 * GIB),
                        ("films/one", 3 * GIB),
                        ("films/two", 3 * GIB),
                        (bin, 9 * GIB),
                    ],
                ),
            ] {
                let missing = Missing::default();
                history.record(&nested(&sizes), NOW - days * DAY, Author::Timer, missing);
            }
            let home = Path::new("/home/ada");
            let said = run(Some(&history), home, NOW - 7 * DAY, false);
            let lines: Vec<_> = said.output.lines().skip(1).map(str::trim).collect();
            let line = |change, name: &str| format!("{change}  {}", shown(name));
            assert_eq!(
                lines,
                [
                    "+6 Gio  /home/ada".to_string(),
                    line("+4 Gio", build),
                    // Neither of the two explains it alone.
                    line("+2 Gio", "films"),
                    line("+1 Gio", "films/one"),
                    line("+1 Gio", "films/two"),
                    "9 Gio sont dans la corbeille, à vider.".to_string(),
                ],
                "{}",
                said.output
            );
            let json = json(history, 7);
            assert_eq!(json["in_the_bin"], 9 * GIB);
            let folders = json["folders"].as_array().unwrap();
            let paths = folders.iter().map(|one| one["path"].as_str().unwrap());
            assert!(!paths.clone().any(|path| path.contains("Trash")));
            assert!(paths.count() > 6, "every level is there");
        });
    }

    #[test]
    fn a_folder_inside_an_analysed_place_shows_what_is_below_it() {
        with_globals(|| {
            let mut history = History::new(&Request::folder("/home/ada"));
            for (days, deep) in [(8, 2), (0, 6)] {
                let tree = nested(&[("a/deep", deep * GIB), ("b", deep * GIB)]);
                let missing = Missing::default();
                history.record(&tree, NOW - days * DAY, Author::Timer, missing);
            }
            let run = |name: &str, json| {
                let folder = Path::new("/home/ada").join(name);
                super::run(Some(&history), &folder, NOW - 7 * DAY, json)
            };
            let said = run("a", false);
            let lines: Vec<_> = said.output.lines().collect();
            assert_eq!(lines.len(), 4, "{}", said.output);
            assert!(lines[0].starts_with(&shown("a")));
            assert!(lines[2].ends_with(&shown("a/deep")), "{}", lines[2]);
            assert!(lines[3].contains("/home/ada."), "{}", lines[3]);
            let json: Value = serde_json::from_str(&run("a", true).output).unwrap();
            assert_eq!(json["path"], shown("a"));
            assert_eq!(json["analysed"]["path"], "/home/ada");
            assert_eq!(json["folders"].as_array().unwrap().len(), 2);

            let unknown = run("small", false);
            assert_eq!(unknown.end, End::Failed);
            assert!(unknown.error.contains(&shown("small")));
        });
    }

    #[test]
    fn without_two_analyses_it_says_so() {
        let home = Path::new("/home/ada");
        assert_eq!(run(None, home, NOW, true).end, End::Failed);
        let empty = History::new(&Request::folder(home));
        let said = run(Some(&empty), home, NOW, true);
        assert!(said.end == End::Failed && said.error.contains("/home/ada"));
    }
}
