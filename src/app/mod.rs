//! The window: its state, and what each message does. The drawing is in
//! `src/screens/`.

mod again;
#[cfg(test)]
mod again_tests;
pub mod basket;
mod bin;
#[cfg(test)]
mod bin_tests;
#[cfg(test)]
mod cadran_tests;
pub mod copies;
#[cfg(test)]
mod copies_tests;
#[cfg(test)]
pub mod demo;
#[cfg(test)]
mod dial_tests;
pub mod explorer;
pub mod finder;
mod hand;
mod keys;
#[cfg(test)]
mod layout_tests;
#[cfg(test)]
mod list_tests;
#[cfg(test)]
mod live;
#[cfg(test)]
mod page_tests;
#[cfg(test)]
mod redraw_tests;
#[cfg(test)]
mod shots;
#[cfg(test)]
mod tests;
mod time;
#[cfg(test)]
mod time_tests;
#[cfg(test)]
mod true_tests;
mod views;
pub mod waiting;

use crate::cli::Opening;
use crate::engine::again as engine_again;
use crate::engine::analysis::{self, Report};
use crate::engine::background;
use crate::engine::bin::emptying::{self, Returned};
use crate::engine::bin::{self as engine_bin, Entry, Guard, Naming, Refusal, Review, contents};
use crate::engine::changed::News;
use crate::engine::copies::{search, share};
use crate::engine::disks::{self, Disk};
use crate::engine::find::Found;
use crate::engine::live::LivePart;
use crate::engine::measure::Place;
use crate::engine::places::Places;
use crate::engine::problem::Problem;
use crate::engine::protection::{BadEntry, Protection};
use crate::engine::scan::{Progress, Request};
use crate::engine::tree::NodeId;
use crate::i18n::{self, t, t_with};
use crate::preferences::{self, Edit, Growth, Language, Prefs};
use crate::ui::hear::Hear;
use crate::ui::rows;
use crate::ui::rows::Heights;
use crate::ui::{Look, Plan, ring};
use crate::{desktop, screens, wording};
use again::{Again, ToRead, Told};
use basket::{Basket, Phase};
use bin::{Contents, Emptying, PutBackAnswer, Undo};
use colony_ui::preferences::Change;
use colony_ui::theme::active_palette;
use explorer::{Explorer, Filter, Stage, Step};
use finder::Finder;
pub use hand::group_of;
use hand::{Carried, Menu};
use iced::keyboard;
use iced::{Element, Event, Point, Size, Task, Theme, event, mouse, window};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
use time::{Daily, TimerAnswer, TimerWork};
pub use views::PATH_FIELD;
use views::{View, Views};
use waiting::Waiting;

/// The names of the lists that the arrows scroll.
pub const TABLE: &str = "table";
pub const SIDE: &str = "side";
/// The Preferences page, which scrolls with the same keys.
pub const PAGE: &str = "page";
/// The button that has the keyboard when the confirmation opens.
pub const CANCEL: &str = "cancel";
/// The fields where names are written, followed by their place in the list.
pub const NAME_FIELD: &str = "name-";

/// How long a message that needs no answer stays.
const NOTICE: Duration = Duration::from_secs(if cfg!(test) { 0 } else { 7 });

/// A motion between the circle and a list: the crown becomes a rail and the band a
/// ruler, or back (plan, section 5).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Unrolling {
    /// One more for each, so that the window tells them apart.
    pub number: u64,
    pub to_list: bool,
}

pub struct App {
    pub prefs: Prefs,
    /// Where preferences are saved. `None` keeps them in memory: in the tests,
    /// and on a system without a configuration folder.
    pub prefs_path: Option<PathBuf>,
    /// The changes that the disk did not take, to write with the next one.
    unsaved: Vec<Edit>,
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
    /// The analysis that the user went up from, while the disks are on screen.
    below: Option<Box<Explorer>>,
    /// The analysis of another place that was on screen before this one.
    other: Option<Box<Explorer>>,
    /// The disk that is on screen above it. `None` for the whole computer.
    above: Option<PathBuf>,
    views: Views,
    /// Folders that are read again, under the analysis on screen.
    pub again: Option<Again>,
    /// Tells the late answers of a look at the disk apart.
    look_number: u64,
    pub finder: Option<Finder>,
    /// The path at the top while it is written in.
    pub path_typed: Option<String>,
    /// The choice of what to look at is open.
    pub choosing: bool,
    /// The last motion between the circle and a list.
    pub unrolling: Option<Unrolling>,
    pub side: Side,
    /// What the user put next to the bin. Nothing of it has moved.
    pub waiting: Waiting,
    /// What the bins of this computer hold.
    pub bin: Contents,
    pub emptying: Option<Emptying>,
    /// What the last emptying gave back.
    last_returned: Option<Returned>,
    /// No file manager shows the bin: the command that empties it is shown.
    pub needs_command: bool,
    /// What the pointer carries to the bin.
    pub carried: Option<Carried>,
    pub menu: Option<Menu>,
    /// What Ctrl+Z takes back, the last one at the end.
    undo: Vec<Undo>,
    pub daily: Daily,
    /// The folder that the command line names, until its place is analysed.
    opening: Option<PathBuf>,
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
    /// The circle as far as it is known.
    pub circle: Vec<LivePart>,
    cancelled: Arc<AtomicBool>,
    /// The analysis on screen before, which comes back when this one stops.
    before: Option<Box<Explorer>>,
    /// What was still to be read again in it, and is read now with the rest.
    done: ToRead,
}

