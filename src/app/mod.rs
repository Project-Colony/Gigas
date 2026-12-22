//! The window: its state, and what each message does. The drawing is in
//! `src/screens/`.

pub mod basket;
#[cfg(test)]
pub mod demo;
pub mod explorer;
mod keys;
#[cfg(test)]
mod shots;
#[cfg(test)]
mod tests;

use crate::engine::analysis::{self, Report};
use crate::engine::background;
use crate::engine::bin::{self, Entry, Guard, Journal, PutBackError, Refusal};
use crate::engine::disks::{self, Disk};
use crate::engine::places::Places;
use crate::engine::protection::{BadEntry, Protection};
use crate::engine::scan::{Progress, Request};
use crate::engine::tree::NodeId;
use crate::i18n::{self, t, t_with};
use crate::preferences::{self, Language, Prefs};
use crate::ui::Look;
use crate::ui::{focus, rows};
use crate::{NAME, desktop, screens, wording};
use basket::{Basket, Phase};
use colony_ui::preferences::Change;
use colony_ui::theme::active_palette;
use explorer::{Explorer, Filter, Stage};
use iced::keyboard;
use iced::{Element, Event, Size, Subscription, Task, Theme, window};
use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

/// The names of the lists that the arrows scroll.
pub const TABLE: &str = "table";
pub const SIDE: &str = "side";
/// The button that has the keyboard when the confirmation opens.
pub const CANCEL: &str = "cancel";

/// How long a message that needs no answer stays.
const NOTICE: Duration = Duration::from_secs(if cfg!(test) { 0 } else { 7 });

pub struct App {
    pub prefs: Prefs,
    /// Where preferences are saved. `None` keeps them in memory: in the tests,
    /// and on a system without a configuration folder.
    pub prefs_path: Option<PathBuf>,
    /// The file could not be read. It is kept under another name when the new
    /// preferences take its place.
    prefs_damaged: bool,
    /// The list of protected folders was in that file: nothing goes to the bin
    /// until the next start.
    protection_lost: bool,
    pub preferences_open: bool,
    /// The selected Preferences category, an index into the category list.
    pub category: usize,
    /// The open sections of the Preferences page, by key.
    pub expanded: HashSet<String>,
    /// The line being typed for the list of protected folders.
    pub entry: String,
    pub entry_error: Option<BadEntry>,

    pub window: Size,
    /// In seconds since 1970. The dates of one frame agree.
    pub now: i64,
    pub notice: Option<Notice>,
    /// `None` when the system gives no home folder: nothing is protected then,
    /// so nothing is analysed.
    pub places: Option<Places>,
    /// Where the history and the journal are.
    pub data: Option<PathBuf>,
    /// `None` until they are listed.
    pub disks: Option<Vec<Disk>>,
    pub screen: Screen,
    pub side: Side,
    /// What Gigas put in the bin and can put back, last one first.
    pub bin: Vec<Entry>,
    /// How far the two lists are scrolled.
    pub table_offset: f32,
    pub side_offset: f32,
    /// Counts the analyses, the baskets and the notices, to tell their late
    /// answers apart.
    number: u64,
}

/// What the main part of the window is about.
#[derive(Debug)]
pub enum Screen {
    /// Where to start.
    Start,
    Reading(Reading),
    Failed {
        request: Request,
        reason: String,
    },
    Ready(Box<Explorer>),
}

/// An analysis that runs.
#[derive(Debug)]
pub struct Reading {
    number: u64,
    pub request: Request,
    pub progress: Progress,
    cancelled: Arc<AtomicBool>,
    /// The analysis on screen before, which comes back when this one stops.
    before: Option<Box<Explorer>>,
}

