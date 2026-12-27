//! What there is on the machine of a test, and what atmosd says of it.

use serde_json::{Value as Json, json};

use atmos_protocol::view::{Call, Dialog, Field, Place};

use atmos::state::Toast;
use atmos::{AppState, Hub};

use crate::standin::{Atmosd, Done, Reading, Standin, State};

/// A machine with two displays, on the page of `hub`.
pub fn with_another_display(hub: Hub) -> AppState {
    let mut s = machine(hub);
    let mut both = s.feed.reading("displays.connected");
    let mut second = both.rows[0].clone();
    second["name"] = json!("DP-9");
    both.rows.push(second);
    s.feed.put("displays.connected", both);
    s
}

/// The machine that atmosd's own tests have made up, with every reading it has of that.
pub fn machine(hub: Hub) -> AppState {
    let mut s = window_on(hub, true);
    // It has no history, and nothing to say of whether that is written.
    s.feed.put("history.collecting", value(true));
    text_size(&mut s, 12.0);
    s
}

/// A machine of which nothing is known yet.
pub fn unknown(hub: Hub) -> AppState {
    window_on(hub, false)
}

pub fn window_on(hub: Hub, made_up: bool) -> AppState {
    let mut s = AppState { active_hub: hub, ..AppState::default() };
    s.feed.reach(Standin::start(made_up));
    s.feed.show(hub);
    s.feed.catch_up();
    s
}

/// Everything is drawn larger with a text size above 12.
pub fn text_size(s: &mut AppState, size: f64) {
    s.feed.put("appearance.text_size", value(size));
}

pub fn reading(state: State, values: impl IntoIterator<Item = (String, f64)>) -> Reading {
    let reason = (state != State::Ok).then(|| "it broke".to_string());
    let values = values.into_iter().map(|(key, v)| (key, json!(v))).collect();
    Reading { state, reason, at: 1, values, ..Reading::default() }
}

/// A table with these rows, as atmosd sends it.
pub fn table(rows: Json) -> Reading {
    Reading { rows: serde_json::from_value(rows).unwrap(), ..reading(State::Ok, []) }
}

pub fn single(state: State, value: impl Into<Json>) -> Reading {
    Reading { values: [(String::new(), value.into())].into(), ..reading(state, []) }
}

/// A metric that has only one value, and this is it.
pub fn value(value: impl Into<Json>) -> Reading {
    single(State::Ok, value)
}

/// One that this machine doesn't have, as this thing isn't there.
pub fn without(thing: &str) -> Reading {
    let (reason, lacks) = (Some(format!("no {thing}")), Some(thing.into()));
    Reading { state: State::Unavailable, reason, lacks, ..Reading::default() }
}

/// An option of a choice, and what it is called.
pub fn an_option(value: impl Into<Json>, label: impl Into<Json>) -> Json {
    json!({"value": value.into(), "label": label.into()})
}

/// A problem as atmosd lists it.
pub fn problem(name: &str, reason: &str) -> Json {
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

/// How something went over a day, by what it is of: when, the average, and between what it was. All every five minutes.
pub fn recorded<'a>(to: i64, points: impl IntoIterator<Item = (&'a str, Vec<[f64; 4]>)>) -> Json {
    let points: serde_json::Map<_, _> = points.into_iter().map(|(of, all)| (of.to_string(), json!(all))).collect();
    json!({"from": to - DAY, "to": to, "stepMs": STEP, "points": points})
}

/// A day, and the time between two points of its history.
pub const DAY: i64 = 86_400_000;

pub const STEP: i64 = 300_000;

/// A point of a history, this many steps after its beginning.
pub fn point(step: i32, average: f64, low: f64, high: f64) -> [f64; 4] {
    [f64::from(step) * STEP as f64, average, low, high]
}

/// The dialog that asks for these fields, each with its name and its label.
pub fn dialog_with(title: &str, body: &str, fields: &[(&str, &str)], button: &str) -> Dialog {
    let field =
        |(name, label): &(&str, &str)| Field { name: (*name).into(), label: (*label).into(), ..Field::default() };
    Dialog {
        title: title.into(),
        body: body.into(),
        fields: fields.iter().map(field).collect(),
        button: button.into(),
        danger: false,
    }
}

