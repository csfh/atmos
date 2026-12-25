mod changes;
mod dialogs;
mod levels;
mod lists;
mod search;
mod span;
mod toasts;
mod visits;

pub use changes::*;
pub use dialogs::*;
pub use levels::*;
pub use span::*;
pub use toasts::*;
pub use visits::*;

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;
use std::rc::Rc;
use std::time::Instant;

use rune::TextEdit;

use crate::hub::Hub;
use crate::metrics::{AppearanceColorsRow, AtmosChangesRow, Feed, Metric, Offered, Reading, Work};
use crate::pages::{self, Item, Section};
use crate::picture::Pictures;
use crate::prefs::Prefs;
use crate::theme::Palette;
use crate::ui::across::Across;

/// How the sidebar lists the pages.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Pages {
    Named,
    /// By their icons alone.
    Folded,
}

/// The open page in the sidebar, as it was last seen there.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Revealed {
    pub hub: Hub,
    pub pages: Pages,
    /// How high the list was.
    pub room: f32,
    /// The list is where it was put for this page, and nobody has scrolled it since.
    pub placed: bool,
    /// How far it was scrolled then.
    pub landed: Option<f32>,
}

pub struct AppState {
    pub active_hub: Hub,
    /// What has the window look again after a while.
    pub alarm: crate::alarm::Alarm,
    /// Pages that are likely to be opened next, which are read until they have been once.
    pub near: Vec<Hub>,
    /// Everything atmosd reports, and what it was asked to change.
    pub metrics: Feed,
    /// The pictures on the open page.
    pub pictures: RefCell<Pictures>,
    pub prefs: Prefs,
    /// The sidebar search field. `search_query` follows its text.
    pub search: TextEdit,
    pub search_query: String,
    /// The menu of a text field, while it is open.
    pub editing: Option<crate::ui::kit::EditMenu>,
    /// The menu of a text that can be copied, while it is open.
    pub context: Option<crate::ui::kit::ContextMenu>,
    /// The button that the open dialog belongs to, if a menu led to it.
    pub asked_by: Option<String>,
    /// Search was opened from the icon rail, so the full sidebar stays until a hub is chosen or
    /// Escape. Focus can't say this: pressing a hub takes it before the release lands.
    pub search_open: bool,
    /// The page whose row in the sidebar was last scrolled into view.
    pub revealed: Option<Revealed>,
    /// How the sidebar lists the pages, as last drawn, or none while it lists what a search found.
    pub pages_shown: Cell<Option<Pages>>,
    /// How high the list of pages is, once it was drawn.
    pub pages_room: Cell<Option<f32>>,
    /// How far that list is scrolled, and how far it can be.
    pub pages_scrolled: Rc<Cell<[f32; 2]>>,
    /// From where to where the row of the open page goes in it.
    pub page_row: Cell<Option<(f32, f32)>>,
    /// How large the window is, and how large it was in the frame before.
    pub room: Cell<Option<(f32, f32)>>,
    pub room_before: Option<(f32, f32)>,
    /// The colors of the theme as of the last reading.
    pub painted: Option<Palette>,
    /// The page that the title of the window names, for whoever looks for it among others.
    pub titled: Option<Hub>,
    /// When that was, on Rune's clock.
    pub opened_at: f64,
    /// The settings in the log of changes whose values have names that only atmosd knows.
    pub logged: Vec<Metric>,
    /// The log that they were found in.
    pub logged_in: Option<Rc<Reading>>,
    /// The favorites as their page listed them before one was taken off, while it is open.
    pub listed: Vec<Hub>,
    /// The favorites as they were before one was added or taken off from afar, to undo that.
    pub before_star: Vec<Hub>,
    /// Whether the open page was made a favorite, or no longer, from the keyboard.
    pub starred: bool,
    /// The favorite that was moved last, while the page is open.
    pub moved_favorite: Option<Hub>,
    /// The app of the dock that was moved last, while the page is open, and where it is now.
    pub moved_app: Option<(String, String)>,
    /// The row that is dragged.
    pub carried: Option<Carried>,
    /// It was let go in this frame, which is no press.
    pub dropped: bool,
    /// The setting that search opened the page for, by key. It is marked.
    pub sought: Option<String>,
    /// The element to scroll to. On a page that is still being read, it stays until all is there.
    pub scroll_to: Option<String>,
    /// The key of a change whose row is to be found in a list of this page, once they are read.
    pub seeking: Option<String>,
    /// What a dialog of this page has just added.
    pub added: Option<Added>,
    /// What is said of that to whoever can't see its row being marked.
    pub told_added: String,
    /// Where the focus of what opened the page goes.
    pub landing: Option<Landing>,
    /// Return has just opened something from a search, and is still held.
    pub arriving: bool,
    /// It was let go before that had been read.
    pub hasty: bool,
    /// The row that has just got the focus this way, and until when Return presses nothing in it, on Rune's
    /// clock. The next frame sets that. Pressed twice for the search, it would restart a service.
    pub landed: Option<(String, Option<f64>)>,
    /// What this led to. It shows its focus ring until the focus goes on.
    pub ringed: Option<Ringed>,
    pub followed: Option<Followed>,
    /// The lists of the open page whose room is remembered, by key.
    pub measured: BTreeSet<String>,
    /// The pages that were left, the latest last, and those that going back left.
    pub behind: Vec<Visit>,
    pub ahead: Vec<Visit>,
    /// The keyboard is walking from page to page, which counts as one way.
    pub walking: bool,
    /// An arrow was pressed in the sidebar, which is about to open the page it leads to.
    pub stepping: bool,
    /// The window has room for the names in the sidebar. The view keeps it current.
    pub roomy: Cell<bool>,
    /// How far the page is scrolled sideways in a window too narrow for it.
    pub across: Across,
    /// How far the page is scrolled, and how far it can be. The view keeps it current.
    pub scrolled: Rc<Cell<[f32; 2]>>,
    /// How much of the page shows at a time.
    pub page_height: Rc<Cell<f32>>,
    /// From where to where an arrow last scrolled it.
    pub gliding: Option<(f32, f32)>,
    /// How far it was scrolled a frame ago.
    pub scrolled_before: f32,
    /// How far to scroll the page that was gone back to.
    pub resume: Option<f32>,
    pub overlay: Option<Overlay>,
    /// The row of the highlighted search result. The first one is, unless this names another.
    pub found_row: Option<String>,
    /// The rows that are built of a list that is too long to build whole, by the list's key.
    pub in_view: BTreeMap<String, Range<usize>>,
    /// The long list that is in the window, by its key, as last drawn.
    pub looked_at: RefCell<Option<String>>,
    /// Where the focus last was that can be told, and what was built then. It is one step further
    /// now at most, and what has it must stay built.
    pub focused: Option<String>,
    pub built: BTreeMap<String, Range<usize>>,
    /// See [`pages::List::entries`].
    pub made: RefCell<BTreeMap<Metric, pages::Made>>,
    /// What the search in the sidebar finds by name.
    pub names: RefCell<Option<Rc<pages::Names>>>,
    /// How changes went, for the controls to say it as the focus comes back to them. A screen reader
    /// reads out what changes about the focused control, and that a change is over is announced
    /// already. So this is brought up to date only once the focus has moved.
    pub known: BTreeMap<String, Work>,
    /// The focus is moving, and when `known` is due for that.
    pub moving: bool,
    pub known_at: Option<f64>,
    /// How often the dot at the top has beaten, and when it did last.
    pub beats: u32,
    pub beat_at: f64,
    /// Since when the microphone is tested, and whether what was said is played by now.
    pub listening: Option<(f64, bool)>,
    /// The theme whose card is first, once another was picked. The cards stay where they are
    /// until the page is left.
    pub first_theme: Option<String>,
    /// Whether only the dark themes show, or only the light ones. Without it all do.
    pub dark_themes: Option<bool>,
    /// The desktop's dialog for a file or a folder is open. There is only one at a time.
    pub choosing: bool,
    /// What needs a file before it is done, and what to call that, until the dialog for it opens.
    pub wants_file: Option<(String, Asks, crate::metrics::Call)>,
    /// The settings file that is looked at, to say what it would change before it does.
    pub checking: Option<crate::metrics::Call>,
    /// The wallpapers that were in use while the page is open, the latest to come first. They stay
    /// in sight, to go back to.
    pub used_wallpapers: Vec<String>,
    /// What was still under way when its page was left, by key, and that page.
    pub left: BTreeMap<String, Hub>,
    /// What is being taken back: its page, and what to say once it is.
    pub taken: BTreeMap<String, (Hub, String)>,
    /// How that went, the latest last.
    pub toasts: Vec<Toast>,
    /// The pointer is on the toasts, so they stay.
    pub toasts_held: bool,
    /// So is the keyboard, and the pointer hasn't moved since.
    pub toasts_reached: bool,
    /// Whether something held them when it was last looked.
    pub toasts_waited: bool,
    /// What another start of Atmos asked this window for.
    pub called: Option<Call>,
    /// Whether the focus is on its way from wherever it was to the page that was asked for.
    pub fetching: bool,
    /// Another window is in use.
    pub away: bool,
    /// The sections with the pointer and the keyboard. The rows of their lists stay where they are:
    /// one must not go from under the pointer just as its button is pressed, or be left out with
    /// the focus on it.
    pub over: Option<&'static Section>,
    pub reached: Option<&'static Section>,
    /// The row with the pointer, if it is below a list of its section.
    pub over_row: Option<&'static Item>,
    /// The key of what is to stay where it is of all that, and how many rows were above it.
    pub above: Option<(String, usize)>,
    /// The places of those rows, by list.
    pub steady: BTreeMap<String, Vec<String>>,
    /// The rows of the open page as of the last reading: see [`AppState::rows_changed`].
    pub rows: Option<lists::Rows>,
    /// How often programs were read since the page was opened, and when they last were.
    pub looks: (usize, i64),
    /// Where the pointer was seen last, and when it moved or the page was scrolled since that was opened. One that
    /// only happens to rest where a page opens aims at nothing.
    pub pointer_at: Option<(f32, f32)>,
    pub stirred: Rc<Cell<Option<Instant>>>,
    /// The highlighted option of a menu that is searched, which Enter chooses. In any other it is
    /// where it opened, which mostly is what is chosen, until the highlight has moved.
    pub pointed: Option<String>,
    /// What was typed to open a menu, and when the last letter was, if more may follow.
    pub word: Option<(String, Option<Instant>)>,
    /// Text being typed, by field.
    pub fields: BTreeMap<String, TextEdit>,
    /// The fields of a dialog as they were sent, passwords too, until it has an answer.
    pub sent: Vec<(String, TextEdit)>,
    /// The reminders that were there when another was asked for.
    pub reminded: Vec<String>,
    /// What is said of the thing that the open dialog would replace. It is looked up as its name is
    /// typed, not later, when the list has the new one.
    pub replaces: Option<String>,
    /// The slider being dragged and where it is. It is set on release.
    pub drag: Option<(Lever, f64)>,
    /// The display being dragged, and how far.
    pub held: Option<(String, [f32; 2])>,
    pub arranged: Option<Arranged>,
    /// The slider that the keyboard moves.
    pub nudged: Option<Nudged>,
    /// The setting whose choices the keyboard goes through.
    pub picked: Option<Picked>,
    /// How many rows of a long list are shown, by list.
    pub shown: BTreeMap<String, usize>,
    /// The lists that aren't in their usual order, by table, and which of theirs they are in.
    pub turned: Vec<(Metric, usize)>,
    pub span: Span,
    /// What the pointer rests on that a tooltip can say more about, by its key.
    pub tip: Option<String>,
    /// Whether there is one. Of a text it shows only if that is cut off.
    pub tip_shown: Cell<bool>,
    /// What the pointer has just left whose tooltip showed, by its key, and until when the next one comes
    /// at once, on Rune's clock. The next frame sets that.
    pub tip_left: Option<(String, Option<f64>)>,
    /// Since when atmosd is gone, on Rune's clock, and whether that is long enough to say so.
    pub gone: Option<(f64, bool)>,
    /// The button that copied something just now, by its key, and until when it says so, on Rune's
    /// clock. The next frame sets that.
    pub copied: Option<(String, Option<f64>)>,
    /// The chart under the pointer, and where along it the pointer is, from 0 to 1.
    pub hovered: Option<(Metric, f32)>,
    /// Whether the keyboard put it there and not the pointer, and the chart it was last used on.
    pub by_keys: bool,
    pub charted: Option<Metric>,
    /// Processor usage of the last two minutes, latest last, each with when it was read.
    pub recent: Vec<(i64, f32)>,
    /// When what says how long ago something was was last written, on Rune's clock.
    pub aged: f64,
}

