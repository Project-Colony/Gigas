//! The Preferences page: the categories of the Colony kit, then what is never
//! thrown away.

use super::{name, over_time};
use crate::app::{App, Message, PAGE};
use crate::i18n::{t, t_with};
use crate::logging;
use crate::preferences::{Language, damaged_path};
use crate::ui::Look;
use crate::ui::controls::{choice, field, link, outline, scroll, words};
use crate::ui::look::typography;
use crate::ui::reach::Reach;
use crate::wording;
use colony_ui::Typography;
use colony_ui::theme::Palette;
use colony_ui::widgets::{self, ABOUT_CATEGORY, PreferencesView, STANDARD_CATEGORIES};
use iced::alignment::Vertical;
use iced::widget::{Column, Row, column, container, row, space, text};
use iced::{Element, Length, Padding};

/// The keys of the program's own sections in General.
const LANGUAGE_SECTION: &str = "language";
const SHORTCUTS_SECTION: &str = "shortcuts";
const DRAWING_SECTION: &str = "drawing";

/// The place of Protection in the list of categories.
pub const PROTECTION: usize = STANDARD_CATEGORIES.len();
const OVER_TIME: usize = PROTECTION + 1;

/// The field for the list of protected folders.
pub const ENTRY: &str = "entry";

/// The shortcuts, as pairs of string keys: what to press, what happens.
const SHORTCUTS: [(&str, &str); 29] = [
    ("keys_arrows", "shortcut_arrows"),
    ("keys_pages", "shortcut_pages"),
    ("keys_ends", "shortcut_ends"),
    ("keys_tab", "shortcut_tab"),
    ("keys_enter", "shortcut_enter"),
    ("keys_backspace", "shortcut_backspace"),
    ("keys_walk", "shortcut_walk"),
    ("keys_find", "shortcut_find"),
    ("keys_find_next", "shortcut_find_next"),
    ("keys_digits", "shortcut_digits"),
    ("keys_space", "shortcut_space"),
    ("keys_delete", "shortcut_delete"),
    ("keys_drag", "shortcut_drag"),
    ("keys_drag_escape", "shortcut_drag_escape"),
    ("keys_menu", "shortcut_menu"),
    ("keys_undo", "shortcut_undo"),
    ("keys_letters_list", "shortcut_list"),
    ("keys_letters_large", "shortcut_large"),
    ("keys_letters_caches", "shortcut_caches"),
    ("keys_letters_bin", "shortcut_bin"),
    ("keys_letters_time", "shortcut_time"),
    ("keys_time_arrows", "shortcut_time_arrows"),
    ("keys_time_escape", "shortcut_time_escape"),
    ("keys_open", "shortcut_open"),
    ("keys_again", "shortcut_again"),
    ("keys_read_again", "shortcut_read_again"),
    ("keys_parts", "shortcut_parts"),
    ("keys_preferences", "shortcut_preferences"),
    ("keys_escape", "shortcut_escape"),
];

