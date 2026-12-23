//! What each page holds, as data. The window draws it, asks atmosd for the metrics in it, and
//! searches it, so a setting is written down in one place.
//!
//! How a setting is drawn follows from the kind of its metric: a toggle is a switch, a level a
//! slider, a choice a picker. Lists are built from their rows in [`lists`].

mod hubs;
mod lists;
pub use lists::{DisplayChanged, display_name, displays_back, named};
mod search;

pub use search::{MOST, THINGS, find, fitting, marks, nearly, options, shortcut, things, things_like};

use std::cell::OnceCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use crate::hub::Hub;
use crate::metrics::{
    Action, Call, Chart, DisplaysConnectedRow, InputDevicesRow, Kind, Metric, Offered, Reading, State, Unit, Value,
};
use crate::state::{AppState, Asks, Field, Lever, Span};
use crate::theme::Palette;

/// A titled block of a page.
pub struct Section {
    pub title: &'static str,
    pub items: &'static [Item],
}

pub enum Item {
    /// A setting, or a reading when atmosd can't change it.
    Set(Metric, &'static str, &'static str),
    /// A reading with the buttons that change it, each there while it would do something.
    With(Metric, &'static str, &'static str, &'static [(While, Run)]),
    Run(Run),
    List(List),
    /// Opens another page.
    Link(Hub),
    Note(&'static str),
    /// How a metric went over time.
    Chart(Metric, &'static str),
    /// Something with a drawing of its own, and the metrics it shows.
    Draw(Drawing, &'static [Metric]),
}

/// What a reading has to say for a button to be there.
#[derive(Clone, Copy)]
pub enum While {
    Always,
    Is(bool),
    Says(&'static str),
}

impl While {
    /// Without a value there is no telling, so what might help is there. What the machine doesn't
    /// have can't be changed.
    fn holds(self, now: &Reading) -> bool {
        match (self, now.values.get("")) {
            (While::Always, _) => true,
            (_, None) => matches!(now.state, State::Failed | State::Denied),
            (While::Is(on), Some(value)) => *value == Value::Flag(on),
            (While::Says(what), Some(value)) => *value == Value::Text(what.into()),
        }
    }
}

/// The buttons of an [`Item::With`] that are there with this reading.
pub fn offered(runs: &'static [(While, Run)], now: &Reading) -> impl Iterator<Item = &'static Run> {
    runs.iter().filter(move |(when, _)| when.holds(now)).map(|(_, run)| run)
}

/// A button for an action.
pub struct Run {
    pub action: Action,
    pub args: &'static [(&'static str, Arg)],
    pub label: &'static str,
    pub hint: &'static str,
    pub button: &'static str,
    /// Asked first. Empty when it just happens.
    pub confirm: &'static str,
    pub fields: &'static [Field],
    pub asks: Option<Asks>,
}

#[derive(Clone, Copy)]
pub enum Arg {
    Text(&'static str),
    Flag(bool),
}

pub struct List {
    /// The first is the table; the rows may need more. None when the window knows them itself.
    pub metrics: &'static [Metric],
    pub rows: fn(&AppState) -> Vec<Entry>,
    /// Said when there are no rows.
    pub none: &'static str,
    /// That is good news, not just an empty list.
    pub well: bool,
    /// It can be long, so it gets a field to search it.
    pub find: Option<&'static str>,
    /// What its rows are in the order of, and what else they can be, the heaviest first.
    pub orders: Option<[&'static str; 2]>,
    /// It has so many rows that they are made once for each reading, not each time it is drawn.
    /// They must say nothing but what is in its table.
    pub long: bool,
}

/// How many wallpapers show before the button for the rest.
pub const WALLPAPERS: usize = 6;

/// A list this long gets its search field.
pub const SEARCHED: usize = 10;

/// The rows of the last long list, the reading they were made from, and whether they are in the other
/// of its two orders.
pub type Made = (Rc<Reading>, Rc<Vec<Entry>>, bool);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Drawing {
    Vitals,
    /// Whether anything needs attention. It is always there, so that nothing moves once it is known.
    Wellness,
    Quick,
    Favorites,
    Threads,
    Memory,
    Span,
    Desktop,
    Themes,
    Wallpapers,
    Accents,
    Machine,
    /// How the displays sit beside each other, where there are several.
    Arrangement,
}

impl Drawing {
    /// What is chosen in it, what that is called, and the key of where that is.
    fn chooses(self) -> Option<(Metric, &'static str, &'static str)> {
        Some(match self {
            Drawing::Themes => (Metric::AppearanceTheme, "Theme", "themes"),
            Drawing::Wallpapers => (Metric::AppearanceWallpaper, "Wallpaper", "wallpapers"),
            Drawing::Accents => (Metric::AppearanceAccent, "Accent of apps", Metric::AppearanceAccent.name()),
            _ => return None,
        })
    }
}

const fn set(metric: Metric, label: &'static str, hint: &'static str) -> Item {
    Item::Set(metric, label, hint)
}

const fn with(metric: Metric, label: &'static str, hint: &'static str, runs: &'static [(While, Run)]) -> Item {
    Item::With(metric, label, hint, runs)
}

const fn run(action: Action, label: &'static str, hint: &'static str, button: &'static str) -> Run {
    Run { action, args: &[], label, hint, button, confirm: "", fields: &[], asks: None }
}

const fn list(metrics: &'static [Metric], rows: fn(&AppState) -> Vec<Entry>, none: &'static str) -> List {
    List { metrics, rows, none, well: false, find: None, orders: None, long: false }
}

impl Run {
    const fn args(mut self, args: &'static [(&'static str, Arg)]) -> Run {
        self.args = args;
        self
    }

    const fn confirm(mut self, question: &'static str) -> Run {
        self.confirm = question;
        self
    }

    const fn fields(mut self, fields: &'static [Field]) -> Run {
        self.fields = fields;
        self
    }

    const fn file(mut self, asks: Asks) -> Run {
        self.asks = Some(asks);
        self
    }

    const fn item(self) -> Item {
        Item::Run(self)
    }

    pub fn call(&self) -> Call {
        self.args.iter().fold(Call::new(self.action), |call, (name, arg)| match arg {
            Arg::Text(text) => call.with(name, *text),
            Arg::Flag(on) => call.with(name, *on),
        })
    }

    pub fn button(&self) -> Button {
        Button {
            label: self.button.into(),
            does: Does::Run(self.call()),
            confirm: (!self.confirm.is_empty()).then(|| self.confirm.into()),
            // Its row already says what it does, as in "Remove the fingerprint".
            title: Some(if self.confirm.is_empty() { self.label.into() } else { format!("{}?", self.label) }),
            fields: self.fields.to_vec(),
            asks: self.asks,
            // As in a list, what has to be confirmed takes something away.
            danger: !self.confirm.is_empty(),
        }
    }
}

impl List {
    const fn find(mut self, what: &'static str) -> List {
        self.find = Some(what);
        self
    }

    const fn well(mut self) -> List {
        self.well = true;
        self
    }

    const fn orders(mut self, usual: &'static str, other: &'static str) -> List {
        self.orders = Some([usual, other]);
        self
    }

    const fn long(mut self) -> List {
        self.long = true;
        self
    }

    const fn item(self) -> Item {
        Item::List(self)
    }

    pub fn table(&self) -> Option<Metric> {
        self.metrics.first().copied()
    }

    /// Its rows as they are now, told apart.
    pub fn entries(&self, s: &AppState) -> Rc<Vec<Entry>> {
        let turned = self.table().is_some_and(|table| s.turned.contains(&table));
        let make = || {
            let mut all = (self.rows)(s);
            tell_apart(&mut all);
            if turned && all.len() > SEARCHED {
                all.sort_by(|a, b| b.weight.total_cmp(&a.weight));
            }
            Rc::new(all)
        };
        let Some(reading) = self.table().filter(|_| self.long).and_then(|table| s.metrics.held(table)) else {
            return make();
        };
        let mut made = s.made.borrow_mut();
        match &*made {
            Some((from, all, was)) if Rc::ptr_eq(from, reading) && *was == turned => all.clone(),
            _ => made.insert((reading.clone(), make(), turned)).1.clone(),
        }
    }
}

impl Item {
    /// What tells it apart on its page, and names its element.
    pub fn key(&self) -> String {
        match self {
            Item::Set(metric, ..) | Item::With(metric, ..) => metric.name().into(),
            Item::Run(run) => run.call().key(),
            Item::List(list) => format!("list {}", list.table().map_or("own", Metric::name)),
            Item::Link(hub) => format!("open-{}", hub.slug()),
            Item::Note(text) => format!("note {}", text.chars().take(24).collect::<String>()),
            Item::Chart(metric, _) => format!("chart {}", metric.name()),
            Item::Draw(drawing, _) => format!("draw {drawing:?}"),
        }
    }

    /// The list that it is, if its rows may change places from one reading to the next. Long ones
    /// are in the order of their names.
    pub fn reorders(&self) -> Option<&List> {
        if let Item::List(list) = self { Some(list).filter(|list| !list.long && list.table().is_some()) } else { None }
    }

    /// The metrics it shows.
    pub fn metrics(&self) -> &[Metric] {
        match self {
            Item::Set(metric, ..) | Item::With(metric, ..) | Item::Chart(metric, _) => std::slice::from_ref(metric),
            Item::List(list) => list.metrics,
            Item::Draw(_, metrics) => metrics,
            Item::Run(_) | Item::Link(_) | Item::Note(_) => &[],
        }
    }

    /// The buttons it can have.
    pub fn runs(&self) -> Vec<&Run> {
        match self {
            Item::Run(run) => vec![run],
            Item::With(.., runs) => runs.iter().map(|(_, run)| run).collect(),
            _ => Vec::new(),
        }
    }

    /// Drawn on the page itself, not as a row of a card.
    pub fn free(&self) -> bool {
        matches!(self, Item::Draw(..) | Item::Chart(..))
    }
}

/// The sections of a page.
pub fn of(hub: Hub) -> &'static [Section] {
    hubs::of(hub)
}

/// What the window itself needs on every page: its colors, how large it is, how it moves, changes
/// on trial, and what needs attention.
const ALWAYS: [Metric; 7] = [
    Metric::AppearanceColors,
    Metric::AppearanceTextSize,
    Metric::AccessibilityReduceMotion,
    Metric::AccessibilityHighContrast,
    Metric::AtmosTrials,
    Metric::DiagnosticsProblems,
    // The menu of the service has its switch.
    Metric::HistoryCollecting,
];

/// How many things need attention. What can't be read on the open page is told there, and is no
/// problem any more once another page is open: it has the name of a metric, which is one word.
pub fn troubles(s: &AppState) -> usize {
    let all = s.metrics.table::<crate::metrics::DiagnosticsProblemsRow>();
    all.iter().filter(|r| r.name.contains(' ') && !s.prefs.ignores(&problem_key(&r.name, &r.reason))).count()
}

/// That so many things need attention, in words.
pub fn need_attention(troubles: usize) -> String {
    format!("{troubles} {} attention", if troubles == 1 { "thing needs" } else { "things need" })
}

/// How the machine is, for a page that sums it up: whether something needs attention, or None while
/// that isn't known, what to say, and more about it.
pub fn wellness(s: &AppState) -> (Option<bool>, String, String) {
    let now = s.metrics.get(Metric::DiagnosticsProblems);
    match (now.state, &now.reason) {
        (State::Ok | State::Stale, _) => {}
        (State::Pending, _) if s.alone() => {
            return (None, "Problems can't be looked for".into(), "Not connected".into());
        }
        (State::Pending, _) => return (None, "Looking for problems".into(), WATCHED.into()),
        (_, reason) => {
            let why = reason.as_deref().unwrap_or("atmosd gave no reason");
            return (None, "Problems can't be looked for".into(), crate::ui::kit::sentence(why));
        }
    }
    let (alert, quiet): (Vec<_>, Vec<_>) =
        lists::problems(s).into_iter().filter(|e| e.key.contains(' ')).partition(|e| e.alert);
    let named = few(&alert.iter().map(|e| e.title.as_str()).collect::<Vec<_>>());
    match (alert.len(), quiet.len()) {
        (0, 0) => (Some(false), "Nothing needs attention".into(), WATCHED.into()),
        (0, n) => (Some(false), "Nothing needs attention".into(), format!("{n} ignored")),
        (n, _) => (Some(true), need_attention(n), named),
    }
}

/// Names in one line: all of three, or else the first two and how many there are besides.
pub fn few(names: &[impl AsRef<str>]) -> String {
    let first = |n: usize| names.iter().take(n).map(AsRef::as_ref).collect::<Vec<_>>().join(", ");
    match names.len() {
        n @ 0..=3 => first(n),
        n => format!("{}, and {} more", first(2), n - 2),
    }
}

const WATCHED: &str = "Disks, drives, services, and Hyprland's configuration";

/// What a problem is ignored by. Something else that is wrong with the same thing is another one,
/// and so is a disk with next to nothing left, which was only getting full before.
pub fn problem_key(name: &str, reason: &str) -> String {
    // Its complaints are numbered as they come.
    let name = name.strip_prefix("Hyprland ").map_or(name, |_| "Hyprland");
    match reason.strip_suffix(" % full").and_then(|used| used.parse::<f64>().ok()) {
        Some(used) if used >= 99.0 => format!("{name}: full to the brim"),
        Some(_) => format!("{name}: full"),
        None => format!("{name}: {reason}"),
    }
}

/// What to do first, for a setting that has no effect as others are now.
pub fn waits_for(s: &AppState, metric: Metric) -> Option<&'static str> {
    let upright = || s.metrics.text(Metric::BarPosition).map(|at| matches!(at, "left" | "right"));
    match metric {
        Metric::WindowsBlurSize if s.metrics.flag(Metric::WindowsBlur) == Some(false) => {
            Some("Turn on Blur to change this.")
        }
        Metric::IdleScreensaver if s.metrics.flag(Metric::IdleScreensaverEnabled) == Some(false) => {
            Some("Turn on Screensaver to change this.")
        }
        Metric::BarHeight if upright() == Some(true) => Some("For a bar at the top or bottom."),
        Metric::BarWidth if upright() == Some(false) => Some("For a bar at the left or right."),
        _ => None,
    }
}

/// What this machine doesn't have, for a setting that is there all the same. It says so only once
/// that is known for sure.
pub fn lacks(s: &AppState, metric: Metric) -> Option<&'static str> {
    use Metric as M;
    let touchpad = matches!(
        metric,
        M::InputTouchpadNaturalScroll | M::InputTapToClick | M::InputDisableWhileTyping | M::InputTouchpadScrollFactor
    );
    let none = || {
        // An old list will do, or all would move when atmosd goes.
        matches!(s.metrics.get(M::InputDevices).state, State::Ok | State::Stale)
            && !s.metrics.table::<InputDevicesRow>().iter().any(|device| device.kind == "Touchpad")
    };
    (touchpad && none()).then_some("no touchpad")
}

/// Whether a setting is in a list instead, for each of several that have it.
pub fn is_apart(s: &AppState, metric: Metric) -> bool {
    if metric != Metric::DisplaysBrightness {
        return false;
    }
    if s.metrics.get(Metric::DisplaysConnected).state == State::Pending {
        return had_several_displays(s);
    }
    s.metrics.table::<DisplaysConnectedRow>().iter().filter(|r| r.on).count() > 1
}

/// Whether there were several displays the last time, for the room that their page keeps for them.
pub fn had_several_displays(s: &AppState) -> bool {
    let key = crate::ui::page::room_key(Hub::Displays, "list displays.connected");
    s.prefs.lists.get(&key).is_some_and(|room| room.rows > 1)
}

/// Why the value of a level isn't what counts now, which its row says in place of what it is for.
pub fn moot(s: &AppState, metric: Metric) -> Option<&'static str> {
    let fixed = matches!(metric, Metric::TweaksDirtyRatio | Metric::TweaksDirtyBackground)
        && s.metrics.number(metric) == Some(0.0);
    too_late(s, metric).or(fixed.then_some("A fixed size now. Moving this makes it a share of memory."))
}