impl Reading {
    /// Whether the analysis before is about the same place, and whole: it comes back
    /// when this one is stopped.
    pub fn is_known(&self) -> bool {
        self.before.as_ref().is_some_and(|before| {
            // Of the start that the user gave: a link has another path.
            let known = &before.report().request.root;
            !before.is_partial() && *known == self.request.root
        })
    }

    /// The analysis of another place, which stays at hand.
    pub fn other(&self) -> Option<&Explorer> {
        self.before.as_deref().filter(|_| !self.is_known())
    }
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
    /// Why the files of a disk do not add up to what it uses.
    Rest,
    Basket(Basket),
    /// Files with the same content.
    Copies(usize),
    /// What waits next to the bin.
    Waiting(usize),
    Bin(usize),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Notice {
    number: u64,
    pub text: String,
    /// Something failed: it stays until it is read.
    pub is_error: bool,
    /// Whether it offers to take back what it tells.
    pub can_undo: bool,
}

#[derive(Debug, Clone)]
pub enum Message {
    /// Sent by the program's name, by the page's Close button and by Escape.
    TogglePreferences,
    Category(usize),
    /// Opens the page on the list of protected folders.
    ShowProtection,
    ToggleSection(&'static str),
    Preference(Change),
    Language(Language),
    /// The list of protected folders.
    TypeEntry(String),
    AddEntry,
    PickEntry,
    EntryPicked(Option<PathBuf>),
    RemoveEntry(String),
    /// The list is complete again after it was lost.
    ListIsComplete,

    Resized(Size),
    /// Pixels of the screen for one of the window.
    Rescaled(f32),
    Key(keyboard::Event),
    /// Escape, while a name was being written.
    EscapeFromField,
    /// Drawing with the processor, from the next start.
    SoftwareDrawing(bool),
    DismissNotice,
    NoticeExpired(u64),

    DisksListed(Vec<Disk>),
    BinRead(u64, contents::Event),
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

    /// Reads these folders again, or what is around them when they are gone.
    ReadAgain(Vec<PathBuf>),
    /// The chosen folder, or the one on screen.
    ReadPartAgain,
    /// All that is not what the analysis saw.
    ReadChangedAgain,
    /// What the question refused because it changed.
    ReadRefusedAgain,
    Again(u64, engine_again::Event),
    AgainEnded(u64),
    StopAgain,
    /// This window has the keyboard again.
    Focused,
    Looked(u64, News),

    /// To the place before, or after, the one on screen.
    Back,
    Forward,
    /// Back to the analysis below the disks.
    GoDown,
    /// Back to the analysis of another place.
    GoToOther,
    /// Up to the disk around the analysis, from any folder of it.
    UpToDisk,
    /// The path at the top becomes a field (Ctrl+L), is written in, and is gone to.
    EditPath,
    TypePath(String),
    GoToPath,
    /// Opens or closes the choice of what to look at: the home folder, a disk, a folder.
    ChooseWhere(bool),

    OpenFinder,
    CloseFinder,
    TypeToFind(String),
    Found(u64, Found),
    FindNext(Step),

    /// Chooses a part, or opens it when it already was the chosen one.
    Press(NodeId),
    Enter(NodeId),
    Up,
    Show(Stage),
    /// The list, from the first part that is too small for the circle.
    ShowSmall,
    Filter(Filter),
    Tick(NodeId),
    TickAll(Vec<NodeId>),
    OpenFolder(PathBuf),
    Opened(Result<(), Problem>),

    /// The pointer took a part to the bin, or let go of it.
    Carry(Vec<NodeId>),
    /// Whether it was over the bin.
    Drop(bool),
    /// The menu of a part, where the pointer is.
    OpenMenu(NodeId, Point),
    CloseMenu,
    /// A line of the menu.
    Choose(Box<Message>),
    /// Another window has the keyboard.
    Unfocused,

    /// Adds a part to the user's list of protected folders.
    Protect(NodeId),
    Undo,

    /// Shows an analysis of the past. The last one is today.
    TravelTo(usize),
    /// To the analysis before or after the one on screen.
    TravelBy(Step),
    BackToToday,
    /// Compares today with an analysis, or with the usual one.
    CompareWith(Option<usize>),
    /// Goes to a folder further down, and chooses it.
    GoTo(NodeId),
    /// Leaves a folder out of this analysis and of those to come.
    DoNotCount(NodeId),
    CountAgain(PathBuf),
    /// Off the list in Preferences: the next analysis reads it.
    ForgetLeftOut(PathBuf),
    /// The list of the folders to leave out was looked at after a loss.
    LeftOutIsComplete,
    /// From when a folder is orange.
    Growth(Growth),

    /// The answer to the question of the call-out.
    AnswerDaily(bool),
    SwitchDaily,
    MeasureToo(Place),
    MeasureNoMore(Place),
    RepairTimer,
    TimerRead(TimerAnswer),
    SwitchWarnings,
    LeastFree(u64),

    /// Back to the explanation of the chosen part.
    CloseSide,
    /// What can go in the chosen part, or in all that was analysed.
    ShowCaches,
    ShowAllCaches,
    /// Shows or hides the parts of a build folder.
    OpenParts(NodeId, bool),
    ShowNotRead,
    ShowRest,
    /// Steam's own window, which removes a game.
    Uninstall(u32),
    SteamOpened(Result<(), Problem>),
    /// What waits, or the bin when nothing does.
    ShowBin,
    /// What the bins hold, even when something waits.
    ShowContents,
    SideLine(usize),
    /// The arrows go to a line of what waits, or of the bin: both are on one page.
    WaitingLine(usize),
    BinLine(usize),
    TableScrolled(f32),
    SideScrolled(f32),

    /// Puts parts next to the bin. Nothing moves.
    SetAside(Vec<NodeId>),
    /// The same with what is ticked, then shows what waits.
    SetTickedAside,
    /// Puts parts next to the bin, then asks about moving what waits.
    ToTheBin(Vec<NodeId>),
    /// The same with what is ticked.
    TickedToTheBin,
    TakeOut(PathBuf),
    TakeAllOut,

    /// Checks what waits, before the question.
    AskToMove,
    Reviewed(u64, usize, Result<Review, Refusal>),
    SharedCounted(u64, Option<u64>),
    /// The name of an item, when it has to be written.
    TypeName(usize, String),
    LeaveOut(usize),
    /// Goes to the first name that is still to be written.
    AskForName,
    Move,
    Moved(u64, usize, Result<Entry, Refusal>),
    /// The bytes that were read to compare the copies before they go, and all of them.
    Compared(u64, u64, u64),
    BasketEnded(u64),
    PutBack(Vec<Entry>, Naming),
    WasPutBack(Vec<PutBackAnswer>),
    OpenBin,
    BinOpened(Result<desktop::Shown, Problem>),
    /// Puts a command on the clipboard. Gigas runs none.
    CopyCommand(String),
    /// The folders that could not be read, one path per line.
    CopyNotRead,
    /// About files with the same content.
    Copies(copies::Ask),
    CopiesSearched(u64, Option<search::Event>),
    CopiesShared(u64, Option<share::Event>),
    Emptying(u64, emptying::Event),
}

impl App {
    /// The state at launch, with the saved preferences in effect before the
    /// first frame is drawn.
    pub fn boot(opening: Option<Opening>) -> (Self, Task<Message>) {
        let prefs_path = preferences::file_path();
        let loaded = prefs_path
            .as_deref()
            .map_or(Ok(Prefs::default()), preferences::load);
        let (prefs, problem) = match loaded {
            Ok(prefs) => (prefs, None),
            Err(problem) => (Prefs::after_a_loss(), Some(problem)),
        };
        // Before the notices below, so they are written in the chosen language.
        prefs.apply();

        let mut app = Self::new(
            prefs,
            prefs_path,
            Places::of_user(),
            colony_ui::paths::locate::data_dir(crate::NAME).ok(),
        );
        if let Some(problem) = problem {
            let reason = problem.message();
            app.fail(t_with("preferences_load_failed", &[("error", &reason)]));
        } else if app.prefs.protection_lost {
            app.fail(t("protection_lost").to_string());
        } else if app.prefs.left_out_lost {
            app.fail(t("left_out_lost").to_string());
        } else if let Some(entry) = app.bad_entry() {
            app.fail(t_with("protection_entry_ignored", &[("entry", entry)]));
        }
        app.load_returned();
        app.read_daily_log();
        let open = opening.map_or(Task::none(), |opening| app.open(opening));
        let start = Task::batch([
            open,
            app.follow_timer(),
            Task::run(
                background::run(|send| send(disks::disks())),
                Message::DisksListed,
            ),
            app.read_bin(),
            window::latest()
                .and_then(window::scale_factor)
                .map(Message::Rescaled),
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
            unsaved: Vec::new(),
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
            below: None,
            other: None,
            above: None,
            views: Views::default(),
            again: None,
            look_number: 0,
            finder: None,
            path_typed: None,
            choosing: false,
            unrolling: None,
            side: Side::About,
            waiting: Waiting::default(),
            bin: Contents::default(),
            emptying: None,
            last_returned: None,
            needs_command: false,
            carried: None,
            menu: None,
            undo: Vec::new(),
            daily: Daily::default(),
            opening: None,
            table_offset: 0.0,
            side_offset: 0.0,
            number: 0,
        }
    }

    pub fn update(&mut self, message: Message) -> Task<Message> {
        if !cfg!(test) {
            self.now = wording::now();
        }
        let (before, walks) = (self.view_now(), self.views.walks);
        let task = self.act(message);
        self.fit_circle();
        // Going back is no new view.
        if let (Some(before), Some(now)) = (before, self.view_now())
            && before != now
            && walks == self.views.walks
        {
            self.views.leave(before);
        }
        // What waited behind a question or another view.
        let reads = self.again.is_some();
        let reading = self.go_on_reading();
        if !reads && self.again.is_some() {
            return Task::batch([task, reading]);
        }
        task
    }

    /// The parts that are drawn depend on the size of the circle.
    fn fit_circle(&mut self) {
        let look = Look::current(self.window);
        let plan = Plan::new(self.window, &look);
        if let Screen::Ready(explorer) = &mut self.screen {
            explorer.draw_from(ring::thinnest(plan.unit));
        }
    }

    fn list_disks(&self) -> Task<Message> {
        // The tests have an invented computer.
        if cfg!(test) {
            return Task::none();
        }
        Task::run(
            background::run(|send| send(disks::disks())),
            Message::DisksListed,
        )
    }

    /// Does what a message asks.
    fn act(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::TogglePreferences => {
                self.preferences_open = !self.preferences_open;
                self.menu = None;
                self.carried = None;
                self.category = 0;
                self.expanded.clear();
                self.entry.clear();
                self.entry_error = None;
                self.notice = None;
                self.read_daily_log();
            }
            Message::Category(index) => self.category = index,
            Message::ShowProtection => {
                self.preferences_open = true;
                self.category = screens::preferences::PROTECTION;
            }
            Message::ToggleSection(key) => {
                if !self.expanded.remove(key) {
                    self.expanded.insert(key.to_string());
                }
            }
            Message::Preference(change) => {
                let saved = self.edit(move |prefs| prefs.standard.update(change));
                return match change {
                    Change::Theme { .. } if saved => self.tell(t("theme_applied").to_string()),
                    _ => Task::none(),
                };
            }
            Message::Language(language) => {
                i18n::set_locale(language.locale());
                self.edit(move |prefs| prefs.language = language);
            }
            Message::TypeEntry(entry) => {
                self.entry = entry;
                self.entry_error = None;
            }
            Message::AddEntry => self.add_entry(None),
            Message::PickEntry => return pick_folder(Message::EntryPicked),
            Message::EntryPicked(Some(folder)) => {
                self.entry = folder.display().to_string();
                self.add_entry(Some(&folder));
            }
            Message::RemoveEntry(entry) => {
                self.edit(move |prefs| prefs.protected.retain(|own| *own != entry));
            }
            Message::ListIsComplete => {
                if self.edit(|prefs| prefs.protection_lost = false) {
                    self.notice = None;
                }
            }

            Message::Resized(size) => {
                self.window = size;
                // It would be somewhere else.
                self.menu = None;
            }
            Message::Rescaled(scale) => crate::ui::metal::set_scale(scale),
            Message::Key(event) => return self.key(event),
            Message::EscapeFromField => {
                if self.path_typed.take().is_some() {
                    return Task::none();
                }
                if self.finder.is_some() && !self.preferences_open {
                    self.close_finder();
                    return self.follow_table();
                }
            }
            Message::SoftwareDrawing(is_on) => {
                self.edit(move |prefs| prefs.software_drawing = is_on);
            }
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
            Message::BinRead(number, event) => self.bin_read(number, event),
            Message::Start => {
                self.go_above(None);
                // A disk may have been plugged in since.
                return self.list_disks();
            }
            Message::Back => return self.walk(false),
            Message::Forward => return self.walk(true),
            Message::GoDown => {
                self.go_down();
                return self.follow_table();
            }
            Message::GoToOther => {
                self.choosing = false;
                self.go_to_other();
                return Task::batch([self.follow_table(), self.look_at_the_disk()]);
            }
            Message::UpToDisk => {
                self.explore(|explorer| explorer.visit(explorer.tree().root()));
                return self.go_up_from_the_top();
            }
            Message::EditPath => return self.edit_path(),
            Message::TypePath(typed) => self.path_typed = Some(typed),
            Message::GoToPath => return self.go_to_path(),
            Message::ChooseWhere(open) => {
                self.choosing = open && !self.is_asking();
                self.menu = None;
            }

            Message::ReadAgain(folders) => return self.read_again(folders, Told::Difference),
            Message::ReadPartAgain => return self.read_part_again(),
            Message::ReadChangedAgain => return self.read_changed_again(),
            Message::ReadRefusedAgain => return self.read_refused_again(),
            Message::Again(number, event) => return self.again(number, event),
            Message::AgainEnded(number) => self.again_ended(number),
            Message::StopAgain => return self.stop_again(),
            Message::Focused => return self.look_at_the_disk(),
            Message::Looked(number, news) => return self.looked(number, &news),

            Message::OpenFinder => return self.open_finder(),
            Message::CloseFinder => {
                self.close_finder();
                return self.follow_table();
            }
            Message::TypeToFind(typed) => return self.type_name_to_find(typed),
            Message::Found(number, found) => self.found(number, found),
            Message::FindNext(step) => return self.find_next(step),
            Message::PickFolder => {
                self.choosing = false;
                return pick_folder(Message::FolderPicked);
            }
            Message::FolderPicked(Some(folder)) => {
                let last = folder.clone();
                self.edit(move |prefs| prefs.last_folder = Some(last.clone()));
                return self.analyse(Request::folder(folder));
            }
            Message::FolderPicked(None) | Message::EntryPicked(None) => {}
            Message::Analyse(request) => {
                self.choosing = false;
                return self.analyse(request);
            }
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
                self.find_from(node);
                self.explore(|explorer| {
                    if explorer.chosen() == Some(node) {
                        explorer.enter(node);
                    } else {
                        explorer.choose(Some(node));
                    }
                });
                let copies = self.follow_part_in_copies(node);
                return Task::batch([self.follow_table(), copies]);
            }
            Message::Enter(node) => {
                // Down, or up from a crumb of the path.
                self.explore(|explorer| explorer.visit(node));
                return self.follow_table();
            }
            Message::Up => {
                let mut at_top = false;
                self.explore(|explorer| at_top = !explorer.up());
                if at_top || matches!(self.screen, Screen::Start) {
                    return self.go_up_from_the_top();
                }
                return self.follow_table();
            }
            Message::Show(stage) => {
                if stage == Stage::LargeFiles {
                    self.finder = None;
                }
                self.unroll_to(stage);
                self.explore(|explorer| explorer.show(stage));
                self.table_offset = 0.0;
                return self.follow_table();
            }
            Message::ShowSmall => {
                self.finder = None;
                self.explore(Explorer::show_small);
                self.table_offset = 0.0;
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
                        send(desktop::show(&path).map_err(Problem::from));
                    }),
                    Message::Opened,
                );
            }
            Message::Opened(Ok(())) => {}
            Message::Opened(Err(problem)) => {
                self.fail(t_with("open_failed", &[("error", &problem.message())]));
            }