/// What the right side shows.
#[derive(Debug)]
pub enum Side {
    /// The explanation of the chosen part.
    About,
    /// What can go, with the line that the arrows are on.
    Caches(usize),
    /// What the analysis could not read.
    NotRead(usize),
    Basket(Basket),
    Bin(usize),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Notice {
    number: u64,
    pub text: String,
    /// Something failed: it stays until it is read.
    pub is_error: bool,
}

#[derive(Debug, Clone)]
pub enum Message {
    /// Sent by the program's name, by the page's Close button and by Escape.
    TogglePreferences,
    Category(usize),
    ToggleSection(&'static str),
    Preference(Change),
    Language(Language),
    /// The list of protected folders.
    TypeEntry(String),
    AddEntry,
    PickEntry,
    EntryPicked(Option<PathBuf>),
    RemoveEntry(usize),

    Resized(Size),
    Key(keyboard::Event),
    DismissNotice,
    NoticeExpired(u64),

    DisksListed(Vec<Disk>),
    BinRead(Result<Vec<Entry>, String>),
    /// Back to the choice of what to analyse.
    Start,
    PickFolder,
    FolderPicked(Option<PathBuf>),
    Analyse(Request),
    AnalyseAgain,
    /// Analyses again, with one more disk or subvolume.
    ReadToo(NodeId),
    Analysis(u64, analysis::Event),
    AnalysisEnded(u64),
    CancelAnalysis,

    /// Chooses a part, or opens it when it already was the chosen one.
    Press(NodeId),
    Enter(NodeId),
    Up,
    Show(Stage),
    Filter(Filter),
    Tick(NodeId),
    TickAll(Vec<NodeId>),
    OpenFolder(PathBuf),
    Opened(Result<(), String>),

    /// Back to the explanation of the chosen part.
    CloseSide,
    ShowCaches,
    ShowNotRead,
    ShowBin,
    SideLine(usize),
    TableScrolled(f32),
    SideScrolled(f32),

    /// Checks what is ticked or chosen, before the question.
    AskToMove,
    Reviewed(u64, usize, Result<(), Refusal>),
    Move,
    Moved(u64, usize, Result<Entry, Refusal>),
    BasketEnded(u64),
    PutBack(Vec<Entry>),
    WasPutBack(Vec<(PathBuf, Result<(), PutBackError>)>),
    OpenBin,
}

impl App {
    /// The state at launch, with the saved preferences in effect before the
    /// first frame is drawn.
    pub fn boot() -> (Self, Task<Message>) {
        let prefs_path = preferences::file_path();
        let loaded = prefs_path
            .as_deref()
            .map_or(Ok(Prefs::default()), preferences::load);
        let (prefs, error) = match loaded {
            Ok(prefs) => (prefs, None),
            Err(error) => (Prefs::default(), Some(error)),
        };
        // Before the notices below, so they are written in the chosen language.
        prefs.apply();

        let mut app = Self::new(
            prefs,
            prefs_path,
            Places::of_user(),
            colony_ui::paths::locate::data_dir(NAME).ok(),
        );
        if let Some(error) = error {
            tracing::warn!("cannot read the preferences: {error}");
            app.fail(t_with("preferences_load_failed", &[("error", &error)]));
            app.prefs_damaged = true;
            app.protection_lost = true;
        } else if let Some(entry) = app.bad_entry() {
            app.fail(t_with("protection_entry_ignored", &[("entry", entry)]));
        }
        let start = Task::batch([
            Task::run(
                background::run(|send| send(disks::disks())),
                Message::DisksListed,
            ),
            app.read_bin(),
        ]);
        (app, start)
    }

    fn new(
        prefs: Prefs,
        prefs_path: Option<PathBuf>,
        places: Option<Places>,
        data: Option<PathBuf>,
    ) -> Self {
        Self {
            prefs,
            prefs_path,
            prefs_damaged: false,
            protection_lost: false,
            preferences_open: false,
            category: 0,
            expanded: HashSet::new(),
            entry: String::new(),
            entry_error: None,
            window: crate::ui::look::DRAWN_FOR,
            now: wording::now(),
            notice: None,
            places,
            data,
            disks: None,
            screen: Screen::Start,
            side: Side::About,
            bin: Vec::new(),
            table_offset: 0.0,
            side_offset: 0.0,
            number: 0,
        }
    }

