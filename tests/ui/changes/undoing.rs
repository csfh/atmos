//! Taking back the last change, and doing it again.

use crate::{app, asked, key, machine, on_trial, press, reading, rect_of, settle, single, texts};
use atmos::metrics::{Metric, Reading, State, Value};
use atmos::state::Lever;
use atmos::{AppState, Hub};
use rune::{Key, KeyEvent, Mods, Runtime};
use serde_json::{Value as Json, json};

/// What Ctrl+Z does can be pressed too, in the bar at the top, which says what it would take back.
#[test]
fn a_change_can_be_taken_back_with_the_mouse() {
    let has = |rt: &Runtime<AppState>, key: &str| rt.elements().iter().any(|e| e.key.as_deref() == Some(key));
    let label = |rt: &Runtime<AppState>, key: &str| {
        rt.elements().iter().find(|e| e.key.as_deref() == Some(key)).and_then(|e| e.label.clone()).unwrap_or_default()
    };
    let answer = |rt: &mut Runtime<AppState>, id: u32| {
        rt.state.metrics.answer(1_000_000 + id, Ok(String::new()));
        rt.state.tell(1.0);
        rt.invalidate();
        settle(rt);
    };
    for w in [560.0, 1040.0] {
        let mut rt = app(machine(Hub::Security), (w, 900.0));
        rt.on_key = Some(atmos::ui::on_key);
        assert!(!has(&rt, "take-back") && !has(&rt, "make-again"), "nothing was changed yet");
        let beside = |rt: &Runtime<AppState>| ["/live", "/favorite", "/breadcrumb"].map(|key| rect_of(rt, key));
        let was_beside = beside(&rt);
        let was = rt.state.metrics.flag(Metric::SecurityFirewall).unwrap();
        rt.state.metrics.set(Metric::SecurityFirewall, Value::Flag(!was));
        answer(&mut rt, 1);
        asked(&mut rt);
        assert_eq!(label(&rt, "take-back"), "Undo: Firewall");
        assert_eq!(label(&rt, "make-again"), "Redo");
        assert_eq!(beside(&rt), was_beside, "they moved");
        let place = rect_of(&rt, "/take-back");
        let [way, live] = [was_beside[2], was_beside[0]];
        assert!(place[0] > way[0] + way[2] && place[0] + 2.0 * place[2] <= live[0], "{place:?}");
        // Nothing is asked for by the one that has nothing to do.
        press(&mut rt, "make-again");
        assert!(rt.state.metrics.unsent.is_empty());

        // Also from a search, where the key would take back what was typed. In a narrow window that lies
        // over the page.
        if w > 1000.0 {
            rt.state.open_search();
        }
        rt.invalidate();
        settle(&mut rt);
        press(&mut rt, "take-back");
        assert_eq!(asked(&mut rt)["value"], json!(was));
        answer(&mut rt, 2);
        assert_eq!(rect_of(&rt, "/take-back"), place);
        assert_eq!((label(&rt, "take-back"), label(&rt, "make-again")), ("Undo".into(), "Redo: Firewall".into()));
        press(&mut rt, "make-again");
        assert_eq!(asked(&mut rt)["value"], json!(!was));
        answer(&mut rt, 3);
        assert_eq!(label(&rt, "take-back"), "Undo: Firewall");

        // What is on trial has a way back of its own.
        on_trial(&mut rt.state);
        rt.invalidate();
        settle(&mut rt);
        assert!(!has(&rt, "take-back"));
    }
    // Of a list it says which row.
    let mut rt = app(machine(Hub::Hooks), (1040.0, 900.0));
    let call = atmos::metrics::Call::new(atmos::metrics::Action::HooksSet).with("path", "theme-set").with("on", false);
    rt.state.flip(&call, "Runs", "Theme set");
    rt.invalidate();
    settle(&mut rt);
    assert_eq!(label(&rt, "take-back"), "Undo: Theme set");
}