/// Why something never happens, for a time after which something else has long ended the wait:
/// Omarchy shows no screensaver on a locked screen.
fn too_late(s: &AppState, metric: Metric) -> Option<&'static str> {
    // Zero is never.
    let time = |of| s.metrics.number(of).filter(|v| *v > 0.0);
    let own = time(metric)?;
    let before = |other| time(other).is_some_and(|v| v < own);
    match metric {
        Metric::IdleScreensaver if before(Metric::IdleLock) => Some("Never shows, as the screen locks before."),
        Metric::IdleScreensaver if before(Metric::IdleSuspend) => Some("Never shows, as the machine suspends before."),
        Metric::IdleDim if before(Metric::IdleSuspend) => Some("Never dims, as the machine suspends before."),
        _ => None,
    }
}

/// Why a level has no effect as others are now, though it can be set for later. This is for who can't
/// see that its slider is gray: on the page the reason is right beside it.
pub fn rests(s: &AppState, metric: Metric) -> Option<&'static str> {
    let on = |other| s.metrics.flag(other) == Some(true);
    match metric {
        Metric::AudioVolume if on(Metric::AudioMuted) => Some("Muted."),
        Metric::AudioMicrophoneVolume if on(Metric::AudioMicrophoneMuted) => Some("Muted."),
        Metric::IdleDim | Metric::IdleScreensaver | Metric::IdleLock | Metric::IdleSuspend
            if on(Metric::IdleStayAwake) =>
        {
            Some("Not while Stay awake is on.")
        }
        // This one the page tells.
        _ => moot(s, metric).map(|_| ""),
    }
}

