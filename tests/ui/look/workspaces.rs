//! Workspaces and profiles.

use crate::{app, asked, machine, plain, press, settle, single, texts};
use atmos::metrics::{Metric, State, Value};
use atmos::{AppState, Hub};
use rune::{Key, KeyEvent, Mods, Runtime};
use serde_json::{Value as Json, json};

/// A profile says what it would change, before it does, and is only replaced when that is asked for.
#[test]
fn a_profile_says_what_it_changes() {
    let mut s = machine(Hub::Profiles);
    let row = |name: &str, settings: u32, differs: &str| json!({"name": name, "settings": settings, "active": differs.is_empty(), "differs": differs});
    let many = "appearance.dark windows.border bar.position idle.lock idle.dim";
    let rows = [row("Day", 52, ""), row("Night", 52, many), row("Talk", 1, "notifications.do_not_disturb")];
    let table = json!({"state": "ok", "at": 1, "rows": rows});
    s.metrics.put(Metric::ProfilesSaved, serde_json::from_value(table).unwrap());
    let mut rt = app(s, (1040.0, 900.0));
    let all = texts(&rt);
    for want in [
        "52 settings",
        "Changes 5 settings in Appearance, Windows, and 2 more",
        "Changes Do Not Disturb in Notifications",
    ] {
        assert!(all.iter().any(|t| t == want), "no {want}: {all:?}");
    }
    // The one in use is as things are now already.
    assert_eq!(all.iter().filter(|t| *t == "Use").count(), 2);
    press(&mut rt, "list profiles.saved Night › Update");
    assert!(rt.state.metrics.unsent.is_empty(), "it asks first");
    press(&mut rt, "dialog-accept");
    assert_eq!(asked(&mut rt), json!({"op": "actions.run", "key": "profiles.update", "value": {"name": "Night"}}));
}

/// A workspace has a layout of its own until it is given the default again, and one above ten is there only then.
#[test]
fn a_workspace_has_a_layout_of_its_own() {
    let mut s = machine(Hub::Windows);
    let rows = json!({"state": "ok", "rows": [{"workspace": "12", "layout": "floating"}, {"workspace": "3", "layout": "scrolling"}]});
    s.metrics.put(Metric::WorkspacesLayouts, serde_json::from_value(rows).unwrap());
    let mut rt = app(s, (1040.0, 2400.0));
    let shown: Vec<_> = texts(&rt).iter().map(|t| plain(t)).filter(|t| t.starts_with("Workspace ")).collect();
    assert_eq!((shown.len(), shown[2].as_str(), shown[10].as_str()), (11, "Workspace 3", "Workspace 12"));
    let set = |layout: &str| json!({"op": "actions.run", "key": "workspaces.set_layout", "value": {"workspace": "3", "layout": layout}});
    press(&mut rt, "list workspaces.layouts 3 Tiling layout-trigger");
    press(&mut rt, "option-default");
    settle(&mut rt);
    assert_eq!(asked(&mut rt), set("default"));
    rt.state.metrics.answer(1_000_001, Ok(String::new()));
    rt.state.tell(1.0);
    rt.on_key = Some(atmos::ui::on_key);
    rt.invalidate();
    settle(&mut rt);
    rt.key(KeyEvent { key: Key::Command('z'), mods: Mods { ctrl: true, cmd: true, ..Mods::default() } });
    settle(&mut rt);
    assert_eq!(asked(&mut rt), set("scrolling"));
}

