//! `gigas scan`: reads a folder and says what it holds. The history does not
//! hear of it.

use super::output::{self, Said, about, date, sized};
use super::{End, JSON_VERSION, not_a_folder};
use crate::engine::history::RECORDED_SIZE;
use crate::engine::scan::{self, Request, Scan, ScanError};
use crate::engine::tree::Kind;
use crate::i18n::{t, t_with};
use crate::preferences::Prefs;
use crate::wording;
use serde_json::json;
use std::path::Path;
use std::sync::atomic::AtomicBool;

pub fn run(path: &Path, prefs: &Prefs, json: bool) -> Said {
    let never = AtomicBool::new(false);
    let read = request_for(path, prefs).real().and_then(|request| {
        let scan = scan::scan(&request, &never, |_| ())?;
        Ok((request, scan))
    });
    let (request, scan) = match read {
        Ok(read) => read,
        Err(ScanError::NotAFolder) => return not_a_folder(path),
        Err(error) => return Said::error(End::Failed, error.message()),
    };
    let end = if scan.unreadable.is_empty() {
        End::Done
    } else {
        End::Partly
    };
    if json {
        Said::json(&as_json(&request, &scan), end)
    } else {
        as_text(&scan, end)
    }
}

/// The analysis that the window makes of the same place: with the parts of a
/// whole disk, and without what the user left out.
pub fn request_for(path: &Path, prefs: &Prefs) -> Request {
    let real = crate::engine::places::real(path);
    let path = real.as_deref().unwrap_or(path);
    let measured = prefs.daily.places.iter().find(|place| place.root == path);
    let request = measured.map(|place| place.request()).or_else(|| {
        let disks = crate::engine::disks::disks();
        let disk = disks.iter().find(|disk| disk.root == path);
        disk.map(Request::disk)
    });
    request
        .unwrap_or_else(|| Request::folder(path))
        .without(prefs.left_out_paths())
}

fn as_json(request: &Request, scan: &Scan) -> serde_json::Value {
    let tree = &scan.tree;
    let root = tree.node(tree.root());
    let mut folders = Vec::new();
    let mut not_entered = Vec::new();
    for id in tree.below(tree.root()).skip(1) {
        let node = tree.node(id);
        if node.is_folder() && node.size >= RECORDED_SIZE {
            let numbers = json!({ "size": node.size, "files": node.files });
            folders.push(about(&tree.path(id), numbers));
        } else if node.kind.is_elsewhere() {
            not_entered.push(tree.path(id));
        }
    }
    let unreadable = scan
        .unreadable
        .iter()
        .map(|(path, problem)| about(path, json!({ "reason": problem.message() })));
    about(
        &request.root,
        json!({
            "version": JSON_VERSION,
            "date": date(wording::now()),
            "size": root.size,
            "files": root.files,
            "smallest_folder_listed": RECORDED_SIZE,
            "folders": folders,
            "unreadable": unreadable.collect::<Vec<_>>(),
            "not_entered": output::paths(not_entered.iter().map(AsRef::as_ref)),
            "left_out": output::paths(request.leave_out.iter().map(AsRef::as_ref)),
        }),
    )
}