/// What to do first, for an action that can only fail as things are now.
pub fn action_waits_for(s: &AppState, action: Action) -> Option<&'static str> {
    let off = |radio| s.metrics.flag(radio) == Some(false);
    let on = |mute| s.metrics.flag(mute) == Some(true);
    let silent = |volume| s.metrics.number(volume) == Some(0.0);
    // It is there in all other cases, as far as anyone knows.
    let without = |radio| s.metrics.get(radio).reason.as_deref().is_some_and(|why| why.ends_with(" adapter"));
    match action {
        Action::NetworkWifiScan | Action::NetworkWifiJoin if without(Metric::NetworkWifi) => {
            Some("Needs a Wi-Fi adapter.")
        }
        Action::BluetoothScan | Action::BluetoothPair | Action::BluetoothConnect
            if without(Metric::BluetoothPowered) =>
        {
            Some("Needs a Bluetooth adapter.")
        }
        Action::NetworkWifiScan | Action::NetworkWifiJoin if off(Metric::NetworkWifi) => Some("Turn on Wi-Fi first."),
        Action::BluetoothScan | Action::BluetoothPair | Action::BluetoothConnect if off(Metric::BluetoothPowered) => {
            Some("Turn on Bluetooth first.")
        }
        Action::AudioTestMicrophone if on(Metric::AudioMicrophoneMuted) => Some("Turn off Mute microphone first."),
        Action::AudioTestMicrophone if silent(Metric::AudioMicrophoneVolume) => {
            Some("Turn up Microphone volume first.")
        }
        // Not the switch right above it, which is off.
        Action::AudioTestMicrophone if on(Metric::AudioMuted) => Some("Turn off Mute under Output first."),
        Action::AudioTestMicrophone if silent(Metric::AudioVolume) => Some("Turn up Volume under Output first."),
        Action::AudioTest if on(Metric::AudioMuted) => Some("Turn off Mute first."),
        Action::AudioTest if silent(Metric::AudioVolume) => Some("Turn up Volume first."),
        // The desktop has one command for both, which would end it.
        Action::CaptureRecord if s.metrics.flag(Metric::CaptureRecording) == Some(true) => {
            Some("Stop the running recording first.")
        }
        _ => None,
    }
}

