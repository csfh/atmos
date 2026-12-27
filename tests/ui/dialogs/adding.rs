//! Dialogs that add something to a list.

use crate::{announced, app, asked, key, machine, plain, press, reading, rect_of, refusal, settle, texts, write};
use atmos::metrics::{Done, Metric, Reading, State};
use atmos::state::{Overlay, Step};
use atmos::{AppState, Hub};
use rune::{Key, Runtime};
use serde_json::{Value as Json, json};

/// A variable that is there already isn't lost without a word when one of its name is added.
#[test]
fn adding_a_variable_says_what_it_replaces() {
    let mut rt = app(machine(Hub::Environment), (1040.0, 720.0));
    press(&mut rt, "environment.set button");
    let says = |rt: &Runtime<AppState>, what: &str| texts(rt).iter().any(|t| t == what);
    let replaces = |rt: &Runtime<AppState>| texts(rt).iter().any(|t| t.contains("This replaces the current value"));
    write(&mut rt, "EDITO");
    assert!(!replaces(&rt) && !says(&rt, "Replace"));
    write(&mut rt, "R");
    assert!(says(&rt, "This replaces the current value, “nvim”."), "{:?}", texts(&rt));
    assert!(says(&rt, "Replace"));
    // Another name is another variable.
    write(&mut rt, "S");
    assert!(!replaces(&rt) && !says(&rt, "Replace"));
    key(&mut rt, Key::Escape);

    // To change one is to replace it: that needs no word.
    press(&mut rt, "list environment.variables OMARCHY_SCREENSHOT_DIR button 0");
    assert!(!replaces(&rt) && !says(&rt, "Replace"));
    key(&mut rt, Key::Escape);

    // One that is new stays new, also when the list has it before the dialog is gone.
    press(&mut rt, "environment.set button");
    write(&mut rt, "NEW");
    key(&mut rt, Key::Tab);
    write(&mut rt, "1");
    press(&mut rt, "dialog-accept");
    let table = json!({"state": "ok", "at": 2, "rows": [{"mine": true, "secret": false, "name": "NEW", "value": "1"}]});
    rt.state.metrics.put(Metric::EnvironmentVariables, serde_json::from_value(table).unwrap());
    rt.invalidate();
    settle(&mut rt);
    assert!(rt.find("dialog-accept").is_some() && !replaces(&rt) && !says(&rt, "Replace"));
}

/// A web app needs a name and an address, and what is wrong with one of them is said below it.
#[test]
fn a_web_app_is_added_by_its_address() {
    let mut rt = app(machine(Hub::Applications), (1040.0, 720.0));
    rt.poll = Some(atmos::live::poll);
    press(&mut rt, "apps.add_web button");
    write(&mut rt, "Calendar");
    key(&mut rt, Key::Enter);
    let focused = |rt: &Runtime<AppState>, name: &str| rt.state.form.fields[&format!("dialog-{name}")].focused;
    assert!(rt.state.metrics.unsent.is_empty() && focused(&rt, "address"));
    write(&mut rt, "ftp://example.com");
    key(&mut rt, Key::Enter);
    let value = json!({"name": "Calendar", "address": "ftp://example.com"});
    assert_eq!(asked(&mut rt), json!({"op": "actions.run", "key": "apps.add_web", "value": value}));
    let answers = [
        ("the website address has to start with https:// or http://", "address"),
        ("there is already an app called Calendar", "name"),
        ("the name can't contain /", "name"),
    ];
    for (n, (why, about)) in (1..).zip(answers) {
        rt.state.metrics.answer(1_000_000 + n, Err(refusal(why, about)));
        rt.state.tell(1.0);
        rt.invalidate();
        settle(&mut rt);
        assert!(focused(&rt, about), "{why}: {:?}", texts(&rt));
        assert!(texts(&rt).iter().any(|t| plain(t).to_lowercase().contains(&why.to_lowercase())), "{:?}", texts(&rt));
        press(&mut rt, "dialog-accept");
        asked(&mut rt);
    }
}

