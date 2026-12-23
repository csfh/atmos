use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::ops::Range;
use std::path::Path;
use std::rc::Rc;
use std::time::Instant;

use rune::{FileDialogOptions, TextEdit, Tx};

use crate::arrange::{self, Screen};
use crate::hub::Hub;
use crate::metrics::{
    Action, AppearanceColorsRow, AppsInstalledRow, AtmosTrialsRow, Call, DisplaysConnectedRow, DisplaysLightRow, End,
    EnvironmentVariablesRow, Feed, Kind, Metric, Offered, ProfilesSavedRow, State, To, Value, Work,
};
use crate::pages::{self, Entry, Found, Item, Pick, Section};
use crate::picture::Pictures;
use crate::prefs::Prefs;
use crate::scale;
use crate::theme::Palette;
use crate::ui::kit::safe;

/// How the sidebar lists the pages.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Pages {
    Named,
    /// By their icons alone.
    Folded,
}

pub struct AppState {
    pub active_hub: Hub,
    /// Everything atmosd reports, and what it was asked to change.
    pub metrics: Feed,
    /// The pictures on the open page.
    pub pictures: RefCell<Pictures>,
    pub prefs: Prefs,
    /// The sidebar search field. `search_query` follows its text.
    pub search: TextEdit,
    pub search_query: String,
    /// Search was opened from the icon rail, so the full sidebar stays until a hub is chosen or
    /// Escape. Focus can't say this: pressing a hub takes it before the release lands.
    pub search_open: bool,
    /// The hub whose sidebar row was last scrolled into view.
    pub revealed: Option<(Hub, Pages)>,
    /// How the sidebar lists the pages, as last drawn, or none while it lists what a search found.
    pub pages_shown: Cell<Option<Pages>>,
    /// The page that the title of the window names, for whoever looks for it among others.
    pub titled: Option<Hub>,
    /// When that was, on Rune's clock.
    pub opened_at: f64,
    /// The favorites as their page listed them before one was taken off, while it is open.
    pub listed: Vec<Hub>,
    /// The setting that search opened the page for, by key. It is marked.
    pub sought: Option<String>,
    /// The element to scroll to. On a page that is still being read, it stays until all is there.
    pub scroll_to: Option<String>,
    /// The key of a change whose row is to be found in a list of this page, once they are read.
    pub seeking: Option<String>,
    /// Where the focus of what opened the page goes.
    pub landing: Option<Landing>,
    /// Return has just opened something from a search, and is still held.
    pub arriving: bool,
    /// It was let go before that had been read.
    pub hasty: bool,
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
    /// How far the page is scrolled, and how far it can be. The view keeps it current.
    pub scrolled: Rc<Cell<[f32; 2]>>,
    /// How far it was scrolled a frame ago.
    pub scrolled_before: f32,
    /// How far to scroll the page that was gone back to.
    pub resume: Option<f32>,
    pub overlay: Option<Overlay>,
    /// The row of the highlighted search result. The first one is, unless this names another.
    pub found_row: Option<String>,
    /// The rows that are built of a list that is too long to build whole, by the list's key.
    pub in_view: BTreeMap<String, Range<usize>>,
    /// Where the focus last was that can be told, and what was built then. It is one step further
    /// now at most, and what has it must stay built.
    pub focused: Option<String>,
    pub built: BTreeMap<String, Range<usize>>,
    /// See [`pages::List::entries`].
    pub made: RefCell<Option<pages::Made>>,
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
    /// The desktop's dialog for a file or a folder is open. There is only one at a time.
    pub choosing: bool,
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
    /// The highlighted option of a menu that is searched, which Enter chooses. In any other it is
    /// where it opened, which mostly is what is chosen, until the highlight has moved.
    pub pointed: Option<String>,
    /// What was typed to open a menu, and when the last letter was, if more may follow.
    pub word: Option<(String, Option<Instant>)>,
    /// Text being typed, by field.
    pub fields: BTreeMap<String, TextEdit>,
    /// The fields of a dialog as they were sent, passwords too, until it has an answer.
    pub sent: Vec<(String, TextEdit)>,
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
    /// How many rows of a long list are shown, by list.
    pub shown: BTreeMap<String, usize>,
    /// The lists that are in the other of their two orders, by table.
    pub turned: Vec<Metric>,
    pub span: Span,
    /// What the pointer rests on that a tooltip can say more about, by its key.
    pub tip: Option<String>,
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

/// Displays that were moved, until atmosd says where they are now.
pub struct Arranged {
    /// The key of that change.
    pub key: String,
    pub from: Vec<Screen>,
    pub to: Vec<Screen>,
}

/// How many pages the way back remembers.
const VISITS: usize = 50;

/// What has the focus without a key that Rune would show it for.
#[derive(Clone, PartialEq, Debug)]
pub enum Ringed {
    /// The control with this key.
    Control(String),
    /// The first control of the row with this key, which came only after Return was let go. It is known
    /// once the row was drawn, for which so many frames are left.
    In(String, u8),
}

/// Where the focus goes on a page that was opened from another, or from a search.
#[derive(Clone, PartialEq, Debug)]
pub enum Landing {
    /// Before all that is on the page, for Tab to go on from.
    Start,
    /// To the element with this key, once these have been read.
    At(String, Vec<Metric>),
}

impl Landing {
    pub fn on(found: &Found) -> Landing {
        found.place().map_or(Landing::Start, |place| Landing::At(safe(&place), found.metrics()))
    }
}

/// What a page that is still being read was scrolled to.
#[derive(Clone, PartialEq, Debug)]
pub struct Followed {
    pub key: String,
    /// How many readings were still to come then.
    pub waiting: usize,
    /// Where that led, once it is drawn.
    pub landed: Option<f32>,
}

/// A page as it was left.
pub struct Visit {
    pub hub: Hub,
    scrolled: f32,
    shown: BTreeMap<String, usize>,
    /// What its lists were searched for.
    searches: Vec<(String, String)>,
    /// The element that led away from it.
    by: Option<String>,
}

/// Tells how something went whose page isn't open any more. On its page a row says it.
#[derive(Clone, PartialEq, Debug)]
pub struct Toast {
    /// The key of what it is about.
    pub key: String,
    pub hub: Hub,
    pub text: String,
    pub failed: bool,
    /// When it goes away, on Rune's clock. A failure stays until it is closed.
    pub until: Option<f64>,
}

/// What a slider moves: a level of the machine, or that of one of its displays.
#[derive(Clone, PartialEq, Debug)]
pub struct Lever {
    /// What it is, and how far it goes.
    pub metric: Metric,
    /// The display, or nothing if there is only one of it.
    pub item: Rc<str>,
}

impl Lever {
    pub fn of(metric: Metric, item: &str) -> Lever {
        Lever { metric, item: item.into() }
    }

    /// The key of its slider.
    pub fn key(&self) -> String {
        match &*self.item {
            "" => format!("{}-slider", self.metric.name()),
            item => safe(&format!("{} {item}-slider", self.metric.name())),
        }
    }

