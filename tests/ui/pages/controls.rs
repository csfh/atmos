//! The settings that devices bring along, such as the zoom of a webcam.

use rune::{Key, KeyEvent, Mods, Runtime};
use serde_json::{Value as Json, json};

use crate::{app, asked, key, machine, press, reading, settle, texts, write};
use atmos::metrics::{Metric, Reading, State};
use atmos::{AppState, Hub};

fn control(device: &str, name: &str, more: Json) -> Json {
    let mut row = json!({"id": format!("{device} {name}"), "device": device, "title": format!("Cam {device}"), "control": name, "label": name, "trial": false});
    row.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
    row
}

fn sent(id: &str, to: &str) -> Json {
    json!({"op": "actions.run", "key": "camera.set", "value": {"id": id, "to": to}})
}

/// Each kind of control asks atmosd for the same action, with a text.
#[test]
fn a_device_is_set_by_its_controls() {
    let mut s = machine(Hub::Camera);
    let rows = vec![
        control("a", "Zoom", json!({"kind": "level", "value": "100", "low": 100, "high": 500, "step": 1, "unit": "%"})),
        control("a", "Light", json!({"kind": "switch", "value": "on"})),
        control("a", "Mains", json!({"kind": "choice", "value": "1", "options": "1\t50 Hz\n2\t60 Hz"})),
        control(
            "a",
            "Focus",
            json!({"kind": "level", "value": "7", "low": 0, "high": 9, "step": 1, "locked": "Turn off automatic focus first"}),
        ),
    ];
    s.metrics.put(Metric::CameraControls, Reading { rows, ..reading(State::Ok, []) });
    let mut rt = app(s, (1040.0, 1200.0));
    rt.on_key = Some(atmos::ui::on_key);
    rt.poll = Some(atmos::live::poll);
    rt.state.metrics.unsent.clear();
    let done = |rt: &mut Runtime<AppState>, id: u32| {
        rt.state.metrics.answer(id, Ok(String::new()));
        rt.invalidate();
        settle(rt);
        rt.state.metrics.unsent.clear();
    };

    // A slider, by its number.
    let row = "list camera.controls a";
    press(&mut rt, &format!("{row} Zoom type"));
    write(&mut rt, "250");
    key(&mut rt, Key::Enter);
    settle(&mut rt);
    assert_eq!(asked(&mut rt), sent("a Zoom", "250"));
    assert!(texts(&rt).iter().any(|text| text == "250%"), "it shows what was asked for");

    // A switch, and back with the keyboard.
    done(&mut rt, 1_000_001);
    press(&mut rt, &format!("{row} Light"));
    assert_eq!(asked(&mut rt), sent("a Light", "off"));
    done(&mut rt, 1_000_002);
    rt.key(KeyEvent { key: Key::Command('z'), mods: Mods { ctrl: true, cmd: true, ..Mods::default() } });
    settle(&mut rt);
    assert_eq!(asked(&mut rt), sent("a Light", "on"));
    done(&mut rt, 1_000_003);

    // A menu.
    press(&mut rt, &format!("{row} Mains-trigger"));
    press(&mut rt, "option-2");
    assert_eq!(asked(&mut rt), sent("a Mains", "2"));

    // What has to be done first is said, and there is nothing to press.
    assert!(texts(&rt).iter().any(|text| text.replace('\u{a0}', " ") == "Turn off automatic focus first."));
    assert!(rt.find(&format!("{row} Focus type")).is_none());
}

/// Several devices have a heading each, one alone has none.
#[test]
fn each_of_several_devices_has_a_heading() {
    for several in [false, true] {
        let mut s = machine(Hub::Camera);
        let light = |device: &str| control(device, "Light", json!({"kind": "switch", "value": "on"}));
        let zoom = |device: &str| control(device, "Dark", json!({"kind": "switch", "value": "off"}));
        let mut rows = vec![light("a"), zoom("a")];
        rows.extend(several.then(|| [light("b"), zoom("b")]).into_iter().flatten());
        s.metrics.put(Metric::CameraControls, Reading { rows, ..reading(State::Ok, []) });
        let all = texts(&app(s, (1040.0, 1200.0)));
        let headed = |device: &str| all.iter().any(|text| *text == format!("Cam {device}"));
        assert_eq!((headed("a"), headed("b")), (several, several), "{all:?}");
    }
}

/// atmosd knows how to undo a change to a device, also one that an agent made.
#[test]
fn a_change_to_a_device_is_undone_by_atmosd() {
    let mut s = machine(Hub::Changes);
    let rows = vec![
        json!({"id": "8", "at": 2000, "name": "camera.set", "now": "Logitech BRIO, zoom: 100% → 150%", "undo": true}),
        json!({"id": "7", "at": 1000, "name": "camera.set", "now": "Logitech BRIO, pan: 0° → 3°"}),
    ];
    s.metrics.put(Metric::AtmosChanges, Reading { rows, ..reading(State::Ok, []) });
    let mut rt = app(s, (1040.0, 900.0));
    let all = texts(&rt);
    assert!(all.iter().any(|text| text == "Camera: Zoom"), "{all:?}");
    assert!(all.iter().any(|text| text == "Logitech BRIO: 100% → 150%"), "{all:?}");
    let buttons = |rt: &Runtime<AppState>| {
        let all = rt.elements().into_iter().filter(|e| e.role == "button" && e.path.contains("/list atmos.changes "));
        all.filter(|e| e.label.as_deref().is_some_and(|label| label.starts_with("Undo")))
            .filter_map(|e| e.key)
            .collect::<Vec<_>>()
    };
    let undo = buttons(&rt);
    assert_eq!(undo.len(), 1, "{undo:?}");
    press(&mut rt, &undo[0]);
    assert_eq!(asked(&mut rt), json!({"op": "actions.run", "key": "atmos.undo", "value": {"id": "8"}}));
}
