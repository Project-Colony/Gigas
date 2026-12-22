//! English, the canonical strings. A new key starts here, then goes to fr.rs.

pub(super) const STRINGS: &[(&str, &str)] = &[
    // Command line
    (
        "usage",
        "Usage: {bin} [OPTION]\n\n\
         With no option, {name} opens its window.\n\n\
         Options:\n\
         \x20 -h, --help     Print this help and exit\n\
         \x20 -V, --version  Print the version and exit",
    ),
    ("unknown_argument", "Unknown argument: {arg}"),
    // Sidebar
    ("nav_sections", "Sections"),
    ("nav_home", "Home"),
    (
        "nav_hint",
        "Click {name} to open Preferences, Esc to close it",
    ),
    // Home
    ("home_empty", "Nothing here yet."),
    (
        "home_empty_desc",
        "This version of {name} is an empty base: only Preferences works.",
    ),
    // Analysis
    ("scan_cancelled", "The analysis was cancelled."),
    (
        "scan_not_a_folder",
        "This is not a folder. Choose a folder or a disk.",
    ),
    (
        "scan_root_unreadable",
        "This folder cannot be opened: {error}",
    ),
    (
        "scan_stopped",
        "The analysis stopped before the end. Start it again. Reason: {error}",
    ),
    (
        "history_unreadable",
        "The past sizes cannot be read, so the growth is not shown. To start over, delete {path}. Reason: {error}",
    ),
    (
        "history_not_saved",
        "The sizes of this analysis cannot be saved in {path}, so the next one will not show the growth. Reason: {error}",
    ),
    // Known caches
    ("cache_cargo_target", "Rust builds"),
    ("cache_cargo_registry", "Rust packages"),
    ("cache_node_modules", "JavaScript packages of a project"),
    ("cache_npm", "npm downloads"),
    ("cache_uv", "Python packages (uv)"),
    ("cache_go_build", "Go builds"),
    ("cache_ccache", "C and C++ builds (ccache)"),
    ("cache_sccache", "Builds kept by sccache"),
    ("cache_paru", "AUR packages (paru)"),
    ("cache_yay", "AUR packages (yay)"),
    ("cache_thumbnails", "Thumbnails"),
    ("cache_mesa", "Graphics shaders (Mesa)"),
    ("cache_nvidia", "Graphics shaders (NVIDIA)"),
    ("cache_steam_shaders", "Steam shaders"),
    (
        "cache_after_build",
        "The next build starts from zero and takes longer.",
    ),
    (
        "cache_after_download",
        "The packages are downloaded again when a project needs them.",
    ),
    (
        "cache_after_node_modules",
        "Install the project's packages again before you use it.",
    ),
    (
        "cache_after_package",
        "The next update of this package downloads and builds everything again.",
    ),
    (
        "cache_after_thumbnails",
        "The file manager makes them again when you open a folder.",
    ),
    (
        "cache_after_shaders",
        "They are made or downloaded again. Games can start slowly or stutter the first time.",
    ),
    // Why something does not go to the bin
    (
        "refusal_home",
        "This is your home folder, or a folder that holds it.",
    ),
    (
        "refusal_colony",
        "It holds the files of the Colony programs.",
    ),
    ("refusal_secrets", "It holds your keys or passwords."),
    ("refusal_bin", "It is the bin, or it holds it."),
    ("refusal_own", "Your list of protected folders has {entry}."),
    ("refusal_vault", "There is a Lilypad vault in {path}."),
    ("refusal_backup", "{path} is a backup made with restic."),
    (
        "refusal_git_uncommitted",
        "The Git repository {path} has changes that are not committed.",
    ),
    (
        "refusal_git_unpushed",
        "The Git repository {path} has commits that no server has.",
    ),
    (
        "refusal_git_unknown",
        "Git cannot say whether {path} holds unsaved work. Git may be missing, or the repository may be damaged.",
    ),
    (
        "refusal_git_store",
        "It is the inside of a Git repository. Choose the whole project.",
    ),
    (
        "refusal_other_disk",
        "Another disk or volume starts at {path}.",
    ),
    (
        "refusal_unreadable",
        "{path} cannot be read, so Gigas cannot check what it holds.",
    ),
    ("refusal_missing", "It is no longer there."),
    (
        "refusal_changed",
        "It has changed since the analysis. Start the analysis again.",
    ),
    (
        "refusal_not_a_cache",
        "It no longer looks like a cache. Start the analysis again.",
    ),
    ("refusal_in_use", "{program} is using it. Close it first."),
    (
        "refusal_not_allowed",
        "You do not have the right to move it.",
    ),
    (
        "refusal_no_bin",
        "The bin of this disk does not accept it, and it stayed in place: {error}",
    ),
    (
        "refusal_no_journal",
        "Gigas cannot write its list of moved items, so it left everything in place: {error}",
    ),
    ("refusal_cancelled", "Cancelled before it moved."),
    // Putting back
    ("put_back_gone", "It is no longer in the bin."),
    (
        "put_back_place_taken",
        "Something has the same name at its old place. Rename or move that first.",
    ),
    (
        "put_back_place_moved",
        "Its old folder is now a link to another place. Take it out of the system's bin instead.",
    ),
    (
        "put_back_use_system_bin",
        "On this system, open the bin to put it back.",
    ),
    ("put_back_failed", "It cannot be put back: {error}"),
    // The user's list of protected folders
    (
        "protection_not_absolute",
        "Write the whole path, from / or from ~.",
    ),
    (
        "protection_not_a_folder",
        "This entry has to name a folder or a file. A whole disk or a path with .. is not accepted.",
    ),
    // Preferences, beyond the shared Colony labels
    ("preferences_section_language", "Language"),
    (
        "preferences_language_desc",
        "The language of the interface. A change applies at once.",
    ),
    ("preferences_language", "Interface language"),
    (
        "preferences_language_auto_desc",
        "Automatic follows the language of your system.",
    ),
    ("preferences_language_auto", "Automatic"),
    ("preferences_language_en", "English"),
    ("preferences_language_fr", "Français"),
    (
        "preferences_about_desc",
        "An empty base so far: only Preferences works.",
    ),
    ("preferences_about_version", "Version {version}"),
    ("preferences_about_license", "License: GPL-3.0-or-later"),
    ("preferences_about_source", "Source code: {url}"),
    ("preferences_about_file", "Preferences file: {path}"),
    ("preferences_about_log", "Log file: {path}"),
    (
        "preferences_about_no_folder",
        "none, this system has no folder for it",
    ),
    (
        "preferences_save_failed",
        "Cannot save preferences: {error}",
    ),
    (
        "preferences_load_failed",
        "Cannot read the saved preferences, so the defaults are in use: {error}",
    ),
];
