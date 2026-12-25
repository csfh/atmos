//! The volume of each program.

use crate::{app, asked, machine, press, reading, rect_of, settle, spoken, texts};
use atmos::metrics::{Metric, Reading, State};
use atmos::{AppState, Hub};
use rune::{Key, KeyEvent, Mods, Runtime};
use serde_json::{Value as Json, json};

/// A program can be muted without losing how loud it was. That shows at once, and can be taken back.
#[test]
fn a_program_can_be_muted() {
    let of = |rt: &Runtime<AppState>, key: &str| {
        let e = rt.elements().into_iter().find(|e| e.key.as_deref() == Some(key));
        e.unwrap_or_else(|| panic!("no {key}")).label.unwrap_or_default()
    };
    let on = |rt: &Runtime<AppState>, name: &str| {
        let has = |all: &Json| all.as_array().is_some_and(|all| all.iter().any(|state| state == "checked"));
        let node = spoken(rt).into_iter().find(|(node, _)| node["name"] == name).unwrap_or_else(|| panic!("no {name}"));
        has(&node.0["states"])
    };
    let mut rt = app(machine(Hub::Sound), (1040.0, 1200.0));
    let button = "list audio.programs Firefox mute";
    assert_eq!(of(&rt, button), "Mute: Firefox");
    assert!(!on(&rt, "Mute: Firefox") && on(&rt, "Mute: mpv"));
    assert!(texts(&rt).contains(&"100%".into()), "that mpv is muted doesn't hide how loud it would be");
    press(&mut rt, button);
    let call =
        |on: bool| json!({"op": "actions.run", "key": "audio.mute_program", "value": {"program": "Firefox", "on": on}});
    assert_eq!(asked(&mut rt), call(true));
    assert!(on(&rt, "Mute: Firefox") && texts(&rt).contains(&"80%".into()));
    press(&mut rt, button);
    assert_eq!(asked(&mut rt), call(false));
}

/// Each program that plays sound has a slider beside its name, which is that program's alone.
#[test]
fn a_program_has_a_volume_of_its_own() {
    let playing = |rows: Json| Reading { rows: rows.as_array().unwrap().clone(), ..reading(State::Ok, []) };
    let mut s = machine(Hub::Sound);
    s.metrics.put(Metric::AudioPrograms, playing(json!([])));
    let mut rt = app(s, (1040.0, 1200.0));
    assert!(texts(&rt).contains(&"No programs are playing sound".into()));
    let more = json!([{"name": "Firefox", "volume": 80, "muted": false, "icon": ""}, {"name": "mpv", "volume": 35, "muted": false, "icon": ""}]);
    rt.state.metrics.put(Metric::AudioPrograms, playing(more));
    rt.invalidate();
    settle(&mut rt);
    let left = |rt: &Runtime<AppState>, key: &str| rt.find(key).unwrap().0;
    assert_eq!(left(&rt, "audio.volume mpv-slider"), left(&rt, "audio.volume-slider"), "in line with the machine's");

    press(&mut rt, "audio.volume mpv-slider");
    let body = asked(&mut rt);
    let to = body["value"]["volume"].as_f64().unwrap();
    assert_eq!(body["key"], "audio.set_program_volume");
    assert!(body["value"]["program"] == "mpv" && (45.0..=55.0).contains(&to), "{body}");
    assert!(texts(&rt).contains(&"80%".into()) && texts(&rt).contains(&format!("{to:.0}%")), "{:?}", texts(&rt));
    press(&mut rt, "list audio.programs mpv type");
    assert!(texts(&rt).contains(&"Volume of mpv".into()), "{:?}", texts(&rt));
    press(&mut rt, "dialog-cancel");

    // It can be taken back, too.
    rt.on_key = Some(atmos::ui::on_key);
    rt.key(KeyEvent { key: Key::Command('z'), mods: Mods { ctrl: true, cmd: true, ..Mods::default() } });
    settle(&mut rt);
    assert_eq!(asked(&mut rt)["value"], json!({"program": "mpv", "volume": 35.0}));
    let said: Vec<_> = rt.state.taken.values().map(|(hub, said)| (*hub, said.as_str())).collect();
    assert_eq!(said, [(Hub::Sound, "Volume of mpv is back to 35%")]);
}

/// Programs choose their names themselves. Whatever they are, each stays on one line and beside its slider.
#[test]
fn a_long_name_stays_beside_its_slider() {
    let names =
        ["mpv", "com.example.unbreakable.application.identifier.without.spaces.Player", &"Long name ".repeat(12)];
    let rows = names.map(|name| json!({"name": name, "volume": 40, "muted": false, "icon": ""})).to_vec();
    for width in [1040.0, 560.0, 480.0] {
        let mut s = machine(Hub::Sound);
        s.metrics.put(Metric::AudioPrograms, Reading { rows: rows.clone(), ..reading(State::Ok, []) });
        let rt = app(s, (width, 1200.0));
        let row = |name: &str, part: &str| rect_of(&rt, &format!("/list audio.programs {name}{part}"));
        for name in names {
            let (label, slider) = (row(name, " label"), rt.find(&format!("audio.volume {name}-slider")).unwrap());
            assert_eq!(row(name, "")[3], row("mpv", "")[3], "{width}: {name}");
            // It has the icon of its app in front, as in every list of apps.
            let icon = row(name, "/icon");
            assert_eq!((icon[2], icon[3], label[0] - icon[0]), (28.0, 28.0, 40.0), "{width}: {name}");
            assert!(label[0] + label[2] < slider.0, "{width}: {name}: {label:?} {slider:?}");
        }
    }
}
