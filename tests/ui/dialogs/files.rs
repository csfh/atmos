//! Dialogs about files and folders.

use crate::{
    Atmosd, Done, app, asked, choose, choose_path, focused, has_no_dialog, key, machine, plain, press, retype, settle,
    texts, value, write,
};
use atmos::feed::Chosen;
use atmos::state::{Overlay, Step};
use atmos::{AppState, Hub};
use rune::{Key, Runtime};
use serde_json::json;

/// A folder is chosen in the desktop's own dialog, which starts where it is now. Only without one is
/// it typed.
#[test]
fn a_folder_is_chosen_not_typed() {
    let change = "capture.screenshot_folder button 1";
    let mut s = machine(Hub::Capture);
    let now = "/data/Shots".to_string();
    s.feed.put("capture.screenshot_folder", value(now.clone()));
    let mut rt = app(s, (1040.0, 900.0));
    press(&mut rt, change);
    assert!(texts(&rt).iter().all(|t| t != "New value"));
    // Another press does nothing while it is open.
    press(&mut rt, change);
    assert!(rt.state.overlay.is_none());
    // Nor does the folder that it is already, or none.
    for chosen in [Chosen::Path(now.clone()), Chosen::Nothing] {
        let dialog = choose(&mut rt, chosen);
        assert_eq!(dialog, json!({"kind": "folder", "title": "Save screenshots in", "from": now}));
        assert!(!rt.state.feed.is_busy("capture.screenshot_folder") && rt.state.feed.requests().is_empty());
        press(&mut rt, change);
    }
    choose_path(&mut rt, "/data/my shots");
    let want = json!({"op": "metrics.set", "key": "capture.screenshot_folder", "value": "/data/my shots"});
    assert_eq!(asked(&rt), want);
    rt.state.feed.answer(1_000_001, Ok(Default::default()));

    // The desktop has no dialog for files.
    press(&mut rt, change);
    has_no_dialog(&mut rt);
    assert!(matches!(&rt.state.overlay, Some(Overlay::Dialog(dialog)) if dialog.asks.fields.len() == 1));
    assert!(
        texts(&rt).iter().any(|t| t.ends_with("Enter the path of a folder, for example ~/Pictures.")),
        "{:?}",
        texts(&rt)
    );
}

/// What was chosen may not be something that Atmos can use. That is told where the button is, and nothing is typed.
#[test]
fn what_can_not_be_chosen_is_told() {
    let why = "Choose a file on this machine.";
    for (hub, button) in [(Hub::Capture, "capture.screenshot_folder button 1"), (Hub::Omafile, "omafile.save button")] {
        let mut rt = app(machine(hub), (1040.0, 900.0));
        press(&mut rt, button);
        choose(&mut rt, Chosen::Failed(why.into()));
        assert!(texts(&rt).iter().any(|t| t == why), "{button}: {:?}", texts(&rt));
        assert!(rt.state.overlay.is_none() && rt.state.feed.requests().is_empty());
        // It can be tried again.
        press(&mut rt, button);
        choose(&mut rt, Chosen::Nothing);
    }
}

/// Where a path has to be typed, the dialog says why, which files fit, and how a path is written.
#[test]
fn a_typed_path_is_explained() {
    for (hub, button, says) in [
        (Hub::Omafile, "omafile.use button", "Enter the path of a .md file, for example ~/example.md."),
        (Hub::Accounts, "accounts.picture button 0", "a .png, .jpg, .jpeg, or .webp file, for example ~/example.png."),
        (Hub::Omafile, "omafile.save button", "Enter where to save the file."),
    ] {
        let mut rt = app(machine(hub), (560.0, 900.0));
        // The desktop has no dialog for files.
        press(&mut rt, button);
        has_no_dialog(&mut rt);
        let said = texts(&rt).into_iter().find(|t| t.contains("didn't open")).unwrap_or_else(|| panic!("{button}"));
        assert!(said.ends_with(says), "{said}");
        // An example is on one line.
        let drawn = rt
            .elements()
            .into_iter()
            .find(|e| e.path.ends_with("/dialog/body-area/body/held/about/text"))
            .and_then(|e| e.text)
            .unwrap();
        assert!(!drawn.contains("~/") || drawn.contains("~/\u{2060}example."), "{drawn:?}");
    }
}

/// What atmosd answers when it is asked what a settings file would change.
fn would(names: &str) -> Done {
    Done { would: names.split_whitespace().map(Into::into).collect(), ..Done::default() }
}

