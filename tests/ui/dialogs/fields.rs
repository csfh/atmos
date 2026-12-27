//! The fields of a dialog, and what is wrong with what was typed.

use crate::{app, asked, key, machine, press, rect_of, refusal, settle, spoken, texts, write};
use atmos::metrics::Metric;
use atmos::{AppState, Hub};
use rune::{Key, KeyEvent, Mods, Runtime};
use serde_json::{Value as Json, json};

/// Why a dialog was refused stays until something else is typed, and the field that was typed in
/// keeps the keyboard.
#[test]
fn a_refusal_goes_once_it_is_corrected() {
    let mut rt = app(machine(Hub::Network), (1040.0, 2400.0));
    rt.poll = Some(atmos::live::poll);
    press(&mut rt, "network.wifi_join button");
    write(&mut rt, "Hidden");
    key(&mut rt, Key::Tab);
    write(&mut rt, "wrong");
    key(&mut rt, Key::Enter);
    settle(&mut rt);
    // While it is under way, nothing can be typed that would be lost with the dialog.
    let read_only = |rt: &Runtime<AppState>| {
        let all = spoken(rt);
        let field = all.iter().find(|(node, _)| node["key"] == "dialog-password").unwrap();
        field.0["states"].to_string().contains("read-only")
    };
    assert!(read_only(&rt));
    write(&mut rt, "er");
    key(&mut rt, Key::Backspace);
    settle(&mut rt);
    assert_eq!((rt.state.typed("dialog-name"), rt.state.typed("dialog-password")), ("Hidden", "wrong"));
    asked(&mut rt);
    rt.state.metrics.answer(1_000_001, Err(refusal("the password is incorrect", "password")));
    rt.invalidate();
    settle(&mut rt);
    let says = |rt: &Runtime<AppState>| texts(rt).contains(&"The password is incorrect.".into());
    let typed_in = |rt: &Runtime<AppState>| rt.elements().iter().find(|e| e.focused).and_then(|e| e.key.clone());
    assert!(says(&rt));
    let (why, field) = (rect_of(&rt, "/problem"), rect_of(&rt, "/dialog-password-field"));
    assert!(why[1] > field[1] && why[1] < field[1] + field[3], "{why:?} is not at {field:?}");
    assert_eq!(typed_in(&rt).as_deref(), Some("dialog-password"));
    assert!(!read_only(&rt) && rt.state.form.sent.is_empty());
    key(&mut rt, Key::Backspace);
    settle(&mut rt);
    assert!(!says(&rt), "it still says what was wrong with something else");
    assert_eq!((rt.state.typed("dialog-name"), rt.state.typed("dialog-password")), ("Hidden", "wron"));
}

/// A long value is wrapped in a field that grows with it. From the seventh line on it scrolls, and has a scroll
/// bar beside the text.
#[test]
fn a_long_value_shows_that_there_is_more_of_it() {
    use atmos::state::{Dialog, Field, Step, Target};
    let mut s = machine(Hub::Environment);
    s.ask(Dialog {
        title: "Change EDITOR".into(),
        body: String::new(),
        fields: vec![Field::new("value", "Value").long()],
        button: "Change".into(),
        danger: false,
        target: Target::Set(Metric::SystemHostname),
        step: Step::Asking,
    });
    let mut rt = app(s, (1040.0, 900.0));
    let bar = |rt: &Runtime<AppState>| {
        let end = "/dialog-value-area/scroll-bar/thumb-slot/thumb";
        let thumb = rt.elements().into_iter().find(|e| e.path.ends_with(end)).unwrap();
        (thumb.fill.a > 0.0).then_some(thumb.rect)
    };
    let tall = |rt: &Runtime<AppState>| rect_of(rt, "/dialog-value-box")[3];
    let one = tall(&rt);
    write(&mut rt, &"/usr/share/folder:".repeat(8));
    let some = tall(&rt);
    assert!(some > one && bar(&rt).is_none(), "{some} after {one}, {:?}", bar(&rt));
    write(&mut rt, &"/usr/share/folder:".repeat(24));
    let ([x, _, w, h], boxed) = (bar(&rt).unwrap(), rect_of(&rt, "/dialog-value-box"));
    assert_eq!(boxed[3], one + 100.0, "it is six lines high at most");
    let text = rect_of(&rt, "/dialog-value-area/scroll/dialog-value");
    assert!(h > 0.0 && h < boxed[3] && x >= text[0] + text[2] && x + w <= boxed[0] + boxed[2]);
    // The text has moved on to where one types.
    assert!((text[1] + text[3] - (boxed[1] + boxed[3])).abs() < 6.0, "{text:?} in {boxed:?}");
}

