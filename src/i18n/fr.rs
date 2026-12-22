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
    // Under the name
    ("analysed_today", "Lu à {time}"),
    ("analysed", "Lu\u{a0}: {day} à {time}"),
    ("not_read_one", "{n} dossier laissé de côté"),
    ("not_read_many", "{n} dossiers laissés de côté"),
    ("home_folder", "Dossier personnel"),
    // The circle
    ("hint_up", "clic\u{a0}: remonter"),
    ("hint_list", "clic\u{a0}: liste"),
    ("hint_cancel", "clic\u{a0}: annuler"),
    ("small_parts_one", "{n} petit élément"),
    ("small_parts_many", "{n} petits éléments"),
    // The line at the bottom
    ("show_circle", "Cercle"),
    ("show_list", "Liste"),
    ("show_large", "Gros fichiers"),
    ("analyse_again", "Relire"),
    // The call-out
    ("has_grown", "a pris {size} {span}"),
    ("has_shrunk", "a rendu {size} {span}"),
    ("has_appeared", "nouveau depuis la dernière fois, {size}"),
    ("is_the_same", "aucun changement {span}"),
    ("takes", "prend {size}"),
    (
        "takes_first",
        "prend {size}. La prochaine analyse dira ce qui a grossi.",
    ),
    ("chart_point", "{day}\u{a0}: {size}"),
    ("inside", "dans {folder}"),
    ("changed", "Dernier changement\u{a0}: {ago}."),
    ("changed_short", "changé {ago}"),
    ("is_a_file", "C’est un fichier."),
    ("is_protected", "Il reste où il est."),
    ("other_disk", "Un autre disque est affiché ici."),
    ("other_disk_after", "Il n’a pas été lu et ne compte pas."),
    ("subvolume", "Un sous-volume btrfs commence ici."),
    ("shared_file", "Ce fichier a d’autres noms ailleurs."),
    (
        "counted_elsewhere",
        "C’est un autre nom d’un fichier compté ailleurs.",
    ),
    (
        "frees_nothing",
        "Sa place revient quand tous ses noms sont partis.",
    ),
    ("nothing_here", "Rien à choisir"),
    ("folder_is_empty", "Ce dossier est vide."),
    ("only_small_files", "Il n’a que {files}, {size} en tout."),
    ("see_what_can_go", "Voir ce qui peut partir"),
    ("read_too", "Lire aussi"),
    ("enter", "Entrer"),
    ("open_folder", "Ouvrir"),
    ("move_to_bin", "Mettre à la corbeille"),
    ("move_to_bin_ask", "Mettre à la corbeille…"),
    // The lists
    ("go_up", "Remonter"),
    ("new", "nouveau"),
    ("not_counted", "pas lu"),
    ("small_files_one", "{n} petit fichier"),
    ("small_files_many", "{n} petits fichiers"),
    ("files_one", "{n} fichier"),
    ("files_many", "{n} fichiers"),
    ("folders_one", "{n} dossier"),
    ("folders_many", "{n} dossiers"),
    ("at_least", "dès {size}"),
    ("age_any", "Tous les âges"),
    ("age_six_months", "Inchangés 6 mois"),
    ("age_one_year", "1 an"),
    ("age_two_years", "2 ans"),
    ("no_large_file", "Aucun fichier ne correspond."),
    ("ticked_one", "{n} coché"),
    ("ticked_many", "{n} cochés"),
    ("ticked_at_most", "{count}, {size} au plus"),
    ("nothing_ticked", "Rien n’est coché."),
    // What can go
    ("what_can_go", "Ce qui peut partir"),
    (
        "nothing_ticked_first",
        "Cochez ce dont vous n’avez plus besoin. Tout passe par la corbeille.",
    ),
    ("no_cache", "Aucun cache connu ici."),
    ("caches_kept_one", "{n} dossier protégé"),
    ("caches_kept_many", "{n} dossiers protégés"),
    ("caches_kept_size", "{count} hors de la liste, {size}."),
    // What was left out
    ("not_read_title", "Laissés de côté"),
    (
        "not_read_desc",
        "Ce qui est dans ces dossiers ne compte pas dans le total.",
    ),
    // The confirmation
    ("ask_title_one", "Mettre {n} élément à la corbeille\u{a0}?"),
    (
        "ask_title_many",
        "Mettre {n} éléments à la corbeille\u{a0}?",
    ),
    ("checking", "Vérification, {done} sur {total}…"),
    (
        "frees_at_most",
        "{files}. {size} au plus reviennent quand la corbeille est vidée.",
    ),
    (
        "nothing_can_go",
        "Rien ici ne peut partir. Les raisons sont ci-dessous.",
    ),
    ("size_and_files", "{size}, {files}"),
    ("cancel", "Annuler"),
    ("move_items_one", "Déplacer {n} élément"),
    ("move_items_many", "Déplacer {n} éléments"),
    ("moving_title", "Vers la corbeille…"),
    ("moving", "{done} sur {total}"),
    ("stop", "Arrêter"),
    ("moved_title_one", "{n} élément est dans la corbeille"),
    ("moved_title_many", "{n} éléments sont dans la corbeille"),
    (
        "moved_after",
        "Leur place revient quand la corbeille est vidée.",
    ),
    ("in_the_bin", "Dans la corbeille."),
    ("put_all_back", "Remettre en place"),
    ("close", "Fermer"),
    (
        "basket_stopped",
        "Gigas s’est arrêté avant lui. Relancez l’analyse pour voir où il en est.",
    ),
    // The bin
    ("bin", "Corbeille"),
    ("bin_empty", "rien de Gigas"),
    ("bin_holds", "{size}, tout est récupérable"),
    ("bin_short", "Corbeille\u{a0}: {size}"),
    (
        "bin_desc",
        "Ce que Gigas y a mis. Gigas ne supprime rien\u{a0}: la corbeille se vide dans votre gestionnaire de fichiers.",
    ),
    ("bin_nothing", "Rien pour l’instant."),
    ("bin_entry", "{size}, {ago}, de {folder}"),
    (
        "bin_unreadable",
        "Impossible de lire la liste de ce que Gigas a déplacé\u{a0}: {error}. La corbeille du système a toujours tout.",
    ),
    ("open_bin", "Ouvrir la corbeille du système"),
    ("put_back", "Remettre"),
    (
        "was_put_back_one",
        "{n} élément est revenu à sa place. Relisez pour le revoir ici.",
    ),
    (
        "was_put_back_many",
        "{n} éléments sont revenus à leur place. Relisez pour les revoir ici.",
    ),
    (
        "put_back_not_done",
        "{path} reste dans la corbeille. {reason}",
    ),
    // The start
    ("this_computer", "Cet ordinateur"),
    ("used", "utilisés"),
    ("start_title", "Par où commencer\u{a0}?"),
    (
        "start_desc",
        "Gigas lit les dossiers sans rien changer, puis montre ce qui prend la place et ce qui a grossi.",
    ),
    ("analyse_home", "Lire mon dossier personnel"),
    ("or_a_disk", "ou un disque entier"),
    ("listing_disks", "Recherche des disques…"),
    ("no_disk", "Aucun disque trouvé. Choisissez un dossier."),
    ("disk_space", "{used} utilisés, {free} libres, {format}"),
    ("choose_folder", "Choisir un dossier…"),
    ("pick_folder", "Choisir un dossier"),
    ("no_home_title", "Pas de dossier personnel"),
    (
        "no_home",
        "Ce système ne donne pas de dossier personnel à Gigas. Gigas ne saurait pas quoi protéger, il ne lit donc rien.",
    ),
    // The analysis
    ("reading_title", "Lecture…"),
    ("closed_folders_one", "{n} dossier illisible"),
    ("closed_folders_many", "{n} dossiers illisibles"),
    ("failed_title", "Ça n’a pas marché"),
    ("try_again", "Réessayer"),
    ("choose_other", "Choisir autre chose"),
    (
        "scan_died",
        "L’analyse s’est arrêtée sans donner de raison. Relancez-la.",
    ),
    (
        "open_failed",
        "Le gestionnaire de fichiers ne s’est pas ouvert\u{a0}: {error}",
    ),
    ("dismiss", "OK"),
    // Sizes and dates
    ("size_units", "o Kio Mio Gio Tio"),
    (
        "small_numbers",
        "zéro un deux trois quatre cinq six sept huit neuf dix onze douze",
    ),
    (
        "months",
        "janvier février mars avril mai juin juillet août septembre octobre novembre décembre",
    ),
    ("today", "aujourd’hui"),
    ("yesterday", "hier"),
    ("unknown_date", "date inconnue"),
    ("days_ago_one", "il y a {n} jour"),
    ("days_ago_many", "il y a {n} jours"),
    ("months_ago_one", "il y a {n} mois"),
    ("months_ago_many", "il y a {n} mois"),
    ("years_ago_one", "il y a {n} an"),
    ("years_ago_many", "il y a {n} ans"),
    ("within_minutes_one", "en une minute"),
    ("within_minutes_many", "en {n} minutes"),
    ("within_hours_one", "en une heure"),
    ("within_hours_many", "en {n} heures"),
    ("within_days_one", "en un jour"),
    ("within_days_many", "en {n} jours"),
    ("within_weeks_one", "en une semaine"),
    ("within_weeks_many", "en {n} semaines"),
    ("within_months_one", "en un mois"),
    ("within_months_many", "en {n} mois"),
    // The caches, in a sentence
    (
        "cache_from_cargo_target",
        "{size} viennent de compilations Rust.",
    ),
    (
        "cache_from_cargo_registry",
        "{size} sont des paquets Rust téléchargés.",
    ),
    (
        "cache_from_node_modules",
        "{size} sont des paquets JavaScript.",
    ),
    ("cache_from_npm", "{size} sont des téléchargements de npm."),
    (
        "cache_from_uv",
        "{size} sont des paquets Python gardés par uv.",
    ),
    ("cache_from_go_build", "{size} viennent de compilations Go."),
    (
        "cache_from_ccache",
        "{size} viennent de compilations C et C++.",
    ),
    (
        "cache_from_sccache",
        "{size} sont des compilations gardées par sccache.",
    ),
    (
        "cache_from_paru",
        "{size} sont des paquets AUR faits par paru.",
    ),
    (
        "cache_from_yay",
        "{size} sont des paquets AUR faits par yay.",
    ),
    ("cache_from_thumbnails", "{size} sont des miniatures."),
    ("cache_from_mesa", "{size} sont des shaders graphiques."),
    ("cache_from_nvidia", "{size} sont des shaders graphiques."),
    (
        "cache_from_steam_shaders",
        "{size} sont des shaders de Steam.",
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
    ("cache_remade", "Elles se refont toutes seules."),
    (
        "cache_after_build",
        "Elles se refont toutes seules. La prochaine sera plus longue.",
    ),
    (
        "cache_after_download",
        "Ils se téléchargent à nouveau au besoin.",
    ),
    (
        "cache_after_node_modules",
        "À réinstaller avant de reprendre le projet.",
    ),
    (
        "cache_after_package",
        "La prochaine mise à jour télécharge et compile tout.",
    ),
    (
        "cache_after_thumbnails",
        "Elles se refont quand un dossier s’ouvre.",
    ),
    (
        "cache_after_shaders",
        "Ils se refont. Un jeu peut saccader au début.",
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
    ("preferences_cat_protection", "Protection"),
    (
        "protection_desc",
        "Les dossiers qui ne vont jamais à la corbeille.",
    ),
    (
        "protection_always",
        "Toujours protégés\u{a0}: le dossier personnel lui-même, les dossiers Colony, les clés et les trousseaux, les coffres Lilypad, les sauvegardes restic, et les dépôts Git dont le travail n’existe que sur cet ordinateur.",
    ),
    (
        "protection_example",
        "~/Documents/Mémoire ou ~/.cache/garder-*",
    ),
    ("protection_add", "Ajouter"),
    ("protection_pick", "Choisir un dossier…"),
    ("protection_remove", "Retirer"),
    ("protection_none", "Votre liste est vide."),
    (
        "protection_entry_ignored",
        "Cette ligne de votre liste ne protège rien\u{a0}: {entry}",
    ),
    (
        "protection_lost",
        "Vos préférences sont illisibles, Gigas ne sait donc pas ce que vous protégez. Vérifiez Préférences, Protection, puis redémarrez Gigas.",
    ),
    ("preferences_section_shortcuts", "Raccourcis clavier"),
    ("keys_arrows", "Flèches"),
    ("shortcut_arrows", "Se déplacer dans le cercle ou la liste"),
    ("keys_enter", "Entrée"),
    ("shortcut_enter", "Entrer dans le dossier choisi"),
    ("keys_backspace", "Retour arrière"),
    ("shortcut_backspace", "Remonter"),
    ("keys_digits", "1 à 9"),
    (
        "shortcut_digits",
        "Choisir par taille, le plus gros d’abord",
    ),
    ("keys_space", "Espace"),
    ("shortcut_space", "Cocher une ligne"),
    ("keys_delete", "Suppr"),
    ("shortcut_delete", "Demander la mise à la corbeille"),
    ("keys_letters_list", "L"),
    ("shortcut_list", "Cercle ou liste"),
    ("keys_letters_large", "F"),
    ("shortcut_large", "Gros fichiers"),
    ("keys_letters_caches", "C"),
    ("shortcut_caches", "Ce qui peut partir"),
    ("keys_letters_bin", "B"),
    ("shortcut_bin", "La corbeille"),
    ("keys_open", "Ctrl+O"),
    ("shortcut_open", "Ouvrir dans le gestionnaire de fichiers"),
    ("keys_preferences", "Ctrl+virgule"),
    ("shortcut_preferences", "Préférences"),
    ("keys_again", "F5"),
    ("shortcut_again", "Relire"),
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
        "Montre ce qui remplit un disque, et ce qui a grossi.",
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
    (
        "preferences_about_data",
        "Historique et liste des éléments déplacés\u{a0}: {path}",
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