            Message::Carry(nodes) => self.carry(nodes),
            Message::Drop(on_the_bin) => return self.drop_carried(on_the_bin),
            Message::OpenMenu(node, at) => self.open_menu(node, at),
            Message::CloseMenu => self.menu = None,
            Message::Choose(message) => {
                self.menu = None;
                return self.act(*message);
            }
            Message::Unfocused => {
                self.carried = None;
                self.menu = None;
            }
            Message::Protect(node) => return self.protect_part(node),
            Message::Undo => return self.take_back(),

            Message::TravelTo(column) => self.travel(|explorer| explorer.travel_to(column)),
            Message::TravelBy(step) => self.travel_by(step),
            Message::BackToToday => self.travel(Explorer::back_to_today),
            Message::CompareWith(column) => self.compare_with(column),
            Message::GoTo(node) => {
                self.explore(|explorer| explorer.go_to(node));
                return self.follow_table();
            }
            Message::DoNotCount(node) => return self.do_not_count(node),
            Message::CountAgain(path) => return self.count_again(&path, Vec::new()),
            Message::ForgetLeftOut(path) => self.forget_left_out(&path),
            Message::LeftOutIsComplete => {
                if self.edit(|prefs| prefs.left_out_lost = false) {
                    self.notice = None;
                }
            }
            Message::Growth(growth) => {
                self.edit(move |prefs| prefs.growth = growth);
                self.explore_beside(|explorer| explorer.set_growth(growth));
            }
            Message::AnswerDaily(yes) => return self.answer_daily(yes),
            Message::SwitchDaily => return self.switch_daily(),
            Message::MeasureToo(place) => return self.measure_too(place),
            Message::MeasureNoMore(place) => return self.measure_no_more(place),
            Message::RepairTimer => return self.timer(TimerWork::Install),
            Message::TimerRead(answer) => self.timer_read(answer),
            Message::SwitchWarnings => {
                self.edit(|prefs| prefs.daily.warns = !prefs.daily.warns);
            }
            Message::LeastFree(size) => {
                self.edit(move |prefs| prefs.daily.least_free = size);
            }

