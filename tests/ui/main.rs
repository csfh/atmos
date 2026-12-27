//! Drives the window headlessly: pages, navigation, search, and that controls ask atmosd for the
//! right thing.

mod changes;
mod charts;
mod dialogs;
mod editing;
mod favorites;
mod focus;
mod layout;
mod lists;
mod look;
mod menus;
mod motion;
mod narrow;
mod overview;
mod pages;
mod readings;
mod search;
mod service;
mod sidebar;
mod sliders;
mod toasts;
mod trials;
mod window;

use rune::{ElementInfo, Env, Key, KeyEvent, Mods, Runtime};
use serde_json::{Value as Json, json};

use atmos::metrics::{Chosen, Metric, Reading, Refusal, State, Value};
use atmos::{AppState, Hub, view};

fn app(mut state: AppState, size: (f32, f32)) -> Runtime<AppState> {
    // The pointer comes from the corner to where a test first moves it.
    state.still.pointer_at.get_or_insert((0.0, 0.0));
    let mut rt = Runtime::new(state, view, size, Env::new(true, 1.0));
    settle(&mut rt);
    rt
}

/// A window that takes keys and polls atmosd, as the running one does.
fn live(s: AppState, size: (f32, f32)) -> Runtime<AppState> {
    let mut rt = app(s, size);
    rt.on_key = Some(atmos::ui::on_key);
    rt.poll = Some(atmos::live::poll);
    rt
}

fn settle(rt: &mut Runtime<AppState>) {
    for _ in 0..90 {
        rt.frame(1.0 / 60.0);
    }
}

/// A machine with two displays, on the page of `hub`.
fn with_another_display(hub: Hub) -> AppState {
    let mut s = machine(hub);
    let mut both = s.metrics.get(Metric::DisplaysConnected).clone();
    let mut second = both.rows[0].clone();
    second["name"] = json!("DP-9");
    both.rows.push(second);
    s.metrics.put(Metric::DisplaysConnected, both);
    s
}

/// Presses what has this key, or of "a row › Remove" the "Remove" in the menu of that row.
fn press(rt: &mut Runtime<AppState>, key: &str) {
    if let Some((row, does)) = key.split_once(" › ") {
        press(rt, &format!("{row} more"));
        let offers = rt.elements().into_iter().filter(|e| e.path.contains("/edit-menu/") && e.role == "menuitem");
        let offer = offers.filter(|e| e.label.as_deref() == Some(does)).find_map(|e| e.key);
        return press(rt, &offer.unwrap_or_else(|| panic!("no {key}")));
    }
    let (x, y) = rt.find(key).unwrap_or_else(|| panic!("no {key}"));
    press_at(rt, x, y);
}

/// Presses with the pointer at this place, and lets the window settle.
fn press_at(rt: &mut Runtime<AppState>, x: f32, y: f32) {
    rt.pointer_down(x, y);
    rt.frame(1.0 / 60.0);
    rt.pointer_up(x, y);
    settle(rt);
}

fn key(rt: &mut Runtime<AppState>, key: Key) {
    rt.key(KeyEvent { key, mods: Mods::default() });
    rt.frame(1.0 / 60.0);
}

fn write(rt: &mut Runtime<AppState>, text: &str) {
    for c in text.chars() {
        key(rt, Key::Text(c.into()));
    }
    settle(rt);
}

/// The backend's own made-up machine, with every reading atmosd would send for it.
fn machine(hub: Hub) -> AppState {
    let file = concat!(env!("CARGO_MANIFEST_DIR"), "/backend/internal/metrics/testdata/expected.json");
    let all: serde_json::Map<String, Json> = serde_json::from_str(&std::fs::read_to_string(file).unwrap()).unwrap();
    let mut s = AppState { active_hub: hub, ..AppState::default() };
    for (name, mut reading) in all {
        reading["state"] = json!(if reading.get("reason").is_some() { "unavailable" } else { "ok" });
        reading["at"] = json!(1);
        s.metrics.put(Metric::from_name(&name).unwrap(), serde_json::from_value(reading).unwrap());
    }
    // It has no history, and nothing to say of whether that is written.
    s.metrics.put(Metric::HistoryCollecting, single(State::Ok, Value::Flag(true)));
    text_size(&mut s, 12.0);
    s
}

/// Everything is drawn larger with a text size above 12.
fn text_size(s: &mut AppState, size: f64) {
    s.metrics.put(Metric::AppearanceTextSize, reading(State::Ok, [(String::new(), size)]));
}

fn reading(state: State, values: impl IntoIterator<Item = (String, f64)>) -> Reading {
    let reason = (state != State::Ok).then(|| "it broke".to_string());
    let values = values.into_iter().map(|(key, v)| (key, Value::Number(v))).collect();
    Reading { state, reason, at: 1, values, ..Reading::default() }
}