/// The message may be left out. The time goes to atmosd as it was typed, and what it says of one that is none stands
/// at its field.
#[test]
fn a_reminder_needs_only_its_time() {
    let mut rt = app(machine(Hub::Notifications), (1040.0, 720.0));
    rt.poll = Some(atmos::live::poll);
    press(&mut rt, "notifications.add_reminder button");
    let refusals = ["the time has to look like 30 min, 1 h 20 min, or 14:30", "the time can be up to 24 h"];
    for (job, (typed, why)) in (1_000_001..).zip(["soon", "25 h"].into_iter().zip(refusals)) {
        *rt.state.field("dialog-time") = rune::TextEdit::new(typed);
        rt.invalidate();
        settle(&mut rt);
        press(&mut rt, "dialog-accept");
        let sent = json!({"op": "actions.run", "key": "notifications.add_reminder", "value": {"time": typed}});
        assert_eq!(asked(&mut rt), sent);
        rt.state.metrics.answer(job, Err(refusal(why, "time")));
        rt.invalidate();
        settle(&mut rt);
        assert!(rt.state.form.fields["dialog-time"].focused, "{:?}", texts(&rt));
        assert!(texts(&rt).iter().any(|t| plain(t).contains(&why[1..])), "{:?}", texts(&rt));
        let Some(Overlay::Dialog(dialog)) = &rt.state.overlay else { panic!("{:?}", texts(&rt)) };
        assert!(matches!(&dialog.step, Step::Refused(_, Some("time"))), "{why}");
    }
    *rt.state.field("dialog-time") = rune::TextEdit::new("2:30 pm");
    rt.invalidate();
    settle(&mut rt);
    press(&mut rt, "dialog-accept");
    let sent = json!({"op": "actions.run", "key": "notifications.add_reminder", "value": {"time": "2:30 pm"}});
    assert_eq!(asked(&mut rt), sent);
}

/// The new one is marked, also where another has the same message or it has none.
#[test]
fn a_new_reminder_is_marked_in_the_list() {
    let row = |unit: &str, message: &str| json!({"unit": unit, "message": message, "left": 300, "at": 1_798_170_300_000_i64, "clock": "8:25 AM"});
    let mut rt = app(machine(Hub::Notifications), (1040.0, 900.0));
    rt.poll = Some(atmos::live::poll);
    let mut rows = vec![row("a", "Tea"), row("b", "90 minute reminder")];
    for (n, unit, typed, called) in [(1, "c", "Tea", "Tea"), (2, "d", "", "5 minute reminder")] {
        let put = |rt: &mut Runtime<AppState>, rows: &[Json]| {
            rt.state
                .metrics
                .put(Metric::NotificationsReminders, Reading { rows: rows.to_vec(), ..reading(State::Ok, []) });
            rt.invalidate();
            settle(rt);
            settle(rt);
        };
        put(&mut rt, &rows);
        press(&mut rt, "notifications.add_reminder button");
        write(&mut rt, "5");
        key(&mut rt, Key::Tab);
        write(&mut rt, typed);
        press(&mut rt, "dialog-accept");
        asked(&mut rt);
        rt.state.metrics.answer(1_000_000 + n, Ok(Default::default()));
        rows.insert(0, row(unit, called));
        put(&mut rt, &rows);
        assert_eq!(rt.state.arrival.sought, Some(format!("list notifications.reminders {unit}")));
        assert!(announced(&rt).contains(&format!("{called} was added to the list")), "{:?}", announced(&rt));
    }
}