/// A password can be looked at while it is typed, and is hidden again in the next dialog.
#[test]
fn a_password_can_be_shown() {
    let mut rt = app(machine(Hub::Network), (1040.0, 2400.0));
    let reveal = "dialog-password-reveal";
    let name = |rt: &Runtime<AppState>| {
        let all = spoken(rt);
        let button = all.iter().find(|(node, _)| node["key"] == reveal).expect("a button that shows it");
        button.0["name"].as_str().unwrap_or_default().to_string()
    };
    press(&mut rt, "network.wifi_join button");
    assert!(rt.find("dialog-name-reveal").is_none(), "a name is no secret");
    write(&mut rt, "Hidden");
    key(&mut rt, Key::Tab);
    write(&mut rt, "corect");
    settle(&mut rt);
    let shown = |rt: &Runtime<AppState>| rt.state.form.fields["dialog-password"].is_revealed();
    assert!(!shown(&rt) && name(&rt) == "Show password");
    press(&mut rt, reveal);
    assert!(shown(&rt) && name(&rt) == "Hide password");
    // Whoever typed there goes on.
    write(&mut rt, "!");
    settle(&mut rt);
    assert_eq!(rt.state.typed("dialog-password"), "corect!");
    assert!(!spoken(&rt).iter().any(|(node, _)| node.to_string().contains("corect!")), "it is read out");
    press(&mut rt, reveal);
    assert!(!shown(&rt) && name(&rt) == "Show password");
    // By key, and not in the next one.
    key(&mut rt, Key::Tab);
    key(&mut rt, Key::Enter);
    settle(&mut rt);
    assert!(shown(&rt));
    key(&mut rt, Key::Escape);
    settle(&mut rt);
    press(&mut rt, "network.wifi_join button");
    assert!(!shown(&rt) && name(&rt) == "Show password");
}

/// A field shows an example of what to type, also to a screen reader, and one that tells enough by its label none.
#[test]
fn an_empty_field_shows_an_example() {
    let examples = |hub: Hub, button: &str| {
        let mut rt = app(machine(hub), (560.0, 720.0));
        press(&mut rt, button);
        let said = rt.accessibility_json().to_string();
        let all = said.split("\"placeholder\":\"").skip(1).filter_map(|rest| rest.split('"').next());
        all.filter(|text| text.starts_with("For example")).map(str::to_string).collect::<Vec<_>>()
    };
    let terminal = examples(Hub::Applications, "apps.add_terminal button");
    assert_eq!(terminal, ["For example, System monitor", "For example, btop"]);
    assert_eq!(examples(Hub::Profiles, "profiles.save button"), ["For example, Work"]);
    assert!(examples(Hub::Network, "network.wifi_join button").is_empty());
}

/// Why a dialog was refused stands at the field that it is about, which gets the keyboard.
#[test]
fn a_refusal_stands_at_its_field() {
    let mut rt = app(machine(Hub::Environment), (1040.0, 720.0));
    rt.poll = Some(atmos::live::poll);
    let fields = ["dialog-name", "dialog-value"];
    let red = |rt: &Runtime<AppState>| {
        let wrong =
            |(node, _): &(Json, bool)| node["states"].as_array().is_some_and(|all| all.contains(&json!("invalid")));
        let all: Vec<_> = spoken(rt).into_iter().filter(wrong).map(|(node, _)| node["name"].clone()).collect();
        ["Name", "Value"].map(|name| all.contains(&json!(name)))
    };
    let typed_in = |rt: &Runtime<AppState>| fields.map(|key| rt.state.form.fields[key].focused);
    // It is about what atmosd says, whatever the words are.
    let cases = [
        ("a name can only contain letters, digits, and underscores", "name", [true, false]),
        ("LD_PRELOAD can't be changed here", "name", [true, false]),
        ("enter a single line of text", "value", [false, true]),
        ("the disk is full", "", [false, false]),
        ("a name is not all", "", [false, false]),
    ];
    for (i, (reason, about, at)) in cases.into_iter().enumerate() {
        press(&mut rt, "environment.set button");
        write(&mut rt, "LD_PRELOAD");
        key(&mut rt, Key::Tab);
        write(&mut rt, "x");
        key(&mut rt, Key::Enter);
        rt.state.metrics.answer(1_000_001 + i as u32, Err(refusal(reason, about)));
        rt.invalidate();
        settle(&mut rt);
        assert_eq!(red(&rt), at, "{reason}");
        assert_eq!(typed_in(&rt), if at[0] { [true, false] } else { [false, true] }, "{reason}");
        let (why, value) = (rect_of(&rt, "/problem"), rect_of(&rt, "/dialog-value-field"));
        assert_eq!(why[1] < value[1], at[0], "{reason}: {why:?} and {value:?}");
        // Typing goes on there, and takes it back.
        write(&mut rt, "Y");
        assert_eq!(rt.state.typed(fields[usize::from(!at[0])]), if at[0] { "LD_PRELOADY" } else { "xY" });
        assert!(red(&rt) == [false, false] && !rt.elements().iter().any(|e| e.path.ends_with("/problem")));
        press(&mut rt, "dialog-cancel");
    }
}

