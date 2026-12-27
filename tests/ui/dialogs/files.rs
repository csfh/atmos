//! Dialogs about files and folders.

use crate::{app, asked, key, machine, press, refusal, settle, single, texts, write};
use atmos::metrics::{Done, Metric, Missed, State, Value};
use atmos::state::{Overlay, Step};
use atmos::{AppState, Hub};
use rune::{Key, Runtime};
use serde_json::json;

/// The dialog starts from a folder that is there, which atmosd tells: some show an error for one that isn't.
#[test]
fn another_folder_is_looked_for_near_one_that_is_gone() {
    let mut s = machine(Hub::Capture);
    let mut now = single(State::Ok, Value::Text("/data/film/Shots".into()));
    now.values.insert("nearest".into(), Value::Text("/data".into()));
    s.metrics.put(Metric::CaptureScreenshotFolder, now);
    let mut rt = app(s, (1040.0, 900.0));
    assert!(texts(&rt).contains(&"/data/film/Shots".into()));
    press(&mut rt, "capture.screenshot_folder button");
    let (_, options) = rt.file_dialog().expect("it asks for a folder");
    assert_eq!(options.directory, Some("/data".into()));
}

/// A folder is chosen in the desktop's own dialog, which starts where it is now. Only without one is
/// it typed.
#[test]
fn a_folder_is_chosen_not_typed() {
    let change = "capture.screenshot_folder button";
    let mut s = machine(Hub::Capture);
    let now = "/data/Shots".to_string();
    s.metrics.put(Metric::CaptureScreenshotFolder, single(State::Ok, Value::Text(now.clone())));
    let mut rt = app(s, (1040.0, 900.0));
    press(&mut rt, change);
    let (kind, options) = rt.file_dialog().expect("it asks for a folder");
    assert_eq!((kind, options.directory.as_ref()), (rune::FileDialogKind::Folder, Some(&now.clone().into())));
    assert!(texts(&rt).iter().all(|t| t != "New value"));

    // Another press does nothing while it is open.
    press(&mut rt, change);
    assert!(rt.state.overlay.is_none());
    // Nor does the folder that it is already, or none.
    for chosen in [Some(now.into()), None] {
        rt.resolve_file_dialog(chosen).unwrap();
        settle(&mut rt);
        assert!(rt.state.metrics.attempt(Metric::CaptureScreenshotFolder).is_none());
        press(&mut rt, change);
    }
    rt.resolve_file_dialog(Some("/data/my shots".into())).unwrap();
    settle(&mut rt);
    let want = json!({"op": "metrics.set", "key": "capture.screenshot_folder", "value": "/data/my shots"});
    assert_eq!(asked(&mut rt), want);
    rt.state.metrics.answer(1_000_001, Ok(Default::default()));

    // The desktop refuses, as here a second one.
    press(&mut rt, change);
    rt.state.form.choosing = false;
    press(&mut rt, change);
    assert!(matches!(&rt.state.overlay, Some(Overlay::Dialog(dialog)) if dialog.fields.len() == 1));
    assert!(
        texts(&rt).iter().any(|t| t.ends_with("Enter the path of a folder, for example ~/Pictures.")),
        "{:?}",
        texts(&rt)
    );
}