/// A terminal app needs a name and a command, and goes the way of a web app: it is shown, and can be taken back.
#[test]
fn a_terminal_app_is_added_by_its_command() {
    let mut rt = app(machine(Hub::Applications), (1040.0, 720.0));
    rt.poll = Some(atmos::live::poll);
    press(&mut rt, "apps.add_terminal button");
    write(&mut rt, "Containers");
    key(&mut rt, Key::Enter);
    write(&mut rt, "lazydoker");
    key(&mut rt, Key::Enter);
    let value = json!({"name": "Containers", "command": "lazydoker"});
    assert_eq!(asked(&mut rt), json!({"op": "actions.run", "key": "apps.add_terminal", "value": value}));
    let why = "the command starts with lazydoker, which isn't an installed program";
    rt.state.metrics.answer(1_000_001, Err(refusal(why, "command")));
    rt.state.tell(1.0);
    rt.invalidate();
    settle(&mut rt);
    assert!(rt.state.form.fields["dialog-command"].focused, "{:?}", texts(&rt));
    assert!(texts(&rt).iter().any(|t| plain(t).to_lowercase().contains(why)), "{:?}", texts(&rt));
    press(&mut rt, "dialog-accept");
    asked(&mut rt);
    rt.state.metrics.answer(1_000_002, Ok(Default::default()));
    rt.invalidate();
    settle(&mut rt);
    assert!(rt.state.overlay.is_none());
}

/// Saving under the name of a profile that is there updates that one, and says so first.
#[test]
fn saving_a_profile_again_replaces_it() {
    let mut rt = app(machine(Hub::Profiles), (1040.0, 720.0));
    let says = |rt: &Runtime<AppState>, what: &str| texts(rt).iter().any(|t| t == what);
    let sent = |action: &str, name: &str| json!({"op": "actions.run", "key": action, "value": {"name": name}});
    press(&mut rt, "profiles.save button");
    write(&mut rt, "Days");
    assert!(!says(&rt, "Replace"));
    press(&mut rt, "dialog-accept");
    assert_eq!(asked(&mut rt), sent("profiles.save", "Days"));
    rt.state.metrics.answer(1_000_001, Err("the disk is full".into()));
    rt.state.settle_dialog();
    rt.invalidate();
    settle(&mut rt);

    key(&mut rt, Key::End);
    key(&mut rt, Key::Backspace);
    settle(&mut rt);
    assert!(says(&rt, "This replaces the profile with the same name.") && says(&rt, "Replace"), "{:?}", texts(&rt));
    press(&mut rt, "dialog-accept");
    assert_eq!(asked(&mut rt), sent("profiles.update", "Day"));
    rt.state.metrics.answer(1_000_002, Ok(Default::default()));
    rt.state.settle_dialog();
    rt.invalidate();
    settle(&mut rt);
    assert!(rt.find("dialog-accept").is_none(), "it is done, so the dialog is gone");
}

/// What was just added is marked in its list and in view, wherever that puts it.
#[test]
fn what_was_added_is_shown() {
    let apps = |names: &[String]| {
        let row = |name: &String| json!({"id": name, "name": name, "comment": "", "source": "", "icon": "", "at_login": false, "command": ""});
        Reading { rows: names.iter().map(row).collect(), ..reading(State::Ok, []) }
    };
    for (count, height) in [(8, 1400.0), (30, 700.0), (80, 700.0)] {
        let names: Vec<String> = (0..count).map(|n| format!("App {n:02}")).collect();
        let mut rt = app(machine(Hub::Applications), (1040.0, height));
        rt.poll = Some(atmos::live::poll);
        rt.state.metrics.put(Metric::AppsInstalled, apps(&names));
        press(&mut rt, "apps.add_web button");
        write(&mut rt, "Zoo");
        key(&mut rt, Key::Enter);
        write(&mut rt, "example.com");
        key(&mut rt, Key::Enter);
        asked(&mut rt);
        rt.state.metrics.answer(1_000_001, Ok(Default::default()));
        rt.invalidate();
        settle(&mut rt);
        assert!(rt.state.overlay.is_none() && rt.state.arrival.sought.is_none(), "{count}: it isn't there yet");
        let before = rt.state.scroll.at.get()[0];
        rt.state.metrics.put(Metric::AppsInstalled, apps(&[names, vec!["Zoo".into()]].concat()));
        rt.invalidate();
        settle(&mut rt);
        settle(&mut rt);
        assert_eq!(rt.state.arrival.sought.as_deref(), Some("list apps.installed Zoo"), "{count}");
        let [_, y, _, h] = rect_of(&rt, "/list apps.installed Zoo");
        assert!(y > 46.0 && y + h < height, "{count}: {y}");
        assert_eq!(rt.state.scroll.at.get()[0] == before, count == 8, "{count}: it scrolls only if it has to");
        assert_eq!(rt.state.focus.key.as_deref(), Some("apps.add_web button"));
        assert!(announced(&rt).contains(&"Zoo was added to the list".to_string()), "{:?}", announced(&rt));
    }
}