fn as_text(scan: &Scan, end: End) -> Said {
    /// More would push the largest out of the terminal.
    const MOST: usize = 20;
    let tree = &scan.tree;
    let root = tree.node(tree.root());
    let head = format!(
        "{}\n{}, {}\n",
        wording::visible(tree.name(tree.root())),
        output::size(root.size),
        wording::count("files", u64::from(root.files)).replace('\u{a0}', " ")
    );
    let children = tree.children(tree.root());
    let mut lines: Vec<_> = children
        .iter()
        .take(MOST)
        .map(|id| {
            let node = tree.node(*id);
            let name = wording::visible(tree.name(*id));
            let size = match node.kind {
                Kind::Mount | Kind::Subvolume | Kind::LeftOut | Kind::Gone => {
                    t("not_counted").to_string()
                }
                _ => output::size(node.size),
            };
            (size, name)
        })
        .collect();
    let shown: u64 = children
        .iter()
        .take(MOST)
        .map(|id| tree.node(*id).size)
        .sum();
    let rest = children.len().saturating_sub(MOST) + root.small_files as usize;
    if rest > 0 {
        let count = wording::count("small_parts", rest as u64).replace('\u{a0}', " ");
        lines.push((output::size(root.size.saturating_sub(shown)), count));
    }
    let closed = scan.unreadable.iter().map(|(path, problem)| {
        let line = [
            ("path", &*wording::visible(path)),
            ("reason", &*problem.message()),
        ];
        t_with("scan_unreadable", &line)
    });
    Said {
        output: format!("{head}{}", sized(&lines)),
        error: closed.collect::<Vec<_>>().join("\n"),
        end,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::demo::with_globals;
    use crate::engine::scan::tests::write;
    use crate::preferences::LeftOut;
    use crate::preferences::tests::Folder;
    use serde_json::Value;

    const MIB: usize = 1024 * 1024;

    #[test]
    fn a_scan_is_told_as_text_and_as_json() {
        with_globals(|| {
            let folder = Folder::new("cli-scan");
            let top = &crate::engine::places::real(&folder.0).unwrap();
            write(&top.join("large/file"), 110 * MIB);
            write(&top.join("left/file"), 110 * MIB);
            write(&top.join("small"), 10);
            let mut prefs = Prefs::default();
            prefs.left_out.push(LeftOut {
                path: top.join("left"),
                size: 1,
            });
            let said = run(top, &prefs, true);
            assert_eq!((said.end, said.error.as_str()), (End::Done, ""));
            let json: Value = serde_json::from_str(&said.output).unwrap();
            assert_eq!(json["version"], 1);
            assert_eq!(json["files"], 2);
            assert_eq!(json["folders"].as_array().unwrap().len(), 1);
            let large = &json["folders"][0];
            assert_eq!(large["path"], top.join("large").to_str().unwrap());
            assert!(large["size"].as_u64().unwrap() >= 110 * MIB as u64);
            let left = json["left_out"][0]["path"].as_str().unwrap();
            assert_eq!(left, top.join("left").to_str().unwrap());

            let text = run(top, &prefs, false).output;
            assert!(text.contains("110 Mio  large"), "{text}");
            assert!(text.contains("à part  left"), "{text}");
            assert!(!text.contains('\u{a0}'), "{text}");

            let missing = run(&top.join("nowhere"), &prefs, false);
            assert_eq!(missing.end, End::Failed);
            assert_eq!(run(&top.join("small"), &prefs, false).end, End::WrongUse);
            let written = std::fs::read_dir(top).unwrap().count();
            assert_eq!(written, 3, "nothing was written");
        });
    }

    #[test]
    #[cfg(target_os = "linux")] // macOS refuses such names.
    fn a_name_cannot_break_a_line_and_its_bytes_are_kept() {
        use std::os::unix::ffi::OsStringExt;
        with_globals(|| {
            let folder = Folder::new("cli-names");
            let odd = std::ffi::OsString::from_vec(b"a\nb\x1b[31m\xe9".to_vec());
            write(&folder.0.join(&odd).join("file"), 110 * MIB);
            let text = run(&folder.0, &Prefs::default(), false).output;
            let line = text.lines().last().unwrap();
            assert!(line.ends_with("a‹000A›b‹001B›[31m\u{fffd}"), "{line}");
            assert_eq!(text.lines().count(), 3);

            let json = run(&folder.0, &Prefs::default(), true).output;
            assert!(!json.contains('\u{1b}'));
            let json: Value = serde_json::from_str(&json).unwrap();
            let bytes = json["folders"][0]["path_bytes"].as_array().unwrap();
            let bytes: Vec<u8> = bytes.iter().map(|b| b.as_u64().unwrap() as u8).collect();
            assert!(bytes.ends_with(b"/a\nb\x1b[31m\xe9"));
        });
    }

    #[test]
    #[cfg(unix)]
    fn a_folder_that_cannot_be_read_gives_the_code_three() {
        use std::os::unix::fs::PermissionsExt;
        let folder = Folder::new("cli-closed");
        let closed = folder.0.join("closed");
        write(&closed.join("file"), 10);
        let mode = |mode| {
            std::fs::set_permissions(&closed, std::fs::Permissions::from_mode(mode)).unwrap();
        };
        mode(0o000);
        let is_root = std::fs::read_dir(&closed).is_ok();
        let said = run(&folder.0, &Prefs::default(), false);
        mode(0o755);
        if !is_root {
            assert_eq!(said.end, End::Partly);
            assert!(said.error.contains("closed"));
        }
    }
}