            // One thing at a time.
            Message::CloseSide if matches!(self.side, Side::Copies(_)) && self.has_open_group() => {
                return self.close_group();
            }
            Message::CloseSide => self.close_side(),
            Message::ShowCaches => {
                self.explore(|explorer| {
                    explorer.list_caches(explorer.chosen().unwrap_or(explorer.folder()));
                });
                self.open_side(Side::Caches(0));
            }
            Message::ShowAllCaches => {
                self.explore(|explorer| explorer.list_caches(explorer.tree().root()));
                self.open_side(Side::Caches(0));
            }
            Message::OpenParts(node, opens) => {
                self.explore_beside(|explorer| explorer.open_parts(node, opens));
            }
            Message::ShowNotRead => self.open_side(Side::NotRead(0)),
            Message::ShowRest => {
                // It is about the disk as a whole.
                self.explore(|explorer| explorer.visit(explorer.tree().root()));
                self.open_side(Side::Rest);
            }
            Message::Uninstall(game) => {
                return Task::run(
                    background::run(move |send| {
                        send(desktop::uninstall(game).map_err(Problem::from));
                    }),
                    Message::SteamOpened,
                );
            }
            Message::SteamOpened(Ok(())) => return self.tell(t("steam_asks").to_string()),
            Message::SteamOpened(Err(problem)) => {
                self.fail(t_with("steam_failed", &[("error", &problem.message())]));
            }
            Message::ShowBin if !self.waiting.items().is_empty() => {
                self.open_side(Side::Waiting(0));
                return self.read_bin();
            }
            Message::WaitingLine(index) => {
                if matches!(self.side, Side::Waiting(_) | Side::Bin(_)) {
                    self.side = Side::Waiting(index);
                }
            }
            Message::BinLine(index) => {
                if matches!(self.side, Side::Waiting(_) | Side::Bin(_)) {
                    self.side = Side::Bin(index);
                }
            }
            Message::ShowBin | Message::ShowContents => {
                self.open_side(Side::Bin(0));
                return self.read_bin();
            }
            Message::SideLine(index) => {
                if let Some(line) = self.side_line() {
                    *line = index;
                }
            }
            Message::TableScrolled(offset) => self.table_offset = offset,
            Message::SideScrolled(offset) => self.side_offset = offset,