/// General (with Language), Appearance and Accessibility from the Colony kit,
/// then Protection, Over time and About.
pub fn view<'a>(app: &'a App, look: &Look) -> Element<'a, Message> {
    // The page has the sizes of the kit, whatever the window.
    let typo = typography();
    let kit = PreferencesView::new(
        typo,
        &app.prefs.standard,
        &app.expanded,
        Message::Preference,
        Message::ToggleSection,
    );
    let content: Element<'a, Message> = match app.category {
        0 => kit
            .general()
            .push(language(app, &typo))
            .push(drawing(app, &typo))
            .push(shortcuts(app, &typo))
            .into(),
        1 => kit.appearance().into(),
        2 => kit.accessibility().into(),
        PROTECTION => protection(app, &typo, look),
        // The controls of the window at the size of this page.
        OVER_TIME => over_time::view(app, &typo, &look.with_text(typo)),
        _ => about(app, &typo).into(),
    };
    let labels: Vec<&'static str> = STANDARD_CATEGORIES
        .iter()
        .map(|key| t(key))
        .chain([
            t("preferences_cat_protection"),
            t("preferences_cat_time"),
            t(ABOUT_CATEGORY),
        ])
        .collect();

    // The controls of the window know the keyboard, and would be reached twice.
    let is_own = [PROTECTION, OVER_TIME].contains(&app.category);
    let content = if is_own {
        content
    } else {
        Reach::new(content, look).into()
    };
    let content = scroll(
        look,
        container(content).padding(Padding::ZERO.right(12.0).bottom(24.0)),
    )
    .id(PAGE)
    .height(Length::Fill);
    let head = Reach::new(
        widgets::preferences_header(&typo, Message::TogglePreferences),
        look,
    );
    let body: Element<'a, Message> = if app.window.width < 640.0 * typo.scale {
        let categories = labels.iter().enumerate().map(|(index, label)| {
            let chosen = index == app.category;
            choice(look, label, chosen, Message::Category(index)).into()
        });
        column![Row::with_children(categories).spacing(4).wrap(), content]
            .spacing(16)
            .into()
    } else {
        let categories = widgets::category_list(&typo, labels, app.category, Message::Category);
        row![Reach::new(categories, look), content].into()
    };
    // The name has a margin of its own.
    let side = look.px(8.0);
    let aligned = |content| container(content).padding(Padding::ZERO.left(side));
    column![name(app, look), aligned(head.into()), aligned(body)]
        .spacing(16)
        .padding(Padding::from([20.0, 26.0]).left((26.0 - side).max(0.0)))
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}

fn section<'a>(
    app: &App,
    typo: &Typography,
    key: &'static str,
    title: &str,
    content: Element<'a, Message>,
) -> Element<'a, Message> {
    let expanded = app.expanded.contains(key);
    let toggle = Message::ToggleSection(key);
    widgets::collapsible_section(typo, t(title), expanded, toggle, content)
}

fn language<'a>(app: &App, typo: &Typography) -> Element<'a, Message> {
    let options = Language::ALL.map(|choice| (choice, t(choice.label_key()).to_string()));
    let list = widgets::dropdown(typo, options, &app.prefs.language, Message::Language);
    let content = column![
        widgets::section_description(typo, t("preferences_language_desc")),
        widgets::setting_row(
            typo,
            t("preferences_language"),
            t("preferences_language_auto_desc"),
            list,
        ),
    ];
    let title = "preferences_section_language";
    section(app, typo, LANGUAGE_SECTION, title, content.into())
}

fn drawing<'a>(app: &App, typo: &Typography) -> Element<'a, Message> {
    let is_on = app.prefs.software_drawing;
    let content = column![
        widgets::section_description(typo, t("drawing_desc")),
        widgets::functional_toggle(
            typo,
            t("drawing_software"),
            "",
            is_on,
            Message::SoftwareDrawing(!is_on),
        ),
    ];
    let title = "preferences_section_drawing";
    section(app, typo, DRAWING_SECTION, title, content.into())
}

fn shortcuts<'a>(app: &App, typo: &Typography) -> Element<'a, Message> {
    let line = |content: &str, color| {
        text(content.to_string())
            .size(typo.sz(13))
            .font(typo.regular)
            .color(color)
    };
    let lines = SHORTCUTS.iter().map(|(keys, action)| {
        row![
            line(t(keys), Palette::TEXT_PRIMARY()).width(170.0 * typo.scale),
            line(t(action), Palette::TEXT_MUTED()).width(Length::Fill),
        ]
        .into()
    });
    let content = Column::with_children(lines).spacing(8).into();
    let title = "preferences_section_shortcuts";
    section(app, typo, SHORTCUTS_SECTION, title, content)
}