/// Where a path has to be typed, the dialog says why, which files fit, and how a path is written.
#[test]
fn a_typed_path_is_explained() {
    for (hub, button, says) in [
        (Hub::Omafile, "omafile.use button", "Enter the path of a .md file, for example ~/example.md."),
        (
            Hub::Accounts,
            "accounts.set_picture button",
            "a .png, .jpg, .jpeg, or .webp file, for example ~/example.png.",
        ),
        (Hub::Omafile, "omafile.save button", "Enter where to save the file."),
    ] {
        let mut rt = app(machine(hub), (560.0, 900.0));
        // The desktop refuses, as here a second one.
        press(&mut rt, button);
        rt.state.form.choosing = false;
        press(&mut rt, button);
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
    rt.on_key = Some(atmos::ui::on_key);
    rt.poll = Some(atmos::live::poll);
    // The desktop refuses, as here a second one.
    press(&mut rt, "omafile.use button");
    rt.state.form.choosing = false;
    press(&mut rt, "omafile.use button");
    write(&mut rt, "/data/omafile.md");
    press(&mut rt, "dialog-accept");
    asked(&mut rt);
    for (n, done) in [(1, would("windows.border")), (2, "1 setting changed.".into())] {
        rt.state.metrics.answer(1_000_000 + n, Ok(done));
        rt.invalidate();
        settle(&mut rt);
        if n == 1 {
            press(&mut rt, "dialog-accept");
            assert_eq!(asked(&mut rt)["value"]["check"], false);
        }
    }
    assert!(rt.state.overlay.is_none() && rt.state.form.fields.is_empty(), "{:?}", rt.state.form.fields.keys());
}

/// A settings file can change dozens of settings at once, so first it is told which, and nothing is changed before
/// somebody agrees. So it is for a path that was typed.
#[test]
fn a_settings_file_tells_what_it_would_change() {
    let choose = "omafile.use button";
    let sent = |check: bool| json!({"op": "actions.run", "key": "omafile.use", "value": {"file": "/data/omafile.md", "check": check}});
    let says = |rt: &Runtime<AppState>, what: &str| texts(rt).iter().any(|t| t.contains(what));
    for typed in [false, true] {
        let open = || {
            let mut rt = app(machine(Hub::Omafile), (560.0, 900.0));
            rt.poll = Some(atmos::live::poll);
            press(&mut rt, choose);
            if typed {
                rt.state.form.choosing = false;
                press(&mut rt, choose);
                rt.state.field("dialog-file").text = "/data/omafile.md".into();
                press(&mut rt, "dialog-accept");
            } else {
                rt.resolve_file_dialog(Some("/data/omafile.md".into())).unwrap();
            }
            settle(&mut rt);
            assert_eq!(asked(&mut rt), sent(true));
            rt
        };
        let answered = |differs: &str| {
            let mut rt = open();
            let nothing = "Nothing in this file would change your settings.";
            let done = if differs.is_empty() { nothing.into() } else { would(differs) };
            rt.state.metrics.answer(1_000_001, Ok(done));
            rt.invalidate();
            settle(&mut rt);
            rt
        };
        let mut rt = answered("appearance.theme windows.border");
        assert!(says(&rt, "Load the settings from omafile.md?"), "{:?}", texts(&rt));
        assert!(says(&rt, "This changes 2 settings: Theme in Appearance and Border in Windows."), "{:?}", texts(&rt));
        let focused = rt.elements().into_iter().find(|e| e.focused).and_then(|e| e.label);
        assert_eq!(focused.as_deref(), Some("Cancel"), "typed: {typed}");
        assert!(
            rt.state.metrics.unsent.is_empty() && !texts(&rt).iter().any(|t| t == "appearance.theme windows.border")
        );
        press(&mut rt, "dialog-accept");
        assert_eq!(asked(&mut rt), sent(false));
        rt.state.metrics.answer(1_000_002, Ok("2 settings changed.".into()));
        rt.invalidate();
        settle(&mut rt);
        assert!(rt.state.overlay.is_none() && says(&rt, "2 settings changed."), "{:?}", texts(&rt));

        // Whoever doesn't agree has nothing changed.
        let mut rt = answered("windows.border");
        assert!(says(&rt, "This changes 1 setting: Border in Windows."));
        key(&mut rt, Key::Escape);
        settle(&mut rt);
        assert!(rt.state.overlay.is_none() && rt.state.metrics.unsent.is_empty());

        // Of many it tells the pages.
        let many =
            "appearance.theme appearance.font windows.gaps_in windows.gaps_out windows.border bar.position idle.lock";
        assert!(says(&answered(many), "This changes 7 settings in Appearance, Windows, Bar, and Idle."));

        // Nothing to do is no question.
        let rt = answered("");
        assert!(
            rt.state.overlay.is_none() && says(&rt, "Nothing in this file would change your settings."),
            "{:?}",
            texts(&rt)
        );

        let mut rt = open();
        rt.state.metrics.answer(1_000_001, Err("/data/omafile.md is not an Omafile".into()));
        rt.invalidate();
        settle(&mut rt);
        assert!(
            says(&rt, "/data/omafile.md is not an Omafile") && rt.state.form.checking.is_none(),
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
    let missed = |names: [&str; 2], reason: &str| Missed { names: names.map(Into::into).into(), reason: reason.into() };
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
            rt.poll = Some(atmos::live::poll);
            press(&mut rt, button);
            if hub == Hub::Omafile {
                rt.resolve_file_dialog(Some("/data/omafile.md".into())).unwrap();
                settle(&mut rt);
                asked(&mut rt);
                rt.state.metrics.answer(1_000_001, Ok(would("windows.border")));
                rt.invalidate();
                settle(&mut rt);
                press(&mut rt, "dialog-accept");
            }
            asked(&mut rt);
            if leaves {
                rt.state.open(Hub::Home);
            }
            let id = if hub == Hub::Omafile { 1_000_002 } else { 1_000_001 };
            rt.state.metrics.answer(id, Ok(done.clone()));
            rt.invalidate();
            settle(&mut rt);
            let line = rt
                .elements()
                .into_iter()
                .find(|e| e.text.as_deref().is_some_and(|t| crate::plain(t).starts_with(told)));
            let line = line.unwrap_or_else(|| panic!("{hub:?} {leaves}: {:?}", texts(&rt)));
            assert!(crate::plain(line.text.as_deref().unwrap()).contains("Firewall in Security"), "{:?}", line.text);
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
        for (answer, says) in [
            (Ok("Saved to /data/a.md".into()), "Saved to /data/a.md"),
            (Err("access to /data was denied".to_string()), "Access to /data was denied."),
        ] {
            let mut rt = app(machine(hub), (1040.0, 4000.0));
            rt.poll = Some(atmos::live::poll);
            press(&mut rt, &format!("{action} button"));
            rt.resolve_file_dialog(Some("/data/a.md".into())).unwrap();
            settle(&mut rt);
            assert_eq!(asked(&mut rt)["key"], action);
            rt.state.metrics.answer(1_000_001, answer.map_err(Into::into));
            rt.invalidate();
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
        rt.poll = Some(atmos::live::poll);
        // The desktop refuses, as here a second one.
        press(&mut rt, save);
        rt.state.form.choosing = false;
        press(&mut rt, save);
        rt.state.field("dialog-file").text = "~/shut/a.md".into();
        press(&mut rt, "dialog-accept");
        rt.state.metrics.answer(1_000_001, Err(refusal(why, "file")));
        rt.invalidate();
        settle(&mut rt);
        let Some(Overlay::Dialog(dialog)) = &rt.state.overlay else { panic!("it closed") };
        assert!(matches!(&dialog.step, Step::Refused(said, Some("file")) if said == why), "{why}");
    }
}

/// A report goes where one likes. Where the desktop has no dialog for files, the path is typed.
#[test]
fn a_report_is_saved_where_one_likes() {
    let save = "diagnostics.save button";
    let mut rt = app(machine(Hub::Diagnostics), (1040.0, 1600.0));
    press(&mut rt, save);
    let (kind, options) = rt.file_dialog().expect("it asks where");
    assert_eq!((kind, options.file_name.as_deref()), (rune::FileDialogKind::Save, Some("atmos-report.md")));
    rt.resolve_file_dialog(Some("/data/for Ann.md".into())).unwrap();
    settle(&mut rt);
    let want = |file: &str| json!({"op": "actions.run", "key": "diagnostics.save", "value": {"file": file}});
    assert_eq!(asked(&mut rt), want("/data/for Ann.md"));
    rt.state.metrics.answer(1_000_001, Ok("Saved to /data/for Ann.md".into()));

    // The desktop refuses, as here a second one.
    press(&mut rt, save);
    rt.state.form.choosing = false;
    press(&mut rt, save);
    assert!(texts(&rt).contains(&"Path".into()), "{:?}", texts(&rt));
    assert_eq!(rt.state.field("dialog-file").text, "~/atmos-report.md");
    // The name that is there can be used as it is.
    press(&mut rt, "dialog-accept");
    assert_eq!(asked(&mut rt), want("~/atmos-report.md"));
}