/// Nothing stays of the path that was typed for a settings file, or it would keep the keyboard, and Ctrl+Z.
#[test]
fn a_typed_settings_file_leaves_nothing_behind() {
    let mut rt = app(machine(Hub::Omafile), (1040.0, 900.0));
    // The desktop has no dialog for files.
    press(&mut rt, "omafile.use button");
    has_no_dialog(&mut rt);
    write(&mut rt, "/data/omafile.md");
    press(&mut rt, "dialog-accept");
    asked(&rt);
    for (n, done) in [(1, would("windows.border")), (2, "1 setting changed.".into())] {
        rt.state.feed.answer(1_000_000 + n, Ok(done));
        settle(&mut rt);
        if n == 1 {
            press(&mut rt, "dialog-accept");
            assert_eq!(asked(&rt)["value"]["check"], false);
        }
    }
    assert!(rt.state.overlay.is_none() && rt.state.form.fields.is_empty(), "{:?}", rt.state.form.fields.keys());
}

/// A settings file can change dozens of settings at once, so it is first only checked, and nothing changes before
/// somebody agrees.
#[test]
fn a_settings_file_tells_what_it_would_change() {
    let button = "omafile.use button";
    let sent = |check: bool| json!({"op": "actions.run", "key": "omafile.use", "value": {"file": "/data/omafile.md", "check": check}});
    let mentions = |rt: &Runtime<AppState>, what: &str| texts(rt).iter().any(|t| t.contains(what));
    for typed in [false, true] {
        let open = || {
            let mut rt = app(machine(Hub::Omafile), (560.0, 900.0));
            press(&mut rt, button);
            if typed {
                has_no_dialog(&mut rt);
                retype(&mut rt, "dialog-file", "/data/omafile.md");
                press(&mut rt, "dialog-accept");
            } else {
                choose_path(&mut rt, "/data/omafile.md");
            }
            settle(&mut rt);
            assert_eq!(asked(&rt), sent(true));
            rt
        };
        let answered = |differs: &str| {
            let mut rt = open();
            let nothing = "Nothing in this file would change your settings.";
            let done = if differs.is_empty() { nothing.into() } else { would(differs) };
            rt.state.feed.answer(1_000_001, Ok(done));
            settle(&mut rt);
            rt
        };
        let mut rt = answered("appearance.theme windows.border");
        assert!(mentions(&rt, "Load the settings from omafile.md?"), "{:?}", texts(&rt));
        assert!(
            mentions(&rt, "This changes 2 settings: Theme in Appearance and Border in Windows."),
            "{:?}",
            texts(&rt)
        );
        let focused = focused(&rt).and_then(|e| e.label);
        assert_eq!(focused.as_deref(), Some("Cancel"), "typed: {typed}");
        assert!(
            rt.state.feed.requests().is_empty() && !texts(&rt).iter().any(|t| t == "appearance.theme windows.border")
        );
        press(&mut rt, "dialog-accept");
        assert_eq!(asked(&rt), sent(false));
        rt.state.feed.answer(1_000_002, Ok("2 settings changed.".into()));
        settle(&mut rt);
        assert!(rt.state.overlay.is_none() && mentions(&rt, "2 settings changed."), "{:?}", texts(&rt));

        // Whoever doesn't agree has nothing changed.
        let mut rt = answered("windows.border");
        assert!(mentions(&rt, "This changes 1 setting: Border in Windows."));
        key(&mut rt, Key::Escape);
        settle(&mut rt);
        assert!(rt.state.overlay.is_none() && rt.state.feed.requests().is_empty());

        // Of many it tells the pages.
        let many =
            "appearance.theme appearance.font windows.gaps_in windows.gaps_out windows.border bar.position idle.lock";
        assert!(mentions(&answered(many), "This changes 7 settings in Appearance, Windows, Bar, and Idle."));

        // Nothing to do is no question.
        let rt = answered("");
        assert!(
            rt.state.overlay.is_none() && mentions(&rt, "Nothing in this file would change your settings."),
            "{:?}",
            texts(&rt)
        );

        let mut rt = open();
        rt.state.feed.answer(1_000_001, Err("/data/omafile.md is not an Omafile".into()));
        settle(&mut rt);
        assert!(
            mentions(&rt, "/data/omafile.md is not an Omafile") && !rt.state.feed.is_busy("omafile.use"),
            "{:?}",
            texts(&rt)
        );
        assert_eq!(rt.state.overlay.is_some(), typed);
    }
}