/// Why a table can have no rows now, whatever there is.
pub fn none_as(s: &AppState, table: Metric) -> Option<&'static str> {
    let off = |radio| s.metrics.flag(radio) == Some(false);
    match table {
        Metric::NetworkWifiNetworks if off(Metric::NetworkWifi) => Some("Wi-Fi is off"),
        Metric::BluetoothNearby if off(Metric::BluetoothPowered) => Some("Bluetooth is off"),
        _ => None,
    }
}

/// The metrics to read while a page is open.
pub fn metrics(hub: Hub) -> Vec<Metric> {
    let shown = of(hub).iter().flat_map(|s| s.items).flat_map(|item| item.metrics().iter().copied());
    let mut all: Vec<_> = ALWAYS.into_iter().chain(shown).collect();
    all.sort_unstable();
    all.dedup();
    all
}

/// The charts of a page over a time span.
pub fn charts(hub: Hub, span: Span) -> Vec<Chart> {
    let (span_ms, points) = span.steps();
    let charted = of(hub).iter().flat_map(|s| s.items).filter_map(|item| match item {
        Item::Chart(metric, _) => Some(Chart { metric: *metric, span_ms, points }),
        _ => None,
    });
    charted.collect()
}

// Rows of a list

/// One row of a list, whatever the list is of.
#[derive(Clone, Default)]
pub struct Entry {
    /// What tells it apart in its list.
    pub key: String,
    pub title: String,
    /// What else its controls are called by, where others of its list have the same title.
    pub apart: String,
    pub detail: String,
    /// The part of the detail that is a command, to set it apart.
    pub code: &'static str,
    pub value: String,
    /// Whether the value is a version. Some look like an address: `7.1.2.36`.
    pub versioned: bool,
    /// How much room or memory it takes, in a column of its own after the value. Empty if only this
    /// one doesn't say.
    pub amount: Option<String>,
    /// Shortcuts that do it, any one of them, each written like "Super + Shift + Q".
    pub keys: Vec<String>,
    pub mark: Option<Mark>,
    /// All of what the value says in short, for whoever points at it.
    pub exact: String,
    /// What it goes by in the other order of its list.
    pub weight: f64,
    /// The detail or value is a problem.
    pub alert: bool,
    /// How full something is, from 0 to 1.
    pub level: Option<f64>,
    /// A switch: what it is for, whether it is on, and what flips it.
    pub switch: Option<(&'static str, bool, Call)>,
    pub picks: Vec<Pick>,
    pub slide: Option<Slide>,
    pub buttons: Vec<Button>,
    /// Where to look at it or do something about it, and what to search for there.
    pub leads: Option<(Found, String)>,
    /// More that it says the outcome of, by what is done to it: a button may be gone by the time that what
    /// it did has failed.
    pub tells: Option<(Call, &'static [Action])>,
    /// Everything it is searched by, in lower case, once it has been. Lists that stay from one
    /// frame to the next are searched in each of them.
    sought: OnceCell<String>,
}

/// What an entry is known by before its name is read.
#[derive(Clone, PartialEq, Debug)]
pub enum Mark {
    /// An app, by the file with its icon, or nothing if it has none.
    App(String),
    /// A device, by the word that atmosd has for its kind, or nothing if it doesn't say.
    Device(String),
    /// A Wi-Fi network, by how strong it is.
    Wifi(Strength),
    /// Something of a page.
    Page(Hub),
    /// A program that others can reach, over the network or only on this machine.
    Reach { open: bool },
}

/// How well a Wi-Fi network is heard.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Strength {
    Weak,
    Fair,
    Strong,
}

impl Strength {
    pub fn of(percent: f64) -> Strength {
        match percent {
            p if p >= 70.0 => Strength::Strong,
            p if p >= 40.0 => Strength::Fair,
            _ => Strength::Weak,
        }
    }

    pub fn word(self) -> &'static str {
        match self {
            Strength::Weak => "Weak",
            Strength::Fair => "Fair",
            Strength::Strong => "Strong",
        }
    }
}

/// Whether the entries of a table have marks.
pub fn marked(table: Metric) -> bool {
    use Metric as M;
    matches!(
        table,
        M::AppsInstalled
            | M::AtmosChanges
            | M::AppsStartup
            | M::BluetoothDevices
            | M::BluetoothNearby
            | M::DiagnosticsProblems
            | M::DisksDrives
            | M::InputDevices
            | M::NetworkListening
            | M::NetworkWifiNetworks
            | M::SystemProcesses
    )
}

/// A slider in the card of an entry.
#[derive(Clone, Debug)]
pub struct Slide {
    pub label: &'static str,
    pub lever: Lever,
    /// None while it isn't known, or if it can't be.
    pub value: Option<f64>,
    /// Said when it can't be.
    pub none: &'static str,
}

/// A picker whose options run an action.
#[derive(Clone)]
pub struct Pick {
    pub label: &'static str,
    pub now: String,
    pub options: Vec<Offered>,
    pub choose: Rc<dyn Fn(&str) -> Call>,
    /// Whether Ctrl+Z takes it back. What is on trial first has a way back of its own.
    pub goes_back: bool,
}

#[derive(Clone)]
pub struct Button {
    pub label: String,
    pub does: Does,
    /// Asked first.
    pub confirm: Option<String>,
    /// What its dialog is called, when it isn't the label and what the button belongs to.
    pub title: Option<String>,
    /// What it needs to know.
    pub fields: Vec<Field>,
    /// A file to choose first.
    pub asks: Option<Asks>,
    /// It takes something away.
    pub danger: bool,
}

#[derive(Clone)]
pub enum Does {
    Run(Call),
    Set(Metric, Value),
    /// Asks for a new text.
    Edit(Metric),
    /// Counts a problem no more, or again.
    Ignore(String),
    /// Copies this, to use it elsewhere.
    Copy(&'static str),
}

impl Button {
    fn run(label: &str, call: Call) -> Button {
        Button {
            label: label.into(),
            does: Does::Run(call),
            confirm: None,
            title: None,
            fields: Vec::new(),
            asks: None,
            danger: false,
        }
    }

    fn confirm(mut self, question: impl Into<String>) -> Button {
        self.confirm = Some(question.into());
        self.danger = true;
        self
    }

    fn field(mut self, field: Field) -> Button {
        self.fields.push(field);
        self
    }