/// Several may have the same name, and then the one that was added is marked. Nothing is if it was refused, though
/// its name is there.
#[test]
fn what_was_added_is_told_from_others_of_its_name() {
    let shows = |rt: &mut Runtime<AppState>, metric: Metric, rows: &[Json]| {
        rt.state.metrics.put(metric, Reading { rows: rows.to_vec(), ..reading(State::Ok, []) });
        rt.invalidate();
        settle(rt);
        settle(rt);
        rt.state.arrival.sought.clone()
    };
    let answers = |rt: &mut Runtime<AppState>, n: u32, answer: Result<Done, String>| {
        asked(rt);
        rt.state.metrics.answer(1_000_000 + n, answer.map_err(Into::into));
        rt.invalidate();
        settle(rt);
    };

    let hook = |path: &str| json!({"path": path, "name": "10-lamp.sh", "title": "Lamp", "event": path.split('.').next(), "on": true});
    let mut rows = vec![hook("font-set.d/10-lamp.sh")];
    let mut rt = app(machine(Hub::Hooks), (1040.0, 900.0));
    rt.poll = Some(atmos::live::poll);
    shows(&mut rt, Metric::HooksScripts, &rows);
    for (n, event, answer) in [(1, "font-set", Err("it exists".to_string())), (2, "theme-set", Ok(Default::default()))]
    {
        press(&mut rt, "hooks.add-trigger");
        press(&mut rt, &format!("option-{event}"));
        rt.resolve_file_dialog(Some("/data/10-lamp.sh".into())).unwrap();
        settle(&mut rt);
        assert_eq!(rt.state.arrival.sought, None, "{event}: it isn't known yet");
        answers(&mut rt, n, answer);
        assert_eq!(rt.state.arrival.sought, None, "{event}");
    }
    rows.push(hook("theme-set.d/10-lamp.sh"));
    let sought = shows(&mut rt, Metric::HooksScripts, &rows);
    assert_eq!(sought.as_deref(), Some("list hooks.scripts theme-set.d/10-lamp.sh"));
    assert!(announced(&rt).contains(&"Lamp was added to the list".to_string()), "{:?}", announced(&rt));

    let shortcut = |keys: &str| json!({"id": keys, "keys": keys, "does": "Files", "also": [], "command": "nautilus"});
    let sequence = |keys: &str| json!({"keys": keys, "text": "Files", "own": true});
    for (hub, metric, action, typed, rows, row) in [
        (
            Hub::Keybindings,
            Metric::KeysShortcuts,
            "keys.add_shortcut",
            &["shift super f", "Files", "nautilus"][..],
            [shortcut("Super + F"), shortcut("Super + Shift + F")],
            "list keys.shortcuts Super + Shift + F",
        ),
        (
            Hub::Input,
            Metric::InputCompose,
            "input.add_compose",
            &["SPACE f", "Files"][..],
            [sequence("f i"), sequence("Space f")],
            "list input.compose Space f",
        ),
    ] {
        let mut rt = app(machine(hub), (1040.0, 3000.0));
        rt.poll = Some(atmos::live::poll);
        shows(&mut rt, metric, &rows[..1]);
        press(&mut rt, &format!("{action} button"));
        for (i, text) in typed.iter().enumerate() {
            if i > 0 {
                key(&mut rt, Key::Tab);
            }
            write(&mut rt, text);
        }
        press(&mut rt, "dialog-accept");
        answers(&mut rt, 1, Ok(Default::default()));
        assert_eq!(rt.state.arrival.sought, None, "{hub:?}: only the other is there");
        assert_eq!(shows(&mut rt, metric, &rows).as_deref(), Some(row));
    }
}