    pub fn update(&mut self, message: Message) -> Task<Message> {
        if !cfg!(test) {
            self.now = wording::now();
        }
        match message {
            Message::TogglePreferences => {
                self.preferences_open = !self.preferences_open;
                self.category = 0;
                self.expanded.clear();
                self.entry.clear();
                self.entry_error = None;
                self.notice = None;
            }
            Message::Category(index) => self.category = index,
            Message::ToggleSection(key) => {
                if !self.expanded.remove(key) {
                    self.expanded.insert(key.to_string());
                }
            }
            Message::Preference(change) => {
                self.prefs.standard.update(change);
                let saved = self.save_preferences();
                return match change {
                    Change::Theme { .. } if saved => self.tell(t("theme_applied").to_string()),
                    _ => Task::none(),
                };
            }
            Message::Language(language) => {
                self.prefs.language = language;
                i18n::set_locale(language.locale());
                self.save_preferences();
            }
            Message::TypeEntry(entry) => {
                self.entry = entry;
                self.entry_error = None;
            }
            Message::AddEntry => self.add_entry(),
            Message::PickEntry => return pick_folder(Message::EntryPicked),
            Message::EntryPicked(Some(folder)) => {
                self.entry = folder.display().to_string();
                self.add_entry();
            }
            Message::RemoveEntry(index) => {
                if index < self.prefs.protected.len() {
                    self.prefs.protected.remove(index);
                    self.save_preferences();
                    self.protect();
                }
            }

            Message::Resized(size) => self.window = size,
            Message::Key(event) => return self.key(event),
            Message::DismissNotice => self.notice = None,
            Message::NoticeExpired(number) => {
                if self
                    .notice
                    .as_ref()
                    .is_some_and(|notice| notice.number == number)
                {
                    self.notice = None;
                }
            }

            Message::DisksListed(disks) => self.disks = Some(disks),
            Message::BinRead(Ok(entries)) => {
                self.bin = entries;
                if let Side::Bin(line) = &mut self.side {
                    *line = (*line).min(self.bin.len().saturating_sub(1));
                }
            }
            Message::BinRead(Err(error)) => {
                self.fail(t_with("bin_unreadable", &[("error", &error)]));
            }
            Message::Start => {
                self.side = Side::About;
                self.screen = Screen::Start;
                // A disk may have been plugged in since.
                return Task::run(
                    background::run(|send| send(disks::disks())),
                    Message::DisksListed,
                );
            }
            Message::PickFolder => return pick_folder(Message::FolderPicked),
            Message::FolderPicked(Some(folder)) => {
                self.prefs.last_folder = Some(folder.clone());
                self.save_preferences();
                return self.analyse(Request::folder(folder));
            }
            Message::FolderPicked(None) | Message::EntryPicked(None) => {}
            Message::Analyse(request) => return self.analyse(request),
            Message::AnalyseAgain => {
                let request = match &self.screen {
                    Screen::Ready(explorer) => explorer.report().request.clone(),
                    Screen::Failed { request, .. } => request.clone(),
                    Screen::Start | Screen::Reading(_) => return Task::none(),
                };
                return self.analyse(request);
            }
            Message::ReadToo(node) => {
                if let Screen::Ready(explorer) = &self.screen {
                    let mut request = explorer.report().request.clone();
                    request.enter.push(explorer.tree().path(node));
                    return self.analyse(request);
                }
            }
            Message::Analysis(number, event) => return self.analysis(number, event),
            Message::AnalysisEnded(number) => {
                // The thread died without an answer.
                if self.is_reading(number) {
                    self.stop_reading(Some(t("scan_died").to_string()));
                }
            }
            Message::CancelAnalysis => {
                if let Screen::Reading(reading) = &self.screen {
                    reading.cancelled.store(true, Ordering::Relaxed);
                }
            }

            Message::Press(node) => {
                self.explore(|explorer| {
                    if explorer.chosen() == Some(node) {
                        explorer.enter(node);
                    } else {
                        explorer.choose(Some(node));
                    }
                });
                return self.follow_table();
            }
            Message::Enter(node) => {
                self.explore(|explorer| explorer.enter(node));
                return self.follow_table();
            }
            Message::Up => {
                let mut at_top = false;
                self.explore(|explorer| at_top = !explorer.up());
                if at_top {
                    return self.update(Message::Start);
                }
                return self.follow_table();
            }
            Message::Show(stage) => {
                self.explore(|explorer| explorer.show(stage));
                return self.follow_table();
            }
            Message::Filter(filter) => {
                self.explore(|explorer| explorer.set_filter(filter));
                return self.follow_table();
            }
            Message::Tick(node) => self.explore_beside(|explorer| explorer.tick(node)),
            Message::TickAll(nodes) => self.explore_beside(|explorer| explorer.tick_all(&nodes)),
            Message::OpenFolder(path) => {
                return Task::run(
                    background::run(move |send| {
                        send(desktop::show(&path).map_err(|error| error.to_string()));
                    }),
                    Message::Opened,
                );
            }
            Message::Opened(Ok(())) => {}
            Message::Opened(Err(error)) => {
                self.fail(t_with("open_failed", &[("error", &error)]));
            }

            Message::CloseSide => self.close_side(),
            Message::ShowCaches => {
                self.explore(Explorer::list_caches);
                self.open_side(Side::Caches(0));
            }
            Message::ShowNotRead => self.open_side(Side::NotRead(0)),
            Message::ShowBin => {
                self.open_side(Side::Bin(0));
                return self.read_bin();
            }
            Message::SideLine(index) => {
                if let Side::Caches(line) | Side::NotRead(line) | Side::Bin(line) = &mut self.side {
                    *line = index;
                }
            }
            Message::TableScrolled(offset) => self.table_offset = offset,
            Message::SideScrolled(offset) => self.side_offset = offset,

            Message::AskToMove => return self.ask_to_move(),
            Message::Reviewed(number, position, answer) => {
                let Some(basket) = self.basket(number) else {
                    return Task::none();
                };
                basket.reviewed(position, answer);
                let ready = basket.phase == Phase::Ready;
                if ready {
                    self.count_gain();
                }
            }
            Message::Move => return self.move_basket(),
            Message::Moved(number, position, answer) => {
                let gone = self
                    .basket(number)
                    .and_then(|basket| basket.moved(position, answer));
                if let (Some(node), Screen::Ready(explorer)) = (gone, &mut self.screen) {
                    explorer.remove(node);
                    return self.read_bin();
                }
            }
            Message::BasketEnded(number) => {
                if let Some(basket) = self.basket(number)
                    && basket.waiting() > 0
                {
                    basket.ended(t("basket_stopped"));
                    self.count_gain();
                }
            }
            Message::PutBack(entries) => return self.put_back(entries),
            Message::WasPutBack(answers) => return self.was_put_back(&answers),
            Message::OpenBin => {
                let Some(places) = &self.places else {
                    return Task::none();
                };
                let data = places.data.clone();
                return Task::run(
                    background::run(move |send| {
                        send(desktop::show_bin(&data).map_err(|error| error.to_string()));
                    }),
                    Message::Opened,
                );
            }
        }
        Task::none()
    }