/// Taking back a switch by its entry in the log is the same as flipping it: it can be made again, and what
/// was changed before can still be taken back.
#[test]
fn the_log_takes_back_switches_like_their_rows() {
    let label = |rt: &Runtime<AppState>, key: &str| {
        rt.elements().iter().find(|e| e.key.as_deref() == Some(key)).and_then(|e| e.label.clone()).unwrap_or_default()
    };
    for (name, now, action, back, forth) in [
        ("hooks.set", "theme-set: On", "hooks.set", json!({"path": "theme-set", "on": false}), "Theme set"),
        ("agents.connect", "Agent: On", "agents.connect", json!({"id": "a", "on": false}), "Agent"),
    ] {
        let mut s = machine(Hub::Changes);
        let mut agents = s.metrics.get(Metric::AgentsInstalled).clone();
        agents.rows.truncate(1);
        for (of, value) in
            [("id", json!("a")), ("name", json!("Agent")), ("connected", json!(true)), ("can_connect", json!(true))]
        {
            agents.rows[0][of] = value;
        }
        s.metrics.put(Metric::AgentsInstalled, agents);
        let row = json!({"id": "1", "at": 1000, "name": name, "now": now});
        s.metrics
            .put(Metric::AtmosChanges, serde_json::from_value(json!({"state": "ok", "at": 1, "rows": [row]})).unwrap());
        let firewall = s.metrics.flag(Metric::SecurityFirewall).unwrap();
        s.metrics.set(Metric::SecurityFirewall, Value::Flag(!firewall));
        s.metrics.answer(1_000_001, Ok(String::new()));
        s.metrics.unsent.clear();
        let mut rt = app(s, (1040.0, 900.0));
        assert_eq!(label(&rt, "take-back"), "Undo: Firewall");
        press(&mut rt, "list atmos.changes 1 button 0");
        assert_eq!(asked(&mut rt), json!({"op": "actions.run", "key": action, "value": back}));
        rt.state.metrics.answer(1_000_002, Ok(String::new()));
        rt.invalidate();
        settle(&mut rt);
        assert_eq!(label(&rt, "take-back"), format!("Undo: {forth}"));
        press(&mut rt, "take-back");
        asked(&mut rt);
        rt.state.metrics.answer(1_000_003, Ok(String::new()));
        rt.state.tell(1.0);
        rt.invalidate();
        settle(&mut rt);
        assert_eq!(label(&rt, "take-back"), "Undo: Firewall", "{name}: what was before it is gone");
        let toast = rt.state.toasts.last().unwrap();
        assert!(toast.hub != Hub::Changes && toast.text.ends_with(&format!("is on again for {forth}")), "{toast:?}");
    }
}

/// The same for a setting, which the log doesn't read. Its latest value stands there. Without that, a press on the
/// wrong row would lose what was chosen, as all that was tried in a row is one row.
#[test]
fn the_log_takes_back_settings_like_their_pages() {
    for known in [false, true] {
        let mut s = machine(Hub::Changes);
        let row = |id: u32, was: &str, now: &str| json!({"id": id.to_string(), "at": 1000 * id, "name": "capture.screenshot_format", "was": was, "now": now});
        let rows = vec![row(2, "jpg", "webp"), row(1, "png", "jpg")];
        s.metrics.put(Metric::AtmosChanges, Reading { rows, ..reading(State::Ok, []) });
        let webp = serde_json::from_value(json!({"state": "ok", "at": 1, "values": {"": "webp"}})).unwrap();
        let read = if known { webp } else { Reading::default() };
        s.metrics.put(Metric::CaptureScreenshotFormat, read);
        let mut rt = app(s, (1040.0, 900.0));
        let label = |rt: &Runtime<AppState>, key: &str| {
            rt.elements()
                .iter()
                .find(|e| e.key.as_deref() == Some(key))
                .and_then(|e| e.label.clone())
                .unwrap_or_default()
        };
        press(&mut rt, "list atmos.changes 1 button 0");
        assert_eq!(asked(&mut rt)["value"], json!("png"));
        rt.state.metrics.answer(1_000_001, Ok(String::new()));
        rt.invalidate();
        settle(&mut rt);
        assert_eq!(label(&rt, "take-back"), "Undo: Screenshot format");
        press(&mut rt, "take-back");
        assert_eq!(asked(&mut rt)["value"], json!("webp"));
        rt.state.metrics.answer(1_000_002, Ok(String::new()));
        rt.state.tell(1.0);
        let toast = rt.state.toasts.last().unwrap();
        assert_eq!(toast.text, "Back to WebP");
    }
}

