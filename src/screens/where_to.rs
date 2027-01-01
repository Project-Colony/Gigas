//! The choice of what to look at, opened by the key Ouvrir and by the key of the disk:
//! the home folder, each disk, the other analysis, or any folder.

use super::{page, start_name};
use crate::app::{App, Message, Screen};
use crate::engine::disks::Disk;
use crate::engine::scan::Request;
use crate::i18n::{t, t_with};
use crate::ui::controls::{Plate, button, one_line, plate_ring, words};
use crate::ui::look::mix;
use crate::ui::press::Status;
use crate::ui::{Look, Plan, Press, icons};
use crate::wording;
use iced::alignment::Vertical;
use iced::widget::canvas::{Frame, Path, Stroke};
use iced::widget::{Space, column, container, row};
use iced::{Element, Length, Point, Rectangle, Size, border};
use std::path::Path as FilePath;

/// One choice: what it is called, where it is, how full, and where it leads.
struct Card {
    icon: &'static str,
    name: String,
    place: String,
    /// What is used of the disk, from 0 to 1, with the used and free words.
    space: Option<(f32, String, String)>,
    is_current: bool,
    message: Message,
}

fn disk_name(disk: &Disk) -> String {
    if disk.root == FilePath::new("/") {
        t("system_disk").to_string()
    } else {
        wording::visible(disk.root.file_name().unwrap_or(disk.root.as_os_str()))
    }
}

fn cards(app: &App) -> Vec<Card> {
    let analysed = match &app.screen {
        Screen::Ready(explorer) => Some(explorer.report().request.root.clone()),
        _ => None,
    };
    let mut all = Vec::new();
    if let Some(places) = &app.places {
        all.push(Card {
            icon: "folder",
            name: t("home_folder").to_string(),
            place: "~".to_string(),
            space: None,
            is_current: analysed.as_ref() == Some(&places.home),
            message: Message::Analyse(Request::folder(places.home.clone())),
        });
    }
    if let Some(other) = app.other() {
        let place = start_name(app, &other.report().request.root);
        all.push(Card {
            icon: "undo",
            name: t_with("back_to", &[("place", &place)]),
            place: wording::visible(&other.report().request.root),
            space: None,
            is_current: false,
            message: Message::GoToOther,
        });
    }
    let holding = analysed.as_deref().and_then(|root| app.disk_holding(root));
    for disk in app.disks.as_deref().unwrap_or_default() {
        let space = disk.space.map(|space| {
            let part = space.used as f32 / space.total.max(1) as f32;
            let used = t_with("disk_used_short", &[("size", &wording::size(space.used))]);
            let free = t_with("disk_free_of", &[("free", &wording::size(space.free))]);
            (part.clamp(0.0, 1.0), used, free)
        });
        all.push(Card {
            icon: "drive",
            name: disk_name(disk),
            place: wording::visible(&disk.root),
            space,
            is_current: holding.is_some_and(|holding| holding.root == disk.root),
            message: Message::Analyse(Request::disk(disk)),
        });
    }
    all
}

/// Where the panel goes: over the dial, under the key of the disk.
fn place(look: &Look, plan: &Plan, rows: usize) -> Rectangle {
    let s = look.typo.scale;
    let height = 64.0 * s + rows as f32 * 128.0 * s + 96.0 * s;
    if plan.narrow {
        let at = plan.side;
        return Rectangle::new(at.position(), Size::new(at.width, height.min(at.height)));
    }
    let zone = plan.corners.zone;
    let top = plan.corners.disk_key.y + plan.corners.disk_key.height + 12.0 * s;
    let width = zone.width.min(970.0 * s);
    let x = zone.x + zone.width - width;
    let bottom = plan.window.height - 12.0;
    Rectangle::new(
        Point::new(x, top),
        Size::new(width, height.min(bottom - top)),
    )
}

