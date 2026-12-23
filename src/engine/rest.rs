//! Why the files of a whole disk do not add up to what it uses.

use super::btrfs::Allocation;
use super::disks::{self, Disk, Space};
use super::scan::Request;
use std::path::PathBuf;

/// What there is to know besides the analysis.
#[derive(Debug, Clone, PartialEq)]
pub struct Rest {
    pub root: PathBuf,
    pub space: Space,
    /// The disk compresses files: they take less than their size.
    pub compressed: bool,
    /// Deleted files that a program keeps open, by program, largest first. Their
    /// space comes back when it closes them.
    pub held: Vec<Held>,
    pub btrfs: Option<Allocation>,
    /// The size of the files at the analysis.
    pub found: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Held {
    pub program: String,
    pub size: u64,
}

impl Rest {
    /// `None` when the analysis is not about a whole disk.
    pub fn of(request: &Request, found: u64) -> Option<Self> {
        let disk = disks::disks()
            .into_iter()
            .find(|disk| disk.root == request.root)?;
        Some(Self {
            space: disk.space?,
            compressed: disk.compressed,
            held: held_open(&disk),
            btrfs: allocation(&disk),
            found,
            root: disk.root,
        })
    }

    /// What the disk uses beyond `found`, the size of the files.
    pub fn hidden(&self, found: u64) -> u64 {
        self.space.used.saturating_sub(found)
    }
}

fn allocation(disk: &Disk) -> Option<Allocation> {
    use super::btrfs::{SYSTEM, allocation};
    (cfg!(target_os = "linux") && disk.format == "btrfs")
        .then(|| allocation(SYSTEM.as_ref(), disk.name.as_ref()))
        .flatten()
}

/// Only this user's programs can be seen.
#[cfg(target_os = "linux")]
fn held_open(disk: &Disk) -> Vec<Held> {
    use std::collections::{HashMap, HashSet};
    use std::fs;
    use std::os::unix::ffi::OsStrExt;
    use std::os::unix::fs::MetadataExt;

    let tops = std::iter::once(&disk.root).chain(&disk.parts);
    let devices: HashSet<_> = tops
        .filter_map(|top| Some(fs::symlink_metadata(top).ok()?.dev()))
        .collect();
    let mut seen = HashSet::new();
    let mut held: HashMap<String, u64> = HashMap::new();
    for process in fs::read_dir("/proc").into_iter().flatten().flatten() {
        let name = process.file_name();
        if !name.as_bytes()[0].is_ascii_digit() {
            continue;
        }
        let files = fs::read_dir(process.path().join("fd"));
        for file in files.into_iter().flatten().flatten() {
            let file = file.path();
            let is_deleted = fs::read_link(&file)
                .is_ok_and(|target| target.as_os_str().as_bytes().ends_with(b" (deleted)"));
            // Through the open file: the name is no longer anywhere.
            let Some(data) = is_deleted.then(|| fs::metadata(&file).ok()).flatten() else {
                continue;
            };
            let is_here = data.is_file() && data.nlink() == 0 && devices.contains(&data.dev());
            if is_here && data.blocks() > 0 && seen.insert((data.dev(), data.ino())) {
                let program = fs::read_to_string(process.path().join("comm"));
                let program = program.map(|name| name.trim().to_string());
                *held.entry(program.unwrap_or_default()).or_default() += data.blocks() * 512;
            }
        }
    }
    let mut held: Vec<_> = held
        .into_iter()
        .map(|(program, size)| Held { program, size })
        .collect();
    held.sort_by(|a, b| b.size.cmp(&a.size).then_with(|| a.program.cmp(&b.program)));
    held
}

#[cfg(not(target_os = "linux"))]
fn held_open(_: &Disk) -> Vec<Held> {
    Vec::new()
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;
    use crate::preferences::tests::Folder;
    use std::io::Write;
    use std::process::{Command, Stdio};

    #[test]
    fn a_deleted_file_that_a_program_holds_is_found_with_its_name() {
        let folder = Folder::new("rest-held");
        let disk = Disk {
            name: String::new(),
            format: String::new(),
            root: folder.0.clone(),
            parts: Vec::new(),
            compressed: false,
            space: None,
        };
        let path = folder.0.join("log");
        let mut file = std::fs::File::create(&path).unwrap();
        file.write_all(&vec![b'x'; 400_000]).unwrap();
        file.sync_all().unwrap();
        // Twice open in one program.
        let mut program = Command::new("sleep")
            .arg("60")
            .stdout(Stdio::from(file.try_clone().unwrap()))
            .stderr(Stdio::from(file))
            .spawn()
            .unwrap();
        let of_sleep = || {
            held_open(&disk)
                .into_iter()
                .find(|held| held.program == "sleep")
        };
        let before = of_sleep();
        std::fs::remove_file(&path).unwrap();
        // For a moment, what another test starts is a copy of this program with the
        // same open files, and may be the first one to be seen.
        let start = std::time::Instant::now();
        let after = loop {
            let found = of_sleep();
            if found.is_some() || start.elapsed().as_secs() > 10 {
                break found;
            }
        };
        program.kill().unwrap();
        program.wait().unwrap();
        assert_eq!(before, None, "it still has its name");
        let size = after.unwrap().size;
        assert!((400_000..800_000).contains(&size), "{size}");
    }
}