/// What has the focus without a key that Rune would show it for.
#[derive(Clone, PartialEq, Debug)]
pub enum Ringed {
    /// The control with this key.
    Control(String),
    /// The first control of the row with this key, which came only after Return was let go. It is known
    /// once the row was drawn, for which so many frames are left.
    In(String, u8),
}

impl Default for AppState {
    fn default() -> Self {
        Self {
            active_hub: Hub::Home,
            alarm: Default::default(),
            near: Vec::new(),
            metrics: Feed::default(),
            pictures: RefCell::default(),
            prefs: Prefs::unsaved(),
            search: TextEdit::new(""),
            search_query: String::new(),
            editing: None,
            context: None,
            asked_by: None,
            search_open: false,
            revealed: None,
            listed: Vec::new(),
            before_star: Vec::new(),
            starred: false,
            moved_favorite: None,
            moved_app: None,
            logged: Vec::new(),
            logged_in: None,
            carried: None,
            dropped: false,
            titled: None,
            opened_at: 0.0,
            pages_shown: Cell::new(None),
            pages_room: Cell::new(None),
            pages_scrolled: Rc::default(),
            page_row: Cell::new(None),
            room: Cell::new(None),
            room_before: None,
            painted: None,
            sought: None,
            landing: None,
            arriving: false,
            hasty: false,
            landed: None,
            ringed: None,
            scroll_to: None,
            seeking: None,
            added: None,
            told_added: String::new(),
            followed: None,
            measured: BTreeSet::new(),
            behind: Vec::new(),
            ahead: Vec::new(),
            walking: false,
            stepping: false,
            roomy: Cell::new(true),
            across: Across::default(),
            scrolled: Rc::default(),
            page_height: Rc::default(),
            scrolled_before: 0.0,
            gliding: None,
            resume: None,
            overlay: None,
            found_row: None,
            in_view: BTreeMap::new(),
            looked_at: RefCell::new(None),
            focused: None,
            built: BTreeMap::new(),
            made: RefCell::default(),
            names: RefCell::default(),
            known: BTreeMap::new(),
            moving: false,
            known_at: None,
            beats: 0,
            beat_at: 0.0,
            listening: None,
            first_theme: None,
            dark_themes: None,
            choosing: false,
            wants_file: None,
            checking: None,
            used_wallpapers: Vec::new(),
            left: BTreeMap::new(),
            taken: BTreeMap::new(),
            toasts: Vec::new(),
            toasts_held: false,
            toasts_reached: false,
            toasts_waited: false,
            called: None,
            fetching: false,
            away: false,
            over: None,
            over_row: None,
            above: None,
            reached: None,
            steady: BTreeMap::new(),
            rows: None,
            looks: (0, 0),
            pointer_at: None,
            stirred: Rc::default(),
            pointed: None,
            word: None,
            fields: BTreeMap::new(),
            sent: Vec::new(),
            reminded: Vec::new(),
            replaces: None,
            drag: None,
            held: None,
            arranged: None,
            nudged: None,
            picked: None,
            shown: BTreeMap::new(),
            turned: Vec::new(),
            span: Span::default(),
            tip: None,
            tip_shown: Cell::default(),
            tip_left: None,
            gone: None,
            copied: None,
            hovered: None,
            by_keys: false,
            charted: None,
            recent: Vec::new(),
            aged: 0.0,
        }
    }
}