pub fn view<'a>(app: &App, look: &Look, plan: &Plan) -> Option<Element<'a, Message>> {
    if !app.choosing {
        return None;
    }
    let all = cards(app);
    let per_row = if plan.narrow { 1 } else { 3 };
    let rows = all.len().div_ceil(per_row);
    let at = place(look, plan, rows);
    let room = page::inner(look, plan, at, &page::Foot::default()).width;
    let close = button(
        look,
        Some("cross"),
        t("close"),
        13.6,
        Plate::Second,
        Some(Message::ChooseWhere(false)),
    )
    .height(look.px(35.2));
    let head = row![
        words(look, t("where_title"), 20.0, look.tones.ink).font(look.typo.bold),
        Space::new().width(Length::Fill),
        close,
    ]
    .align_y(Vertical::Center);
    let mut grid = column![].spacing(look.px(12.0));
    let mut cards = all.into_iter().peekable();
    let card_width = (room - look.px(12.0) * (per_row - 1) as f32) / per_row as f32;
    while cards.peek().is_some() {
        let mut line = row![].spacing(look.px(12.0));
        for _ in 0..per_row {
            match cards.next() {
                Some(card) => line = line.push(card_view(look, card, card_width)),
                None => line = line.push(Space::new().width(card_width)),
            }
        }
        grid = grid.push(line);
    }
    let pick = button(
        look,
        Some("open"),
        t("choose_folder"),
        14.4,
        Plate::Second,
        Some(Message::PickFolder),
    )
    .height(look.px(40.0));
    let foot = row![
        words(look, t("where_any"), 14.4, look.tones.soft).width(Length::Fill),
        pick,
    ]
    .spacing(look.px(16.0))
    .align_y(Vertical::Center);
    let rule = container(Space::new())
        .width(Length::Fill)
        .height(1.5)
        .style({
            let line = look.tones.line;
            move |_| container::background(line)
        });
    let content = column![head, grid, rule, foot].spacing(look.px(16.0));
    Some(page::view(
        look,
        plan,
        at,
        content.into(),
        page::Foot::default(),
    ))
}

fn card_view<'a>(look: &Look, card: Card, width: f32) -> Element<'a, Message> {
    let look = *look;
    let t = &look.tones;
    let icon_size = look.px(21.6);
    let text_room = width - look.px(16.0) - icon_size - look.px(30.0);
    let names = column![
        one_line(&look, &card.name, 15.2, t.ink, text_room, true),
        one_line(&look, &card.place, 12.8, t.soft, text_room, false),
    ];
    let mut content = column![
        row![Space::new().width(icon_size + look.px(14.0)), names].align_y(Vertical::Center)
    ]
    .spacing(look.px(10.0));
    if let Some((part, used, free)) = &card.space {
        let part = *part;
        let bar = Press::new(Space::new(), move |frame: &mut Frame, _| {
            let t = &look.tones;
            let whole = Path::rounded_rectangle(Point::ORIGIN, frame.size(), border::radius(3.2));
            frame.fill(&whole, t.well);
            let used = Size::new(frame.width() * part, frame.height());
            frame.fill(
                &Path::rounded_rectangle(Point::ORIGIN, used, border::radius(3.2)),
                t.here,
            );
        })
        .tab_stop(false)
        .width(Length::Fill)
        .height(look.px(11.2));
        let figures = row![
            words(&look, used.clone(), 12.8, t.ink).font(look.typo.medium),
            Space::new().width(Length::Fill),
            words(&look, free.clone(), 12.8, t.soft),
        ];
        content = content.push(bar).push(figures);
    }
    let icon = card.icon;
    let current = card.is_current;
    Press::new(content, move |frame: &mut Frame, status: Status| {
        let t = &look.tones;
        let shape = Path::rounded_rectangle(
            Point::new(1.0, 1.0),
            Size::new(frame.width() - 2.0, frame.height() - 2.0),
            border::radius(look.px(9.6)),
        );
        if current {
            frame.fill(&shape, mix(t.surface, mix(t.accent, t.growth, 0.4), 0.15));
            frame.stroke(
                &shape,
                Stroke::default().with_color(t.accent).with_width(2.0),
            );
        } else if status.hover > 0.0 || status.pressed {
            let fill = if status.pressed { t.well } else { t.raised };
            frame.fill(
                &shape,
                iced::Color {
                    a: if status.pressed {
                        0.6
                    } else {
                        0.7 * status.hover
                    },
                    ..fill
                },
            );
        }
        let color = if current {
            t.accent
        } else {
            mix(t.warm, t.ink, 0.3)
        };
        let at = Point::new(
            look.px(12.0) + icon_size / 2.0,
            look.px(12.0) + look.px(18.0),
        );
        icons::draw(frame, icon, at, icon_size, look.px(1.6), color);
        if status.focused {
            plate_ring(frame, &look, look.px(9.6));
        }
    })
    .on_press(card.message)
    .padding(look.px(12.0))
    .width(width)
    .into()
}