/// Joining a network by its name leads to what has to be put right: the name, or the password.
#[test]
fn joining_says_which_field_is_wrong() {
    let (name, password) = (Some("dialog-name"), Some("dialog-password"));
    for (reason, about) in [
        ("no network called My Home is in range", name),
        ("the password must be 8 to 63 characters long", password),
        ("the password is incorrect", password),
        ("a password is required for this network", password),
        ("the network didn't respond. It may be too far away", None),
    ] {
        let mut rt = app(machine(Hub::Network), (1040.0, 900.0));
        rt.poll = Some(atmos::live::poll);
        press(&mut rt, "network.wifi_join button");
        write(&mut rt, "My Home");
        key(&mut rt, Key::Tab);
        write(&mut rt, "password");
        key(&mut rt, Key::Enter);
        let field = about.map_or("", |key| key.trim_start_matches("dialog-"));
        rt.state.metrics.answer(1_000_001, Err(refusal(reason, field)));
        rt.invalidate();
        settle(&mut rt);
        let wrong =
            |(node, _): &(Json, bool)| node["states"].as_array().is_some_and(|all| all.contains(&json!("invalid")));
        assert_eq!(spoken(&rt).iter().filter(|node| wrong(node)).count(), usize::from(about.is_some()), "{reason}");
        // Whoever was in the password stays there if it is about neither.
        let on = ["dialog-name", "dialog-password"].into_iter().find(|key| rt.state.form.fields[*key].focused);
        assert_eq!(on, about.or(password), "{reason}");
        let above = rect_of(&rt, "/problem")[1] < rect_of(&rt, "/dialog-password-field")[1];
        assert_eq!(above, about == name, "{reason}");
        assert_eq!((rt.state.typed("dialog-name"), rt.state.typed("dialog-password")), ("My Home", "password"));
    }
}

/// A press on the name of a field goes to the field, after what is there. Tab selects that, to be typed
/// over.
#[test]
fn a_field_is_entered_by_its_name_and_by_tab() {
    let mut rt = app(machine(Hub::Environment), (1040.0, 1600.0));
    rt.on_key = Some(atmos::ui::on_key);
    press(&mut rt, "environment.set button");
    write(&mut rt, "EDITOR");
    let on = |rt: &Runtime<AppState>| -> Vec<String> {
        rt.state.form.fields.iter().filter(|(_, edit)| edit.focused).map(|(key, _)| key.clone()).collect()
    };
    for (field, typed) in [("dialog-value", "helix"), ("dialog-name", "S")] {
        let [x, y, w, h] = rect_of(&rt, &format!("/{field}-field/label"));
        rt.pointer_down(x + w / 2.0, y + h / 2.0);
        rt.frame(1.0 / 60.0);
        rt.pointer_up(x + w / 2.0, y + h / 2.0);
        settle(&mut rt);
        assert_eq!(on(&rt), [field]);
        write(&mut rt, typed);
    }
    assert_eq!((rt.state.typed("dialog-name"), rt.state.typed("dialog-value")), ("EDITORS", "helix"));

    key(&mut rt, Key::Tab);
    assert_eq!((on(&rt), rt.state.form.fields["dialog-value"].selected()), (vec!["dialog-value".to_string()], "helix"));
    write(&mut rt, "vim");
    assert_eq!(rt.state.typed("dialog-value"), "vim");
    // Only what the keyboard comes to: what it leaves is as it was typed.
    rt.key(KeyEvent { key: Key::Tab, mods: Mods { shift: true, ..Mods::default() } });
    settle(&mut rt);
    assert_eq!((on(&rt), rt.state.form.fields["dialog-name"].selected()), (vec!["dialog-name".to_string()], "EDITORS"));
    assert_eq!((rt.state.typed("dialog-name"), rt.state.typed("dialog-value")), ("EDITORS", "vim"));
}