impl AppState {
    /// Whether atmosd is gone for longer than a restart takes.
    pub fn alone(&self) -> bool {
        self.metrics.lost().is_some() && self.gone.is_some_and(|(_, told)| told)
    }

    /// The state of a window that opens as the last one was left.
    pub fn remembering(prefs: Prefs) -> AppState {
        let (span, turned) = prefs.views();
        let mut s = AppState { prefs, span, turned, ..AppState::default() };
        let missing = s.prefs.missing.iter();
        s.metrics.expect(missing.filter_map(|(name, why)| Some((Metric::from_name(name)?, why.clone()))));
        s
    }

    /// Remembers where the focus is, or where it is just leaving.
    pub fn note_focus(&mut self, key: Option<&str>) {
        self.focused = key.map(Into::into);
        self.built = self.in_view.clone();
    }

    /// The metrics to follow: those of the open page, and what a search goes through from the moment
    /// that somebody is about to type one.
    pub fn followed_metrics(&self) -> Vec<Metric> {
        let mut all = pages::metrics(self.active_hub);
        all.extend(self.near.iter().flat_map(|&hub| pages::metrics(hub)));
        if self.search.focused || self.searching() {
            all.extend(pages::THINGS);
        }
        // Which keys are taken is told as they are typed.
        if matches!(&self.overlay, Some(Overlay::Dialog(dialog)) if dialog.is_for_a_shortcut()) {
            all.push(Metric::KeysShortcuts);
        }
        // Its keys work on every page, and lead back to how it was.
        all.extend(self.metrics.turning());
        if self.active_hub == Hub::Changes || self.near.contains(&Hub::Changes) {
            all.extend(&self.logged);
        }
        all.sort_unstable();
        all.dedup();
        all
    }