/// All that Atmos has changed is taken back from a window that asks, not by the press itself.
#[test]
fn everything_can_be_taken_back() {
    let mut rt = app(machine(Hub::Changes), (1040.0, 900.0));
    press(&mut rt, "atmos.reset button");
    assert_eq!(asked(&mut rt), json!({"op": "actions.run", "key": "atmos.reset", "value": {}}));
    rt.state.metrics.answer(1_000_001, Ok("Continue in the terminal window that opens.".into()));
    rt.invalidate();
    settle(&mut rt);
    assert!(texts(&rt).iter().any(|t| t == "Continue in the terminal window that opens."));
}

/// Ctrl+Z makes the last setting as it was, then the one before, and says so.
#[test]
fn the_last_change_is_taken_back() {
    let undo = |rt: &mut Runtime<AppState>, shift: bool| {
        let mods = Mods { ctrl: true, cmd: true, shift, ..Mods::default() };
        rt.key(KeyEvent { key: Key::Command('z'), mods });
        settle(rt);
    };
    let sent = |rt: &mut Runtime<AppState>| {
        let all = std::mem::take(&mut rt.state.metrics.unsent);
        let of = |body: &Json| (body["key"].as_str().unwrap_or_default().to_string(), body["value"].clone());
        all.iter().map(of).collect::<Vec<_>>()
    };
    let mut answered = 0;
    let mut answer = |rt: &mut Runtime<AppState>, how: Result<String, String>| {
        answered += 1;
        rt.state.metrics.answer(1_000_000 + answered, how);
        rt.state.tell(1.0);
        rt.invalidate();
        settle(rt);
    };
    let mut rt = app(machine(Hub::Sound), (1040.0, 900.0));
    rt.on_key = Some(atmos::ui::on_key);
    undo(&mut rt, false);
    assert!(sent(&mut rt).is_empty(), "nothing was changed yet");

    // A slider that is moved is one change, however many steps it takes.
    for to in [50.0, 60.0, 70.0] {
        rt.state.metrics.set(Metric::AudioMicrophoneVolume, Value::Number(to));
        answer(&mut rt, Ok(String::new()));
    }
    let muted = rt.state.metrics.flag(Metric::AudioMicrophoneMuted).unwrap();
    rt.state.metrics.set(Metric::AudioMicrophoneMuted, Value::Flag(!muted));
    answer(&mut rt, Ok(String::new()));
    // What failed changed nothing.
    rt.state.metrics.set(Metric::AudioVolume, Value::Number(10.0));
    answer(&mut rt, Err("no".into()));
    rt.state.open(Hub::Power);
    rt.invalidate();
    settle(&mut rt);
    sent(&mut rt);

    undo(&mut rt, true);
    assert!(sent(&mut rt).is_empty(), "nothing was taken back yet");
    undo(&mut rt, false);
    assert_eq!(sent(&mut rt), [("audio.microphone_muted".into(), json!(muted))]);
    assert!(!texts(&rt).iter().any(|t| t.starts_with("Back to")), "it isn't done yet");
    answer(&mut rt, Ok(String::new()));
    let said = if muted { "Back to On" } else { "Back to Off" };
    assert!(texts(&rt).iter().any(|t| t == said), "{:?}", texts(&rt));
    undo(&mut rt, false);
    assert_eq!(sent(&mut rt), [("audio.microphone_volume".into(), json!(40.0))]);
    answer(&mut rt, Err("the microphone is gone".into()));
    assert!(texts(&rt).iter().any(|t| t == "The microphone is gone."), "{:?}", texts(&rt));
    // That can be tried again.
    undo(&mut rt, false);
    assert_eq!(sent(&mut rt), [("audio.microphone_volume".into(), json!(40.0))]);
    answer(&mut rt, Ok(String::new()));
    undo(&mut rt, false);
    assert!(sent(&mut rt).is_empty(), "there is nothing before that");

    // With Shift it goes the other way, to where the slider was left.
    undo(&mut rt, true);
    assert_eq!(sent(&mut rt), [("audio.microphone_volume".into(), json!(70.0))]);
    answer(&mut rt, Ok(String::new()));
    assert!(texts(&rt).iter().any(|t| t == "Changed to 70% again"), "{:?}", texts(&rt));
    undo(&mut rt, true);
    assert_eq!(sent(&mut rt), [("audio.microphone_muted".into(), json!(!muted))]);
    answer(&mut rt, Ok(String::new()));
    undo(&mut rt, true);
    assert!(sent(&mut rt).is_empty(), "there is nothing after that");
    // Not after something else was changed.
    undo(&mut rt, false);
    answer(&mut rt, Ok(String::new()));
    rt.state.metrics.put(Metric::AudioVolume, single(State::Ok, Value::Number(30.0)));
    rt.state.metrics.set(Metric::AudioVolume, Value::Number(10.0));
    answer(&mut rt, Ok(String::new()));
    sent(&mut rt);
    undo(&mut rt, true);
    assert!(sent(&mut rt).is_empty(), "it goes another way now");
}

