//! The keyboard. Tab goes through the buttons, everything else is here: the
//! arrows move in the circle or in the list on screen.

use super::explorer::{CacheLine, Stage, Step};
use super::{App, Message, PAGE, SIDE, Screen, Side};
use crate::engine::bin;
use crate::engine::scan::Request;
use crate::screens;
use crate::ui::rows::Heights;
use crate::ui::{Look, Plan, focus, rows};
use iced::Task;
use iced::keyboard::key::{Code, Physical};
use iced::keyboard::{Event, Key, Modifiers, key::Named};

/// Lines that Page up and Page down go over.
const PAGE_LINES: usize = 10;

impl App {
    pub(super) fn key(&mut self, event: Event) -> Task<Message> {
        let Event::KeyPressed {
            key,
            physical_key,
            modifiers,
            ..
        } = event
        else {
            return Task::none();
        };
        match key.as_ref() {
            Key::Named(Named::Tab) => return focus::step(!modifiers.shift()),
            Key::Named(Named::Escape) => return self.back(),
            Key::Character(",") if modifiers.command() => {
                return self.update(Message::TogglePreferences);
            }
            _ => {}
        }
        if self.preferences_open {
            return match key {
                Key::Named(key) => self.scroll(PAGE, key),
                _ => Task::none(),
            };
        }
        if modifiers.command() {
            return match key.as_ref() {
                Key::Character("o" | "O") => self.open_chosen(),
                _ => Task::none(),
            };
        }
        if modifiers != Modifiers::empty() && modifiers != Modifiers::SHIFT {
            return Task::none();
        }
        match key.as_ref() {
            Key::Named(Named::F5) => self.update(Message::AnalyseAgain),
            Key::Named(key) => match &self.side {
                Side::About => self.key_in_main(key),
                Side::Caches(_) | Side::NotRead(_) | Side::Bin(_) => self.key_in_side(key),
                // The whole list is there to be read before the answer.
                Side::Basket(_) => self.scroll(SIDE, key),
            },
            Key::Character(letter) => self.letter(letter, physical_key),
            Key::Unidentified => Task::none(),
        }
    }

    fn scroll(&self, area: &'static str, key: Named) -> Task<Message> {
        rows::scroll_with(area, key, self.window.height * 0.5).unwrap_or_else(Task::none)
    }

    /// Escape closes one thing at a time.
    fn back(&mut self) -> Task<Message> {
        let message = if self.notice.is_some() {
            Message::DismissNotice
        } else if self.preferences_open {
            Message::TogglePreferences
        } else if !matches!(self.side, Side::About) {
            Message::CloseSide
        } else {
            match &self.screen {
                Screen::Reading(_) => Message::CancelAnalysis,
                Screen::Failed { .. } => Message::Start,
                Screen::Ready(explorer) if explorer.stage != Stage::Circle => {
                    Message::Show(self.home_stage())
                }
                Screen::Ready(_) | Screen::Start => return Task::none(),
            }
        };
        self.update(message)
    }

    /// The view that shows folders: the circle, or the list where the circle
    /// has no room.
    fn home_stage(&self) -> Stage {
        let look = Look::current(self.window);
        if Plan::new(screens::page_size(self), &look, false).circle_fits {
            Stage::Circle
        } else {
            Stage::List
        }
    }

    fn open_chosen(&mut self) -> Task<Message> {
        let Screen::Ready(explorer) = &self.screen else {
            return Task::none();
        };
        let node = explorer.chosen().unwrap_or(explorer.folder());
        let path = explorer.tree().path(node);
        self.update(Message::OpenFolder(path))
    }

    fn letter(&mut self, letter: &str, physical: Physical) -> Task<Message> {
        const DIGITS: [Code; 9] = [
            Code::Digit1,
            Code::Digit2,
            Code::Digit3,
            Code::Digit4,
            Code::Digit5,
            Code::Digit6,
            Code::Digit7,
            Code::Digit8,
            Code::Digit9,
        ];
        let Screen::Ready(explorer) = &self.screen else {
            return Task::none();
        };
        // By place: a French keyboard needs Shift for its digits.
        let digit = DIGITS
            .iter()
            .position(|digit| Physical::Code(*digit) == physical);
        if let Some(rank) = digit {
            self.explore(|explorer| explorer.choose_rank(rank));
            return self.follow_table();
        }
        let list = if explorer.stage == Stage::List {
            Stage::Circle
        } else {
            Stage::List
        };
        match letter.to_lowercase().as_str() {
            "l" => self.update(Message::Show(list)),
            "f" => self.update(Message::Show(Stage::LargeFiles)),
            "c" => self.update(Message::ShowCaches),
            "b" => self.update(Message::ShowBin),
            _ => Task::none(),
        }
    }