    /// Finds which settings the log of changes is about. What they are now says what can still be undone, and has
    /// the names of what was chosen. Says whether these are others than before.
    pub fn note_logged(&mut self) -> bool {
        let log = self.metrics.held(Metric::AtmosChanges);
        if log.map(Rc::as_ptr) == self.logged_in.as_ref().map(Rc::as_ptr) {
            return false;
        }
        self.logged_in = log.cloned();
        let rows = self.metrics.table::<AtmosChangesRow>();
        let mut all: Vec<_> =
            rows.iter().filter_map(|row| Metric::from_name(&row.name)).filter(|m| m.writable()).collect();
        all.sort_unstable();
        all.dedup();
        std::mem::replace(&mut self.logged, all) != self.logged
    }

    /// The text typed so far into the field with this key.
    pub fn typed(&self, key: &str) -> &str {
        self.fields.get(key).map_or("", |edit| edit.text.as_str())
    }

    pub fn field(&mut self, key: &str) -> &mut TextEdit {
        self.fields.entry(key.to_string()).or_insert_with(|| TextEdit::new(""))
    }

    /// Takes back what was typed into a field, to type something else.
    pub fn empty_field(&mut self, key: &str) {
        let edit = self.field(key);
        edit.clear();
        edit.focused = true;
    }