/// A table with these rows, as atmosd sends it.
fn table(rows: Json) -> Reading {
    Reading { rows: serde_json::from_value(rows).unwrap(), ..reading(State::Ok, []) }
}

fn single(state: State, value: Value) -> Reading {
    Reading { values: [(String::new(), value)].into(), ..reading(state, []) }
}

/// A problem as atmosd lists it.
fn problem(name: &str, reason: &str) -> Json {
    let mut row = json!({"name": name, "title": name, "reason": reason});
    match name.split_once(' ') {
        Some(("disk", at)) => {
            row["table"] = json!(if at.starts_with('/') { "disks.mounted" } else { "disks.drives" });
            row["row"] = json!(at);
            row["title"] = json!(if at == "/" { "System" } else { at.rsplit('/').next().unwrap() });
        }
        Some(("Hyprland", at)) => {
            row["title"] = json!(match at.split_once(':') {
                Some((file, line)) => format!("Hyprland: {file}, line {line}"),
                None => "Hyprland's configuration".into(),
            });
        }
        Some((table, service)) => {
            row["title"] = json!(service.trim_end_matches(".service"));
            (row["table"], row["row"]) = (json!(table), json!(service));
        }
        None => row["unread"] = json!(true),
    }
    row
}

/// What the last press asked atmosd for, without the request's number.
fn asked(rt: &mut Runtime<AppState>) -> Json {
    let mut last = rt.state.metrics.unsent.pop().expect("nothing was asked for");
    assert!(rt.state.metrics.unsent.is_empty(), "more was asked for");
    last.as_object_mut().unwrap().remove("id");
    last
}

/// This comes of the dialog for a file or a folder that the last press asked atmosd for. Gives what dialog that was.
fn choose(rt: &mut Runtime<AppState>, chosen: Chosen) -> Json {
    let mut asked = asked(rt);
    assert_eq!(asked["op"], "files.choose");
    rt.state.metrics.has_file(chosen);
    rt.state.settle_file();
    rt.invalidate();
    settle(rt);
    asked["value"].take()
}

/// Somebody chooses this path.
fn choose_path(rt: &mut Runtime<AppState>, path: &str) -> Json {
    choose(rt, Chosen::Path(path.into()))
}

/// What atmosd says that it didn't do, and which of the things that it was given is wrong, or "" for none.
fn refusal(why: &str, about: &str) -> Refusal {
    serde_json::from_value(json!({"message": why, "about": Some(about).filter(|about| !about.is_empty())})).unwrap()
}

/// A text without what only decides how it is drawn.
fn plain(text: &str) -> String {
    text.replace('\u{a0}', " ").replace(['\u{202f}', '\u{2060}'], "")
}

fn texts(rt: &Runtime<AppState>) -> Vec<String> {
    rt.elements().into_iter().filter_map(|e| e.text).map(|text| plain(&text)).collect()
}

fn placeholders(rt: &Runtime<AppState>) -> usize {
    rt.elements().iter().filter(|e| e.label.as_deref() == Some("Reading")).count()
}

fn rect_of(rt: &Runtime<AppState>, end: &str) -> [f32; 4] {
    rt.elements().into_iter().find(|e| e.path.ends_with(end)).unwrap_or_else(|| panic!("no {end}")).rect
}

/// The first element whose path ends with `end`, if there is one.
fn ending(rt: &Runtime<AppState>, end: &str) -> Option<ElementInfo> {
    rt.elements().into_iter().find(|e| e.path.ends_with(end))
}

/// The element that has the keyboard, if one does.
fn focused(rt: &Runtime<AppState>) -> Option<ElementInfo> {
    rt.elements().into_iter().find(|e| e.focused)
}

/// Whether the window says this text, as a whole.
fn says(rt: &Runtime<AppState>, text: &str) -> bool {
    texts(rt).iter().any(|t| t == text)
}

/// The key of the element that has the keyboard, if it has one.
fn focused_key(rt: &Runtime<AppState>) -> Option<String> {
    focused(rt).and_then(|e| e.key)
}

/// Goes on with Tab until this is so. It gives up after more tabs than any page needs, which the test then sees.
fn tab_until(rt: &mut Runtime<AppState>, done: impl Fn(&Runtime<AppState>) -> bool) {
    for _ in 0..900 {
        if done(rt) {
            break;
        }
        key(rt, Key::Tab);
    }
}

/// The window loses atmosd, and says so.
fn disconnect(rt: &mut Runtime<AppState>) {
    rt.state.metrics.lose(Some("the Atmos service stopped"));
    rt.state.gone = Some((0.0, true));
    rt.invalidate();
    settle(rt);
}

/// Answers the request with this id, and lets the window show what came of it.
fn answer(rt: &mut Runtime<AppState>, id: u32, how: Result<atmos::metrics::Done, String>) {
    rt.state.metrics.answer(id, how.map_err(Into::into));
    rt.invalidate();
    settle(rt);
}