/// The volume has keys and Omarchy has a menu for themes. What was set with those is there again after going back
/// and forth, and not what Atmos had made of it before.
#[test]
fn going_forth_leads_to_where_it_was() {
    let step = |rt: &mut Runtime<AppState>, forth: bool| {
        rt.state.metrics.unsent.clear();
        assert!(rt.state.go_over(forth));
        let id = rt.state.metrics.next_job() - 1;
        let asked = std::mem::take(&mut rt.state.metrics.unsent).remove(0)["value"].clone();
        rt.state.metrics.answer(1_000_000 + id, Ok(String::new()));
        asked
    };
    let volume = |to: f64| single(State::Ok, Value::Number(to));
    let mut rt = app(machine(Hub::Sound), (1040.0, 900.0));
    rt.state.metrics.put(Metric::AudioVolume, volume(30.0));
    rt.state.metrics.set(Metric::AudioVolume, Value::Number(50.0));
    rt.state.metrics.answer(1_000_001, Ok(String::new()));
    // Read a little off from where it was set, it is still that.
    rt.state.metrics.put(Metric::AudioVolume, volume(50.2));
    assert_eq!((step(&mut rt, false), step(&mut rt, true)), (json!(30.0), json!(50.0)));
    rt.state.metrics.put(Metric::AudioVolume, volume(80.0));
    assert_eq!((step(&mut rt, false), step(&mut rt, true)), (json!(30.0), json!(80.0)));
    // The same the other way.
    assert_eq!(step(&mut rt, false), json!(30.0));
    rt.state.metrics.put(Metric::AudioVolume, volume(10.0));
    assert_eq!((step(&mut rt, true), step(&mut rt, false)), (json!(80.0), json!(10.0)));

    // Also from a page that has nothing to do with it, which goes on reading what may be gone back to.
    let mut rt = app(machine(Hub::Sound), (1040.0, 900.0));
    rt.state.metrics.put(Metric::AudioVolume, volume(30.0));
    let follows = |rt: &Runtime<AppState>| rt.state.followed_metrics().contains(&Metric::AudioVolume);
    rt.state.open(Hub::Tweaks);
    assert!(!follows(&rt));
    rt.state.open(Hub::Sound);
    rt.state.metrics.set(Metric::AudioVolume, Value::Number(50.0));
    rt.state.metrics.answer(1_000_001, Ok(String::new()));
    rt.state.open(Hub::Tweaks);
    assert!(follows(&rt));
    rt.state.metrics.put(Metric::AudioVolume, volume(80.0));
    assert_eq!(step(&mut rt, false), json!(30.0));
    assert!(follows(&rt), "it can be made again");
    assert_eq!(step(&mut rt, true), json!(80.0));

    // So has a display.
    let light = |to: f64| {
        let table = json!({"state": "ok", "at": 1, "rows": [{"name": "eDP-1", "brightness": to}]});
        serde_json::from_value::<Reading>(table).unwrap()
    };
    let mut rt = app(machine(Hub::Displays), (1040.0, 900.0));
    rt.state.metrics.put(Metric::DisplaysLight, light(62.0));
    rt.state.set_level(&Lever::of(Metric::DisplaysBrightness, "eDP-1"), 70.0);
    rt.state.metrics.answer(1_000_001, Ok(String::new()));
    rt.state.metrics.put(Metric::DisplaysLight, light(40.0));
    let (back, forth) = (step(&mut rt, false), step(&mut rt, true));
    assert_eq!((&back["brightness"], &forth["brightness"]), (&json!(62.0), &json!(40.0)));
}

