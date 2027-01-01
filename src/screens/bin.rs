//! What the bins hold, how to get it back, and what happens when they are
//! emptied in the file manager.

use super::short_path;
use crate::app::{App, Message};
use crate::engine::bin::{self, Binned, Naming};
use crate::i18n::{t, t_with};
use crate::ui::Look;
use crate::ui::controls::whole_detail;
use crate::ui::fit::fit_in;
use crate::wording;
use std::path::PathBuf;

/// What puts `item` back, if anything does.
pub fn way_back(app: &App, item: &Binned) -> Option<Message> {
    let has_place = item.entry.original != PathBuf::new();
    let naming = if app.bin.taken.contains(&item.entry.trashed) {
        Naming::Second
    } else {
        Naming::Same
    };
    (bin::CAN_PUT_BACK && has_place).then(|| Message::PutBack(vec![item.entry.clone()], naming))
}

/// The line under the name, `room` wide. Only a path loses letters in it.
pub(super) fn about(app: &App, look: &Look, item: &Binned, room: f32) -> String {
    let entry = &item.entry;
    if app.bin.taken.contains(&entry.trashed) {
        let sentences = [t("place_is_taken"), t("place_is_taken_short")];
        return whole_detail(look, sentences, room);
    }
    let size = if item.measured {
        wording::size(entry.size)
    } else {
        "…".to_string()
    };
    let ago = wording::ago(entry.date, app.now);
    let when = [("size", size.as_str()), ("ago", &ago)];
    let Some(folder) = entry.original.parent() else {
        let long = t_with("bin_entry_no_place", &when);
        let short = t("bin_entry_no_place_short");
        return whole_detail(look, [&long, short], room);
    };
    let small = look.px(11.0).round();
    let lines = look.detail_lines;
    let sentence = |folder: &str| t_with("bin_entry", &[when[0], when[1], ("folder", folder)]);
    // The size is beside the name on the page: the line says when and from where.
    let folder = short_path(app, folder);
    fit_in(&folder, look.typo.regular, small, room, lines, sentence)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::demo;
    use crate::i18n::{Locale, set_locale};
    use iced::Size;

    /// These two say why an item cannot simply come back.
    #[test]
    fn the_sentences_of_the_list_are_never_cut() {
        demo::with_globals(|| {
            let mut app = demo::app();
            let items = demo::binned_by_others();
            let (taken, mut nowhere) = (&items[0], items[3].clone());
            nowhere.entry.size = 1_023 << 20;
            app.bin.taken.insert(taken.entry.trashed.clone());
            for locale in [Locale::Fr, Locale::En] {
                set_locale(locale);
                for window in [Size::new(1160.0, 560.0), Size::new(400.0, 640.0)] {
                    let look = Look::current(window);
                    let mut app_in = demo::app();
                    app_in.window = window;
                    let width = crate::screens::content_width(&app_in);
                    let line = |item, button: f32| {
                        about(&app, &look, item, width - look.px(12.0 + 14.0 + button))
                    };
                    for text in [line(taken, 130.0), line(&nowhere, 0.0)] {
                        let small = look.px(11.0).round();
                        let font = look.typo.regular;
                        let room = width - look.px(26.0);
                        assert_eq!(
                            crate::ui::fit::fit(&text, font, small, room, look.detail_lines),
                            text,
                            "in {window:?}"
                        );
                        assert!(!text.contains('…'), "{text} in {window:?}");
                    }
                }
            }
        });
    }
}