/// The display of a workspace is chosen for good: one that is kept when empty stays so, what fails is
/// said in its row, and all of it can be taken back.
#[test]
fn a_workspace_moves_with_all_it_has() {
    let undo = |rt: &mut Runtime<AppState>| {
        rt.key(KeyEvent { key: Key::Command('z'), mods: Mods { ctrl: true, cmd: true, ..Mods::default() } });
        settle(rt);
    };
    let mut s = machine(Hub::Workspaces);
    let mut both = s.metrics.get(Metric::DisplaysConnected).clone();
    both.rows.truncate(1);
    let mut second = both.rows[0].clone();
    (second["name"], second["title"]) = (json!("DP-9"), json!("Desk"));
    both.rows.push(second);
    s.metrics.put(Metric::DisplaysConnected, both);
    let first = s.metrics.get(Metric::DisplaysConnected).rows[0]["name"].clone();
    let rule = json!({"workspace": "4", "display": first, "persistent": true, "removable": true});
    let rules = json!({"state": "ok", "at": 1, "rows": [rule]});
    s.metrics.put(Metric::WorkspacesRules, serde_json::from_value(rules).unwrap());
    let mut rt = app(s, (1040.0, 1400.0));
    rt.on_key = Some(atmos::ui::on_key);
    let assign = |display: &Json| {
        let value = json!({"workspace": "4", "display": display, "persistent": true});
        json!({"op": "actions.run", "key": "workspaces.assign", "value": value})
    };
    let release = json!({"op": "actions.run", "key": "workspaces.release", "value": {"workspace": "4"}});
    let choose = |rt: &mut Runtime<AppState>, option: &str| {
        press(rt, "list workspaces.rules 4 Display-trigger");
        press(rt, &format!("option-{option}"));
        settle(rt);
        asked(rt)
    };
    let mut answered = 0;
    let mut answer = |rt: &mut Runtime<AppState>, how: Result<String, String>| {
        answered += 1;
        rt.state.metrics.answer(1_000_000 + answered, how);
        rt.state.tell(1.0);
        rt.invalidate();
        settle(rt);
    };
    let says = |rt: &Runtime<AppState>, what: &str| texts(rt).iter().any(|t| t == what);

    assert_eq!(choose(&mut rt, "DP-9"), assign(&json!("DP-9")));
    answer(&mut rt, Ok(String::new()));
    undo(&mut rt);
    assert_eq!(asked(&mut rt), assign(&first));
    answer(&mut rt, Ok(String::new()));
    let said = rt.state.toasts.iter().map(|t| t.text.clone()).collect::<Vec<_>>();
    assert!(said.len() == 1 && said[0].starts_with("Display of Workspace 4 is back to "), "{said:?}");

    assert_eq!(choose(&mut rt, "-"), release);
    answer(&mut rt, Err("Hyprland is busy".into()));
    assert!(says(&rt, "Hyprland is busy."), "{:?}", texts(&rt));
    // It is no news once something else was chosen.
    assert_eq!(choose(&mut rt, "DP-9"), assign(&json!("DP-9")));
    answer(&mut rt, Ok(String::new()));
    assert!(!says(&rt, "Hyprland is busy."));
    assert_eq!(choose(&mut rt, "-"), release);
    answer(&mut rt, Ok(String::new()));
    // It goes back to where it was right before that.
    undo(&mut rt);
    assert_eq!(asked(&mut rt), assign(&json!("DP-9")));
    answer(&mut rt, Ok(String::new()));

    // The switch is flipped for the display that was chosen just now, though the row says another still.
    assert_eq!(choose(&mut rt, "eDP-1"), assign(&first));
    assert_eq!(choose(&mut rt, "DP-9"), assign(&json!("DP-9")));
    press(&mut rt, "list workspaces.rules 4 switch");
    let let_go = json!({"workspace": "4", "display": "DP-9", "persistent": false});
    assert_eq!(asked(&mut rt)["value"], let_go);
}

/// Hyprland has more layouts than are on offer. Whoever set another sees which, and can still pick one of these.
#[test]
fn a_layout_set_elsewhere_can_be_changed() {
    for width in [560.0, 1040.0] {
        let mut s = machine(Hub::Windows);
        s.metrics.put(Metric::WindowsLayout, single(State::Ok, Value::Text("master".into())));
        let mut rt = app(s, (width, 2000.0));
        let says = "Set to “master” outside Atmos.";
        assert!(texts(&rt).contains(&says.into()), "{width}: {:?}", texts(&rt));
        if width > 600.0 {
            press(&mut rt, "windows.layout-dwindle");
            assert_eq!(asked(&mut rt), json!({"op": "metrics.set", "key": "windows.layout", "value": "dwindle"}));
        }
    }
}