    /// What sets it for one display.
    pub fn call(&self, to: f64) -> Call {
        Call::new(Action::DisplaysSetBrightness).with("display", &*self.item).with("brightness", to)
    }
}

impl From<Metric> for Lever {
    fn from(metric: Metric) -> Lever {
        Lever::of(metric, "")
    }
}

/// A slider that keys move, and where to.
#[derive(Clone, PartialEq, Debug)]
pub struct Nudged {
    pub lever: Lever,
    pub to: f64,
    /// Whether that is set already.
    pub set: bool,
    /// When the keys count as done, on Rune's clock. The next frame sets that.
    pub until: Option<f64>,
}

/// How long a toast stays, and how many there are at most.
const TOAST: f64 = 8.0;
const TOASTS: usize = 3;

/// What lies over the page.
#[derive(Clone, Debug)]
pub enum Overlay {
    /// The options of the picker with this key.
    Menu(String),
    Dialog(Dialog),
}

/// Asks before something is done, for a confirmation or for what it needs to know.
#[derive(Clone, Debug)]
pub struct Dialog {
    pub title: String,
    pub body: String,
    pub fields: Vec<Field>,
    pub button: String,
    /// It can't be undone.
    pub danger: bool,
    pub target: Target,
    pub step: Step,
}

/// How far a dialog with fields has come. It stays open until what it asked for has worked.
#[derive(Clone, PartialEq, Debug, Default)]
pub enum Step {
    #[default]
    Asking,
    /// It was accepted with something missing, which it points out.
    Missing,
    /// It waits for the change with this key.
    Sent(String),
    /// Why atmosd didn't do it.
    /// With the name of the field that it is about, if it is about one.
    Refused(String, Option<&'static str>),
}

#[derive(Clone, Debug)]
pub enum Target {
    /// Runs this with the fields as further arguments.
    Run(Call),
    /// Sets this to its only field.
    Set(Metric),
    /// The same for one display.
    Level(Lever),
}

#[derive(Clone, PartialEq, Debug)]
pub struct Field {
    /// The argument it fills.
    pub name: &'static str,
    /// Empty when the title of its dialog is its name.
    pub label: &'static str,
    pub secret: bool,
    /// It may be left empty, and is then left out.
    pub optional: bool,
}

impl Field {
    pub const fn new(name: &'static str, label: &'static str) -> Field {
        Field { name, label, secret: false, optional: false }
    }

    /// The only thing its dialog is about, which the title names.
    pub const fn titled(name: &'static str) -> Field {
        Field::new(name, "")
    }

    pub const fn secret(mut self) -> Field {
        self.secret = true;
        self
    }

    pub const fn optional(mut self) -> Field {
        self.optional = true;
        self
    }

    /// Where its text is while the dialog is open.
    pub fn key(&self) -> String {
        format!("dialog-{}", self.name)
    }
}

/// How far back the charts go.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Span {
    Hour,
    #[default]
    Day,
    Month,
}

impl Span {
    pub const ALL: [Span; 3] = [Span::Hour, Span::Day, Span::Month];

    pub fn label(self) -> &'static str {
        match self {
            Span::Hour => "Hour",
            Span::Day => "Day",
            Span::Month => "Month",
        }
    }

    /// Where a chart starts.
    pub fn ago(self) -> &'static str {
        match self {
            Span::Hour => "An hour ago",
            Span::Day => "24 hours ago",
            Span::Month => "30 days ago",
        }
    }

    /// The time in the middle of it.
    pub fn half_ago(self) -> &'static str {
        match self {
            Span::Hour => "30 minutes ago",
            Span::Day => "12 hours ago",
            Span::Month => "15 days ago",
        }
    }

    /// Its length in milliseconds, and how many steps a chart of it has.
    pub fn steps(self) -> (i64, u32) {
        const HOUR: i64 = 60 * 60 * 1000;
        match self {
            Span::Hour => (HOUR, 180),
            Span::Day => (24 * HOUR, 288),
            Span::Month => (30 * 24 * HOUR, 360),
        }
    }
}