    /// Where its progress is found in [`crate::metrics::Feed::work`].
    pub fn key(&self) -> String {
        match &self.does {
            Does::Run(call) => call.key(),
            Does::Set(metric, _) | Does::Edit(metric) => metric.name().into(),
            Does::Ignore(problem) => format!("ignore {problem}"),
            Does::Copy(what) => format!("copy {what}"),
        }
    }
}

impl Entry {
    /// Whether its row has anything that takes the focus.
    pub fn pressable(&self) -> bool {
        self.switch.is_some() || !self.picks.is_empty() || !self.buttons.is_empty() || self.leads.is_some()
    }

    fn new(key: impl Into<String>, title: impl Into<String>) -> Entry {
        Entry { key: key.into(), title: title.into(), ..Entry::default() }
    }

    fn version(self, version: impl Into<String>) -> Entry {
        Entry { versioned: true, ..self.value(version) }
    }

    fn detail(mut self, detail: impl Into<String>) -> Entry {
        self.detail = detail.into();
        self
    }

    fn value(mut self, value: impl Into<String>) -> Entry {
        self.value = value.into();
        self
    }

    fn amount(mut self, amount: impl Into<String>) -> Entry {
        self.amount = Some(amount.into());
        self
    }

    fn weight(mut self, weight: f64) -> Entry {
        self.weight = weight;
        self
    }

    fn mark(mut self, mark: Mark) -> Entry {
        self.mark = Some(mark);
        self
    }

    fn keys(mut self, keys: impl Into<String>) -> Entry {
        self.keys.push(keys.into());
        self
    }

    fn alert(mut self, alert: bool) -> Entry {
        self.alert = alert;
        self
    }

    fn switch(mut self, what: &'static str, on: bool, flip: Call) -> Entry {
        self.switch = Some((what, on, flip));
        self
    }

    fn button(mut self, button: Button) -> Entry {
        self.buttons.push(button);
        self
    }

    fn pick(mut self, pick: Pick) -> Entry {
        self.picks.push(pick);
        self
    }

    /// What it is called where its row isn't seen.
    pub fn name(&self) -> String {
        // Devices and programs may tell no name. The buttons must still say what they are for.
        let title = if self.title.trim().is_empty() { "No name" } else { self.title.as_str() };
        if self.apart.is_empty() { title.into() } else { format!("{title}, {}", self.apart) }
    }

    /// Whether it has every word of a lower-case query.
    pub fn matches(&self, query: &str) -> bool {
        query.is_empty() || query.split_whitespace().all(|word| self.sought().contains(word))
    }

    /// The same, but for a typo in some of them.
    pub fn nearly_matches(&self, query: &str) -> bool {
        nearly(self.sought(), query)
    }

    fn sought(&self) -> &str {
        self.sought.get_or_init(|| {
            let keys = self.keys.join(" ");
            // "Super + Q" is typed "super+q" too.
            let close = keys.replace(" + ", "+");
            let amount = self.amount.as_deref().unwrap_or_default();
            let said = [&self.title, &self.detail, &self.value, amount, &self.exact, &keys, &close];
            said.join(" ").to_lowercase()
        })
    }

    /// Where the progress of everything it can do is found.
    pub fn work_keys(&self) -> impl Iterator<Item = String> {
        let switch = self.switch.iter().map(|(_, _, call)| call.key());
        // Some options have an action of their own.
        let picks = self.picks.iter().flat_map(|pick| {
            let mut keys: Vec<_> = pick.options.iter().map(|option| (pick.choose)(&option.value).key()).collect();
            keys.dedup();
            keys
        });
        let slide = self.slide.iter().map(|slide| slide.lever.call(0.0).key());
        let told = self
            .tells
            .iter()
            .flat_map(|(call, all)| all.iter().map(|&action| Call { action, args: call.args.clone() }.key()));
        told.chain(switch).chain(picks).chain(slide).chain(self.buttons.iter().map(Button::key))
    }
}

/// Tells entries with the same title apart: by what only some of them have in their detail, like
/// the number of a process, or else by their place among them.
pub fn tell_apart(all: &mut [Entry]) {
    let mut same: HashMap<&str, Vec<usize>> = HashMap::new();
    for (i, entry) in all.iter().enumerate() {
        same.entry(entry.title.trim()).or_default().push(i);
    }
    let same: Vec<_> = same.into_values().filter(|same| same.len() > 1).collect();
    for same in same {
        let parts = |i: usize| all[i].detail.split(" · ");
        let shared = parts(same[0]).filter(|part| same.iter().all(|&i| parts(i).any(|p| p == *part)));
        let shared: Vec<&str> = shared.collect();
        let own = |&i: &usize| parts(i).filter(|part| !shared.contains(part)).collect::<Vec<_>>().join(", ");
        let mut apart: Vec<String> = same.iter().map(own).collect();
        let different: HashSet<&String> = apart.iter().filter(|own| !own.is_empty()).collect();
        if different.len() < same.len() {
            apart = (1..=same.len()).map(|n| format!("{n} of {}", same.len())).collect();
        }
        for (i, apart) in same.into_iter().zip(apart) {
            all[i].apart = apart;
        }
    }
}

// Words

/// Whether a value is often needed outside this window, in a terminal or in a report.
pub fn is_of_use_elsewhere(metric: Metric) -> bool {
    use Metric as M;
    matches!(
        metric,
        M::NetworkAddress
            | M::NetworkGateway
            | M::NetworkDnsServers
            | M::HardwareProcessor
            | M::HardwareMainboard
            | M::HardwareBios
            | M::SystemOmarchy
            | M::SystemKernel
            | M::AccountsUser
    )
}

/// A setting's value as its page writes it.
pub fn write(metric: Metric, value: &Value) -> String {
    match (metric, value) {
        (Metric::IdleDim | Metric::IdleLock | Metric::IdleScreensaver | Metric::IdleSuspend, Value::Number(0.0)) => {
            "Never".into()
        }
        // The kernel has none of the two as a share while it is a number of bytes.
        (Metric::TweaksDirtyRatio | Metric::TweaksDirtyBackground, Value::Number(0.0)) => "Fixed".into(),
        (Metric::WindowsInactiveOpacity, Value::Number(v)) => Unit::Percent.format(v * 100.0),
        (
            Metric::AccessibilityZoom | Metric::InputScrollFactor | Metric::InputTouchpadScrollFactor,
            Value::Number(v),
        ) => {
            format!("{}×", (v * 100.0).round() / 100.0)
        }
        // As `uptime` has it, and as wide with every reading.
        (Metric::SystemLoad, Value::Number(v)) => format!("{v:.2}"),
        // Adding zero turns -0 into 0.
        (Metric::InputSensitivity, Value::Number(v)) => {
            format!("{:.2}", (v * 100.0).round() / 100.0 + 0.0)
        }
        // There is a button beside it.
        (Metric::SystemRestartNeeded, Value::Text(why)) if why == "Yes, the kernel was updated" => {
            "Kernel updated".into()
        }
        // "Set up" is what the button beside "Not set up" says.
        (Metric::SecurityFingerprint | Metric::SecurityKey, Value::Text(text)) if text == "Set up" => "Ready".into(),
        (Metric::AccountsPicture, Value::Text(path)) => crate::paths::short(path),
        (_, Value::Text(path)) if is_folder(metric) => crate::paths::short(path),
        (Metric::SystemChannel, Value::Text(name)) if name == "rc" => "Release candidate".into(),
        (Metric::SystemChannel, Value::Text(name)) => titled(name),
        (_, Value::Text(text)) if metric.options().is_some() => option_label(metric, text),
        _ => metric.format(value),
    }
}

/// What the row of a setting says below its name.
pub fn hint(metric: Metric) -> &'static str {
    let items = Hub::ALL.iter().flat_map(|&hub| of(hub)).flat_map(|section| section.items);
    let hint = |item: &'static Item| match item {
        Item::Set(of, _, hint) if *of == metric => Some(*hint),
        _ => None,
    };
    items.filter_map(hint).next().unwrap_or_default()
}