/// The message that this setting or action of a page couldn't be changed, and why.
pub fn failure(key: &str, page: Hub, why: &str) -> Toast {
    let at = Place { page: page.slug().into(), key: key.into(), ..Place::default() };
    Toast { key: key.into(), at, of: key.into(), text: why.into(), failed: true, back: None, until: None }
}

/// An action with its arguments, on this thing.
pub fn call(action: &str, on: &str, args: Json) -> Call {
    Call { op: "actions.run".into(), name: action.into(), value: args, key: format!("{action} {on}") }
}

/// A package from Arch, as the software list has it.
pub fn package_row(i: usize) -> Json {
    json!({"name": format!("package-{i}"), "version": "1", "about": "x", "size": 1, "source": "Arch"})
}

/// A service that runs, under a unit name without its ".service".
pub fn active_service(unit: &str) -> Json {
    json!({"name": format!("{unit}.service"), "title": unit, "about": "", "state": "active", "running": true, "failed": false, "at_start": true, "can_enable": true})
}

/// Windows as low and as narrow as they get.
pub const SMALL: [(f32, f32); 5] = [(560.0, 420.0), (700.0, 420.0), (1040.0, 420.0), (560.0, 300.0), (1040.0, 300.0)];

pub fn long_reason() -> String {
    format!("couldn't write /home/user/{}report.txt: no space left on device", "a-long-folder/".repeat(12))
}

/// Now, as atmosd tells the time.
pub fn now() -> f64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as f64
}

/// What was changed, the latest first, each with what `row` says of it.
pub fn put_changes(s: &mut AppState, rows: impl IntoIterator<Item = Json>) {
    let whole = |mut row: Json| {
        let at = json!(now());
        row.as_object_mut().unwrap().entry("at").or_insert(at);
        row
    };
    let rows = rows.into_iter().map(whole).collect();
    s.feed.put("atmos.changes", Reading { rows, ..reading(State::Ok, []) });
}

/// What atmosd answers once a change was made, undone or made again.
pub fn done(said: &str, mut change: Json) -> Done {
    change.as_object_mut().unwrap().entry("at").or_insert(json!(1.0));
    Done { change: Some(change), ..said.into() }
}

/// Puts a change of the keyboard layout on trial. Its id is 1.
pub fn on_trial(s: &mut AppState) {
    put_changes(s, [json!({"id": "1", "name": "input.layout", "undo": true, "until": now() + 20_000.0})]);
}

/// All that the open page shows is read, and is as on the made-up machine.
pub fn read_page(s: &mut AppState) {
    let known = machine(s.active_hub);
    for metric in known.feed.metrics(Some(s.active_hub)) {
        s.feed.put(&metric.name, known.feed.reading(&metric.name));
    }
}

/// The window as `machine` leaves it for the next start, with nothing read yet.
pub fn unread(hub: Hub, memory: atmos::memory::Memory) -> AppState {
    let mut s = unknown(hub);
    s.memory.recall(memory);
    text_size(&mut s, 12.0);
    s
}

/// Pictures of one pixel.
pub const RED: &[u8] = b"\x89PNG\x0d\x0a\x1a\x0a\x00\x00\x00\x0dIHDR\x00\x00\x00\x01\x00\x00\x00\x01\x08\x02\x00\x00\x00\x90wS\xde\x00\x00\x00\x0cIDATx\x9cc8\xa0\xa0\x00\x00\x02\xa4\x01\x01\xe3L\xa7-\x00\x00\x00\x00IEND\xaeB`\x82";

pub const BLUE: &[u8] = b"\x89PNG\x0d\x0a\x1a\x0a\x00\x00\x00\x0dIHDR\x00\x00\x00\x01\x00\x00\x00\x01\x08\x02\x00\x00\x00\x90wS\xde\x00\x00\x00\x0cIDATx\x9ccPP8\x00\x00\x01d\x01\x01\xa4\xa1\x91.\x00\x00\x00\x00IEND\xaeB`\x82";