/// The user's list. What is always protected is told first, so that nobody
/// adds it for nothing.
fn protection<'a>(app: &'a App, typo: &Typography, look: &Look) -> Element<'a, Message> {
    // The controls of the window at the size of this page.
    let look = &look.with_text(*typo);
    let error = app.entry_error.map(|error| {
        let color = look.text_in(look.error);
        words(look, error.message(), 12.0, color)
    });
    let field = field(
        look,
        t("protection_example"),
        &app.entry,
        Message::TypeEntry,
    )
    .id(ENTRY)
    .on_submit(Message::AddEntry);
    let entries = app.prefs.protected.iter().map(|entry| {
        let is_bad = app.places.as_ref().is_some_and(|places| {
            crate::engine::protection::Protection::check_entry(entry, &places.home).is_err()
        });
        let color = if is_bad {
            look.text_in(look.error)
        } else {
            look.heading
        };
        let text = if is_bad {
            t_with("protection_entry_ignored", &[("entry", entry)])
        } else {
            wording::visible(entry)
        };
        row![
            words(look, text, 13.0, color).width(Length::Fill),
            link(
                look,
                t("protection_remove"),
                Some(Message::RemoveEntry(entry.clone()))
            ),
        ]
        .align_y(Vertical::Center)
        .into()
    });
    let list = if app.prefs.protected.is_empty() {
        column![words(look, t("protection_none"), 13.0, look.faint)]
    } else {
        Column::with_children(entries).spacing(6)
    };
    let can_add = !app.entry.trim().is_empty();
    widgets::category_heading(typo, t("preferences_cat_protection"), t("protection_desc"))
        .push(words(look, t("protection_always"), 12.0, look.muted))
        .push(space().height(10))
        .push(app.prefs.protection_lost.then(|| lost(app, look)))
        .push(
            row![
                field,
                outline(
                    look,
                    t("protection_add"),
                    can_add.then_some(Message::AddEntry)
                )
                .padding([9, 16]),
            ]
            .spacing(10)
            .align_y(Vertical::Center),
        )
        .push(error)
        .push(link(look, t("protection_pick"), Some(Message::PickEntry)))
        .push(space().height(8))
        .push(list)
        .into()
}

/// The list went with a damaged file. The user says when it is whole again.
fn lost<'a>(app: &App, look: &Look) -> Element<'a, Message> {
    let kept = app.prefs_path.as_deref().map(|path| {
        let kept = wording::short(&damaged_path(path));
        let text = t_with("protection_lost_file", &[("path", &kept)]);
        words(look, text, 12.0, look.muted)
    });
    let color = look.text_in(look.error);
    let complete = outline(
        look,
        t("protection_complete"),
        Some(Message::ListIsComplete),
    );
    column![words(look, t("protection_lost"), 13.0, color)]
        .push(kept)
        .push(complete.padding([9, 16]))
        .push(space().height(10))
        .spacing(8)
        .into()
}

fn about<'a>(app: &App, typo: &Typography) -> Column<'a, Message> {
    let line = |value: String| {
        text(value)
            .size(typo.sz(13))
            .font(typo.regular)
            .color(Palette::TEXT_SECONDARY())
    };
    let path_line = |key, path: Option<String>| {
        let path = path.unwrap_or_else(|| t("preferences_about_no_folder").to_string());
        line(t_with(key, &[("path", &path)]))
    };
    let shown = |path: std::path::PathBuf| path.display().to_string();

    widgets::category_heading(typo, t(ABOUT_CATEGORY), t("preferences_about_desc"))
        .push(line(t_with(
            "preferences_about_version",
            &[("version", env!("CARGO_PKG_VERSION"))],
        )))
        .push(line(t("preferences_about_license").to_string()))
        .push(line(t_with(
            "preferences_about_source",
            &[("url", env!("CARGO_PKG_REPOSITORY"))],
        )))
        .push(path_line(
            "preferences_about_file",
            app.prefs_path.clone().map(shown),
        ))
        .push(path_line(
            "preferences_about_data",
            app.data.clone().map(shown),
        ))
        .push(path_line(
            "preferences_about_log",
            logging::file_path().map(shown),
        ))
}