    /// Tells something that needs no answer, for a few seconds.
    fn tell(&mut self, text: String) -> Task<Message> {
        self.number += 1;
        let number = self.number;
        self.notice = Some(Notice {
            number,
            text,
            is_error: false,
        });
        Task::run(
            background::run(move |send| {
                std::thread::sleep(NOTICE);
                send(number);
            }),
            Message::NoticeExpired,
        )
    }

    fn fail(&mut self, text: String) {
        self.number += 1;
        self.notice = Some(Notice {
            number: self.number,
            text,
            is_error: true,
        });
    }

    /// Writes the preferences after a change; there is no Save button. A
    /// failure is shown, and the change still applies until the window closes.
    fn save_preferences(&mut self) -> bool {
        let Some(path) = &self.prefs_path else {
            return true;
        };
        if self.prefs_damaged {
            let kept = path.with_extension("damaged.json");
            if let Err(error) = std::fs::rename(path, &kept) {
                tracing::warn!("cannot keep the damaged preferences: {error}");
            }
            self.prefs_damaged = false;
        }
        let saved = preferences::save(path, &self.prefs);
        if let Err(error) = &saved {
            tracing::warn!("cannot save the preferences: {error}");
            self.fail(t_with(
                "preferences_save_failed",
                &[("error", &error.to_string())],
            ));
        }
        saved.is_ok()
    }

