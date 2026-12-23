//! French. Same keys as en.rs, written as French rather than translated word
//! for word. A no-break space keeps each colon on the line of the word before
//! it.

pub(super) const STRINGS: &[(&str, &str)] = &[
    // Command line
    (
        "usage",
        "Utilisation\u{a0}: {bin} [DOSSIER [--show DOSSIER]]\n\
         \x20             {bin} scan DOSSIER [--json]\n\
         \x20             {bin} growth [DOSSIER] [--since 7d] [--json]\n\
         \x20             {bin} status [--json]\n\n\
         Sans argument, {name} ouvre sa fenêtre. Avec un dossier, il analyse ce\n\
         dossier aussitôt, et --show va à un dossier qu’il contient.\n\n\
         Commandes\u{a0}:\n\
         \x20 scan      Lit un dossier et affiche ce qu’il contient\n\
         \x20 growth    Affiche ce qui a pris de la place, d’après les analyses\n\
         \x20           gardées. Sans dossier\u{a0}: le dossier personnel. --since prend\n\
         \x20           une durée (7d, 2w, 3m, 1y) ou un jour (2026-12-01)\n\
         \x20 status    Affiche ce qui est gardé et où en est la mesure du jour\n\
         \x20 measure   Ce que lance le minuteur\u{a0}: ajoute à l’historique les\n\
         \x20           endroits choisis dans Préférences\n\n\
         Options\u{a0}:\n\
         \x20 --json         Affiche du JSON, avec un numéro de version\n\
         \x20 -h, --help     Affiche cette aide et quitte\n\
         \x20 -V, --version  Affiche la version et quitte\n\n\
         Aucune commande ne déplace ni ne supprime un fichier. Codes de sortie\u{a0}:\n\
         0 fait, 1 échec, 2 mauvais usage, 3 fait sans les dossiers illisibles.",
    ),
    ("unknown_argument", "Argument inconnu\u{a0}: {arg}"),
    (
        "no_display",
        "{name} ouvre une fenêtre, et il n’y a pas d’écran ici. Lancez-le depuis votre bureau.",
    ),
    ("option_needs_value", "{option} attend une valeur."),
    (
        "option_needs_folder",
        "{option} attend d’abord le dossier à analyser.",
    ),
    ("path_not_a_folder", "Ce n’est pas un dossier\u{a0}: {path}"),
    (
        "scan_needs_folder",
        "Donnez le dossier à lire\u{a0}: scan DOSSIER.",
    ),
    ("scan_unreadable", "Pas lu\u{a0}: {path}. {reason}"),
    (
        "wrong_since",
        "«\u{a0}{since}\u{a0}» n’est ni une durée comme 7d, 2w, 3m ou 1y, ni un jour comme 2026-12-01.",
    ),
    (
        "growth_no_history",
        "Aucune analyse de {path} n’est gardée. Analysez-le d’abord dans la fenêtre\u{a0}: les commandes n’ajoutent rien à l’historique.",
    ),
    (
        "growth_one_analysis",
        "Une seule analyse de {path} est gardée, il n’y a donc encore rien à comparer.",
    ),
    (
        "growth_unknown",
        "Aucune taille de {path} n’est gardée dans les analyses de {place}. Il fait moins de 100\u{a0}Mio, ou il n’a pas été lu.",
    ),
    ("growth_from", "D’après les analyses de {place}."),
    ("growth_head", "{path}, du {from} au {to}"),
    (
        "growth_nothing",
        "Aucun dossier de 100\u{a0}Mio ou plus n’a changé.",
    ),
    (
        "growth_uneven_one",
        "{n} dossier n’est pas comparé\u{a0}: une partie n’a compté qu’à une des deux dates.",
    ),
    (
        "growth_uneven_many",
        "{n} dossiers ne sont pas comparés\u{a0}: une partie n’a compté qu’à une des deux dates.",
    ),
    ("status_nothing", "Aucun endroit n’a encore été analysé."),
    (
        "status_last_window",
        "Dernière analyse\u{a0}: {day} à {time}, dans la fenêtre",
    ),
    (
        "status_last_timer",
        "Dernière analyse\u{a0}: {day} à {time}, par la mesure de chaque jour",
    ),
    ("status_free", "{free} libres sur {total}"),
    // Under the name
    ("analysed_today", "Analysé à {time}"),
    ("analysed", "Analysé\u{a0}: {day} à {time}"),
    ("not_read_one", "{n} dossier laissé de côté"),
    ("not_read_many", "{n} dossiers laissés de côté"),
    ("home_folder", "Dossier personnel"),
    // The circle
    ("hint_up", "clic\u{a0}: remonter"),
    ("hint_choose", "clic\u{a0}: choisir"),
    ("hint_enter", "clic\u{a0}: entrer"),
    ("hint_analyse", "clic\u{a0}: analyser"),
    ("hint_list", "clic\u{a0}: liste"),
    ("hint_cancel", "clic\u{a0}: annuler"),
    ("hint_today", "clic\u{a0}: aujourd’hui"),
    ("without_folders_one", "sans {n} dossier"),
    ("without_folders_many", "sans {n} dossiers"),
    ("not_recorded", "non enregistré"),
    ("gone_since", "disparu depuis"),
    ("small_parts_one", "{n} petit élément"),
    ("small_parts_many", "{n} petits éléments"),
    // The line at the bottom
    ("show_circle", "Cercle"),
    ("show_list", "Liste"),
    ("show_large", "Gros fichiers"),
    ("analyse_again", "Analyser à nouveau"),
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
    ("chart_go", "clic\u{a0}: voir ce jour"),
    ("since_day", "depuis {day}"),
    ("since_then", "depuis lors"),
    ("culprit_one", "{size} dans {path}"),
    ("culprit_several", "surtout\u{a0}:"),
    (
        "culprit_no_detail",
        "En fichiers ou dossiers de moins de 100\u{a0}Mio.",
    ),
    ("moved_from", "peut-être déplacé depuis {path}"),
    ("moved_to", "peut-être déplacé vers {path}"),
    ("other_analysis", "Voir {day} ({size})"),
    (
        "uneven_left_out",
        "Pas de comparaison\u{a0}: {name} n’a compté qu’à une des deux dates.",
    ),
    (
        "uneven_unreadable",
        "Pas de comparaison\u{a0}: {name} n’était lisible qu’à une des deux dates.",
    ),
    ("past_took", "prenait {size} {day}"),
    ("past_unknown", "n’a pas de taille connue {day}"),
    ("past_less", "{size} de moins qu’aujourd’hui."),
    ("past_more", "{size} de plus qu’aujourd’hui."),
    ("past_same", "Autant qu’aujourd’hui."),
    (
        "no_past",
        "Une seule analyse connaît {name}. Il n’a donc pas encore de passé à montrer.",
    ),
    (
        "no_past_of_files",
        "Seuls les dossiers ont un passé. Choisissez-en un, puis appuyez sur T.",
    ),
    ("past_fact", "Vous regardez le passé."),
    (
        "past_after",
        "Pour choisir ou déplacer, revenez à aujourd’hui.",
    ),
    ("past_is_compared", "Aujourd’hui est comparé à ce jour."),
    ("compare_with_day", "Comparer avec ce jour"),
    ("go_back", "Remonter le temps"),
    ("compare_as_usual", "Oublier la comparaison"),
    ("back_to_today", "Revenir à aujourd’hui"),
    ("is_left_out", "laissé de côté, {size} avant"),
    ("left_out_fact", "Aucune analyse ne le lit."),
    (
        "left_out_after",
        "Il n’est pas dans les totaux. Les dossiers autour ne se comparent pas aux jours où il comptait.",
    ),
    ("do_not_count", "Ne plus compter"),
    ("count_again", "Compter à nouveau"),
    (
        "now_left_out",
        "{name} ne compte plus, dans cette analyse et les suivantes.",
    ),
    ("daily_ask", "Mesurer chaque jour\u{a0}?"),
    (
        "daily_ask_why",
        "Gigas lira «\u{a0}{place}\u{a0}» une fois par jour et pourra dire ce qui a grossi, même si vous ne l’ouvrez pas.",
    ),
    ("daily_yes", "Chaque jour"),
    ("daily_no", "Non merci"),
    (
        "daily_started",
        "La première mesure vient dans la journée. Pour l’arrêter\u{a0}: Préférences, Suivi.",
    ),
    ("inside", "dans {folder}"),
    ("changed", "Dernier changement\u{a0}: {ago}."),
    ("changed_short", "changé {ago}"),
    ("modified_on", "Modifié le {day}."),
    ("that_is", "C’était {ago}."),
    ("is_protected", "Protégé, donc jamais mis à la corbeille."),
    ("other_disk", "Un autre disque est affiché ici."),
    (
        "other_disk_after",
        "Il n’a pas été analysé et ne compte pas.",
    ),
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
    (
        "only_small_files",
        "Ce dossier ne contient que {files}, {size} en tout.",
    ),
    ("see_what_can_go", "Voir ce qui peut partir"),
    ("read_too", "Analyser aussi"),
    ("enter", "Entrer"),
    ("open_folder", "Explorateur"),
    ("open_its_folder", "Ouvrir son dossier"),
    ("set_aside", "Vers la corbeille"),
    ("take_out", "Retirer de la liste d’attente"),
    ("protect", "Protéger"),
    ("own_list_show", "Voir votre liste"),
    (
        "only_its_content",
        "Ce dossier reste. Son contenu peut partir.",
    ),
    ("is_building", "Compilation récente."),
    (
        "choose_before",
        "Choisissez d’abord une partie, puis appuyez sur Suppr.",
    ),
    // The lists
    ("go_up", "Remonter"),
    ("new", "nouveau"),
    ("not_counted", "à part"),
    ("small_files_one", "{n} petit fichier"),
    ("small_files_many", "{n} petits fichiers"),
    ("files_one", "{n} fichier"),
    ("files_many", "{n} fichiers"),
    ("folders_one", "{n} dossier"),
    ("folders_many", "{n} dossiers"),
    ("at_least", "dès {size}"),
    ("age_any", "Tous les âges"),
    ("age_six_months", "Inchangés depuis 6 mois"),
    ("age_one_year", "1 an"),
    ("age_two_years", "2 ans"),
    ("no_large_file", "Aucun fichier ne fait {size} ou plus."),
    (
        "no_old_file",
        "Aucun fichier de {size} ou plus n’est inchangé depuis si longtemps.",
    ),
    ("reset_filters", "Remettre les filtres à zéro"),
    ("ticked_one", "{n} coché"),
    ("ticked_many", "{n} cochés"),
    ("ticked_at_most", "{count}, {size} au plus"),
    ("items_one", "{n} élément"),
    ("items_many", "{n} éléments"),
    ("nothing_ticked", "Rien n’est coché."),
    // What can go
    ("what_can_go", "Ce qui peut partir"),
    ("what_can_go_in", "Ce qui peut partir dans {folder}"),
    (
        "nothing_ticked_first",
        "Cochez ce dont vous n’avez plus besoin. Tout passe par la corbeille.",
    ),
    (
        "own_list_empty",
        "Votre liste de dossiers protégés est vide.",
    ),
    ("own_list_fill", "La remplir"),
    (
        "cache_busy",
        "Compilation en cours, ou finie depuis moins de 5 minutes.",
    ),
    ("no_cache_here", "Aucun cache connu ici."),
    ("no_cache", "Aucun cache connu dans {folder}."),
    ("see_all_caches", "Voir dans toute l’analyse"),
    ("caches_kept_one", "{n} dossier protégé"),
    ("caches_kept_many", "{n} dossiers protégés"),
    ("caches_kept_size", "{count} hors de la liste, {size}."),
    // What was left out
    ("not_read_title", "Laissés de côté"),
    (
        "not_read_desc",
        "Ce qui est dans ces dossiers ne compte pas dans le total.",
    ),
    // What waits next to the bin
    ("waiting_one", "{n} élément en attente"),
    ("waiting_many", "{n} éléments en attente"),
    ("up_to", "jusqu’à {size}, rien n’a bougé"),
    ("waiting_title", "En attente"),
    (
        "waiting_desc",
        "Rien n’a encore bougé. Cette liste est oubliée à la fermeture de la fenêtre.",
    ),
    ("waiting_gain", "{count}, jusqu’à {size}."),
    ("ask_to_move_one", "Mettre {n} élément à la corbeille…"),
    ("ask_to_move_many", "Mettre {n} éléments à la corbeille…"),
    ("take_all_out", "Tout retirer de la liste"),
    ("see_bin", "Voir la corbeille ({size})"),
    (
        "waits_already",
        "Il attend déjà, seul ou avec le dossier qui le contient.",
    ),
    (
        "no_longer_waiting_one",
        "{n} élément n’attend plus\u{a0}: il a disparu ou il est maintenant protégé.",
    ),
    (
        "no_longer_waiting_many",
        "{n} éléments n’attendent plus\u{a0}: ils ont disparu ou sont maintenant protégés.",
    ),
    (
        "refusal_on_screen",
        "C’est le dossier affiché. Choisissez plutôt quelque chose dedans.",
    ),
    ("drag_here", "Glissez une partie ici."),
    ("drop_here", "Déposez ici. Rien ne bouge encore."),
    ("let_go", "Relâchez pour le mettre en attente."),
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
    ("nothing_can_go", "Rien ne peut partir"),
    ("nothing_moved", "Rien n’a bougé"),
    ("reasons_below", "Les raisons sont ci-dessous."),
    ("stay_one", "{n} reste en place."),
    ("stay_many", "{n} restent en place."),
    ("leave_out", "Retirer"),
    (
        "write_its_name",
        "Pour confirmer, écrivez son nom\u{a0}: {name}",
    ),
    (
        "caution_whole_folder",
        "C’est un dossier entier à vous, ou tout ce qu’un programme garde.",
    ),
    (
        "caution_assistant",
        "Ceci appartient à un assistant de programmation, avec vos conversations.",
    ),
    (
        "caution_wine",
        "Des programmes Windows vivent dans {path}, souvent avec les sauvegardes de vos jeux.",
    ),
    (
        "caution_virtual_disk",
        "{path} est le disque entier d’une machine virtuelle.",
    ),
    (
        "caution_virtual_disks",
        "Ce sont les disques entiers de machines virtuelles\u{a0}: {path}.",
    ),
    (
        "caution_browser",
        "Il y a un profil de navigateur dans {path}, avec des favoris et des mots de passe.",
    ),
    (
        "caution_browsers",
        "Il y a des profils de navigateur dans {path}, avec des favoris et des mots de passe.",
    ),
    (
        "caution_saves",
        "Il y a des sauvegardes de jeux Steam dans {path}.",
    ),
    (
        "caution_large",
        "C’est plus de 50\u{a0}Gio ou de 100\u{a0}000 fichiers, et Gigas ne sait pas ce que c’est.",
    ),
    (
        "ignored_by_git",
        "Git ignore ceci, aucun serveur ne l’a donc\u{a0}: {names}",
    ),
    ("and_more_one", "et {n} autre"),
    ("and_more_many", "et {n} autres"),
    (
        "counting_shared",
        "Recherche de ce qui est partagé avec d’autres fichiers…",
    ),
    (
        "shared_may_stay",
        "{size} servent aussi à d’autres fichiers et peuvent rester occupés.",
    ),
    (
        "nothing_shared",
        "Aucun autre fichier ne partage cette place.",
    ),
    (
        "last_time",
        "La dernière fois, {announced} annoncés ont rendu environ {returned}.",
    ),
    ("size_and_files", "{size}, {files}"),
    ("cancel", "Annuler"),
    ("move_items_one", "Mettre {n} élément à la corbeille"),
    ("move_items_many", "Mettre {n} éléments à la corbeille"),
    ("move_short", "Mettre à la corbeille"),
    ("moving_title", "Vers la corbeille…"),
    ("moving", "{done} sur {total}"),
    ("stop", "Arrêter"),
    ("moved_title_one", "{n} élément est dans la corbeille"),
    ("moved_title_many", "{n} éléments sont dans la corbeille"),
    (
        "moved_after",
        "La place revient quand la corbeille est vidée.",
    ),
    ("in_the_bin", "Dans la corbeille."),
    ("put_all_back", "Remettre en place"),
    ("see_the_bin", "Voir la corbeille"),
    ("close", "Fermer"),
    (
        "basket_stopped",
        "Gigas s’est arrêté avant lui. Choisissez «\u{a0}Analyser à nouveau\u{a0}» pour voir où il en est.",
    ),
    // The bin
    ("bin", "Corbeille"),
    ("bin_empty", "vide"),
    ("bin_empty_own", "Gigas n’y a rien mis"),
    ("bin_measuring", "calcul des tailles…"),
    ("bin_holds", "{size}, tout est récupérable"),
    ("bin_short", "Corbeille\u{a0}: {size}"),
    (
        "bin_desc",
        "Les corbeilles de tous vos disques. Gigas ne supprime rien\u{a0}: elles se vident dans votre explorateur.",
    ),
    (
        "bin_desc_own",
        "Ce que Gigas y a mis. Gigas ne supprime rien\u{a0}: la corbeille se vide dans votre explorateur de fichiers.",
    ),
    ("bin_total", "{size} en tout."),
    ("bin_at_least", "{size} pour l’instant, le calcul continue…"),
    ("bin_nothing", "La corbeille est vide."),
    ("bin_entry", "{size}, {ago}, de {folder}"),
    ("bin_entry_no_place", "{size}, {ago}. Origine inconnue."),
    ("bin_entry_no_place_short", "Origine inconnue."),
    (
        "place_is_taken",
        "Sa place est prise. Il aura un second nom.",
    ),
    ("place_is_taken_short", "Sa place est prise."),
    (
        "bin_unreadable",
        "Gigas ne peut pas lire la liste de ce qu’il a déplacé. {error} La corbeille du système a toujours tout. Pour commencer une nouvelle liste, renommez {path}.",
    ),
    ("open_bin", "Ouvrir la corbeille du système"),
    (
        "empty_there",
        "Videz la corbeille dans la fenêtre ouverte. Gigas regarde ce qui revient.",
    ),
    ("coming_back", "Environ {size} sont revenus jusqu’ici…"),
    ("came_back", "Environ {size} sont revenus."),
    (
        "no_bin_program",
        "Aucun explorateur de fichiers ne montre la corbeille ici. Dans un terminal, cette commande la vide entièrement, même de ce que Gigas n’y a pas mis\u{a0}:",
    ),
    ("copy_command", "Copier"),
    ("command_copied", "La commande est copiée."),
    ("put_back", "Remettre"),
    ("put_back_beside", "Remettre à côté"),
    ("put_own_back_one", "Remettre ce que Gigas a mis ({n})"),
    ("put_own_back_many", "Remettre ce que Gigas a mis ({n})"),
    ("was_put_back_as", "Il est revenu sous le nom {name}."),
    (
        "was_put_back_one",
        "{n} élément est revenu à sa place. Choisissez «\u{a0}Analyser à nouveau\u{a0}» pour le revoir ici.",
    ),
    (
        "was_put_back_many",
        "{n} éléments sont revenus à leur place. Choisissez «\u{a0}Analyser à nouveau\u{a0}» pour les revoir ici.",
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
        "Gigas analyse les dossiers sans rien y changer, puis montre ce qui prend la place et ce qui a grossi.",
    ),
    ("analyse_home", "Analyser mon dossier personnel"),
    ("or_a_disk", "ou un disque entier"),
    (
        "or_a_disk_of_the_circle",
        "ou un disque (anneau extérieur\u{a0}: utilisé)",
    ),
    ("listing_disks", "Recherche des disques…"),
    ("no_disk", "Aucun disque trouvé. Choisissez un dossier."),
    ("disk_space", "{used} utilisés, {free} libres, {format}"),
    (
        "compressed_disk",
        "Sur un disque compressé, le total des fichiers peut dépasser la place utilisée.",
    ),
    ("choose_folder", "Choisir un dossier…"),
    ("last_folder", "Dernier dossier\u{a0}: {path}"),
    ("pick_folder", "Choisir un dossier"),
    ("no_home_title", "Pas de dossier personnel"),
    (
        "no_home",
        "Ce système ne donne pas de dossier personnel à Gigas. Gigas ne saurait pas quoi protéger, il n’analyse donc rien.",
    ),
    // The analysis
    ("reading_title", "Analyse en cours…"),
    ("closed_folders_one", "{n} dossier illisible"),
    ("closed_folders_many", "{n} dossiers illisibles"),
    ("failed_title", "Ça n’a pas marché"),
    ("try_again", "Réessayer"),
    ("choose_other", "Choisir autre chose"),
    (
        "scan_died",
        "L’analyse s’est arrêtée sans donner de raison. Recommencez.",
    ),
    (
        "open_failed",
        "L’explorateur de fichiers ne s’est pas ouvert. {error}",
    ),
    ("dismiss", "OK"),
    ("undo", "Annuler"),
    ("nothing_to_undo", "Il n’y a rien à annuler."),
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
    ("today_at", "aujourd’hui à {time}"),
    ("on_day", "le {day}"),
    ("seconds_one", "{n} seconde"),
    ("seconds_many", "{n} secondes"),
    ("minutes_one", "{n} minute"),
    ("minutes_many", "{n} minutes"),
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
        "problem_not_allowed",
        "Vous n’avez pas le droit d’y accéder.",
    ),
    (
        "problem_disk_full",
        "Le disque est plein. Libérez un peu de place, par exemple en vidant la corbeille.",
    ),
    ("problem_read_only", "Ce disque est en lecture seule."),
    ("problem_gone", "Il n’est plus là."),
    (
        "problem_path_too_long",
        "Son chemin est trop long pour ce système.",
    ),
    (
        "problem_disk_away",
        "Le disque ne répond pas. Il a peut-être été débranché.",
    ),
    ("problem_damaged", "Le fichier est abîmé."),
    ("problem_not_supported", "Ce disque ne le permet pas."),
    ("problem_other", "Réponse du système\u{a0}: {error}."),
    (
        "scan_not_a_folder",
        "Ce n’est pas un dossier. Choisissez un dossier ou un disque.",
    ),
    (
        "scan_root_unreadable",
        "{error} Choisissez un autre dossier, ou vérifiez ses droits d’accès et son disque.",
    ),
    (
        "scan_stopped",
        "L’analyse s’est arrêtée avant la fin. {error} Recommencez.",
    ),
    (
        "history_unreadable",
        "Les tailles passées sont illisibles, la croissance n’est donc pas affichée. {error} Pour repartir de zéro, supprimez {path}.",
    ),
    (
        "history_not_saved",
        "Les tailles de cette analyse ne sont pas enregistrées, la prochaine n’affichera donc pas la croissance. {error} Elles vont dans {path}.",
    ),
    (
        "history_restarted",
        "Les tailles passées étaient illisibles. L’ancien fichier s’appelle maintenant {path}, et un nouvel historique commence avec cette analyse.",
    ),
    (
        "history_newer",
        "Une version plus récente de Gigas a écrit les tailles passées. Elles restent telles quelles, et cette analyse n’est pas ajoutée.",
    ),
    ("daily_on", "La mesure de chaque jour est active."),
    ("daily_off", "La mesure de chaque jour est arrêtée."),
    (
        "daily_broken",
        "La mesure de chaque jour est active, mais son minuteur ne tourne pas.",
    ),
    (
        "daily_unsupported",
        "La mesure de chaque jour a besoin de Linux avec systemd, absent d’ici.",
    ),
    (
        "daily_last",
        "Dernière mesure\u{a0}: {day} à {time}, en {took}.",
    ),
    ("daily_failed", "{path}\u{a0}: {reason}"),
    (
        "daily_skipped",
        "Rien à faire {day} à {time}\u{a0}: une analyse récente existait, ou une fenêtre analysait.",
    ),
    (
        "daily_not_yet",
        "Pas encore de mesure. La première vient dans la journée.",
    ),
    (
        "daily_timer_failed",
        "Le minuteur de la mesure de chaque jour n’est pas en place. Réponse du système\u{a0}: {error}",
    ),
    (
        "daily_untold",
        "Un avertissement n’a pas pu s’afficher {day} à {time}\u{a0}: «\u{a0}{warning}\u{a0}». Réponse du système\u{a0}: {error}",
    ),
    (
        "measure_waits",
        "La mesure attend que vous confirmiez la liste des dossiers laissés de côté, qui était abîmée.",
    ),
    ("warning_grew", "{name} a pris {size}"),
    ("warning_full", "Il reste {free} sur le disque"),
    (
        "warning_low",
        "Il reste {free} sur ce disque, moins que votre limite de {limit}.",
    ),
    ("warning_left", "Il reste {free} sur ce disque."),
    ("warning_open", "Ouvrir Gigas"),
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
        "refusal_base",
        "Des programmes comptent sur ce dossier, ou sur un de ceux qu’il contient. Choisissez plutôt quelque chose dedans.",
    ),
    (
        "refusal_personal",
        "C’est un de vos dossiers personnels, comme Documents, ou il en contient un. Choisissez plutôt quelque chose dedans.",
    ),
    (
        "refusal_assistant",
        "Il contient les notes, les réglages ou les clés de votre assistant de programmation.",
    ),
    ("refusal_saves", "Il contient vos sauvegardes Steam."),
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
        "refusal_git_tagged",
        "Dans le dépôt Git {path}, seule une étiquette garde certains commits. Git ne dit pas si un serveur les a.",
    ),
    (
        "refusal_git_unknown",
        "Git ne peut pas dire si {path} contient du travail qui n’existe que là. Regardez vous-même, par exemple avec «\u{a0}git status\u{a0}».",
    ),
    (
        "refusal_git_store",
        "C’est l’intérieur d’un dépôt Git. Choisissez le projet entier.",
    ),
    (
        "refusal_worktree",
        "{worktree} travaille avec le dépôt Git {path} et ne retrouverait plus ses commits.",
    ),
    (
        "refusal_browser",
        "Votre navigateur garde un profil dans {path}, avec vos favoris et vos mots de passe.",
    ),
    (
        "refusal_bound_from",
        "Ce dossier est seulement affiché ici. Déplacez-le depuis sa vraie place\u{a0}: {path}",
    ),
    (
        "refusal_bound",
        "Un dossier venu d’ailleurs est affiché dans {path}. Sa corbeille serait créée parmi vos fichiers.",
    ),
    (
        "refusal_other_disk",
        "Un autre disque ou volume commence à {path}.",
    ),
    (
        "refusal_left_out",
        "{path} ne compte pas, Gigas ne sait donc pas ce qu’il contient. Comptez-le d’abord à nouveau.",
    ),
    (
        "refusal_unreadable",
        "{path} est illisible, Gigas ne peut donc pas vérifier son contenu.",
    ),
    ("refusal_missing", "Il n’est plus là."),
    (
        "refusal_changed",
        "Il a changé depuis l’analyse. Choisissez «\u{a0}Analyser à nouveau\u{a0}».",
    ),
    (
        "refusal_swapped",
        "Autre chose a pris sa place pendant le déplacement. C’est dans la corbeille, d’où vous pouvez le remettre.",
    ),
    (
        "refusal_not_a_cache",
        "Il ne ressemble plus à un cache. Choisissez «\u{a0}Analyser à nouveau\u{a0}».",
    ),
    (
        "refusal_in_use",
        "{program} s’en sert. Fermez d’abord ce programme.",
    ),
    (
        "refusal_building",
        "Une compilation y travaille, ou y a écrit il y a moins de 5 minutes. Cinq minutes après sa fin, choisissez «\u{a0}Analyser à nouveau\u{a0}».",
    ),
    (
        "refusal_not_allowed",
        "Vous n’avez pas le droit de le déplacer.",
    ),
    (
        "refusal_no_bin",
        "La corbeille de ce disque ne le prend pas, il est donc resté en place. {error}",
    ),
    (
        "refusal_no_journal",
        "Gigas ne peut pas écrire sa liste des éléments déplacés, il a donc tout laissé en place. {error}",
    ),
    (
        "refusal_journal_damaged",
        "La liste de ce que Gigas a déplacé est abîmée, il ne pourrait donc pas remettre ceci en place. Pour commencer une nouvelle liste, renommez {path}.",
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
        "put_back_other_disk",
        "Son ancienne place est sur un autre disque. Sortez-le dans votre explorateur de fichiers.",
    ),
    (
        "put_back_no_place",
        "La corbeille ne dit pas où il était, ou nomme une place qui n’est pas sur son disque. Sortez-le dans votre explorateur de fichiers.",
    ),
    (
        "put_back_use_system_bin",
        "Sur ce système, ouvrez la corbeille pour le remettre en place.",
    ),
    (
        "put_back_failed",
        "Impossible de le remettre en place. {error}",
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
    (
        "protection_not_writable",
        "Le nom de ce dossier ne peut pas s’écrire dans la liste. Renommez-le, ou protégez le dossier qui le contient.",
    ),
    // Preferences, beyond the shared Colony labels
    ("preferences_cat_protection", "Protection"),
    (
        "protection_desc",
        "Les dossiers qui ne vont jamais à la corbeille.",
    ),
    (
        "protection_always",
        "Toujours protégés\u{a0}: le dossier personnel et ceux que des programmes y attendent, vos dossiers comme Documents (leur contenu peut partir), les dossiers Colony, les clés et les trousseaux, les profils de navigateur, les sauvegardes Steam, les notes et réglages des assistants de programmation, les coffres Lilypad, les sauvegardes restic, et les dépôts Git dont le travail n’existe que sur cet ordinateur.",
    ),
    (
        "protection_example",
        "~/Documents/Mémoire ou ~/.cache/garder-*",
    ),
    ("protection_add", "Ajouter"),
    ("protection_pick", "Choisir un dossier…"),
    ("protection_remove", "Retirer"),
    ("protection_none", "Votre liste est vide."),
    ("now_protected", "{entry} est maintenant protégé."),
    (
        "protection_entry_ignored",
        "Cette ligne de votre liste ne protège rien\u{a0}: {entry}",
    ),
    (
        "protection_lost",
        "Vos préférences étaient abîmées, et votre liste de dossiers protégés est perdue avec elles. Rien ne va à la corbeille tant que vous n’avez pas confirmé la liste dans Préférences, Protection.",
    ),
    (
        "protection_lost_file",
        "L’ancien fichier est gardé ici\u{a0}: {path}",
    ),
    ("protection_complete", "Ma liste est complète"),
    ("preferences_cat_time", "Suivi"),
    (
        "time_desc",
        "Ce qui compte comme une hausse, la mesure de chaque jour et les dossiers laissés de côté.",
    ),
    ("growth_title", "Ce qui a grossi"),
    ("growth_size", "Orange à partir de"),
    (
        "growth_size_desc",
        "Ce que le dossier a pris depuis le jour auquel il est comparé.",
    ),
    ("growth_percent", "Et au moins"),
    ("growth_percent_desc", "En proportion de sa taille."),
    ("percent", "{n}\u{a0}%"),
    ("daily_title", "La mesure de chaque jour"),
    ("daily_switch", "Mesurer chaque jour"),
    (
        "daily_switch_desc",
        "Lit les endroits ci-dessous une fois par jour, sauf sur batterie. N’ajoute que leurs tailles à l’historique.",
    ),
    (
        "daily_kept",
        "Gardés pour la prochaine fois\u{a0}: {places}",
    ),
    ("daily_repair", "Réparer"),
    ("daily_also", "Mesurer aussi {path}"),
    ("warn_switch", "Me prévenir"),
    (
        "warn_switch_desc",
        "Une notification par jour au plus, quand la place manque ou qu’un dossier a pris plus de 20\u{a0}Gio depuis la mesure d’avant.",
    ),
    ("warn_free", "Place libre"),
    (
        "warn_free_desc",
        "Prévenir en dessous. Sur un petit disque, en dessous d’un cinquième.",
    ),
    ("left_out_title", "Dossiers laissés de côté"),
    (
        "left_out_desc",
        "Aucune analyse ne les lit. Un dossier retiré de cette liste compte à nouveau dès l’analyse suivante.",
    ),
    (
        "left_out_none",
        "Aucun. Un clic droit sur une partie du cercle permet de ne plus la compter.",
    ),
    (
        "left_out_lost",
        "Votre liste de dossiers laissés de côté était abîmée, et une partie manque. Gigas lit à nouveau ces dossiers. Complétez la liste, puis confirmez-la dans Préférences, Suivi.",
    ),
    ("left_out_entry", "{path} ({size})"),
    ("preferences_section_shortcuts", "Raccourcis clavier"),
    ("keys_arrows", "Flèches"),
    ("shortcut_arrows", "Se déplacer dans le cercle ou la liste"),
    ("keys_pages", "Page préc. / suiv."),
    ("shortcut_pages", "Avancer plus vite dans une liste"),
    ("keys_ends", "Début, Fin"),
    ("shortcut_ends", "Aller au début ou à la fin d’une liste"),
    ("keys_tab", "Tab"),
    ("shortcut_tab", "Passer d’un bouton à l’autre"),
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
    (
        "shortcut_delete",
        "Mettre la partie choisie en attente de la corbeille",
    ),
    ("keys_drag", "Glisser"),
    (
        "shortcut_drag",
        "Porter une partie ou une ligne vers la corbeille",
    ),
    ("keys_drag_escape", "Échap en glissant"),
    ("shortcut_drag_escape", "La laisser en place"),
    ("keys_menu", "Menu, Maj+F10"),
    (
        "shortcut_menu",
        "Ce qu’on peut faire de la partie choisie, comme un clic droit",
    ),
    ("keys_undo", "Ctrl+Z"),
    ("shortcut_undo", "Remettre ce qui a bougé en dernier"),
    ("keys_letters_list", "L"),
    ("shortcut_list", "Cercle ou liste"),
    ("keys_letters_large", "F"),
    ("shortcut_large", "Gros fichiers"),
    ("keys_letters_caches", "C"),
    ("shortcut_caches", "Ce qui peut partir"),
    ("keys_letters_bin", "B"),
    ("shortcut_bin", "La corbeille"),
    ("keys_letters_time", "T"),
    (
        "shortcut_time",
        "La poignée de la courbe, qui remonte le temps",
    ),
    ("keys_time_arrows", "Flèches, sur la courbe"),
    (
        "shortcut_time_arrows",
        "Aller à l’analyse d’avant ou d’après",
    ),
    ("keys_time_escape", "Échap, dans le passé"),
    ("shortcut_time_escape", "Revenir à aujourd’hui"),
    ("keys_open", "Ctrl+O"),
    (
        "shortcut_open",
        "Ouvrir le dossier choisi dans l’explorateur de fichiers",
    ),
    ("keys_preferences", "Ctrl+virgule"),
    ("shortcut_preferences", "Préférences"),
    ("keys_again", "F5"),
    ("shortcut_again", "Analyser à nouveau"),
    ("keys_escape", "Échap"),
    ("shortcut_escape", "Fermer ou annuler"),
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
        "Votre changement n’est pas enregistré et sera perdu à la fermeture. {error}",
    ),
    (
        "preferences_load_failed",
        "Vos préférences sont illisibles, les valeurs par défaut sont donc utilisées. {error} Rien ne va à la corbeille tant que vous n’avez pas confirmé votre liste de dossiers protégés dans Préférences, Protection.",
    ),
];