/// Settings that a file or a profile couldn't change are told by the names on their pages, and not as if all went
/// well. Whoever has gone to another page is told there, for as long as it takes to see it.
#[test]
fn settings_that_did_not_change_are_told() {
    let missed = |names: [&str; 2], reason: &str| json!({"names": names, "reason": reason});
    let done = Done {
        missed: vec![
            missed(["windows.gaps_out", "windows.border"], "the change had no effect"),
            missed(["security.firewall", "Hello, you"], "not allowed in settings files and profiles"),
        ],
        ..Done::from("2 settings changed.")
    };
    let told = "2 settings changed. Couldn't change Outer gaps and Border in Windows: the change had no effect.";
    for (hub, button) in [(Hub::Omafile, "omafile.use button"), (Hub::Profiles, "list profiles.saved Night button 0")] {
        for leaves in [false, true] {
            let mut rt = app(machine(hub), (1040.0, 900.0));
            press(&mut rt, button);
            if hub == Hub::Omafile {
                choose_path(&mut rt, "/data/omafile.md");
                asked(&rt);
                rt.state.feed.answer(1_000_001, Ok(would("windows.border")));
                settle(&mut rt);
                press(&mut rt, "dialog-accept");
            }
            asked(&rt);
            if leaves {
                rt.state.open(Hub::Home);
            }
            let id = if hub == Hub::Omafile { 1_000_002 } else { 1_000_001 };
            rt.state.feed.answer(id, Ok(done.clone()));
            settle(&mut rt);
            let line =
                rt.elements().into_iter().find(|e| e.text.as_deref().is_some_and(|t| plain(t).starts_with(told)));
            let line = line.unwrap_or_else(|| panic!("{hub:?} {leaves}: {:?}", texts(&rt)));
            assert!(plain(line.text.as_deref().unwrap()).contains("Firewall in Security"), "{:?}", line.text);
            assert_eq!(rt.state.toasts.all.len(), usize::from(leaves));
            assert!(rt.state.toasts.all.iter().all(|toast| toast.failed && toast.until.is_none()));
        }
    }
}

/// How it went with a file that was chosen is told in the row of its button.
#[test]
fn what_became_of_a_chosen_file_is_told() {
    for (hub, action) in [
        (Hub::Diagnostics, "diagnostics.save"),
        (Hub::Omafile, "omafile.save"),
        (Hub::Appearance, "appearance.add_wallpaper"),
        (Hub::Accounts, "accounts.set_picture"),
    ] {
        let button = if hub == Hub::Accounts { "accounts.picture button 0" } else { &format!("{action} button") };
        for (answer, says) in [
            (Ok("Saved to /data/a.md".into()), "Saved to /data/a.md"),
            (Err("access to /data was denied"), "Access to /data was denied."),
        ] {
            let mut rt = app(machine(hub), (1040.0, 4000.0));
            press(&mut rt, button);
            choose_path(&mut rt, "/data/a.md");
            assert_eq!(asked(&rt)["key"], action);
            rt.state.feed.answer(1_000_001, answer.map_err(Into::into));
            settle(&mut rt);
            assert_eq!(texts(&rt).iter().filter(|t| *t == says).count(), 1, "{action}: {:?}", texts(&rt));
        }
    }
}

/// What is wrong with a path that was typed is told at its field.
#[test]
fn a_wrong_path_is_marked() {
    let save = "omafile.save button";
    for why in [
        "~/shut/a.md doesn't exist",
        "access to ~/shut/a.md was denied",
        "access to ~/shut was denied",
        "choose a PNG, JPEG, or WebP picture",
    ] {
        let mut rt = app(machine(Hub::Omafile), (560.0, 900.0));
        // The desktop has no dialog for files.
        press(&mut rt, save);
        has_no_dialog(&mut rt);
        retype(&mut rt, "dialog-file", "~/shut/a.md");
        press(&mut rt, "dialog-accept");
        rt.state.feed.answer(1_000_001, Err((why, "file").into()));
        settle(&mut rt);
        let Some(Overlay::Dialog(dialog)) = &rt.state.overlay else { panic!("it closed") };
        assert!(
            matches!(&dialog.step, Step::Refused(said, Some(about)) if said.contains(&why[1..]) && about == "file"),
            "{why}"
        );
    }
}

/// A report goes where one likes. Where the desktop has no dialog for files, the path is typed.
#[test]
fn a_report_is_saved_where_one_likes() {
    let save = "diagnostics.save button";
    let mut rt = app(machine(Hub::Diagnostics), (1040.0, 1600.0));
    press(&mut rt, save);
    let dialog = choose_path(&mut rt, "/data/for Ann.md");
    assert_eq!(dialog, json!({"kind": "save", "title": "Save a report", "name": "atmos-report.md"}));
    let want = |file: &str| json!({"op": "actions.run", "key": "diagnostics.save", "value": {"file": file}});
    assert_eq!(asked(&rt), want("/data/for Ann.md"));
    rt.state.feed.answer(1_000_001, Ok("Saved to /data/for Ann.md".into()));

    // The desktop has no dialog for files.
    press(&mut rt, save);
    has_no_dialog(&mut rt);
    assert!(texts(&rt).contains(&"Path".into()), "{:?}", texts(&rt));
    assert_eq!(rt.state.field("dialog-file").text, "~/atmos-report.md");
    // The name that is there can be used as it is.
    press(&mut rt, "dialog-accept");
    assert_eq!(asked(&rt), want("~/atmos-report.md"));
}