/// The search is typed over, too, by who comes back to it with Tab.
#[test]
fn tab_selects_what_was_searched_for() {
    let mut rt = app(machine(Hub::Home), (1040.0, 900.0));
    rt.on_key = Some(atmos::ui::on_key);
    press(&mut rt, "search");
    write(&mut rt, "sound");
    assert_eq!(rt.state.search.field.selected(), "");
    let tab = |rt: &mut Runtime<AppState>, shift| {
        rt.key(KeyEvent { key: Key::Tab, mods: Mods { shift, ..Mods::default() } });
        settle(rt);
    };
    tab(&mut rt, false);
    assert!(!rt.state.search.field.focused);
    tab(&mut rt, true);
    assert!(rt.state.search.field.focused);
    assert_eq!(rt.state.search.field.selected(), "sound");
    write(&mut rt, "disks");
    assert_eq!(rt.state.search.field.text, "disks");
}

/// The field that is typed in keeps its place and size as its edge gets stronger, in a sharp window too.
#[test]
fn a_field_stays_put_as_it_is_typed_in() {
    for scale in [1.0, 2.0] {
        let env = rune::Env::new(true, scale);
        let mut rt = Runtime::new(machine(Hub::Network), atmos::ui::view, (1040.0, 900.0), env);
        settle(&mut rt);
        press(&mut rt, "network.wifi_join button");
        let place = |rt: &Runtime<AppState>| {
            ["/dialog-name-box", "/dialog-name", "/dialog-password-box"].map(|end| rect_of(rt, end))
        };
        let first = place(&rt);
        key(&mut rt, Key::Tab);
        settle(&mut rt);
        assert_eq!(place(&rt), first, "at {scale}");
    }
}

/// All of a search path can be seen while a part of it is changed, and one key doesn't replace it all. It has one
/// line, whatever is pasted, and its field has the keys of the others.
#[test]
fn a_long_value_can_be_seen_whole() {
    let paths: Vec<_> = (0..12).map(|i| format!("/usr/lib/one-of-many-{i}")).collect();
    let long = paths.join(":");
    let open = |value: &str| {
        let mut s = machine(Hub::Environment);
        let rows = [json!({"name": "LIBRARIES", "value": value, "mine": true, "secret": false})];
        let table = serde_json::from_value(json!({"state": "ok", "at": 1, "rows": rows})).unwrap();
        s.metrics.put(Metric::EnvironmentVariables, table);
        let mut rt = app(s, (1040.0, 900.0));
        rt.on_key = Some(atmos::ui::on_key);
        press(&mut rt, "list environment.variables LIBRARIES button 0");
        rt
    };
    let high = |rt: &Runtime<AppState>| rect_of(rt, "/dialog-value-box")[3];
    let now = |rt: &Runtime<AppState>| rt.state.typed("dialog-value").to_string();

    // What fits is typed over, as in the other fields, and its field is as high as they are.
    let mut rt = open("/usr/lib/one");
    assert_eq!((high(&rt), rt.state.form.fields["dialog-value"].selected()), (28.0, "/usr/lib/one"));
    write(&mut rt, "x");
    assert_eq!(now(&rt), "x");

    let mut rt = open(&long);
    let lines = high(&rt);
    assert!((68.0..=128.0).contains(&lines), "{lines}");
    write(&mut rt, "x");
    assert_eq!(now(&rt), format!("{long}x"));

    let shift = Mods { shift: true, ..Mods::default() };
    rt.key(KeyEvent { key: Key::Enter, mods: shift });
    settle(&mut rt);
    rt.paste(":/a\n:/b\r\n:/c\n");
    settle(&mut rt);
    write(&mut rt, "y");
    assert_eq!(now(&rt), format!("{long}x:/a:/b:/cy"));

    // It scrolls once it would take too much of the window.
    rt.paste(format!(":{long}").repeat(4));
    settle(&mut rt);
    assert_eq!(high(&rt), 128.0);
    let all = now(&rt);
    key(&mut rt, Key::Tab);
    settle(&mut rt);
    assert_eq!((now(&rt), rt.state.form.fields["dialog-value"].focused), (all.clone(), false));

    rt.key(KeyEvent { key: Key::Tab, mods: shift });
    settle(&mut rt);
    key(&mut rt, Key::Enter);
    settle(&mut rt);
    let value = json!({"name": "LIBRARIES", "value": all});
    assert_eq!(asked(&mut rt), json!({"op": "actions.run", "key": "environment.set", "value": value}));
}
