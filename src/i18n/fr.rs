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
    // Analysis
    ("scan_cancelled", "L’analyse a été annulée."),
    (
        "scan_not_a_folder",
        "Ce n’est pas un dossier. Choisissez un dossier ou un disque.",
    ),
    (
        "scan_root_unreadable",
        "Impossible d’ouvrir ce dossier\u{a0}: {error}",
    ),
    (
        "scan_stopped",
        "L’analyse s’est arrêtée avant la fin. Relancez-la. Raison\u{a0}: {error}",
    ),
    (
        "history_unreadable",
        "Impossible de lire les tailles passées, la croissance n’est donc pas affichée. Pour repartir de zéro, supprimez {path}. Raison\u{a0}: {error}",
    ),
    (
        "history_not_saved",
        "Impossible d’enregistrer les tailles de cette analyse dans {path}, la prochaine n’affichera donc pas la croissance. Raison\u{a0}: {error}",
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
    // Why something does not go to the bin
    (
        "refusal_home",
        "C’est votre dossier personnel, ou un dossier qui le contient.",
    ),
    (
        "refusal_colony",
        "Il contient les fichiers des programmes Colony.",
    ),
    (
        "refusal_secrets",
        "Il contient vos clés ou vos mots de passe.",
    ),
    (
        "refusal_bin",
        "C’est la corbeille, ou un dossier qui la contient.",
    ),
    (
        "refusal_own",
        "Votre liste de dossiers protégés contient {entry}.",
    ),
    ("refusal_vault", "Il y a un coffre Lilypad dans {path}."),
    (
        "refusal_backup",
        "{path} est une sauvegarde faite avec restic.",
    ),
    (
        "refusal_git_uncommitted",
        "Le dépôt Git {path} a des changements qui ne sont dans aucun commit.",
    ),
    (
        "refusal_git_unpushed",
        "Le dépôt Git {path} a des commits qu’aucun serveur n’a.",
    ),
    (
        "refusal_git_unknown",
        "Git ne peut pas dire si {path} contient du travail non enregistré. Git est peut-être absent, ou le dépôt abîmé.",
    ),
    (
        "refusal_git_store",
        "C’est l’intérieur d’un dépôt Git. Choisissez le projet entier.",
    ),
    (
        "refusal_other_disk",
        "Un autre disque ou volume commence à {path}.",
    ),
    (
        "refusal_unreadable",
        "{path} est illisible, Gigas ne peut donc pas vérifier son contenu.",
    ),
    ("refusal_missing", "Il n’est plus là."),
    (
        "refusal_changed",
        "Il a changé depuis l’analyse. Relancez l’analyse.",
    ),
    (
        "refusal_not_a_cache",
        "Il ne ressemble plus à un cache. Relancez l’analyse.",
    ),
    (
        "refusal_in_use",
        "{program} s’en sert. Fermez d’abord ce programme.",
    ),
    (
        "refusal_not_allowed",
        "Vous n’avez pas le droit de le déplacer.",
    ),
    (
        "refusal_no_bin",
        "La corbeille de ce disque ne l’accepte pas, il est resté en place\u{a0}: {error}",
    ),
    (
        "refusal_no_journal",
        "Gigas ne peut pas écrire sa liste des éléments déplacés, il a donc tout laissé en place\u{a0}: {error}",
    ),
    ("refusal_cancelled", "Annulé avant le déplacement."),
    // Putting back
    ("put_back_gone", "Il n’est plus dans la corbeille."),
    (
        "put_back_place_taken",
        "Un autre élément porte le même nom à son ancienne place. Renommez-le ou déplacez-le d’abord.",
    ),
    (
        "put_back_place_moved",
        "Son ancien dossier est maintenant un lien vers un autre endroit. Sortez-le plutôt depuis la corbeille du système.",
    ),
    (
        "put_back_use_system_bin",
        "Sur ce système, ouvrez la corbeille pour le remettre en place.",
    ),
    (
        "put_back_failed",
        "Impossible de le remettre en place\u{a0}: {error}",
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
