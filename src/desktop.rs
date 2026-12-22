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

/// Shows the system's bin, where it is emptied. `data` is the folder of the
/// programs' data, such as `~/.local/share`.
#[cfg(target_os = "linux")]
pub fn show_bin(data: &Path) -> io::Result<()> {
    // The default file manager may not know what a bin is, and then opens an
    // error or nothing. These do.
    const KNOW_THE_BIN: [(&str, &str); 5] = [
        ("nautilus", "trash:///"),
        ("dolphin", "trash:/"),
        ("nemo", "trash:///"),
        ("caja", "trash:///"),
        ("thunar", "trash:///"),
    ];
    KNOW_THE_BIN
        .into_iter()
        .find_map(|(program, bin)| open::with_detached(bin, program).ok())
        .map_or_else(|| open::that_detached(data.join("Trash").join("files")), Ok)
}

#[cfg(target_os = "macos")]
pub fn show_bin(_data: &Path) -> io::Result<()> {
    let home = dirs::home_dir().ok_or(io::ErrorKind::NotFound)?;
    open::that_detached(home.join(".Trash"))
}

#[cfg(windows)]
pub fn show_bin(_data: &Path) -> io::Result<()> {
    open::with_detached("shell:RecycleBinFolder", "explorer.exe")
}
