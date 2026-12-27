//! Apps, windows and the account.

use crate::{BLUE, RED, app, asked, machine, plain, press, reading, rect_of, settle, single, texts};
use atmos::metrics::{Metric, Picture, Reading, State, Value};
use atmos::{AppState, Hub};
use rune::Runtime;
use serde_json::json;

/// A script of Omarchy is told by when it runs, in words.
#[test]
fn a_hook_says_when_it_runs() {
    let hook = |name: &str, title: &str, event: &str| json!({"path": format!("{event}.d/{name}"), "name": name, "title": title, "event": event, "on": true});
    let rows = [
        hook("setup-agent.hook", "Setup agent", "post-update"),
        hook("10-sync.sh", "Sync", "theme-set"),
        hook("show", "Show", "my-app-start"),
    ];
    let mut s = machine(Hub::Hooks);
    let table = json!({"state": "ok", "at": 1, "rows": rows});
    s.metrics.put(Metric::HooksScripts, serde_json::from_value(table).unwrap());
    let all = texts(&app(s, (1040.0, 1200.0)));
    for said in [
        "Setup agent",
        "After an Omarchy update",
        "Sync",
        "When the theme changes",
        "Show",
        "When a program runs “my-app-start”",
    ] {
        assert!(all.iter().any(|t| t == said), "{said}: {all:?}");
    }
}

/// An agent that Atmos can't connect has no switch, and says what to do instead.
#[test]
fn an_agent_without_a_switch_says_what_to_do() {
    let mut rt = app(machine(Hub::Agentic), (560.0, 1200.0));
    rt.poll = Some(atmos::live::poll);
    let all = rt.elements();
    let switches: Vec<_> = all.iter().filter(|e| e.path.ends_with(" switch")).map(|e| e.path.as_str()).collect();
    assert!(switches.iter().any(|path| path.contains("pi")), "{switches:?}");
    assert!(!switches.iter().any(|path| path.contains("opencode")), "{switches:?}");
    let advice = "Add atmos mcp to its MCP servers yourself.";
    assert!(texts(&rt).iter().any(|t| t == advice), "{:?}", texts(&rt));
    // The command is in a box, as in the note below, and is read out as it was written.
    let line = rt.elements().into_iter().find(|e| e.text.as_deref().is_some_and(|t| plain(t) == advice)).unwrap();
    assert_ne!(line.text.as_deref(), Some(advice), "it has no room for a box");
    assert!(rt.accessibility_json().to_string().contains(advice));
    // The command is a press away, with a space that a terminal knows.
    let copy = "list agents.installed opencode button 0";
    let place = rect_of(&rt, &format!("/{copy}"));
    let (x, y) = rt.find(copy).unwrap();
    rt.pointer_down(x, y);
    rt.frame(1.0 / 60.0);
    rt.pointer_up(x, y);
    (0..10).for_each(|_| _ = rt.frame(1.0 / 60.0));
    let taken = rt.copy_request.take().map(|copy| copy.content().text().to_string());
    assert_eq!(taken.as_deref(), Some("atmos mcp"));
    assert!(texts(&rt).contains(&"Copied".into()) && rt.state.metrics.unsent.is_empty());
    for _ in 0..180 {
        rt.frame(1.0 / 60.0);
    }
    assert_eq!(rect_of(&rt, &format!("/{copy}")), place);
}