    /// Takes the keyboard out of all fields.
    pub fn leave_fields(&mut self) {
        self.fields.values_mut().chain([&mut self.search]).for_each(|edit| edit.focused = false);
    }

    /// Puts the keyboard in a field, after what is there.
    pub fn enter_field(&mut self, key: &str) {
        self.leave_fields();
        let edit = self.field(key);
        edit.set_selection(edit.text.len(), edit.text.len());
        edit.focused = true;
    }

    /// Selects what is in the fields that the keyboard isn't in. The one that it comes to with Tab is then
    /// typed over, as everywhere else.
    pub fn select_fields(&mut self) {
        for edit in self.fields.values_mut().chain([&mut self.search]).filter(|edit| !edit.focused) {
            edit.set_selection(0, edit.text.len());
        }
    }

    /// What a choice offers, with a readable name for each.
    pub fn options(&self, metric: Metric) -> Vec<Offered> {
        match metric.options() {
            Some(fixed) => fixed.iter().map(|value| Offered::new(*value, pages::option_label(metric, value))).collect(),
            None => self.metrics.get(metric).options.clone(),
        }
    }

    /// How much larger than usual to draw everything, to go with the text size of the desktop.
    pub fn zoom(&self) -> f32 {
        /// What Omarchy uses unless told otherwise.
        const USUAL: f64 = 12.0;
        let size = self.metrics.number(Metric::AppearanceTextSize).or(self.prefs.text_size).unwrap_or(USUAL);
        (size.clamp(9.0, 20.0) / USUAL) as f32
    }

    /// How round the desktop's windows are, or were the last time.
    pub fn rounding(&self) -> f32 {
        let now = self.metrics.number(Metric::WindowsRounding).or(self.prefs.rounding);
        now.map_or(crate::theme::radius::WINDOWS, |px| px as f32)
    }

    /// The theme's colors: the ones atmosd reads, or until then the ones of last time.
    pub fn palette(&self) -> Palette {
        let rows = self.metrics.table::<AppearanceColorsRow>();
        if rows.is_empty() {
            return Palette::from(self.prefs.colors.iter().map(|(name, value)| (name.as_str(), value.as_str())));
        }
        Palette::from(rows.iter().map(|row| (row.name.as_str(), row.value.as_str())))
    }
}