/// One display's brightness goes back as well. What no key takes back isn't passed over for an
/// older change, and somebody who types takes back what was typed.
#[test]
fn only_the_last_change_is_taken_back() {
    let undo = |rt: &mut Runtime<AppState>| {
        rt.state.metrics.unsent.clear();
        rt.key(KeyEvent { key: Key::Command('z'), mods: Mods { ctrl: true, cmd: true, ..Mods::default() } });
        settle(rt);
        std::mem::take(&mut rt.state.metrics.unsent)
    };
    let mut rt = app(machine(Hub::Displays), (1040.0, 900.0));
    rt.on_key = Some(atmos::ui::on_key);
    let light = json!({"state": "ok", "at": 1, "rows": [{"name": "eDP-1", "brightness": 62.0}]});
    rt.state.metrics.put(Metric::DisplaysLight, serde_json::from_value(light).unwrap());
    let lever = Lever::of(Metric::DisplaysBrightness, "eDP-1");
    for to in [70.0, 80.0] {
        rt.state.set_level(&lever, to);
    }
    // Also from a page that knows neither the display nor its name.
    rt.state.open(Hub::Power);
    rt.state.metrics.watch(&[]);
    let body = undo(&mut rt);
    let said: Vec<_> = rt.state.taken.values().map(|(_, said)| said.as_str()).collect();
    assert_eq!(said, ["Brightness of Built-in display is back to 62%"]);
    assert_eq!(body.len(), 1);
    assert_eq!((&body[0]["key"], &body[0]["value"]["brightness"]), (&json!("displays.set_brightness"), &json!(62.0)));
    assert!(undo(&mut rt).is_empty());

    let set = |rt: &mut Runtime<AppState>| rt.state.metrics.set(Metric::DisplaysNightLight, Value::Flag(false));
    rt.state.metrics.put(Metric::DisplaysNightLight, single(State::Ok, Value::Flag(true)));
    set(&mut rt);
    rt.state.open_search();
    rt.invalidate();
    settle(&mut rt);
    assert!(undo(&mut rt).is_empty(), "while something is typed");
    key(&mut rt, Key::Escape);
    settle(&mut rt);
    let stop = atmos::metrics::Call::new(atmos::metrics::Action::ServicesStop).with("name", "sshd.service");
    rt.state.run(&stop);
    assert!(undo(&mut rt).is_empty(), "a service was stopped after it");
    rt.state.metrics.set(Metric::DisplaysNightLight, Value::Flag(true));
    set(&mut rt);
    assert_eq!(undo(&mut rt).len(), 1, "one that comes after is taken back again");
}