/// Whether its text is where a folder is, which nobody should have to type.
pub fn is_folder(metric: Metric) -> bool {
    matches!(metric, Metric::CaptureScreenshotFolder | Metric::CaptureRecordingFolder)
}

/// The name of an option that is always the same.
pub fn option_label(metric: Metric, value: &str) -> String {
    match (metric, value) {
        (Metric::PowerProfile, "power-saver") => "Saver".into(),
        (Metric::InputCapsLock, "omarchy") => "Compose, Shift for caps".into(),
        (Metric::InputCapsLock, "caps") => "Caps Lock".into(),
        (Metric::InputCapsLock, "escape") => "Escape".into(),
        (Metric::InputCapsLock, "ctrl") => "Control".into(),
        (Metric::WindowsCorners, "theme") => "As the theme".into(),
        (Metric::BarBackground, "none") => "Clear".into(),
        (Metric::BarBackground, "opaque") => "Solid".into(),
        (Metric::CaptureScreenshotFormat, "webp") => "WebP".into(),
        (Metric::CaptureRecordingFormat, "webm") => "WebM".into(),
        (Metric::CaptureScreenshotFormat | Metric::CaptureRecordingFormat, _) => value.to_uppercase(),
        _ => titled(value),
    }
}

/// `power-saver` as `Power saver`.
fn titled(slug: &str) -> String {
    capital(&slug.replace(['-', '_'], " "))
}

/// Why something isn't there. Most reasons say it all: "No battery", "Night light is off". What names a
/// program or a file is about how it was looked for, and doesn't.
pub fn absent(reason: &str) -> String {
    let within = ["atmosd", "no such file", "is not installed", "is not running"];
    if within.iter().any(|part| reason.contains(part)) {
        return format!("Not available: {reason}");
    }
    capital(reason)
}

/// Words with a capital in front.
fn capital(words: &str) -> String {
    let mut letters = words.chars();
    letters.next().map_or_else(String::new, |first| first.to_uppercase().chain(letters).collect())
}

/// A value as atmosd's log writes it, or None when it isn't one of this metric.
pub(crate) fn logged(metric: Metric, text: &str) -> Option<Value> {
    match metric.kind() {
        Kind::Toggle => text.parse().ok().map(Value::Flag),
        Kind::Level | Kind::Timeseries => text.parse().ok().map(Value::Number),
        Kind::Choice | Kind::Text | Kind::Fact => Some(Value::Text(text.into())),
        Kind::Table => None,
    }
}

/// The page of an action that atmosd logs, and what was done there.
pub(crate) fn deed(action: Action) -> Option<(Hub, &'static str)> {
    use Action as A;
    Some(match action {
        A::AccountsSetPicture => (Hub::Accounts, "Picture"),
        A::AgentsConnect => (Hub::Agentic, "Connected"),
        A::AppearanceAddWallpaper => (Hub::Appearance, "Wallpaper added"),
        A::AppearanceRemoveWallpaper => (Hub::Appearance, "Wallpaper removed"),
        A::AppsSetStartup => (Hub::Applications, "Starts at login"),
        A::BluetoothForget => (Hub::Bluetooth, "Forgotten"),
        A::BluetoothPair => (Hub::Bluetooth, "Paired"),
        A::DisplaysArrange => (Hub::Displays, "Arrangement"),
        A::DisplaysSetBrightness => (Hub::Displays, "Brightness"),
        A::DisplaysSetMode => (Hub::Displays, "Resolution"),
        A::DisplaysSetRotation => (Hub::Displays, "Rotation"),
        A::DisplaysSetScale => (Hub::Displays, "Scale"),
        A::EnvironmentRemove => (Hub::Environment, "Removed"),
        A::EnvironmentSet => (Hub::Environment, "Set"),
        A::HooksSet => (Hub::Hooks, "Switched"),
        A::NetworkWifiForget => (Hub::Network, "Forgotten"),
        A::NetworkWifiJoin => (Hub::Network, "Joined"),
        A::ProfilesRemove => (Hub::Profiles, "Removed"),
        A::ProfilesSave => (Hub::Profiles, "Saved"),
        A::ProfilesUpdate => (Hub::Profiles, "Updated"),
        A::ProfilesUse => (Hub::Profiles, "Used"),
        A::ServicesDisable => (Hub::Services, "Switched off"),
        A::ServicesEnable => (Hub::Services, "Switched on"),
        A::ServicesStart => (Hub::Services, "Started"),
        A::ServicesStop => (Hub::Services, "Stopped"),
        A::WorkspacesAssign => (Hub::Workspaces, "Assigned"),
        A::WorkspacesRelease => (Hub::Workspaces, "Released"),
        _ => return None,
    })
}

/// What the pages call a setting or an action, by its name, after the page it is on: a width alone
/// could be anything's.
pub(crate) fn label(name: &str) -> Option<String> {
    if let Some((hub, what)) = Action::from_name(name).and_then(deed) {
        return Some(format!("{}: {what}", hub.label()));
    }
    let all = Hub::ALL.iter().filter(|&&hub| hub != Hub::Home).flat_map(|&hub| of(hub).iter().map(move |s| (hub, s)));
    all.flat_map(|(hub, s)| s.items.iter().map(move |item| (hub, item))).find_map(|(hub, item)| match item {
        Item::Set(metric, label, _) | Item::With(metric, label, ..) if metric.name() == name => {
            Some(format!("{}: {label}", hub.label()))
        }
        Item::Draw(drawing, _) => {
            let (_, label, _) = drawing.chooses().filter(|(metric, ..)| metric.name() == name)?;
            Some(format!("{}: {label}", hub.label()))
        }
        _ => {
            let runs = item.runs();
            let run = runs.iter().find(|run| run.action.name() == name)?;
            Some(format!("{}: {}", hub.label(), run.label))
        }
    })
}