    /// An entry of the user's list that protects nothing.
    fn bad_entry(&self) -> Option<&String> {
        let home = &self.places.as_ref()?.home;
        let mut entries = self.prefs.protected.iter();
        entries.find(|entry| Protection::check_entry(entry, home).is_err())
    }

    fn add_entry(&mut self) {
        let Some(places) = &self.places else {
            return;
        };
        let entry = self.entry.trim().to_string();
        if entry.is_empty() {
            return;
        }
        match Protection::check_entry(&entry, &places.home) {
            Ok(()) => {
                if !self.prefs.protected.contains(&entry) {
                    self.prefs.protected.push(entry);
                    self.save_preferences();
                    self.protect();
                }
                self.entry.clear();
                self.entry_error = None;
            }
            Err(error) => self.entry_error = Some(error),
        }
    }

    /// Puts the list of protected folders into effect.
    fn protect(&mut self) {
        let Some(guard) = self.guard() else {
            return;
        };
        let explorer = match &mut self.screen {
            Screen::Ready(explorer) => Some(explorer),
            Screen::Reading(reading) => reading.before.as_mut(),
            Screen::Start | Screen::Failed { .. } => None,
        };
        if let Some(explorer) = explorer {
            explorer.protect(guard.protection);
        }
        // What was on the list may not be allowed to go any more.
        if !matches!(&self.side, Side::Basket(basket) if basket.phase == Phase::Moving) {
            self.close_side();
        }
    }

    fn guard(&self) -> Option<Guard> {
        let places = self.places.clone()?;
        Some(Guard {
            protection: Protection::new(&places, &self.prefs.protected),
            places,
        })
    }

    fn journal(&self) -> Option<Journal> {
        Some(Journal::new(self.data.as_ref()?.join("bin.json")))
    }

    fn read_bin(&self) -> Task<Message> {
        let Some(journal) = self.journal() else {
            return Task::none();
        };
        Task::run(
            background::run(move |send| {
                send(journal.in_bin().map_err(|error| error.to_string()));
            }),
            Message::BinRead,
        )
    }

    fn analyse(&mut self, request: Request) -> Task<Message> {
        if self.is_moving() || matches!(self.screen, Screen::Reading(_)) {
            return Task::none();
        }
        let (Some(guard), Some(data)) = (self.guard(), &self.data) else {
            self.fail(t("no_home").to_string());
            return Task::none();
        };
        self.number += 1;
        let number = self.number;
        let cancelled = Arc::new(AtomicBool::new(false));
        let stream = analysis::start(
            request.clone(),
            guard,
            data.join("history"),
            Arc::clone(&cancelled),
        );
        let before = match std::mem::replace(&mut self.screen, Screen::Start) {
            Screen::Ready(explorer) => Some(explorer),
            _ => None,
        };
        self.side = Side::About;
        self.notice = None;
        self.screen = Screen::Reading(Reading {
            number,
            request,
            progress: Progress::default(),
            cancelled,
            before,
        });
        Task::run(stream, move |event| Message::Analysis(number, event))
            .chain(Task::done(Message::AnalysisEnded(number)))
    }

    fn is_reading(&self, number: u64) -> bool {
        matches!(&self.screen, Screen::Reading(reading) if reading.number == number)
    }

    fn analysis(&mut self, number: u64, event: analysis::Event) -> Task<Message> {
        if !self.is_reading(number) {
            return Task::none();
        }
        match event {
            analysis::Event::Progress(progress) => {
                if let Screen::Reading(reading) = &mut self.screen {
                    reading.progress = progress;
                }
            }
            analysis::Event::Finished(report) => self.finished(report),
            analysis::Event::Failed(crate::engine::scan::ScanError::Cancelled) => {
                self.stop_reading(None);
                return self.tell(t("scan_cancelled").to_string());
            }
            analysis::Event::Failed(error) => self.stop_reading(Some(error.message())),
        }
        Task::none()
    }

