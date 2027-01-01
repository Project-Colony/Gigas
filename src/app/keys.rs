//! The keyboard. Tab goes through the buttons, everything else is here: the
//! arrows move in the circle or in the list on screen.

use super::basket::Phase;
use super::copies::Ask;
use super::explorer::{CacheLine, Explorer, Stage, Step};
use super::{App, Message, PAGE, SIDE, Screen, Side};
use crate::engine::scan::Request;
use crate::i18n::{t, t_with};
use crate::screens;
use crate::ui::chart::HANDLE_ID;
use crate::ui::rows::Heights;
use crate::ui::{Look, Plan, focus, rows};
use crate::wording;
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
            Key::Named(Named::Tab) if self.menu.is_some() => {
                return self.key_in_menu(if modifiers.shift() {
                    Named::ArrowUp
                } else {
                    Named::ArrowDown
                });
            }
            Key::Named(Named::Tab) => return focus::step(!modifiers.shift()),
            Key::Named(Named::Escape) => return self.back(),
            Key::Named(key) if self.menu.is_some() => return self.key_in_menu(key),
            Key::Character(",") if modifiers.command() => {
                return self.act(Message::TogglePreferences);
            }
            _ => {}
        }
        // The menu is for one part, and a letter is for another.
        if self.menu.is_some() {
            return Task::none();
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
                Key::Character("f" | "F") => self.act(Message::OpenFinder),
                Key::Character("l" | "L") => self.act(Message::EditPath),
                Key::Character("r" | "R") => self.act(Message::ReadPartAgain),
                // A question is answered first, and a name is being written.
                Key::Character("z" | "Z") if !self.is_asking() || self.basket_is_over() => {
                    self.act(Message::Undo)
                }
                _ => Task::none(),
            };
        }
        if modifiers == Modifiers::ALT {
            return match key {
                Key::Named(Named::ArrowLeft) => self.act(Message::Back),
                Key::Named(Named::ArrowRight) => self.act(Message::Forward),
                _ => Task::none(),
            };
        }
        if modifiers != Modifiers::empty() && modifiers != Modifiers::SHIFT {
            return Task::none();
        }
        match key.as_ref() {
            Key::Named(Named::F10) if modifiers.shift() => self.menu_of_chosen(),
            Key::Named(Named::ContextMenu) => self.menu_of_chosen(),
            Key::Named(Named::F5) => self.act(Message::AnalyseAgain),
            Key::Named(Named::BrowserBack) => self.act(Message::Back),
            Key::Named(Named::BrowserForward) => self.act(Message::Forward),
            Key::Named(Named::Find) => self.act(Message::OpenFinder),
            Key::Named(key) => match &self.side {
                Side::About => self.key_in_main(key),
                Side::Caches(_)
                | Side::NotRead(_)
                | Side::Copies(_)
                | Side::Waiting(_)
                | Side::Bin(_) => self.key_in_side(key),
                // The whole list is there to be read before the answer.
                Side::Basket(_) | Side::Rest => self.scroll(SIDE, key),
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
        let message = if self.carried.is_some() {
            Message::Drop(false)
        } else if self.menu.is_some() {
            Message::CloseMenu
        } else if self.choosing {
            Message::ChooseWhere(false)
        } else if self.path_typed.is_some() {
            self.path_typed = None;
            return Task::none();
        } else if self.notice.is_some() {
            Message::DismissNotice
        } else if self.preferences_open {
            Message::TogglePreferences
        } else if !matches!(self.side, Side::About) {
            Message::CloseSide
        } else if self.finder.is_some() {
            Message::CloseFinder
        } else if self.again.is_some() {
            Message::StopAgain
        } else {
            match &self.screen {
                Screen::Ready(explorer) if explorer.travel().is_some() => Message::BackToToday,
                Screen::Reading(_) => Message::CancelAnalysis,
                Screen::Failed { .. } => Message::Start,
                Screen::Start if self.analysis_at_hand().is_some() => Message::GoDown,
                Screen::Ready(explorer) if explorer.stage != Stage::Circle => {
                    Message::Show(self.home_stage())
                }
                Screen::Ready(_) | Screen::Start => return Task::none(),
            }
        };
        self.act(message)
    }

    /// The arrows and Enter in the menu of a part.
    fn key_in_menu(&mut self, key: Named) -> Task<Message> {
        let mut choices = self.menu_choices();
        let count = choices.len();
        let Some(menu) = &mut self.menu else {
            return Task::none();
        };
        match (key, menu.line) {
            (Named::ArrowDown, line) => {
                menu.line = Some(line.map_or(0, |line| (line + 1) % count.max(1)));
            }
            (Named::ArrowUp, line) => {
                let line = line.unwrap_or(0);
                menu.line = Some((line + count).saturating_sub(1) % count.max(1));
            }
            (Named::Enter | Named::Space, Some(line)) if line < count => {
                let (_, message) = choices.swap_remove(line);
                return self.act(Message::Choose(Box::new(message)));
            }
            _ => {}
        }
        Task::none()
    }

    fn menu_of_chosen(&mut self) -> Task<Message> {
        let Screen::Ready(explorer) = &self.screen else {
            return Task::none();
        };
        let Some(node) = explorer.chosen().filter(|_| explorer.travel().is_none()) else {
            return Task::none();
        };
        let at = screens::place_of(self, explorer, node);
        self.open_menu(node, at);
        self.key_in_menu(Named::ArrowDown)
    }

    fn basket_is_over(&self) -> bool {
        matches!(&self.side, Side::Basket(basket) if basket.phase == Phase::Done)
    }

    /// The view that shows folders: the circle, or the list where the circle
    /// has no room.
    pub(super) fn home_stage(&self) -> Stage {
        let look = Look::current(self.window);
        if Plan::new(screens::page_size(self), &look).circle_fits {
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
        self.act(Message::OpenFolder(path))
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
        // The name of a key, wherever it is on the keyboard.
        if letter == "/" {
            return self.act(Message::OpenFinder);
        }
        // By place: a French keyboard needs Shift for its digits.
        let digit = DIGITS
            .iter()
            .position(|digit| Physical::Code(*digit) == physical);
        if let Some(rank) = digit.filter(|_| explorer.travel().is_none()) {
            let lines = self.listed(explorer).to_vec();
            self.explore(|explorer| explorer.choose_rank(&lines, rank));
            return self.follow_table();
        }
        let list = if explorer.stage == Stage::List {
            Stage::Circle
        } else {
            Stage::List
        };
        match letter.to_lowercase().as_str() {
            "l" => self.act(Message::Show(list)),
            "f" => self.act(Message::Show(Stage::LargeFiles)),
            "c" => self.act(Message::ShowCaches),
            "b" => self.act(Message::ShowBin),
            "d" => self.act(Message::Copies(Ask::Open)),
            "t" => self.show_the_past(),
            _ => Task::none(),
        }
    }

    /// To the handle of the chart. Two analyses make no chart, and a tiny window has
    /// no room for one: it goes to the analysis before, where the arrows go on.
    fn show_the_past(&mut self) -> Task<Message> {
        if self.is_asking() {
            return Task::none();
        }
        let Screen::Ready(explorer) = &self.screen else {
            return Task::none();
        };
        let Some(about) = explorer.about() else {
            return Task::none();
        };
        let count = about.points.len();
        if count < 2 {
            let node = explorer.tree().node(about.node);
            if !node.is_folder() {
                return self.tell(t("no_past_of_files").to_string());
            }
            let name = wording::visible(explorer.tree().name(about.node));
            return self.tell(t_with("no_past", &[("name", &name)]));
        }
        let has_chart = count > 2 && screens::has_explanation(self, explorer);
        let is_past = explorer.travel().is_some();
        // The chart is in the explanation, whatever list is in its place.
        if matches!(self.side, Side::Caches(_)) {
            self.explore_beside(Explorer::untick_all);
        }
        self.side = Side::About;
        self.side_offset = 0.0;
        if has_chart {
            focus::on(HANDLE_ID)
        } else if is_past {
            Task::none()
        } else {
            self.act(Message::TravelBy(Step::Previous))
        }
    }

    fn key_in_main(&mut self, key: Named) -> Task<Message> {
        if matches!(self.screen, Screen::Start) {
            match key {
                Named::Backspace if self.above.is_some() => return self.act(Message::Up),
                Named::Enter if self.analysis_at_hand().is_some() => {
                    return self.act(Message::GoDown);
                }
                _ => {}
            }
        }
        // The arrows go from one match to the next, as Enter in the field.
        let has_matches = self.listed_matches().is_some_and(|found| !found.is_empty());
        if has_matches && let Named::ArrowDown | Named::ArrowUp = key {
            return self.act(Message::FindNext(if key == Named::ArrowUp {
                Step::Previous
            } else {
                Step::Next
            }));
        }
        let explorer = match (&self.screen, &self.places) {
            (Screen::Ready(explorer), _) => explorer,
            // The main button of these screens, without going to it first.
            (Screen::Start, Some(places)) if key == Named::Enter => {
                let home = Request::folder(&places.home);
                return self.act(Message::Analyse(home));
            }
            (Screen::Failed { .. }, _) if key == Named::Enter => {
                return self.act(Message::AnalyseAgain);
            }
            _ => return Task::none(),
        };
        if explorer.travel().is_some() {
            // Nothing can be chosen in the past.
            let step = match key {
                Named::ArrowLeft => Step::Previous,
                Named::ArrowRight => Step::Next,
                Named::Home => Step::Outwards,
                Named::End => Step::Inwards,
                _ => return Task::none(),
            };
            return self.act(Message::TravelBy(step));
        }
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
            let lines = self.listed(explorer).to_vec();
            self.explore(|explorer| {
                for _ in 0..times {
                    if as_list {
                        explorer.step_in_list(&lines, step);
                    } else {
                        explorer.step_in_circle(step);
                    }
                }
            });
            return self.follow_table();
        }
        match (key, chosen) {
            (Named::Enter, Some(node)) => self.act(Message::Enter(node)),
            (Named::ArrowRight, Some(node)) => self.act(Message::Enter(node)),
            (Named::Backspace | Named::ArrowLeft, _) => self.act(Message::Up),
            (Named::Space, Some(node)) if !in_circle => self.act(Message::Tick(node)),
            (Named::Delete, _) if !explorer.ticked().is_empty() => {
                self.act(Message::SetTickedAside)
            }
            // Nothing is chosen in advance for this one.
            (Named::Delete, Some(node)) if explorer.is_picked() => {
                self.act(Message::SetAside(vec![node]))
            }
            (Named::Delete, Some(_)) => self.tell(t("choose_before").to_string()),
            _ => Task::none(),
        }
    }

    fn key_in_side(&mut self, key: Named) -> Task<Message> {
        let count = match (&self.side, &self.screen) {
            (Side::Bin(_), _) => self.bin.items.len(),
            (Side::Waiting(_), _) => self.waiting.items().len(),
            (Side::Caches(_), Screen::Ready(explorer)) => explorer.cache_lines().len(),
            (Side::NotRead(_), Screen::Ready(explorer)) => screens::not_read::count(explorer),
            (Side::Copies(_), Screen::Ready(explorer)) => self.copy_lines(explorer),
            _ => 0,
        };
        let last = count.saturating_sub(1);
        // What waits and the bin are one page: the arrows cross from one to the other.
        let waiting = self.waiting.items().len();
        let binned = self.bin.items.len();
        let crossing = match (&self.side, key) {
            (Side::Waiting(line), Named::ArrowDown | Named::PageDown | Named::End)
                if binned > 0 && (*line >= last || key == Named::End) =>
            {
                Some(Side::Bin(if key == Named::End { binned - 1 } else { 0 }))
            }
            (Side::Bin(line), Named::ArrowUp | Named::PageUp | Named::Home)
                if waiting > 0 && (*line == 0 || key == Named::Home) =>
            {
                Some(Side::Waiting(if key == Named::Home {
                    0
                } else {
                    waiting - 1
                }))
            }
            _ => None,
        };
        if let Some(side) = crossing {
            self.side = side;
            let look = Look::current(self.window);
            let width = screens::content_width(self);
            let heights = screens::waiting::heights(self, &look, width);
            return rows::reveal(SIDE, heights.place(screens::waiting::index_of(self)));
        }
        let Some(line) = self.side_line() else {
            return Task::none();
        };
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
        let width = screens::content_width(self);
        let heights = match (&self.side, &self.screen) {
            (Side::Caches(_), Screen::Ready(explorer)) => {
                screens::caches::heights(self, explorer, &look, width)
            }
            (Side::Copies(_), Screen::Ready(explorer)) => screens::copies::heights(self, explorer),
            (Side::Waiting(_) | Side::Bin(_), _) => {
                let heights = screens::waiting::heights(self, &look, width);
                return rows::reveal(SIDE, heights.place(screens::waiting::index_of(self)));
            }
            _ => {
                let kind = screens::page_type(self, &look);
                Heights::Same(count, look.px(kind.item.2).round())
            }
        };
        rows::reveal(SIDE, heights.place(line))
    }

    fn act_in_side(&mut self, key: Named) -> Task<Message> {
        let message = match (&self.side, &self.screen, key) {
            (Side::Bin(line), _, Named::Enter) => {
                let item = self.bin.items.get(*line);
                item.and_then(|item| screens::bin::way_back(self, item))
            }
            (Side::Waiting(line), _, Named::Delete | Named::Backspace) => {
                let item = self.waiting.items().get(*line);
                item.map(|item| Message::TakeOut(item.candidate.path.clone()))
            }
            (Side::Waiting(_), _, Named::Enter) => Some(Message::AskToMove),
            (Side::Caches(line), Screen::Ready(explorer), Named::Space) => {
                let line = explorer.cache_lines().get(*line);
                line.and_then(|line| screens::caches::on_space(self, explorer, line))
            }
            // The parts of a build folder open and close as in a list of files.
            (Side::Caches(line), Screen::Ready(explorer), Named::ArrowRight | Named::ArrowLeft) => {
                let line = explorer.cache_lines().get(*line);
                let node = line.and_then(|line| screens::caches::build_folder(explorer, line));
                node.map(|node| Message::OpenParts(node, key == Named::ArrowRight))
            }
            (Side::Caches(line), Screen::Ready(explorer), Named::Enter)
                if matches!(
                    explorer.cache_lines().get(*line),
                    Some(CacheLine::Advice(_))
                ) =>
            {
                match explorer.cache_lines().get(*line) {
                    Some(CacheLine::Advice(rank)) => {
                        let command = explorer.advice(*rank).command.clone();
                        command.map(Message::CopyCommand)
                    }
                    _ => None,
                }
            }
            (Side::Caches(_), Screen::Ready(explorer), Named::Enter | Named::Delete)
                if !explorer.ticked().is_empty() =>
            {
                Some(Message::SetTickedAside)
            }
            (Side::Copies(line), Screen::Ready(explorer), _) => {
                screens::copies::on_key(self, explorer, *line, key).map(Message::Copies)
            }
            (Side::NotRead(line), Screen::Ready(explorer), Named::Enter) => {
                screens::not_read::way_back(explorer, *line)
            }
            _ => None,
        };
        message.map_or(Task::none(), |message| self.act(message))
    }
}