impl Default for AppState {
    fn default() -> Self {
        Self {
            active_hub: Hub::Home,
            metrics: Feed::default(),
            pictures: RefCell::default(),
            prefs: Prefs::unsaved(),
            search: TextEdit::new(""),
            search_query: String::new(),
            search_open: false,
            revealed: None,
            listed: Vec::new(),
            titled: None,
            opened_at: 0.0,
            pages_shown: Cell::new(None),
            sought: None,
            landing: None,
            arriving: false,
            hasty: false,
            ringed: None,
            scroll_to: None,
            seeking: None,
            followed: None,
            measured: BTreeSet::new(),
            behind: Vec::new(),
            ahead: Vec::new(),
            walking: false,
            stepping: false,
            scrolled: Rc::default(),
            scrolled_before: 0.0,
            resume: None,
            overlay: None,
            found_row: None,
            in_view: BTreeMap::new(),
            focused: None,
            built: BTreeMap::new(),
            made: RefCell::default(),
            known: BTreeMap::new(),
            moving: false,
            known_at: None,
            beats: 0,
            beat_at: 0.0,
            listening: None,
            first_theme: None,
            choosing: false,
            used_wallpapers: Vec::new(),
            left: BTreeMap::new(),
            taken: BTreeMap::new(),
            toasts: Vec::new(),
            toasts_held: false,
            toasts_reached: false,
            toasts_waited: false,
            away: false,
            over: None,
            over_row: None,
            above: None,
            reached: None,
            steady: BTreeMap::new(),
            pointed: None,
            word: None,
            fields: BTreeMap::new(),
            sent: Vec::new(),
            replaces: None,
            drag: None,
            held: None,
            arranged: None,
            nudged: None,
            shown: BTreeMap::new(),
            turned: Vec::new(),
            span: Span::default(),
            tip: None,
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

/// Which file a button asks for before it does anything.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Asks {
    /// One to read, with the kinds it may be.
    Open(&'static [&'static str]),
    /// One to write, with the name to suggest.
    Save(&'static str),
}

impl AppState {
    pub fn open(&mut self, hub: Hub) {
        if self.active_hub != hub {
            if !self.walking {
                self.behind.push(self.visit());
                let extra = self.behind.len().saturating_sub(VISITS);
                self.behind.drain(..extra);
            }
            self.ahead.clear();
        }
        self.walking = false;
        self.show(hub);
    }

    /// Opens what the element `by` on the page leads to. The focus goes along, and back to it.
    pub fn lead(&mut self, found: &Found, by: &str) {
        let left = self.active_hub;
        self.go(found);
        if let Some(visit) = self.behind.last_mut().filter(|visit| left != found.hub && visit.hub == left) {
            visit.by = Some(by.into());
        }
        self.landing = Some(Landing::on(found));
    }

    /// `open` for the next page or the one before, on the way to another.
    pub fn walk(&mut self, hub: Hub) {
        self.open(hub);
        self.walking = true;
    }

    fn visit(&self) -> Visit {
        // Of what is typed only the searches of its lists, never what a dialog asks for.
        let searches = self.fields.iter().filter(|(key, edit)| key.starts_with("list ") && !edit.text.is_empty());
        let searches = searches.map(|(key, edit)| (key.clone(), edit.text.clone())).collect();
        Visit { hub: self.active_hub, scrolled: self.scrolled.get()[0], shown: self.shown.clone(), searches, by: None }
    }

    /// Goes to the page that was left last, as it was, or on again to the one that this left.
    pub fn go_back(&mut self, on: bool) {
        let here = self.visit();
        let (from, to) = if on { (&mut self.ahead, &mut self.behind) } else { (&mut self.behind, &mut self.ahead) };
        let Some(visit) = from.pop() else { return };
        to.push(here);
        self.walking = false;
        self.show(visit.hub);
        self.shown = visit.shown;
        self.fields.extend(visit.searches.into_iter().map(|(list, text)| (list, TextEdit::new(&text))));
        self.resume = Some(visit.scrolled);
        self.landing = Some(visit.by.map_or(Landing::Start, |by| Landing::At(by, pages::metrics(visit.hub))));
    }

    fn show(&mut self, hub: Hub) {
        self.resume = None;
        if self.active_hub != hub {
            self.settle_nudge();
            let under_way: Vec<_> = self.metrics.busy().map(str::to_string).collect();
            for key in under_way {
                self.left.entry(key).or_insert(self.active_hub);
            }
            // The page tells by itself how these go.
            self.left.retain(|_, of| *of != hub);
            let (here, toasts) = std::mem::take(&mut self.toasts).into_iter().partition::<Vec<_>, _>(|t| t.hub == hub);
            self.toasts = toasts;
            self.active_hub = hub;
            self.metrics.tidy(|key| here.iter().any(|toast| toast.key == key));
            self.know();
            self.fields.clear();
            self.shown.clear();
            self.in_view.clear();
            self.focused = None;
            self.built.clear();
            self.made.take();
            (self.over, self.reached) = (None, None);
            (self.over_row, self.above) = (None, None);
            self.steady.clear();
            self.first_theme = None;
            self.used_wallpapers.clear();
            self.listed.clear();
            self.measured.clear();
            self.hovered = None;
            self.by_keys = false;
            self.charted = None;
            self.drag = None;
            self.held = None;
            self.arranged = None;
        }
        self.sought = None;
        self.scroll_to = None;
        self.seeking = None;
        self.followed = None;
        self.landing = None;
        self.ringed = None;
        self.hasty = false;
        self.overlay = None;
        self.sent.clear();
        self.tip = None;
    }

    /// Moves a slider by a key. The first step is set at once. Those that follow it closely, as from
    /// a key that is held down, are set together when they end: each can take the machine a moment.
    pub fn nudge(&mut self, lever: &Lever, to: f64) {
        match &mut self.nudged {
            Some(nudged) if nudged.lever == *lever => {
                (nudged.set, nudged.to, nudged.until) = (nudged.set && nudged.to == to, to, None);
            }
            _ => {
                self.settle_nudge();
                self.set_level(lever, to);
                self.nudged = Some(Nudged { lever: lever.clone(), to, set: true, until: None });
            }
        }
    }

    /// Where a slider is when nobody moves it.
    pub fn level(&self, lever: &Lever) -> Option<f64> {
        if lever.item.is_empty() {
            return self.metrics.number(lever.metric);
        }
        self.metrics.table::<DisplaysLightRow>().into_iter().find(|r| r.name == *lever.item).map(|r| r.brightness)
    }

    pub fn set_level(&mut self, lever: &Lever, to: f64) {
        if lever.item.is_empty() {
            return self.metrics.set(lever.metric, Value::Number(to));
        }
        let was = self.level(lever).filter(|was| *was != to);
        self.metrics.run(&lever.call(to));
        if let Some(was) = was {
            let all = self.metrics.table::<DisplaysConnectedRow>();
            let of = all.iter().find(|display| display.name == *lever.item);
            let of = of.map_or(lever.item.to_string(), |display| pages::display_name(display, &all));
            let end = |to: f64| End { to: To::Level(lever.clone(), to), name: Some(of.clone()) };
            self.metrics.note(&lever.call(to).key(), end(was), end(to));
        }
        // It shows there at once. atmosd reads it again when it is done, however that went.
        self.metrics.suppose(Metric::DisplaysLight, &lever.item, "brightness", to);
    }

    /// Flips the switch of a row, by what it is for and what the row is called.
    pub fn flip(&mut self, call: &Call, what: &str, of: &str) {
        let end = |call: Call| {
            let said = format!("“{what}” is {} again for {of}", if call.turns_on() { "on" } else { "off" });
            (call, said)
        };
        self.change_row(of, end(call.opposite()), end(call.clone()));
    }

    /// Chooses an option of the picker of a row.
    pub fn choose(&mut self, pick: &Pick, value: &str, of: &str) {
        if value == pick.now {
            return;
        }
        if !pick.goes_back {
            return self.metrics.run(&(pick.choose)(value));
        }
        let end = |value: &str| {
            let option = pick.options.iter().find(|option| option.value == value);
            let name = option.map_or(value, |option| &option.label);
            ((pick.choose)(value), format!("{} of {of} is back to {name}", pick.label))
        };
        self.change_row(of, end(&pick.now), end(value));
    }

    /// Sets or removes a variable. One that isn't the user's own is only covered by theirs, so taking that
    /// away brings it back.
    fn change_variable(&mut self, call: &Call) {
        /// What a message has room for.
        const SHORT: usize = 40;
        let given = |call: &Call, which: &str| {
            let given = call.args.iter().find(|(name, _)| *name == which)?.1.as_str()?;
            Some(given.to_string())
        };
        let Some(name) = given(call, "name") else { return self.metrics.run(call) };
        let all = self.metrics.table::<EnvironmentVariablesRow>();
        let was = match all.into_iter().find(|r| r.mine && r.name == name) {
            Some(r) => Call::new(Action::EnvironmentSet).with("name", name.clone()).with("value", r.value),
            None => Call::new(Action::EnvironmentRemove).with("name", name.clone()),
        };
        let end = |call: Call| {
            let said = match given(&call, "value") {
                Some(value) if value.chars().count() <= SHORT => format!("{name} is “{value}” again"),
                Some(_) => format!("{name} is as it was"),
                None => format!("{name} is removed again"),
            };
            (call, said)
        };
        self.change_row(&name, end(was), end(call.clone()));
    }

    /// Changes a row in a way that can be taken back: by what it takes to have it as it was and as it
    /// is to be, and what to say once it is so again.
    fn change_row(&mut self, of: &str, was: (Call, String), now: (Call, String)) {
        let key = now.0.key();
        // How it went the other way is no news any more.
        self.metrics.forget(&was.0.key());
        self.metrics.change(&now.0);
        let hub = pages::deed(now.0.action).map_or(self.active_hub, |(hub, _)| hub);
        let end = |(call, said)| End { to: To::Row(call, hub, of.into()), name: Some(said) };
        let (was, now) = (end(was), end(now));
        self.metrics.note(&key, was, now);
    }

    /// Sets what the keys left to be set.
    pub fn settle_nudge(&mut self) {
        if let Some(Nudged { lever, to, set: false, .. }) = self.nudged.take() {
            self.set_level(&lever, to);
        }
    }

    /// Where a slider is while it is moved, before that is set.
    pub fn moved(&self, lever: &Lever) -> Option<f64> {
        let nudged = self.nudged.as_ref().map(|n| (&n.lever, n.to));
        let dragged = self.drag.as_ref().map(|(of, to)| (of, *to));
        dragged.or(nudged).filter(|(of, _)| *of == lever).map(|(_, to)| to)
    }

    /// Closes what the keyboard opened on a chart. Says whether there was anything.
    pub fn close_reading(&mut self) -> bool {
        let open = std::mem::take(&mut self.by_keys);
        if open {
            self.hovered = None;
        }
        open
    }

    /// Keeps the rows of the lists with the pointer or the keyboard where they are, with a place at
    /// the end for those that came since. The other lists are free to change.
    pub fn hold_rows(&mut self) {
        let mut had = std::mem::take(&mut self.steady);
        for item in [self.over, self.reached].into_iter().flatten().flat_map(|section| section.items) {
            let Some(list) = item.reorders() else { continue };
            let key = item.key();
            let rows = self.steadied(&key, list.entries(self));
            let mut order = had.remove(&key).unwrap_or_default();
            let mut left: BTreeSet<&str> = rows.iter().map(|entry| entry.key.as_str()).collect();
            order.retain(|row| left.remove(row.as_str()));
            order.extend(rows.iter().filter(|entry| left.contains(entry.key.as_str())).map(|entry| entry.key.clone()));
            self.steady.insert(key, order);
        }
        self.above = self.rows_above();
    }

    /// The key of what is to stay in its place, and how many rows the lists above it have: the row with
    /// the pointer if it is below a list of its section, or else the section with the pointer or the
    /// keyboard.
    fn rows_above(&self) -> Option<(String, usize)> {
        let held = self.over.or(self.reached)?;
        let all = pages::of(self.active_hub);
        let at = all.iter().position(|section| std::ptr::eq(section, held))?;
        let row = self.over_row.and_then(|row| held.items.iter().position(|item| std::ptr::eq(item, row)));
        let before = held.items[..row.unwrap_or(0)].iter();
        let lists = all[..at].iter().flat_map(|section| section.items).chain(before);
        let rows = lists.filter_map(|item| if let Item::List(list) = item { Some(list) } else { None });
        let key = row.map_or_else(|| format!("section-{at}"), |row| safe(&held.items[row].key()));
        Some((key, rows.map(|list| list.entries(self).len()).sum()))
    }

    /// Keeps the change on trial that ends first, or takes it back. False if there is none that can
    /// be seen. A key that is still held doesn't answer the next one as well.
    pub fn answer_trial(&mut self, keep: bool, held: bool) -> bool {
        let trials = self.metrics.table::<AtmosTrialsRow>();
        let Some(first) = trials.first().filter(|_| self.overlay.is_none()) else { return false };
        let settled = matches!(self.metrics.work(&format!("trial {}", first.name)), Some(Work::Busy | Work::Done(_)));
        if !held && !settled {
            self.metrics.settle_trial(&first.name, keep);
        }
        true
    }

    /// Takes back what was changed last in this window, and what was before it the next time. Going
    /// `forth` makes it again. False if there is nothing. A key that is still held goes only one step.
    pub fn take_back(&mut self, forth: bool, held: bool) -> bool {
        // A text has its own way back.
        let typing = self.search.focused || self.fields.values().any(|edit| edit.focused);
        !typing && !held && self.go_over(forth)
    }

    /// What [`AppState::go_over`] would take back, or make again. None while something is on trial, which
    /// has a way back of its own.
    pub fn next_over(&self, forth: bool) -> Option<String> {
        if !self.metrics.table::<AtmosTrialsRow>().is_empty() {
            return None;
        }
        let end = self.metrics.next(forth)?;
        Some(match &end.to {
            To::Set(metric, _) => {
                let hub = pages::home_of(*metric).map_or(self.active_hub, |found| found.hub);
                pages::place_of(hub, metric.name()).map_or(hub.label(), |(label, _)| label).into()
            }
            To::Level(..) => format!("Brightness of {}", end.name.as_deref().unwrap_or("the display")),
            To::Row(.., of) => of.clone(),
        })
    }

    /// [`AppState::take_back`], wherever the keyboard is.
    pub fn go_over(&mut self, forth: bool) -> bool {
        if self.overlay.is_some() {
            return false;
        }
        self.settle_nudge();
        let Some((End { to, name }, until)) = self.metrics.go(forth) else { return false };
        let (key, hub, said) = match &to {
            To::Set(metric, value) => {
                let hub = pages::home_of(*metric).map_or(self.active_hub, |found| found.hub);
                let value = name.unwrap_or_else(|| pages::named(self, *metric, value));
                let said = if forth { format!("Changed to {value} again") } else { format!("Back to {value}") };
                (metric.name().to_string(), hub, said)
            }
            To::Level(lever, value) => {
                let (of, value) = (name.unwrap_or_default(), pages::write(lever.metric, &Value::Number(*value)));
                let is = if forth { format!("{value} again") } else { format!("back to {value}") };
                (lever.call(0.0).key(), Hub::Displays, format!("Brightness of {of} is {is}"))
            }
            To::Row(call, hub, _) => (call.key(), *hub, name.unwrap_or_default()),
        };
        match to {
            To::Set(metric, value) => self.metrics.put_back(metric, value),
            To::Level(lever, value) => {
                self.metrics.run(&lever.call(value));
                self.metrics.suppose(Metric::DisplaysLight, &lever.item, "brightness", value);
            }
            To::Row(call, ..) => {
                // What was said of the way there may be under another key, and isn't so any more.
                if let To::Row(other, ..) = until.to {
                    let other = other.key();
                    self.toasts.retain(|toast| toast.key != other);
                    self.metrics.forget(&other);
                }
                self.metrics.change(&call);
            }
        }
        self.taken.insert(key, (hub, said));
        // Its button has nothing left to say, and can't tell when the pointer leaves it.
        if self.next_over(forth).is_none() {
            self.tip = None;
        }
        true
    }

    /// Whether atmosd is gone for longer than a restart takes.
    pub fn alone(&self) -> bool {
        self.metrics.lost().is_some() && self.gone.is_some_and(|(_, told)| told)
    }

    /// Notes which list the keyboard has gone to, if any.
    pub fn reach(&mut self, focused: Option<&str>) {
        let has = |item: &Item| {
            let within = |key: &str| key.strip_prefix(&safe(&item.key())).is_some_and(|rest| rest.starts_with(' '));
            matches!(item, Item::List(_)) && focused.is_some_and(within)
        };
        self.reached = pages::of(self.active_hub).iter().find(|section| section.items.iter().any(has));
        self.hold_rows();
    }

    /// The rows of a list in the places that are kept for them, if any are. Those that came since
    /// are after them.
    pub fn steadied(&self, list: &str, all: Rc<Vec<Entry>>) -> Rc<Vec<Entry>> {
        let Some(order) = self.steady.get(list) else { return all };
        let places: HashMap<&str, usize> = order.iter().enumerate().map(|(i, key)| (key.as_str(), i)).collect();
        let place = |entry: &Entry| places.get(entry.key.as_str()).copied().unwrap_or(usize::MAX);
        if all.is_sorted_by_key(place) {
            return all;
        }
        let mut all = Rc::unwrap_or_clone(all);
        all.sort_by_key(place);
        Rc::new(all)
    }

    /// The state of a window that opens as the last one was left.
    pub fn remembering(prefs: Prefs) -> AppState {
        let (span, turned) = prefs.views();
        AppState { prefs, span, turned, ..AppState::default() }
    }

    /// Chooses how far back the charts go.
    pub fn look_back(&mut self, span: Span) {
        self.span = span;
        self.hovered = None;
        self.by_keys = false;
        self.prefs.remember_views(self.span, &self.turned);
    }

    /// Puts a list in the first or the other of its two orders.
    pub fn turn(&mut self, table: Metric, other: bool) {
        self.turned.retain(|had| *had != table);
        if other {
            self.turned.push(table);
        }
        self.prefs.remember_views(self.span, &self.turned);
        // The places that were kept are those of the order before.
        self.steady.clear();
        self.hold_rows();
    }

    /// Remembers where the focus is, or where it is just leaving.
    pub fn note_focus(&mut self, key: Option<&str>) {
        self.focused = key.map(Into::into);
        self.built = self.in_view.clone();
    }

    /// Lets the controls say how their last changes went. Says whether any now says something else.
    pub fn know(&mut self) -> bool {
        let known = self.metrics.over().map(|(key, work)| (key.clone(), work.clone())).collect();
        self.known_at = None;
        std::mem::replace(&mut self.known, known) != self.known
    }

    /// Asks for an action of a button.
    pub fn run(&mut self, call: &Call) {
        // The same as a switch, on this page or on another.
        if let Some((what, of)) = self.switch_of(call) {
            return self.flip(call, what, &of);
        }
        if call.action == Action::AppsSetStartup {
            // The same as the switch that the app gets by it.
            let mut all = self.metrics.table::<AppsInstalledRow>().into_iter();
            if let Some(app) = all.find(|r| call.args.iter().any(|(name, id)| *name == "id" && *id == *r.id)) {
                return self.flip(call, "Starts at login", &app.name);
            }
        }
        self.metrics.run(call);
        if call.action == Action::DisksEject {
            // Its row goes, and with it the place that would say so.
            self.left.insert(call.key(), self.active_hub);
        }
    }

    /// The switch that this would flip: what that is for, and what its row is called.
    fn switch_of(&self, call: &Call) -> Option<(&'static str, String)> {
        let (hub, _) = pages::deed(call.action)?;
        pages::of(hub).iter().flat_map(|section| section.items).find_map(|item| {
            let Item::List(list) = item else { return None };
            list.entries(self).iter().find_map(|entry| {
                let (what, _, flips) = entry.switch.as_ref()?;
                (flips == call).then(|| (*what, entry.title.clone()))
            })
        })
    }

    /// Whether a list of this page has a row that says how this went.
    fn has_row(&self, key: &str) -> bool {
        let lists = pages::of(self.active_hub).iter().flat_map(|section| section.items);
        let mut lists = lists.filter_map(|item| if let Item::List(list) = item { Some(list) } else { None });
        lists.any(|list| list.entries(self).iter().any(|entry| entry.work_keys().any(|own| own == key)))
    }

    /// Tells about what was left and has finished, and takes away the toasts whose time is up.
    /// They wait for the pointer or the keyboard to leave them, and for whoever is in another window.
    /// Says whether anything changed, and in how many seconds to look again.
    pub fn tell(&mut self, clock: f64) -> (bool, Option<f64>) {
        let had = self.toasts.clone();
        let done: Vec<_> =
            self.left.keys().filter(|key| self.metrics.work(key) != Some(&Work::Busy)).cloned().collect();
        for key in done {
            if self.left.get(&key) == Some(&self.active_hub) && self.has_row(&key) {
                // The row says why it failed. If it went well the row is about to go.
                if matches!(self.metrics.work(&key), Some(Work::Failed(_)) | None) {
                    self.left.remove(&key);
                }
                continue;
            }
            let Some(hub) = self.left.remove(&key) else { continue };
            let (text, failed) = match self.metrics.work(&key) {
                Some(Work::Failed(reason)) => (reason.clone(), true),
                Some(Work::Done(said)) if !said.is_empty() => (said.clone(), false),
                _ => continue,
            };
            self.toasts.retain(|toast| toast.key != key);
            self.toasts.push(Toast { key, hub, text, failed, until: (!failed).then_some(clock + TOAST) });
        }
        let over = |key: &&String| self.metrics.work(key) != Some(&Work::Busy);
        for key in self.taken.keys().filter(over).cloned().collect::<Vec<_>>() {
            let Some((hub, said)) = self.taken.remove(&key) else { continue };
            let (text, failed) = match self.metrics.work(&key) {
                // Its row says so.
                Some(Work::Failed(_)) if pages::place_of(self.active_hub, &key).is_some() || self.has_row(&key) => {
                    continue;
                }
                Some(Work::Failed(reason)) => (reason.clone(), true),
                // It was called off.
                None => continue,
                _ => (said, false),
            };
            self.toasts.retain(|toast| toast.key != key);
            self.toasts.push(Toast { key, hub, text, failed, until: (!failed).then_some(clock + TOAST) });
        }
        let extra = self.toasts.len().saturating_sub(TOASTS);
        self.toasts.drain(..extra);
        let wait = self.toasts_held || self.toasts_reached || self.away;
        if std::mem::replace(&mut self.toasts_waited, wait) || wait {
            // Once that is over there is still a moment to read on.
            self.toasts.iter_mut().for_each(|t| t.until = t.until.map(|until| until.max(clock + TOAST / 2.0)));
        }
        self.toasts.retain(|toast| toast.until.is_none_or(|until| until > clock));
        self.toasts_held &= !self.toasts.is_empty();
        self.toasts_reached &= !self.toasts.is_empty();
        let next = self.toasts.iter().filter_map(|toast| toast.until).reduce(f64::min).map(|until| until - clock);
        let seen = |toasts: &[Toast]| toasts.iter().map(|t| (t.key.clone(), t.text.clone())).collect::<Vec<_>>();
        (seen(&had) != seen(&self.toasts), next)
    }

    /// Opens the page a toast is about, at what it is about.
    pub fn follow(&mut self, toast: &Toast) {
        self.open(toast.hub);
        self.toasts.retain(|other| other.key != toast.key);
        if let Some((_, row)) = pages::place_of(toast.hub, &toast.key) {
            self.landing = Some(Landing::At(safe(&row), pages::metrics(toast.hub)));
            self.scroll_to = Some(safe(&row));
            self.sought = Some(row);
        } else {
            // The focus waits until the row is known.
            self.landing = Some(Landing::At("sought".into(), Vec::new()));
            self.seeking = Some(toast.key.clone());
        }
    }

    /// Goes to the row that a toast is about once the lists of the page are read. Says whether they are.
    pub fn seek(&mut self) -> bool {
        let Some(key) = self.seeking.take() else { return false };
        let items = || pages::of(self.active_hub).iter().flat_map(|section| section.items);
        let lists = || items().filter_map(|item| if let Item::List(list) = item { Some((item, list)) } else { None });
        if lists().any(|(_, list)| list.metrics.iter().any(|m| self.metrics.get(*m).state == State::Pending)) {
            self.seeking = Some(key);
            return false;
        }
        // The button may be gone by now, as that to restart what has failed is. Then it is any row of the
        // same thing. A hook that is off has another file.
        let thing = |key: &str| key.split_once(' ').map(|(_, thing)| thing.trim_end_matches(".sample").to_string());
        let of = thing(&key);
        let find = |fits: &dyn Fn(&str) -> bool| {
            lists().find_map(|(item, list)| {
                let entries = list.entries(self);
                let entry = entries.iter().find(|entry| entry.work_keys().any(|own| fits(&own)))?;
                Some((item.key(), entry.key.clone(), entry.title.clone()))
            })
        };
        let found = find(&|own| own == key).or_else(|| find(&|own| of.is_some() && thing(own) == of));
        let Some((list, entry, title)) = found else {
            self.landing = Some(Landing::Start);
            return true;
        };
        let row = format!("{list} {entry}");
        self.uncover(&list, &title);
        self.landing = Some(Landing::At(safe(&row), Vec::new()));
        self.scroll_to = Some(safe(&row));
        self.sought = Some(row);
        true
    }

    /// Has a list of the open page show the row of this name, however long it is.
    fn uncover(&mut self, list: &str, name: &str) {
        // In a list that has a search, it is searched for.
        let searched = pages::list_of(self.active_hub, list).filter(|of| of.find.is_some());
        let all = searched.map_or(0, |of| of.entries(self).len());
        if all > pages::SEARCHED {
            *self.field(list) = TextEdit::new(name.trim());
        }
        // It may be among those that only show when all do.
        self.shown.insert(list.into(), usize::MAX);
    }

    /// What the sidebar lists while somebody searches: pages, then settings, then what has a name of
    /// its own. That comes last, as it may have to be read first.
    pub fn found(&self) -> Vec<Found> {
        let things = pages::things(self, &self.search_query);
        // A guess at what was meant would be in the way of a thing that is called just that.
        let find = if things.is_empty() { pages::find } else { pages::fitting };
        let mut found = find(&self.search_query);
        let guess = things.is_empty() && pages::fitting(&self.search_query).is_empty();
        found.extend(if guess { pages::things_like(self, &self.search_query) } else { things });
        found
    }

    /// The metrics to follow: those of the open page, and what a search goes through from the moment
    /// that somebody is about to type one.
    pub fn followed_metrics(&self) -> Vec<Metric> {
        let mut all = pages::metrics(self.active_hub);
        if self.search.focused || self.searching() {
            all.extend(pages::THINGS);
        }
        all.sort_unstable();
        all.dedup();
        all
    }

    /// Whether the sidebar lists what a search found, in place of the pages.
    pub fn searching(&self) -> bool {
        !self.search_query.trim().is_empty()
    }

    /// Which of the results is highlighted.
    pub fn highlighted(&self, found: &[Found]) -> usize {
        found.iter().position(|f| Some(f.row()) == self.found_row).unwrap_or(0)
    }

    /// Opens what search found.
    pub fn go(&mut self, found: &Found) {
        self.open(found.hub);
        self.sought = if found.thing.is_some() { found.place() } else { found.key.clone() };
        self.scroll_to = found.place().as_deref().map(safe);
        if let Some((list, thing)) = found.key.as_ref().zip(found.thing.as_ref()) {
            self.uncover(list, &thing.name);
        }
        // The search goes on in the list of shortcuts, which is long.
        let list = found.key.as_deref().filter(|key| *key == "list keys.shortcuts");
        if let Some((list, word)) = list.zip(pages::shortcut(&self.search_query)) {
            *self.field(list) = TextEdit::new(word);
        }
        self.clear_search();
    }

    pub fn open_search(&mut self) {
        self.search.focused = true;
        self.search_open = true;
    }

    pub fn clear_search(&mut self) {
        self.landing = None;
        self.search_open = false;
        self.search.clear();
        self.search_query.clear();
        self.found_row = None;
    }

    /// The favorites to list. On their own page, one that was just taken off stays until the page is
    /// left, so that it can be put back.
    pub fn favorites(&self) -> Vec<Hub> {
        if self.listed.is_empty() { self.prefs.favorites().collect() } else { self.listed.clone() }
    }

    pub fn toggle_favorite(&mut self, hub: Hub) {
        self.tip = None;
        if self.active_hub == Hub::Favorites {
            self.listed = self.favorites();
        }
        if let Err(reason) = self.prefs.toggle_favorite(hub, &self.listed) {
            eprintln!("atmos: the favorites were not saved: {reason}");
        }
    }

    /// Remembers the wallpaper in use while its page is open.
    pub fn note_wallpaper(&mut self) {
        if self.active_hub != Hub::Appearance {
            return;
        }
        let Some(now) = self.metrics.text(Metric::AppearanceWallpaper) else { return };
        if !self.used_wallpapers.iter().any(|used| used == now) {
            let now = now.to_string();
            self.used_wallpapers.insert(0, now);
            self.used_wallpapers.truncate(pages::WALLPAPERS);
        }
    }

    /// Asks for the value of a slider, for one that is hard to hit or between its stops.
    pub fn ask_value(&mut self, lever: &Lever, label: &str) {
        self.settle_nudge();
        self.note_focus(Some(&lever.key()));
        self.ask(Dialog {
            title: label.into(),
            body: format!("{}.", scale::range(lever.metric)),
            fields: vec![Field::titled("value")],
            button: "Set".into(),
            danger: false,
            target: match lever.item.is_empty() {
                true => Target::Set(lever.metric),
                false => Target::Level(lever.clone()),
            },
            step: Step::Asking,
        });
    }

    /// Counts a problem no more, or again.
    pub fn ignore(&mut self, problem: &str) {
        if let Err(reason) = self.prefs.toggle_ignored(problem) {
            eprintln!("atmos: what is ignored was not saved: {reason}");
        }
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

    pub fn ask(&mut self, dialog: Dialog) {
        for (i, field) in dialog.fields.iter().enumerate() {
            let mut edit = TextEdit::new(self.now(&dialog.target, field));
            // Typing replaces what is there, and an arrow key keeps it.
            edit.set_selection(0, edit.text.len());
            if field.secret {
                edit = edit.secure();
            }
            edit.focused = i == 0;
            self.fields.insert(field.key(), edit);
        }
        self.replaces = self.replaced(&dialog);
        self.overlay = Some(Overlay::Dialog(dialog));
    }

    /// What a field of a dialog is about to change: the value of the setting, or what the call has
    /// for it already.
    fn now(&self, target: &Target, field: &Field) -> String {
        match target {
            Target::Set(metric) => match self.metrics.number(*metric) {
                Some(v) => pages::write(*metric, &Value::Number(v)),
                None => self.metrics.text(*metric).unwrap_or_default().into(),
            },
            Target::Level(lever) => {
                self.level(lever).map_or(String::new(), |v| pages::write(lever.metric, &Value::Number(v)))
            }
            Target::Run(call) => {
                let had = call.args.iter().find(|(name, _)| *name == field.name);
                had.and_then(|(_, value)| value.as_str()).unwrap_or_default().into()
            }
        }
    }

    /// Whether a dialog that changes something was left with all of it as it is.
    fn unchanged(&self, dialog: &Dialog) -> bool {
        let same = |field: &Field| {
            let now = self.now(&dialog.target, field);
            !now.trim().is_empty() && self.typed(&field.key()).trim() == now.trim()
        };
        !dialog.fields.is_empty() && dialog.fields.iter().all(same)
    }

    /// Whether a dialog still needs this field.
    pub fn lacks(&self, field: &Field) -> bool {
        !field.optional && self.typed(&field.key()).trim().is_empty()
    }

    /// What a dialog that adds something says when the name typed is taken.
    fn replaced(&self, dialog: &Dialog) -> Option<String> {
        let Target::Run(call) = &dialog.target else { return None };
        let field = dialog.fields.iter().find(|field| field.name == "name")?;
        let name = self.typed(&field.key()).trim();
        match call.action {
            Action::EnvironmentSet => {
                let all = self.metrics.table::<EnvironmentVariablesRow>();
                let now = all.into_iter().find(|r| r.name == name)?.value;
                Some(match now.is_empty() {
                    true => "It is there already, and empty.".into(),
                    false => format!("Now “{now}”, which this replaces."),
                })
            }
            Action::ProfilesSave => {
                let all = self.metrics.table::<ProfilesSavedRow>();
                all.iter().any(|r| r.name == name).then(|| "There is one already, which this replaces.".into())
            }
            _ => None,
        }
    }

    /// Does what the open dialog is about.
    pub fn accept(&mut self) {
        let Some(Overlay::Dialog(mut dialog)) = self.overlay.take() else {
            return;
        };
        if matches!(dialog.step, Step::Sent(_)) {
            self.overlay = Some(Overlay::Dialog(dialog));
            return;
        }
        if let Some(missing) = dialog.fields.iter().find(|field| self.lacks(field)) {
            self.field(&missing.key()).focused = true;
            dialog.step = Step::Missing;
            self.overlay = Some(Overlay::Dialog(dialog));
            return;
        }
        // Nothing to do, which may ask for a password.
        if self.unchanged(&dialog) {
            self.overlay = Some(Overlay::Dialog(dialog));
            return self.dismiss();
        }
        let mut given = Vec::new();
        for field in &dialog.fields {
            let text = self.typed(&field.key()).to_string();
            // A password may begin with a space.
            let text = if field.secret { text } else { text.trim().to_string() };
            if !text.is_empty() {
                given.push((field.name, text));
            }
        }
        let key = match &dialog.target {
            Target::Run(call) => {
                let call = given.into_iter().fold(call.clone(), |call, (name, text)| call.with(name, text));
                // Saving never replaces a profile by itself, and here that was said.
                let call = match call.action {
                    Action::ProfilesSave if self.replaces.is_some() => Call { action: Action::ProfilesUpdate, ..call },
                    _ => call,
                };
                match call.action {
                    Action::EnvironmentSet | Action::EnvironmentRemove => self.change_variable(&call),
                    _ => self.metrics.run(&call),
                }
                call.key()
            }
            Target::Level(lever) => {
                let Some((_, text)) = given.pop() else { return };
                match scale::typed(lever.metric, &text) {
                    Ok(to) => {
                        let lever = lever.clone();
                        self.set_level(&lever, to);
                        lever.call(to).key()
                    }
                    Err(why) => {
                        self.field(&dialog.fields[0].key()).focused = true;
                        dialog.step = Step::Refused(why, Some(dialog.fields[0].name));
                        self.overlay = Some(Overlay::Dialog(dialog));
                        return;
                    }
                }
            }
            Target::Set(metric) => {
                let Some((_, text)) = given.pop() else { return };
                let value = match metric.kind() {
                    Kind::Level => scale::typed(*metric, &text).map(Value::Number),
                    _ => Ok(Value::Text(text)),
                };
                match value {
                    Ok(value) => self.metrics.set(*metric, value),
                    Err(why) => {
                        self.field(&dialog.fields[0].key()).focused = true;
                        dialog.step = Step::Refused(why, Some(dialog.fields[0].name));
                        self.overlay = Some(Overlay::Dialog(dialog));
                        return;
                    }
                }
                metric.name().to_string()
            }
        };
        self.sent = dialog.fields.iter().map(|field| (field.key(), self.field(&field.key()).clone())).collect();
        // A plain question is answered. What was typed may have to be typed differently.
        if !dialog.fields.is_empty() {
            dialog.step = Step::Sent(key);
            self.overlay = Some(Overlay::Dialog(dialog));
        }
    }

    /// Puts the displays somewhere else.
    pub fn arrange(&mut self, from: Vec<Screen>, to: Vec<Screen>) {
        let call = arrange::ask(&to);
        self.metrics.run(&call);
        self.arranged = Some(Arranged { key: call.key(), from, to });
    }

    /// Forgets where displays were moved to once they are there. It may be taken back. Says whether
    /// that changed anything.
    pub fn settle_arrangement(&mut self) -> bool {
        let there = self.arranged.as_ref().is_some_and(|a| {
            self.metrics.work(&a.key) != Some(&Work::Busy)
                && a.from != arrange::screens(&self.metrics.table::<DisplaysConnectedRow>())
        });
        if there {
            self.arranged = None;
        }
        there
    }

    /// Whether a refusal is about what was typed in this field: "a name is ...", "the password was
    /// not accepted", or that name itself, also as in "no network called ... is in reach".
    fn is_about(&self, reason: &str, field: &Field) -> bool {
        let called = if field.label.is_empty() { "name" } else { field.label }.to_lowercase();
        let typed = self.typed(&field.key()).trim();
        let begins = |with: &str| reason.strip_prefix(with).is_some_and(|rest| rest.starts_with(' '));
        begins(&format!("a {called}"))
            || begins(&format!("the {called}"))
            || (!field.secret
                && !typed.is_empty()
                && (begins(typed) || format!("{reason} ").contains(&format!(" called {typed} "))))
    }

    /// Closes the open dialog once what it asked for is done, or has it say why it isn't. Says
    /// whether anything changed.
    pub fn settle_dialog(&mut self) -> bool {
        let Some(Overlay::Dialog(dialog)) = &self.overlay else { return false };
        let Step::Sent(key) = &dialog.step else { return false };
        match self.metrics.work(key) {
            Some(Work::Busy) => return false,
            Some(Work::Failed(reason)) => {
                let about = dialog.fields.iter().find(|field| self.is_about(reason, field));
                // Whoever is in a field already, as in the password that was wrong, stays there.
                let is_in = |field: &&Field| self.fields.get(&field.key()).is_some_and(|edit| edit.focused);
                let to = about.or(dialog.fields.iter().find(is_in)).or(dialog.fields.first()).map(Field::key);
                let step = Step::Refused(reason.clone(), about.map(|field| field.name));
                let all: Vec<_> = dialog.fields.iter().map(Field::key).collect();
                if let Some(Overlay::Dialog(dialog)) = &mut self.overlay {
                    dialog.step = step;
                }
                self.sent.clear();
                self.scroll_to = Some("problem".into());
                for key in all {
                    let focused = Some(&key) == to.as_ref();
                    self.field(&key).focused = focused;
                }
            }
            // It was called off, as at the prompt for the password. What was typed can be sent again.
            None => {
                if let Some(Overlay::Dialog(dialog)) = &mut self.overlay {
                    dialog.step = Step::Asking;
                }
                self.sent.clear();
            }
            Some(Work::Done(_)) => self.dismiss(),
        }
        true
    }

    /// Whether a press outside a dialog would lose something: what was typed in it, or the question
    /// it asks. Those want an answer.
    pub fn wants_answer(&self, dialog: &Dialog) -> bool {
        let typed = |field: &Field| self.typed(&field.key()) != self.now(&dialog.target, field);
        dialog.fields.is_empty() || dialog.fields.iter().any(typed)
    }

    /// A press outside what lies over the page closes it, unless it wants an answer.
    pub fn press_outside(&mut self) {
        if !matches!(&self.overlay, Some(Overlay::Dialog(dialog)) if self.wants_answer(dialog)) {
            self.dismiss();
        }
    }

    /// Something is typed in the open dialog, so it takes back why it was refused. While what it
    /// asked for is under way it stays as it was sent: a change would be lost with the dialog.
    pub fn reconsider(&mut self) {
        if let Some(Overlay::Dialog(Dialog { step: Step::Sent(_), .. })) = &self.overlay {
            for (key, sent) in self.sent.clone() {
                let field = self.field(&key);
                let focused = std::mem::replace(field, sent).focused;
                field.focused = focused;
            }
            return;
        }
        if let Some(Overlay::Dialog(Dialog { step: step @ Step::Refused(..), .. })) = &mut self.overlay {
            *step = Step::Asking;
        }
        if let Some(Overlay::Dialog(dialog)) = &self.overlay {
            self.replaces = self.replaced(dialog);
        }
    }

    pub fn dismiss(&mut self) {
        self.sent.clear();
        if let Some(Overlay::Dialog(dialog)) = self.overlay.take() {
            for field in &dialog.fields {
                self.fields.remove(&field.key());
            }
            // Under the name of something new no row looks for how it went, so a toast tells it.
            if let (Step::Sent(key), Target::Run(call)) = (dialog.step, dialog.target)
                && key != call.key()
            {
                self.left.insert(key, self.active_hub);
            }
        }
    }

    /// Asks for another folder with the desktop's own dialog. Without one it is typed.
    pub fn choose_folder(&mut self, metric: Metric, label: &str, tx: &mut Tx) {
        if std::mem::replace(&mut self.choosing, true) {
            return;
        }
        let now = self.metrics.text(metric).unwrap_or_default().to_string();
        // One that is gone, or not made yet, is looked for from where it would be.
        let near = Path::new(&now).ancestors().find(|dir| dir.is_dir()).map(Path::to_path_buf);
        let options = FileDialogOptions { title: label.into(), directory: near, ..FileDialogOptions::default() };
        let label = label.to_string();
        tx.open_folder(options, move |s: &mut AppState, chosen, _: &mut Tx| {
            s.choosing = false;
            match chosen {
                Ok(Some(folder)) => match folder.to_str() {
                    Some(folder) if s.metrics.text(metric) == Some(folder) => {}
                    Some(folder) => s.metrics.set(metric, Value::Text(folder.into())),
                    None => s.metrics.fail(metric.name(), "the name of that folder can't be read".into()),
                },
                Ok(None) => {}
                Err(_) => s.ask_text(metric, &label),
            }
        });
    }

    /// Asks for another text.
    pub fn ask_text(&mut self, metric: Metric, label: &str) {
        self.ask(Dialog {
            title: label.into(),
            body: pages::hint(metric).into(),
            fields: vec![Field::titled("value")],
            button: "Change".into(),
            danger: false,
            target: Target::Set(metric),
            step: Step::Asking,
        });
    }

    /// Asks for a file with the desktop's own dialog, then runs `call` on it. Without one its path is
    /// typed.
    pub fn with_file(&mut self, title: &str, asks: Asks, call: Call, tx: &mut Tx) {
        if std::mem::replace(&mut self.choosing, true) {
            return;
        }
        let mut options = FileDialogOptions { title: title.into(), ..FileDialogOptions::default() };
        let title = title.to_string();
        let answer = move |s: &mut AppState, chosen: rune::FileDialogResult, _: &mut Tx| {
            s.choosing = false;
            match chosen {
                Ok(Some(path)) => match path.to_str() {
                    Some(path) => s.metrics.run(&call.clone().with("file", path)),
                    None => s.metrics.fail(&call.key(), "the name of that file can't be read".into()),
                },
                Ok(None) => {}
                Err(_) => s.ask_path(&title, asks, call.clone()),
            }
        };
        match asks {
            Asks::Open(kinds) => {
                // The dialog tells IMG_1.JPG from IMG_1.jpg.
                let loud: Vec<_> = kinds.iter().map(|kind| kind.to_uppercase()).collect();
                let all: Vec<_> = kinds.iter().copied().chain(loud.iter().map(String::as_str)).collect();
                options = options.filter("Files", &all);
                tx.open_file(options, answer);
            }
            Asks::Save(name) => {
                options.file_name = Some(name.into());
                tx.save_file(options, answer);
            }
        }
    }

    /// Has the path of a file typed, then runs `call` on it.
    fn ask_path(&mut self, title: &str, asks: Asks, call: Call) {
        let (button, path) = match asks {
            Asks::Open(_) => ("Choose", String::new()),
            Asks::Save(name) => ("Save", format!("~/{name}")),
        };
        let field = Field::new("file", "Path");
        let key = field.key();
        self.ask(Dialog {
            title: title.into(),
            body: String::new(),
            fields: vec![field],
            button: button.into(),
            danger: false,
            target: Target::Run(call),
            step: Step::Asking,
        });
        let edit = self.field(&key);
        *edit = TextEdit::new(path);
        edit.set_selection(0, edit.text.len());
        edit.focused = true;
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

    /// The theme's colors: the ones atmosd reads, or until then the ones of last time.
    pub fn palette(&self) -> Palette {
        let rows = self.metrics.table::<AppearanceColorsRow>();
        if rows.is_empty() {
            return Palette::from(self.prefs.colors.iter().map(|(name, value)| (name.as_str(), value.as_str())));
        }
        Palette::from(rows.iter().map(|row| (row.name.as_str(), row.value.as_str())))
    }
}