    fn finished(&mut self, report: Arc<Report>) {
        let Some(guard) = self.guard() else {
            return;
        };
        if let Some(problem) = &report.history_problem {
            self.fail(problem.clone());
        }
        let mut explorer = Explorer::new(report, guard.protection);
        // The user stays in the view of before.
        if let Screen::Reading(Reading {
            before: Some(before),
            ..
        }) = &self.screen
            && before.report().request.root == explorer.report().request.root
        {
            let folder = before.tree().path(before.folder());
            if let Some(folder) = explorer.tree().find(&folder) {
                explorer.enter(folder);
            }
            explorer.show(before.stage);
        }
        self.table_offset = 0.0;
        self.screen = Screen::Ready(Box::new(explorer));
    }

    /// Ends an analysis that gave nothing. The one before comes back.
    fn stop_reading(&mut self, reason: Option<String>) {
        let Screen::Reading(reading) = std::mem::replace(&mut self.screen, Screen::Start) else {
            return;
        };
        self.screen = match (reading.before, reason) {
            (Some(before), reason) => {
                if let Some(reason) = reason {
                    self.fail(reason);
                }
                Screen::Ready(before)
            }
            (None, Some(reason)) => Screen::Failed {
                request: reading.request,
                reason,
            },
            (None, None) => Screen::Start,
        };
    }

    /// Changes what the main part shows, which closes the lists on the right:
    /// they are about the part that was chosen.
    fn explore(&mut self, change: impl FnOnce(&mut Explorer)) {
        if self.is_moving() {
            return;
        }
        if let Screen::Ready(explorer) = &mut self.screen {
            change(explorer);
            self.side = Side::About;
            self.side_offset = 0.0;
        }
    }

    /// Changes something that leaves the right side as it is.
    fn explore_beside(&mut self, change: impl FnOnce(&mut Explorer)) {
        if let Screen::Ready(explorer) = &mut self.screen {
            change(explorer);
        }
    }

    fn open_side(&mut self, side: Side) {
        if !self.is_moving() {
            self.side = side;
            self.side_offset = 0.0;
        }
    }

    fn close_side(&mut self) {
        match &self.side {
            // It stays, to say what moved and what did not.
            Side::Basket(basket) if basket.phase == Phase::Moving => {
                basket.cancelled.store(true, Ordering::Relaxed);
            }
            side => {
                // Ticks go with the list they were in.
                if matches!(side, Side::Caches(_) | Side::Basket(_)) {
                    self.explore_beside(Explorer::untick_all);
                }
                self.side = Side::About;
                self.side_offset = 0.0;
            }
        }
    }

    fn is_moving(&self) -> bool {
        matches!(&self.side, Side::Basket(basket) if basket.phase == Phase::Moving)
    }

    fn basket(&mut self, number: u64) -> Option<&mut Basket> {
        match &mut self.side {
            Side::Basket(basket) if basket.number == number => Some(basket),
            _ => None,
        }
    }

    fn ask_to_move(&mut self) -> Task<Message> {
        let (Some(guard), Screen::Ready(explorer)) = (self.guard(), &self.screen) else {
            return Task::none();
        };
        if self.is_moving() {
            return Task::none();
        }
        if self.protection_lost {
            self.fail(t("protection_lost").to_string());
            return Task::none();
        }
        let wanted: Vec<_> = bin::outermost(explorer.wanted())
            .into_iter()
            .filter_map(|candidate| {
                let node = explorer.tree().find(&candidate.path)?;
                Some((candidate, node))
            })
            .collect();
        if wanted.is_empty() {
            return Task::none();
        }
        self.number += 1;
        let number = self.number;
        let basket = Basket::new(number, wanted);
        let answers = bin::review_all(basket.candidates(), guard, Arc::clone(&basket.cancelled));
        self.side = Side::Basket(basket);
        self.side_offset = 0.0;
        Task::batch([
            Task::run(answers, move |(position, answer)| {
                Message::Reviewed(number, position, answer)
            })
            .chain(Task::done(Message::BasketEnded(number))),
            focus::on(CANCEL),
        ])
    }