/// What the pages call something they only show: its chart, or else the section it is in.
pub fn shown_as(metric: Metric) -> Option<String> {
    let charted = |section: &Section| {
        section.items.iter().find_map(|item| match item {
            Item::Chart(of, label) if *of == metric => Some(*label),
            _ => None,
        })
    };
    let chart = of(Hub::Monitor).iter().find_map(charted).map(|label| (Hub::Monitor, label));
    let (hub, name) = chart.or_else(|| home_of(metric).map(|home| (home.hub, home.section)))?;
    // A section may be called like its page.
    Some(if name == hub.label() { name.into() } else { format!("{}: {name}", hub.label()) })
}

// Search

/// A page or a setting that search found.
#[derive(Clone, PartialEq, Debug)]
pub struct Found {
    pub hub: Hub,
    /// The setting's place on the page. None is the page itself.
    pub key: Option<String>,
    pub label: &'static str,
    /// The title of its section, if it has one.
    pub section: &'static str,
    /// What it is in the list with that key, when it isn't all of the list.
    pub thing: Option<Thing>,
}

impl Found {
    /// What has to be read before it is there. For what is drawn that is all of the page.
    pub fn metrics(&self) -> Vec<Metric> {
        let mut items = of(self.hub).iter().flat_map(|section| section.items);
        let item = items.find(|item| self.key.as_ref().is_some_and(|key| item.key() == *key));
        item.map_or_else(|| metrics(self.hub), |item| item.metrics().to_vec())
    }
}

/// Something of this machine that has a name, such as a device or an app.
#[derive(Clone, PartialEq, Debug)]
pub struct Thing {
    /// The key of its row or card on the page.
    pub place: String,
    pub name: String,
    pub look: Look,
}

/// What a thing is known by beside its name.
#[derive(Clone, PartialEq, Debug)]
pub enum Look {
    /// The icon of its page.
    Page,
    /// An app, by the file with its icon.
    App(String),
    /// A theme, by its colors.
    Theme(Palette),
}

/// What the setting or button with this key is called on its page, and the key of the row it is
/// in. None for what is in a list.
pub fn place_of(hub: Hub, key: &str) -> Option<(&'static str, String)> {
    of(hub).iter().flat_map(|section| section.items).find_map(|item| match item {
        Item::Set(metric, label, _) | Item::With(metric, label, ..) if metric.name() == key => {
            Some((*label, item.key()))
        }
        Item::Draw(drawing, _) => {
            let (_, label, place) = drawing.chooses().filter(|(metric, ..)| metric.name() == key)?;
            Some((label, place.into()))
        }
        _ => item.runs().into_iter().find(|run| run.call().key() == key).map(|run| (run.label, item.key())),
    })
}

/// The key of a theme's card.
pub fn theme_place(slug: &str) -> String {
    format!("theme-{slug}")
}

/// The list with this key on a page.
pub fn list_of(hub: Hub, key: &str) -> Option<&'static List> {
    of(hub).iter().flat_map(|section| section.items).find_map(|item| match item {
        Item::List(list) if item.key() == key => Some(list),
        _ => None,
    })
}

/// Where a metric is at home: not on a page that sums up others, unless it is only there.
pub fn home_of(metric: Metric) -> Option<Found> {
    let sums_up = [Hub::Home, Hub::Sentinel, Hub::Favorites, Hub::Monitor, Hub::Diagnostics];
    let pages = Hub::ALL.iter().filter(|hub| !sums_up.contains(hub)).chain([&Hub::Monitor]);
    pages.copied().find_map(|hub| {
        of(hub).iter().find_map(|section| {
            let item = section.items.iter().find(|item| item.metrics().contains(&metric))?;
            let key = match item {
                // What is drawn has places of its own.
                Item::Draw(drawing, _) => drawing.chooses().map_or(item.key(), |(.., place)| place.into()),
                _ => item.key(),
            };
            Some(Found { hub, key: Some(key), label: hub.label(), section: section.title, thing: None })
        })
    })
}

impl Found {
    /// A page itself.
    pub fn page(hub: Hub) -> Found {
        Found { hub, key: None, label: hub.label(), section: "", thing: None }
    }

    /// What it is called.
    pub fn name(&self) -> &str {
        self.thing.as_ref().map_or(self.label, |thing| &thing.name)
    }

    /// The key of what is found on its page: the row, or for a list the section it fills.
    pub fn place(&self) -> Option<String> {
        let key = self.key.as_ref()?;
        if let Some(thing) = &self.thing {
            return Some(thing.place.clone());
        }
        let lists = |s: &Section| s.items.iter().any(|i| matches!(i, Item::List(_)) && i.key() == *key);
        Some(of(self.hub).iter().position(lists).map_or(key.clone(), |i| format!("section-{i}")))
    }