    fn key_in_main(&mut self, key: Named) -> Task<Message> {
        let explorer = match (&self.screen, &self.places) {
            (Screen::Ready(explorer), _) => explorer,
            // The main button of these screens, without going to it first.
            (Screen::Start, Some(places)) if key == Named::Enter => {
                let home = Request::folder(&places.home);
                return self.update(Message::Analyse(home));
            }
            (Screen::Failed { .. }, _) if key == Named::Enter => {
                return self.update(Message::AnalyseAgain);
            }
            _ => return Task::none(),
        };
        let chosen = explorer.chosen();
        let in_circle = explorer.stage == Stage::Circle && self.home_stage() == Stage::Circle;
        let step = match (key, in_circle) {
            (Named::ArrowRight, true) | (Named::ArrowDown, false) => Some((Step::Next, 1)),
            (Named::ArrowLeft, true) | (Named::ArrowUp, false) => Some((Step::Previous, 1)),
            (Named::ArrowUp, true) | (Named::Home, false) => Some((Step::Outwards, 1)),
            (Named::ArrowDown, true) | (Named::End, false) => Some((Step::Inwards, 1)),
            (Named::PageDown, false) => Some((Step::Next, PAGE_LINES)),
            (Named::PageUp, false) => Some((Step::Previous, PAGE_LINES)),
            _ => None,
        };
        if let Some((step, times)) = step {
            let as_list = !in_circle;
            self.explore(|explorer| {
                for _ in 0..times {
                    if as_list {
                        explorer.step_in_list(step);
                    } else {
                        explorer.step_in_circle(step);
                    }
                }
            });
            return self.follow_table();
        }
        match (key, chosen) {
            (Named::Enter, Some(node)) => self.update(Message::Enter(node)),
            (Named::ArrowRight, Some(node)) => self.update(Message::Enter(node)),
            (Named::Backspace | Named::ArrowLeft, _) => self.update(Message::Up),
            (Named::Space, Some(node)) if !in_circle => self.update(Message::Tick(node)),
            (Named::Delete, Some(_)) => self.update(Message::AskToMove),
            _ => Task::none(),
        }
    }

    fn key_in_side(&mut self, key: Named) -> Task<Message> {
        let count = match (&self.side, &self.screen) {
            (Side::Bin(_), _) => self.bin.len(),
            (Side::Caches(_), Screen::Ready(explorer)) => explorer.cache_lines().len(),
            (Side::NotRead(_), Screen::Ready(explorer)) => screens::not_read::count(explorer),
            _ => 0,
        };
        let (Side::Caches(line) | Side::NotRead(line) | Side::Bin(line)) = &mut self.side else {
            return Task::none();
        };
        let last = count.saturating_sub(1);
        let next = match key {
            Named::ArrowDown => line.saturating_add(1),
            Named::ArrowUp => line.saturating_sub(1),
            Named::PageDown => line.saturating_add(PAGE_LINES),
            Named::PageUp => line.saturating_sub(PAGE_LINES),
            Named::Home => 0,
            Named::End => last,
            _ => return self.act_in_side(key),
        };
        *line = next.min(last);
        let line = *line;
        let look = Look::current(self.window);
        let width = Plan::new(screens::page_size(self), &look, true).side.width;
        let heights = match (&self.side, &self.screen) {
            (Side::Caches(_), Screen::Ready(explorer)) => {
                screens::caches::heights(self, explorer, &look, width)
            }
            _ => Heights::Same(count, screens::side_line_height(&look)),
        };
        rows::reveal(SIDE, heights.place(line))
    }

    fn act_in_side(&mut self, key: Named) -> Task<Message> {
        let message = match (&self.side, &self.screen, key) {
            (Side::Bin(line), _, Named::Enter) if bin::CAN_PUT_BACK => self
                .bin
                .get(*line)
                .map(|entry| Message::PutBack(vec![entry.clone()])),
            (Side::Caches(line), Screen::Ready(explorer), Named::Space) => {
                explorer.cache_lines().get(*line).map(|line| match line {
                    CacheLine::Group { nodes, .. } => Message::TickAll(nodes.clone()),
                    CacheLine::Folder(node) => Message::Tick(*node),
                })
            }
            (Side::Caches(_), Screen::Ready(explorer), Named::Enter | Named::Delete)
                if !explorer.ticked().is_empty() =>
            {
                Some(Message::AskToMove)
            }
            (Side::NotRead(line), Screen::Ready(explorer), Named::Enter) => explorer
                .not_entered()
                .get(*line)
                .map(|node| Message::ReadToo(*node)),
            _ => None,
        };
        message.map_or(Task::none(), |message| self.update(message))
    }
}