    fn count_gain(&mut self) {
        if let (Side::Basket(basket), Screen::Ready(explorer)) = (&mut self.side, &self.screen) {
            basket.gain = explorer.gain(basket.accepted().map(|item| item.node));
        }
    }

    fn move_basket(&mut self) -> Task<Message> {
        let (Some(guard), Some(journal)) = (self.guard(), self.journal()) else {
            return Task::none();
        };
        let Side::Basket(basket) = &mut self.side else {
            return Task::none();
        };
        if basket.phase != Phase::Ready || basket.accepted().next().is_none() {
            return Task::none();
        }
        let number = basket.number;
        let cancelled = Arc::clone(&basket.cancelled);
        let answers = bin::move_all(basket.send(), guard, journal, cancelled);
        Task::run(answers, move |(position, answer)| {
            Message::Moved(number, position, answer)
        })
        .chain(Task::done(Message::BasketEnded(number)))
    }

    fn put_back(&mut self, entries: Vec<Entry>) -> Task<Message> {
        let Some(journal) = self.journal() else {
            return Task::none();
        };
        Task::run(
            background::run(move |send| {
                let answers = entries
                    .iter()
                    .map(|entry| (entry.original.clone(), bin::put_back(entry, &journal)))
                    .collect();
                send(answers);
            }),
            Message::WasPutBack,
        )
    }

    fn was_put_back(&mut self, answers: &[(PathBuf, Result<(), PutBackError>)]) -> Task<Message> {
        if matches!(self.side, Side::Basket(_)) {
            self.close_side();
        }
        let failed = answers
            .iter()
            .find_map(|(path, answer)| Some((path, answer.as_ref().err()?)));
        let told = if let Some((path, error)) = failed {
            self.fail(t_with(
                "put_back_not_done",
                &[
                    ("path", &path.display().to_string()),
                    ("reason", &error.message()),
                ],
            ));
            Task::none()
        } else {
            let count = answers.len() as u64;
            self.tell(wording::count("was_put_back", count))
        };
        Task::batch([told, self.read_bin()])
    }

    /// Scrolls the list to the chosen line.
    fn follow_table(&self) -> Task<Message> {
        match &self.screen {
            Screen::Ready(explorer) => match explorer.chosen_line() {
                Some(line) => {
                    let look = Look::current(self.window);
                    let height = screens::list::line_height(&look, explorer.stage);
                    rows::reveal(TABLE, line, height)
                }
                None => Task::none(),
            },
            _ => Task::none(),
        }
    }

    pub fn subscription(&self) -> Subscription<Message> {
        Subscription::batch([
            keyboard::listen().map(Message::Key),
            iced::event::listen_with(|event, _status, _window| match event {
                Event::Window(
                    window::Event::Opened { size, .. } | window::Event::Resized(size),
                ) => Some(Message::Resized(size)),
                _ => None,
            }),
        ])
    }

    /// The iced theme built from the active palette, so the widgets colony-ui
    /// does not draw (scrollbars, the drop-down list) match the rest.
    pub fn theme(&self) -> Theme {
        let palette = active_palette();
        Theme::custom(
            "Colony",
            iced::theme::Palette {
                background: palette.bg_primary,
                text: palette.text_primary,
                primary: colony_ui::theme::effective_accent(),
                success: palette.success,
                warning: palette.warning,
                danger: palette.error,
            },
        )
    }

    pub fn view(&self) -> Element<'_, Message> {
        screens::view(self)
    }
}

fn pick_folder(answer: fn(Option<PathBuf>) -> Message) -> Task<Message> {
    let window = rfd::AsyncFileDialog::new()
        .set_title(t("pick_folder"))
        .pick_folder();
    Task::perform(window, move |folder| {
        answer(folder.map(|folder| folder.path().to_path_buf()))
    })
}