    /// The key of its row in the sidebar.
    pub fn row(&self) -> String {
        match &self.key {
            None => format!("nav-{}", self.hub.slug()),
            Some(key) => {
                let place = self.thing.as_ref().map_or(key, |thing| &thing.place);
                format!("found-{}-{}", self.hub.slug(), crate::ui::kit::safe(place))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;

    fn items() -> impl Iterator<Item = (Hub, &'static Item)> {
        Hub::ALL.iter().flat_map(|&hub| of(hub).iter().flat_map(move |s| s.items.iter().map(move |i| (hub, i))))
    }

    /// What atmosd offers but no page has would be work for nobody.
    /// The ways to other pages are in one place on every page: together, and last.
    #[test]
    fn links_are_at_the_end() {
        for &hub in Hub::ALL {
            let sections = of(hub);
            for (i, section) in sections.iter().enumerate() {
                let links = section.items.iter().filter(|item| matches!(item, Item::Link(_))).count();
                let related = section.title == "Related";
                assert_eq!(links, if related { section.items.len() } else { 0 }, "{hub:?}, {}", section.title);
                assert!(!related || i + 1 == sections.len(), "{hub:?}: Related is not last");
            }
        }
    }

    /// The rows of a list come and go, and a button below them would go with them, or be far down.
    #[test]
    fn a_button_stands_above_its_list() {
        // For what isn't in the list, and for a list that is as long as there are displays.
        let below = [Action::NetworkWifiJoin, Action::DisplaysIdentify];
        for &hub in Hub::ALL {
            for section in of(hub) {
                let rows = section.items.iter().skip_while(|item| !matches!(item, Item::List(_)));
                let runs = rows.filter_map(|item| if let Item::Run(run) = item { Some(run) } else { None });
                let late: Vec<_> = runs.filter(|run| !below.contains(&run.action)).map(|run| run.label).collect();
                assert!(late.is_empty(), "{hub:?}, {}: {late:?}", section.title);
            }
        }
    }

    #[test]
    fn everything_atmosd_offers_is_on_a_page() {
        let shown: BTreeSet<_> = Hub::ALL.iter().flat_map(|&hub| metrics(hub)).collect();
        let missing: Vec<_> = Metric::ALL.iter().filter(|m| !shown.contains(m)).map(|m| m.name()).collect();
        assert!(missing.is_empty(), "on no page: {missing:?}");
    }

    #[test]
    fn a_page_has_each_key_once() {
        for &hub in Hub::ALL {
            let mut seen = BTreeSet::new();
            for (_, item) in items().filter(|(of, _)| *of == hub) {
                assert!(seen.insert(item.key()), "{hub:?} has {} twice", item.key());
            }
            assert!(!seen.is_empty(), "{hub:?} is empty");
        }
    }

    #[test]
    fn buttons_give_what_their_actions_take() {
        for (hub, item) in items() {
            for run in item.runs() {
                check(&run.button(), &format!("{hub:?} {}", run.label));
            }
        }
    }

    /// Fails when a button leaves out an argument, or gives one its action doesn't take.
    pub fn check(button: &Button, place: &str) {
        named(&button.label, place);
        for field in &button.fields {
            named(field.label, place);
        }
        if let Some(question) = &button.confirm {
            told(question, place);
            let title = button.title.as_ref().unwrap_or(&button.label);
            assert!(title.starts_with(&*button.label), "{place}: “{}” doesn't answer “{title}”", button.label);
        }
        let Does::Run(call) = &button.does else {
            return;
        };
        let mut given: Vec<_> = call.args.iter().map(|(name, _)| *name).collect();
        given.extend(button.fields.iter().map(|f| f.name));
        given.extend(button.asks.map(|_| "file"));
        for (name, holds, needed) in call.action.takes() {
            assert!(!needed || given.contains(name), "{place}: {} needs {name}", call.action.name());
            if let Some((_, value)) = call.args.iter().find(|(had, _)| had == name) {
                assert_eq!(
                    (value.is_string(), value.is_boolean()),
                    (*holds == "text", *holds == "flag"),
                    "{place}: {name}"
                );
            }
        }
        for name in given {
            assert!(call.action.takes().iter().any(|(takes, ..)| *takes == name), "{place}: takes no {name}");
        }
    }

    /// What holds for every text: one kind of quotes, one word for one thing.
    fn written(text: &str, place: &str) {
        let first = text.trim_start_matches('`').chars().next();
        assert!(first.is_some_and(|c| c.is_uppercase() || c.is_numeric()), "{place}: “{text}” starts small");
        assert!(!text.contains('"'), "{place}: “{text}” has straight quotes");
        assert!(text.matches('`').count().is_multiple_of(2), "{place}: “{text}” leaves code open");
        assert!(!text.to_lowercase().contains("computer"), "{place}: “{text}” should say machine");
    }

    /// A label, a title, a button, or an empty state.
    fn named(text: &str, place: &str) {
        written(text, place);
        assert!(!text.ends_with(['.', ':', '!']), "{place}: “{text}” is a name, not a sentence");
    }

    /// A hint, a note, or a question's text.
    fn told(text: &str, place: &str) {
        written(text, place);
        assert!(text.ends_with('.'), "{place}: “{text}” has no full stop");
    }

    #[test]
    fn texts_are_written_alike() {
        let row = |label: &str, hint: &str, place: &str| {
            named(label, place);
            if !hint.is_empty() {
                told(hint, place);
                assert_ne!(hint.trim_end_matches('.').to_lowercase(), label.to_lowercase(), "{place}: said twice");
            }
        };
        for &hub in Hub::ALL {
            named(hub.label(), hub.slug());
            named(hub.description(), hub.slug());
            for section in of(hub).iter().filter(|section| !section.title.is_empty()) {
                named(section.title, hub.slug());
            }
        }
        for (hub, item) in items() {
            let place = format!("{hub:?} {}", item.key());
            match item {
                Item::Set(_, label, hint) | Item::With(_, label, hint, _) => row(label, hint, &place),
                Item::Chart(_, label) => named(label, &place),
                Item::Note(text) => told(text, &place),
                Item::List(list) => {
                    // Only the window's own shortcuts are never missing.
                    if list.table().is_some() {
                        named(list.none, &place);
                    }
                    if let Some(find) = list.find {
                        named(find, &place);
                    }
                }
                Item::Run(_) | Item::Link(_) | Item::Draw(..) => {}
            }
            for run in item.runs() {
                row(run.label, run.hint, &place);
            }
        }
    }

    #[test]
    fn a_button_is_found_in_the_row_it_is_in() {
        let place = place_of;
        let in_row = |name, row: &str| Some((name, row.to_string()));
        assert_eq!(place(Hub::Capture, "capture.stop"), in_row("Stop recording", "capture.recording"));
        assert_eq!(place(Hub::Profiles, "profiles.save"), in_row("Save the current settings", "profiles.save"));
        assert_eq!(place(Hub::Sound, "audio.volume"), in_row("Volume", "audio.volume"));
        assert_eq!(place(Hub::Sound, "capture.stop"), None);
        assert_eq!(label("security.remove_key").as_deref(), Some("Security: Remove the security key"));
    }

    #[test]
    fn values_are_written_for_people() {
        assert_eq!(write(Metric::IdleLock, &Value::Number(0.0)), "Never");
        assert_eq!(write(Metric::IdleLock, &Value::Number(300.0)), "5 min");
        assert_eq!(write(Metric::PowerProfile, &Value::Text("power-saver".into())), "Saver");
        assert_eq!(write(Metric::SystemChannel, &Value::Text("stable".into())), "Stable");
        assert_eq!(write(Metric::InputSensitivity, &Value::Number(-0.001)), "0.00");
        assert_eq!(write(Metric::WindowsInactiveOpacity, &Value::Number(0.95)), "95%");
        assert_eq!(logged(Metric::AudioMuted, "true"), Some(Value::Flag(true)));
        assert_eq!(logged(Metric::AudioVolume, "40"), Some(Value::Number(40.0)));
        assert_eq!(logged(Metric::AudioVolume, "loud"), None);
    }
}