/// The picture of the account is shown and not named, also a new one under the old name. One that
/// can't be shown has its name at least.
#[test]
fn the_account_shows_its_picture() {
    const FILE: &str = "/home/someone/.face";
    let page = |rt: &mut Runtime<AppState>| {
        // Decoding is done by threads of its own. Only that it is done draws the page again.
        rt.invalidate();
        for _ in 0..200 {
            settle(rt);
            let ends = |end: &str| rt.elements().iter().any(|e| e.path.ends_with(end));
            assert!(ends("/accounts.picture/control/picture"), "there is always something round");
            let unseen = texts(rt).iter().any(|t| plain(t) == "No preview for this picture.");
            if unseen || !ends("/picture/nobody") {
                return (!ends("/picture/nobody"), unseen);
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        panic!("the picture is never ready");
    };
    let mut s = machine(Hub::Accounts);
    s.metrics.put(Metric::AccountsPicture, single(State::Ok, Value::Text(FILE.into())));
    let mut rt = app(s, (560.0, 1000.0));
    rt.poll = Some(atmos::live::poll);
    rt.state.metrics.put_picture(FILE, None);
    assert_eq!(page(&mut rt), (false, true), "there is no such file");
    let id = |rt: &Runtime<AppState>| match rt.state.metrics.picture(FILE) {
        Picture::There(image) => image.id(),
        _ => panic!("there is none"),
    };

    rt.state.metrics.put_picture(FILE, Some(RED));
    assert_eq!(page(&mut rt), (true, false));
    let (red, row) = (id(&rt), rect_of(&rt, "/accounts.picture"));
    assert_eq!(row[3], 56.0, "it makes the row higher");
    rt.state.metrics.put_picture(FILE, Some(BLUE));
    assert_eq!(page(&mut rt), (true, false));
    assert_ne!(id(&rt), red, "it is still the old one");

    let webp = b"RIFF<\x00\x00\x00WEBPVP8 0\x00\x00\x00\xd0\x01\x00\x9d\x01*\x08\x00\x08\x00\x01@&%\xa0\x02t\xba\x01\xf8\x00\x03\xb0\x00\xfe\xf2\xeb\x7f\xfc\xd8\x15\xcds\xef\xf7\xff\xd2\xe0\xfd.\x0f\xd2\xe0\xff\xd2\x90\x00\x00";
    rt.state.metrics.put_picture(FILE, Some(webp));
    assert_eq!(page(&mut rt), (true, false), "Choose offers those, too");

    rt.state.metrics.put_picture(FILE, Some(b"RIFF, as a WebP has it"));
    assert_eq!(page(&mut rt), (false, true));

    // Nor does the row move when there is none at all.
    rt.state.metrics.put(Metric::AccountsPicture, reading(State::Unavailable, []));
    rt.invalidate();
    settle(&mut rt);
    let all = rt.elements();
    assert!(all.iter().any(|e| e.path.ends_with("/accounts.picture/control/picture/nobody")));
    assert_eq!(rect_of(&rt, "/accounts.picture"), row);
}

/// Apps have their icons in front, and the names of those without one are in line with the rest,
/// also while the list is being read.
#[test]
fn apps_have_their_icons() {
    for window in [(1040.0, 1400.0), (480.0, 1400.0)] {
        let rt = app(machine(Hub::Applications), window);
        let all = rt.elements();
        let of = |start: &str, end: &str| {
            // The button for the menu of a row has one, too.
            let of = all.iter().filter(|e| e.path.contains(start) && e.path.ends_with(end));
            of.filter(|e| !e.path.contains("/control/")).map(|e| e.rect).collect::<Vec<_>>()
        };
        for (list, count) in [("/list apps.installed ", 5), ("/list apps.startup ", 3)] {
            let (icons, labels) = (of(list, "/icon"), of(list, "/labels"));
            assert_eq!((icons.len(), labels.len()), (count, count), "{list}");
            for (icon, label) in icons.iter().zip(&labels) {
                assert_eq!((icon[2], icon[3], label[0] - icon[0]), (28.0, 28.0, 40.0), "{list}");
            }
        }
        // Pages without apps have none.
        let services = app(machine(Hub::Services), window).elements();
        assert!(!services.iter().any(|e| e.path.contains("/list ") && e.path.ends_with("/icon")));

        let mut s = machine(Hub::Applications);
        s.metrics.put(Metric::AppsInstalled, reading(State::Pending, []));
        let rt = app(s, window);
        let blank = rect_of(&rt, "/list apps.installed reading 0/labels");
        assert_eq!(blank[0], of("/list apps.installed ", "/labels")[0][0]);
    }
}

/// Omarchy plays no intro video while windows aren't animated. The switch can still be set, and says so.
#[test]
fn intro_videos_need_animations() {
    let said = |on: Option<bool>| {
        let mut s = machine(Hub::Appearance);
        let animations = on.map_or_else(Reading::default, |on| single(State::Ok, Value::Flag(on)));
        s.metrics.put(Metric::WindowsAnimations, animations);
        let rt = app(s, (1040.0, 2000.0));
        let all = rt.elements();
        let of = |e: &&rune::ElementInfo| e.path.contains("/appearance.wallpaper_intros/");
        all.iter()
            .filter(of)
            .filter_map(|e| e.text.clone())
            .any(|text| text.contains("Not played while Animations is off"))
    };
    assert_eq!([Some(true), Some(false), None].map(said), [false, true, false]);
}

/// Floating windows have the size that they are given, alone or not.
#[test]
fn a_floating_window_is_not_kept_square() {
    let said = |layout: &str| {
        let mut s = machine(Hub::Windows);
        s.metrics.put(Metric::WindowsLayout, single(State::Ok, Value::Text(layout.into())));
        texts(&app(s, (1040.0, 2000.0))).iter().any(|t| plain(t) == "Not used while the tiling layout is Floating.")
    };
    assert_eq!(["dwindle", "floating"].map(said), [false, true]);
}

/// Glass is what Hyprland blurs. Without that it is only see-through, and the setting says why.
#[test]
fn glassy_says_when_nothing_is_blurred() {
    for (hub, metric, glass, says) in [
        (Hub::Windows, Metric::WindowsTransparency, "glassy", "Glassy doesn't blur while Blur is turned off."),
        (Hub::Bar, Metric::BarBackground, "glassy", "Glassy doesn't blur while Blur is off on the Windows page."),
        (Hub::Bar, Metric::DockBackground, "auto", "Glassy doesn't blur while Blur is off on the Windows page."),
    ] {
        for (looks, blur, said) in [(glass, false, true), (glass, true, false), ("opaque", false, false)] {
            let mut s = machine(hub);
            for other in [Metric::WindowsTransparency, Metric::BarBackground, Metric::DockBackground] {
                s.metrics.put(other, single(State::Ok, Value::Text("opaque".into())));
            }
            s.metrics.put(metric, single(State::Ok, Value::Text(looks.into())));
            s.metrics.put(Metric::WindowsBlur, single(State::Ok, Value::Flag(blur)));
            let there = texts(&app(s, (1040.0, 3000.0))).iter().any(|text| plain(text) == says);
            assert_eq!(there, said, "{metric:?} {looks}, blur {blur}");
        }
    }
}

/// While Do Not Disturb is on a test banner would never be seen, so its row says what to do first. Those that it
/// hid can still be looked at.
#[test]
fn a_test_banner_waits_for_do_not_disturb() {
    let mut rt = app(machine(Hub::Notifications), (1040.0, 900.0));
    for (on, asks) in [(false, 1), (true, 0)] {
        rt.state.metrics.put(Metric::NotificationsDoNotDisturb, single(State::Ok, Value::Flag(on)));
        rt.invalidate();
        settle(&mut rt);
        press(&mut rt, "notifications.test button");
        assert_eq!(rt.state.metrics.unsent.drain(..).count(), asks, "{on}");
        assert_eq!(texts(&rt).contains(&"Turn off Do Not Disturb first.".into()), on);
    }
    press(&mut rt, "notifications.show_recent button");
    assert_eq!(asked(&mut rt)["key"], "notifications.show_recent");
}