            Message::SetAside(nodes) => return self.set_aside(&nodes),
            Message::TickedToTheBin => {
                let Screen::Ready(explorer) = &self.screen else {
                    return Task::none();
                };
                let nodes = explorer.by_size(explorer.ticked().iter().copied());
                self.explore_beside(Explorer::untick_all);
                return self.update(Message::ToTheBin(nodes));
            }
            Message::ToTheBin(nodes) => {
                let told = self.set_aside(&nodes);
                // Only when they all wait now: a refusal has been told.
                let Screen::Ready(explorer) = &self.screen else {
                    return told;
                };
                let tree = explorer.tree();
                let all_wait = nodes
                    .iter()
                    .all(|node| self.waiting.holding(&tree.path(*node)).is_some());
                if !all_wait {
                    return told;
                }
                return Task::batch([told, self.ask_to_move()]);
            }
            Message::SetTickedAside => {
                let Screen::Ready(explorer) = &self.screen else {
                    return Task::none();
                };
                let nodes = explorer.by_size(explorer.ticked().iter().copied());
                let told = self.set_aside(&nodes);
                self.explore_beside(Explorer::untick_all);
                if !self.waiting.items().is_empty() {
                    self.open_side(Side::Waiting(0));
                }
                return told;
            }
            Message::TakeOut(path) => self.take_out(&path),
            Message::TakeAllOut => {
                self.waiting.clear();
                if matches!(self.side, Side::Waiting(_)) {
                    self.close_side();
                }
            }
            Message::AskToMove => return self.ask_to_move(),
            Message::Reviewed(number, position, answer) => {
                return self.reviewed(number, position, answer);
            }
            Message::SharedCounted(number, part) => self.shared_counted(number, part),
            Message::TypeName(index, name) => {
                if let Side::Basket(basket) = &mut self.side
                    && let Some(item) = basket.items.get_mut(index)
                {
                    item.typed = name;
                }
            }
            Message::LeaveOut(index) => return self.leave_out(index),
            Message::AskForName => {
                if let Side::Basket(basket) = &self.side
                    && let Some(index) = basket.missing_name()
                {
                    return crate::ui::focus::on(format!("{NAME_FIELD}{index}"));
                }
            }
            Message::Move => return self.move_basket(),
            Message::Moved(number, position, answer) => {
                return self.moved(number, position, answer);
            }
            Message::Compared(number, done, total) => {
                if let Some(basket) = self.basket(number) {
                    basket.compared = Some((done, total));
                }
            }
            Message::BasketEnded(number) => return self.basket_ended(number),
            Message::PutBack(entries, naming) => return self.put_back(entries, naming),
            Message::WasPutBack(answers) => return self.was_put_back(answers),
            Message::OpenBin => return self.open_bin(),
            Message::BinOpened(answer) => return self.bin_opened(answer),
            Message::CopyCommand(command) => return self.copy(command, "command_copied"),
            Message::CopyNotRead => {
                if let Screen::Ready(explorer) = &self.screen {
                    let closed = explorer.report().scan.unreadable.keys();
                    // One line each, whatever is in a name.
                    let lines: Vec<_> = closed.map(wording::visible).collect();
                    return self.copy(lines.join("\n"), "list_copied");
                }
            }
            Message::Copies(ask) => return self.ask_copies(ask),
            Message::CopiesSearched(number, event) => return self.copies_searched(number, event),
            Message::CopiesShared(number, event) => return self.copies_shared(number, event),
            Message::Emptying(number, event) => return self.emptied(number, event),
        }
        Task::none()
    }

    fn copy(&mut self, text: String, told: &str) -> Task<Message> {
        let told = self.tell(t(told).to_string());
        Task::batch([iced::clipboard::write(text), told])
    }

    /// Tells something that needs no answer, for a few seconds.
    fn tell(&mut self, text: String) -> Task<Message> {
        self.number += 1;
        let number = self.number;
        self.notice = Some(Notice {
            number,
            text,
            is_error: false,
            can_undo: false,
        });
        Task::run(
            background::run(move |send| {
                std::thread::sleep(NOTICE);
                send(number);
            }),
            Message::NoticeExpired,
        )
    }

    pub(super) fn fail(&mut self, text: String) {
        self.number += 1;
        self.notice = Some(Notice {
            number: self.number,
            text,
            is_error: true,
            can_undo: false,
        });
    }

    /// Adds a part to the user's list, and offers to take it back.
    fn protect_part(&mut self, node: NodeId) -> Task<Message> {
        let (Screen::Ready(explorer), Some(places)) = (&self.screen, &self.places) else {
            return Task::none();
        };
        let path = explorer.tree().path(node);
        // As people write it, and as the list is easier to read.
        let entry = match path.strip_prefix(&places.home) {
            Ok(rest) => Path::new("~").join(rest),
            Err(_) => path.clone(),
        };
        let entry = entry.display().to_string();
        let typed = std::mem::replace(&mut self.entry, entry.clone());
        self.add_entry(Some(&path));
        self.entry = typed;
        if let Some(error) = self.entry_error.take() {
            self.fail(error.message().to_string());
            return Task::none();
        }
        self.undo.push(Undo::Protect(entry.clone()));
        self.tell_with_undo(t_with("now_protected", &[("entry", &entry)]))
    }

    /// Tells what was just done, with a way to take it back.
    fn tell_with_undo(&mut self, text: String) -> Task<Message> {
        let told = self.tell(text);
        if let Some(notice) = &mut self.notice {
            notice.can_undo = true;
        }
        told
    }

    /// Changes the preferences and writes them at once; there is no Save
    /// button. A failure is shown, and the change still applies until the window
    /// closes.
    fn edit(&mut self, edit: impl Fn(&mut Prefs) + 'static) -> bool {
        let before = self.prefs.protected.clone();
        let saved = if let Some(path) = &self.prefs_path {
            self.unsaved.push(Box::new(edit));
            match preferences::edit(path, &self.unsaved) {
                Ok(prefs) => {
                    self.unsaved.clear();
                    // With what another window changed.
                    prefs.apply();
                    self.prefs = prefs;
                    true
                }
                Err(error) => {
                    tracing::warn!("cannot save the preferences: {error}");
                    if let Some(edit) = self.unsaved.last() {
                        edit(&mut self.prefs);
                    }
                    let reason = Problem::from(error).message();
                    self.fail(t_with("preferences_save_failed", &[("error", &reason)]));
                    false
                }
            }
        } else {
            edit(&mut self.prefs);
            true
        };
        if self.prefs.protected != before {
            self.protect();
        }
        saved
    }

    /// Takes in what another window wrote about the protected folders.
    fn read_protected(&mut self) {
        let Some(path) = &self.prefs_path else {
            return;
        };
        let Ok(mut saved) = preferences::load(path) else {
            self.prefs.protection_lost = true;
            return;
        };
        for edit in &self.unsaved {
            edit(&mut saved);
        }
        self.prefs.protection_lost = saved.protection_lost;
        if self.prefs.protected != saved.protected {
            self.prefs.protected = saved.protected;
            self.protect();
        }
    }

    /// An entry of the user's list that protects nothing.
    fn bad_entry(&self) -> Option<&String> {
        let home = &self.places.as_ref()?.home;
        let mut entries = self.prefs.protected.iter();
        entries.find(|entry| Protection::check_entry(entry, home).is_err())
    }

    /// `picked` is the folder that the entry has to protect, when the user did
    /// not type it.
    fn add_entry(&mut self, picked: Option<&Path>) {
        let Some(places) = &self.places else {
            return;
        };
        let entry = self.entry.trim().to_string();
        if entry.is_empty() {
            return;
        }
        let covers = |folder: &Path| {
            let rules = Protection::new(places, std::slice::from_ref(&entry));
            rules.reason(folder).is_some()
        };
        let checked = Protection::check_entry(&entry, &places.home).and_then(|()| {
            if picked.is_none_or(covers) {
                Ok(())
            } else {
                Err(BadEntry::Unwritable)
            }
        });
        self.entry_error = checked.err();
        if checked.is_ok() {
            self.entry.clear();
            self.edit(move |prefs| {
                if !prefs.protected.contains(&entry) {
                    prefs.protected.push(entry.clone());
                }
            });
        }
    }

    /// Puts the list of protected folders into effect.
    fn protect(&mut self) {
        let Some(guard) = self.guard() else {
            return;
        };
        for explorer in self.analyses_mut() {
            explorer.protect(guard.protection.clone());
        }
        // What was on the list may not be allowed to go any more.
        if !self.is_moving() {
            self.close_side();
        }
        self.rebind_waiting();
    }

    fn guard(&self) -> Option<Guard> {
        let places = self.places.clone()?;
        Some(Guard {
            protection: Protection::new(&places, &self.prefs.protected),
            places,
        })
    }

    /// The same, read again from the file each time.
    fn guards(&self) -> Option<impl engine_bin::Guards + use<>> {
        let places = self.places.clone()?;
        let path = self.prefs_path.clone();
        let known = self.prefs.protected.clone();
        Some(move || {
            let saved = path
                .as_deref()
                .map_or(Ok(Prefs::default()), preferences::load);
            let saved = saved.ok().filter(|saved| !saved.protection_lost);
            let mut own = saved.ok_or(Refusal::ListLost)?.protected;
            own.extend(known.iter().cloned());
            Ok(Guard {
                protection: Protection::new(&places, &own),
                places: places.clone(),
            })
        })
    }

    fn analyse(&mut self, request: Request) -> Task<Message> {
        if self.is_moving() || matches!(self.screen, Screen::Reading(_)) {
            return Task::none();
        }
        let (Some(guard), Some(data)) = (self.guard(), &self.data) else {
            self.fail(t("no_home").to_string());
            return Task::none();
        };
        let is_it = |other: &Explorer| other.report().request.root == request.root;
        let history = data.join("history");
        if self.other().is_some_and(is_it) {
            // It comes back when this one is stopped, or gives its view.
            self.go_to_other();
        }
        let before = match std::mem::replace(&mut self.screen, Screen::Start) {
            Screen::Ready(explorer) => Some(explorer),
            _ => self.below.take(),
        };
        let done = before.as_ref().filter(|before| {
            let known = &before.report().request.root;
            *known == request.root
        });
        let done = done
            .map(|before| before.to_read.clone())
            .unwrap_or_default();
        let mut left_out = self.prefs.left_out.clone();
        done.apply(&mut left_out);
        let request = request.without(left_out.into_iter().map(|one| one.path));
        self.number += 1;
        let number = self.number;
        let cancelled = Arc::new(AtomicBool::new(false));
        let stream = analysis::start(request.clone(), guard, history, Arc::clone(&cancelled));
        self.above = None;
        self.again = None;
        self.side = Side::About;
        self.notice = None;
        self.menu = None;
        self.carried = None;
        self.screen = Screen::Reading(Reading {
            number,
            request,
            progress: Progress::default(),
            circle: Vec::new(),
            cancelled,
            before,
            done,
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
            analysis::Event::Circle(parts) => {
                if let Screen::Reading(reading) = &mut self.screen {
                    reading.circle = parts;
                }
            }
            analysis::Event::Finished(report) => {
                if report.scan.is_partial && !self.is_worth_a_look(&report) {
                    return self.cancelled();
                }
                return self.finished(report);
            }
            analysis::Event::Failed(crate::engine::scan::ScanError::Cancelled) => {
                return self.cancelled();
            }
            analysis::Event::Failed(error) => self.stop_reading(Some(error.message())),
        }
        Task::none()
    }

    fn cancelled(&mut self) -> Task<Message> {
        self.stop_reading(None);
        self.tell(t("scan_cancelled").to_string())
    }

    /// A part of a place that is known as a whole says nothing new, and neither does
    /// a first folder.
    fn is_worth_a_look(&self, report: &Report) -> bool {
        let before = match &self.screen {
            Screen::Reading(reading) => reading.before.as_ref(),
            _ => None,
        };
        let is_known = before.is_some_and(|before| {
            !before.is_partial() && before.report().request.root == report.request.root
        });
        let tree = &report.scan.tree;
        !is_known && tree.node(tree.root()).size > 0
    }

    fn finished(&mut self, report: Arc<Report>) -> Task<Message> {
        let Some(guard) = self.guard() else {
            return Task::none();
        };
        if let Some(problem) = &report.history_problem {
            self.fail(problem.clone());
        }
        let (before, done) = match std::mem::replace(&mut self.screen, Screen::Start) {
            Screen::Reading(reading) => (reading.before, reading.done),
            _ => (None, ToRead::default()),
        };
        let is_partial = report.scan.is_partial;
        if !is_partial {
            self.count_from_now_on(&done);
        }
        let mut explorer = Explorer::new(report, guard.protection, &self.prefs);
        match before {
            // The user stays in the view of before.
            Some(mut before) if before.report().request.root == explorer.report().request.root => {
                explorer.to_read = std::mem::take(&mut before.to_read).without(&done);
                explorer.resume(&before);
                explorer.take_copies_of(&mut before);
                self.follow_comparison(&before, &mut explorer);
            }
            Some(before) => {
                self.views.leave(View::of(&before));
                // A whole one is worth more than one that was stopped.
                if !before.is_partial() || self.other.is_none() {
                    self.other = Some(before);
                }
            }
            None => self.views.forget(),
        }
        self.table_offset = 0.0;
        self.screen = Screen::Ready(Box::new(explorer));
        let opening = self.opening.take();
        self.show_opening(opening);
        let followed = self.follow_new_tree();
        let told = if is_partial {
            self.tell(t("scan_stopped_early").to_string())
        } else {
            Task::none()
        };
        Task::batch([told, followed])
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
            explorer.back_to_today();
            change(explorer);
            // Folders are chosen for this one in the circle.
            if !matches!(self.side, Side::Copies(_)) {
                self.side = Side::About;
                self.side_offset = 0.0;
            }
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
            // The lists are about what is there now.
            self.explore_beside(Explorer::back_to_today);
            self.side = side;
            self.side_offset = 0.0;
        }
    }

    /// The line that the arrows are on, in the list on the right.
    fn side_line(&mut self) -> Option<&mut usize> {
        match &mut self.side {
            Side::Caches(line)
            | Side::NotRead(line)
            | Side::Copies(line)
            | Side::Waiting(line)
            | Side::Bin(line) => Some(line),
            Side::About | Side::Rest | Side::Basket(_) => None,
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
                let had_ticks = matches!(side, Side::Caches(_));
                // What was asked for still waits.
                let is_waiting = self.has_leftovers();
                if had_ticks {
                    self.explore_beside(Explorer::untick_all);
                }
                self.side = if is_waiting {
                    Side::Waiting(0)
                } else {
                    Side::About
                };
                self.side_offset = 0.0;
            }
        }
    }

    /// Starts the motion between the circle and a list, when the window goes from one
    /// to the other with the dial in its place. Not with reduced motion: the new view
    /// is there at once.
    fn unroll_to(&mut self, stage: Stage) {
        let Screen::Ready(explorer) = &self.screen else {
            return;
        };
        let look = Look::current(self.window);
        let plan = Plan::new(screens::page_size(self), &look);
        let before = explorer.stage == Stage::Circle;
        let after = stage == Stage::Circle;
        if before == after || plan.narrow || !plan.circle_fits || !colony_ui::effects_enabled() {
            return;
        }
        let number = self.unrolling.map_or(0, |unrolling| unrolling.number) + 1;
        self.unrolling = Some(Unrolling {
            number,
            to_list: !after,
        });
    }

    /// Scrolls the list to the chosen line.
    fn follow_table(&self) -> Task<Message> {
        match &self.screen {
            Screen::Ready(explorer) => match self.chosen_line(explorer) {
                Some(line) => {
                    let look = Look::current(self.window);
                    let height = screens::list::line_height(self, &look, explorer.stage);
                    rows::reveal(TABLE, Heights::Same(line + 1, height).place(line))
                }
                None => Task::none(),
            },
            _ => Task::none(),
        }
    }

    /// The lines of the list on screen: those of a folder, or what was found.
    pub fn listed<'a>(&'a self, explorer: &'a Explorer) -> &'a [NodeId] {
        self.listed_matches()
            .filter(|_| explorer.stage != Stage::LargeFiles)
            .unwrap_or(explorer.lines())
    }

    /// The place of the chosen part among them.
    pub fn chosen_line(&self, explorer: &Explorer) -> Option<usize> {
        let chosen = explorer.chosen()?;
        let mut lines = self.listed(explorer).iter();
        lines.position(|node| *node == chosen)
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
        Hear::new(screens::view(self), heard).into()
    }
}

/// What the window is told by an event, which a control may have captured.
fn heard(event: &Event, status: event::Status) -> Option<Message> {
    let is_free = status == event::Status::Ignored;
    match event {
        Event::Keyboard(key @ keyboard::Event::KeyPressed { .. }) if is_free => {
            Some(Message::Key(key.clone()))
        }
        // A field takes this key for itself, and only lets go of the keyboard.
        Event::Keyboard(keyboard::Event::KeyPressed {
            key: keyboard::Key::Named(keyboard::key::Named::Escape),
            ..
        }) => Some(Message::EscapeFromField),
        Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Back)) => Some(Message::Back),
        Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Forward)) => Some(Message::Forward),
        Event::Window(window::Event::Opened { size, .. } | window::Event::Resized(size)) => {
            Some(Message::Resized(*size))
        }
        Event::Window(window::Event::Rescaled(scale)) => Some(Message::Rescaled(*scale)),
        Event::Window(window::Event::Unfocused) => Some(Message::Unfocused),
        Event::Window(window::Event::Focused) => Some(Message::Focused),
        _ => None,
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