/// A package from Arch, as the software list has it.
fn package_row(i: usize) -> Json {
    json!({"name": format!("package-{i}"), "version": "1", "about": "x", "size": 1, "source": "Arch"})
}

/// A service that runs, under a unit name without its ".service".
fn active_service(unit: &str) -> Json {
    json!({"name": format!("{unit}.service"), "title": unit, "about": "", "state": "active", "running": true, "failed": false, "at_start": true, "can_enable": true})
}

/// Has a long list show all of its rows.
fn show_all(s: &mut AppState, list: &str) {
    s.long.shown.insert(list.into(), usize::MAX);
}

/// Windows as low and as narrow as they get.
const SMALL: [(f32, f32); 5] = [(560.0, 420.0), (700.0, 420.0), (1040.0, 420.0), (560.0, 300.0), (1040.0, 300.0)];

fn long_reason() -> String {
    format!("couldn't write /home/user/{}report.txt: no space left on device", "a-long-folder/".repeat(12))
}

/// Now, as atmosd tells the time.
fn now() -> f64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as f64
}

/// What was changed, the latest first, each with what `row` says of it.
fn put_changes(s: &mut AppState, rows: impl IntoIterator<Item = Json>) {
    let whole = |mut row: Json| {
        let at = json!(now());
        row.as_object_mut().unwrap().entry("at").or_insert(at);
        row
    };
    let rows = rows.into_iter().map(whole).collect();
    s.metrics.put(Metric::AtmosChanges, Reading { rows, ..reading(State::Ok, []) });
}

/// What atmosd answers once a change was made, undone or made again.
fn done(said: &str, mut change: Json) -> atmos::metrics::Done {
    change.as_object_mut().unwrap().entry("at").or_insert(json!(1.0));
    atmos::metrics::Done { change: serde_json::from_value(change).unwrap(), ..said.into() }
}

/// Puts a change of the keyboard layout on trial. Its id is 1.
fn on_trial(s: &mut AppState) {
    put_changes(s, [json!({"id": "1", "name": "input.layout", "undo": true, "until": now() + 20_000.0})]);
}

/// What a screen reader is given: every node with whether changes to it are announced, which goes
/// for all that is inside an announced one, too.
fn spoken(rt: &Runtime<AppState>) -> Vec<(Json, bool)> {
    fn gather(node: &Json, live: bool, all: &mut Vec<(Json, bool)>) {
        let states = node["states"].as_array().into_iter().flatten().filter_map(Json::as_str);
        let live = live || states.into_iter().any(|state| state.starts_with("live-"));
        all.push((node.clone(), live));
        for child in node["children"].as_array().into_iter().flatten() {
            gather(child, live, all);
        }
    }
    let mut all = Vec::new();
    gather(&rt.accessibility_json(), false, &mut all);
    all
}

/// The names that are announced.
fn announced(rt: &Runtime<AppState>) -> Vec<String> {
    let live = spoken(rt).into_iter().filter(|(_, live)| *live);
    live.filter_map(|(node, _)| Some(node["name"].as_str()?.to_string())).filter(|name| !name.is_empty()).collect()
}

/// The frames drawn until nothing moves.
fn frames(rt: &mut Runtime<AppState>) -> usize {
    (0..120).take_while(|_| rt.frame(1.0 / 60.0)).count()
}

/// A window that opens like the last one.
fn remembering(memory: atmos::memory::Memory) -> AppState {
    let mut s = AppState::default();
    s.recall(memory);
    s
}

/// The window as `machine` leaves it for the next start, with nothing read yet.
fn unread(hub: Hub, memory: atmos::memory::Memory) -> AppState {
    let mut s = AppState { active_hub: hub, ..remembering(memory) };
    text_size(&mut s, 12.0);
    s
}

/// Pictures of one pixel.
const RED: &[u8] = b"\x89PNG\x0d\x0a\x1a\x0a\x00\x00\x00\x0dIHDR\x00\x00\x00\x01\x00\x00\x00\x01\x08\x02\x00\x00\x00\x90wS\xde\x00\x00\x00\x0cIDATx\x9cc8\xa0\xa0\x00\x00\x02\xa4\x01\x01\xe3L\xa7-\x00\x00\x00\x00IEND\xaeB`\x82";

const BLUE: &[u8] = b"\x89PNG\x0d\x0a\x1a\x0a\x00\x00\x00\x0dIHDR\x00\x00\x00\x01\x00\x00\x00\x01\x08\x02\x00\x00\x00\x90wS\xde\x00\x00\x00\x0cIDATx\x9ccPP8\x00\x00\x01d\x01\x01\xa4\xa1\x91.\x00\x00\x00\x00IEND\xaeB`\x82";
