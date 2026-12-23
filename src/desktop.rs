//! Hands folders and the bin over to the user's file manager. The only caller
//! of `open`.

use std::io;
use std::path::Path;

/// Shows a folder, or the folder of a file.
pub fn show(path: &Path) -> io::Result<()> {
    let folder = if path.is_dir() {
        path
    } else {
        path.parent().unwrap_or(path)
    };
    open::that_detached(folder)
}

/// Opens the window of Steam that removes a game. Steam asks before it does.
pub fn uninstall(game: u32) -> io::Result<()> {
    open::that_detached(format!("steam://uninstall/{game}"))
}

/// What the user sees after [`show_bin`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shown {
    /// The bin, with a button that empties it.
    Bin,
    /// Only the folder that holds its files.
    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    Files,
}

/// Empties every bin of the user, for those whose file manager cannot.
pub const EMPTYING_COMMAND: &str = "gio trash --empty";

/// Shows the system's bin, where it is emptied. `data` is the folder of the
/// programs' data, such as `~/.local/share`.
#[cfg(target_os = "linux")]
pub fn show_bin(data: &Path) -> io::Result<Shown> {
    // The default file manager may not know what a bin is, and then opens an
    // error or nothing. These do.
    const KNOW_THE_BIN: [(&str, &str); 5] = [
        ("nautilus", "trash:///"),
        ("nemo", "trash:///"),
        ("caja", "trash:///"),
        ("thunar", "trash:///"),
        ("dolphin", "trash:/"),
    ];
    first_that_opens(KNOW_THE_BIN, |program, bin| {
        open::with_detached(bin, program)
    })
    .map_or_else(
        || open::that_detached(data.join("Trash").join("files")).map(|()| Shown::Files),
        |_| Ok(Shown::Bin),
    )
}

/// Tries each program in turn, and gives the one that started.
#[cfg(target_os = "linux")]
fn first_that_opens<'a>(
    programs: impl IntoIterator<Item = (&'a str, &'a str)>,
    mut open: impl FnMut(&str, &str) -> io::Result<()>,
) -> Option<&'a str> {
    let mut programs = programs.into_iter();
    programs.find_map(|(program, bin)| open(program, bin).ok().map(|()| program))
}

#[cfg(target_os = "macos")]
pub fn show_bin(_data: &Path) -> io::Result<Shown> {
    let home = dirs::home_dir().ok_or(io::ErrorKind::NotFound)?;
    open::that_detached(home.join(".Trash")).map(|()| Shown::Bin)
}

#[cfg(windows)]
pub fn show_bin(_data: &Path) -> io::Result<Shown> {
    open::with_detached("shell:RecycleBinFolder", "explorer.exe").map(|()| Shown::Bin)
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;

    #[test]
    fn the_first_file_manager_that_is_installed_shows_the_bin() {
        let mut tried = Vec::new();
        let list = [("a", "trash:///"), ("b", "trash:/"), ("c", "trash:/")];
        let shown = first_that_opens(list, |program, bin| {
            tried.push(format!("{program} {bin}"));
            if program == "b" {
                Ok(())
            } else {
                Err(io::ErrorKind::NotFound.into())
            }
        });
        assert_eq!(shown, Some("b"));
        assert_eq!(tried, ["a trash:///", "b trash:/"]);
        // A program that is missing has to be told from one that started.
        let missing = first_that_opens([("gigas-no-such-program", "x")], |program, bin| {
            open::with_detached(bin, program)
        });
        assert_eq!(missing, None);
    }
}
