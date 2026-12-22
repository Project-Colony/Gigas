//! French. Same keys as en.rs, written as French rather than translated word
//! for word. A no-break space keeps each colon on the line of the word before
//! it.

pub(super) const STRINGS: &[(&str, &str)] = &[
    // Command line
    (
        "usage",
        "Utilisation\u{a0}: {bin} [OPTION]\n\n\
         Sans option, {name} ouvre sa fenêtre.\n\n\
         Options\u{a0}:\n\
         \x20 -h, --help     Affiche cette aide et quitte\n\
         \x20 -V, --version  Affiche la version et quitte",
    ),
    ("unknown_argument", "Argument inconnu\u{a0}: {arg}"),
    // Sidebar
    ("nav_sections", "Sections"),
    ("nav_home", "Accueil"),
    (
        "nav_hint",
        "Cliquez sur {name} pour ouvrir les préférences, Échap les ferme",
    ),
    // Home
    ("home_empty", "Rien ici pour l’instant."),
    (
        "home_empty_desc",
        "Cette version de {name} est une base vide\u{a0}: seules les préférences fonctionnent.",
    ),
    // Known caches
    ("cache_cargo_target", "Compilations Rust"),
    ("cache_cargo_registry", "Paquets Rust"),
    ("cache_node_modules", "Paquets JavaScript d’un projet"),
    ("cache_npm", "Téléchargements de npm"),
    ("cache_uv", "Paquets Python (uv)"),
    ("cache_go_build", "Compilations Go"),
    ("cache_ccache", "Compilations C et C++ (ccache)"),
    ("cache_sccache", "Compilations gardées par sccache"),
    ("cache_paru", "Paquets AUR (paru)"),
    ("cache_yay", "Paquets AUR (yay)"),
    ("cache_thumbnails", "Miniatures"),
    ("cache_mesa", "Shaders graphiques (Mesa)"),
    ("cache_nvidia", "Shaders graphiques (NVIDIA)"),
    ("cache_steam_shaders", "Shaders de Steam"),
    (
        "cache_after_build",
        "La prochaine compilation repart de zéro et prend plus de temps.",
    ),
    (
        "cache_after_download",
        "Les paquets sont téléchargés à nouveau quand un projet en a besoin.",
    ),
    (
        "cache_after_node_modules",
        "Réinstallez les paquets du projet avant de vous en servir.",
    ),
    (
        "cache_after_package",
        "La prochaine mise à jour de ce paquet télécharge et compile tout à nouveau.",
    ),
    (
        "cache_after_thumbnails",
        "Le gestionnaire de fichiers les refait quand vous ouvrez un dossier.",
    ),
    (
        "cache_after_shaders",
        "Ils sont refaits ou téléchargés à nouveau. Les jeux peuvent démarrer lentement ou saccader la première fois.",
    ),
    // The user's list of protected folders
    (
        "protection_not_absolute",
        "Écrivez le chemin entier, à partir de / ou de ~.",
    ),
    (
        "protection_not_a_folder",
        "Cette ligne doit nommer un dossier ou un fichier. Un disque entier ou un chemin avec .. n’est pas accepté.",
    ),
    // Preferences, beyond the shared Colony labels
    ("preferences_section_language", "Langue"),
    (
        "preferences_language_desc",
        "La langue de l’interface. Un changement s’applique aussitôt.",
    ),
    ("preferences_language", "Langue de l’interface"),
    (
        "preferences_language_auto_desc",
        "Automatique suit la langue du système.",
    ),
    ("preferences_language_auto", "Automatique"),
    ("preferences_language_en", "English"),
    ("preferences_language_fr", "Français"),
    (
        "preferences_about_desc",
        "Une base vide pour l’instant\u{a0}: seules les préférences fonctionnent.",
    ),
    ("preferences_about_version", "Version {version}"),
    (
        "preferences_about_license",
        "Licence\u{a0}: GPL-3.0-or-later",
    ),
    ("preferences_about_source", "Code source\u{a0}: {url}"),
    (
        "preferences_about_file",
        "Fichier de préférences\u{a0}: {path}",
    ),
    ("preferences_about_log", "Journal\u{a0}: {path}"),
    (
        "preferences_about_no_folder",
        "aucun, ce système n’a pas de dossier pour lui",
    ),
    (
        "preferences_save_failed",
        "Impossible d’enregistrer les préférences\u{a0}: {error}",
    ),
    (
        "preferences_load_failed",
        "Impossible de lire les préférences enregistrées, les valeurs par défaut sont utilisées\u{a0}: {error}",
    ),
];
