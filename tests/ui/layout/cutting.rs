//! Text that is cut off.

use crate::{app, machine, plain, settle, single, text_size, texts};
use atmos::metrics::{Metric, Reading, State, Value};
use atmos::{AppState, Hub};
use rune::Runtime;
use serde_json::json;

/// What is cut off is told in full by the same tooltip as everything else, and only then.
#[test]
fn what_is_cut_off_is_told_in_full() {
    let long = "A name so long that no row of any list in this window could ever hold all of it, whatever its width";
    let told = |rt: &mut Runtime<AppState>, end: &str| {
        let on = rt.elements().into_iter().find(|e| e.path.ends_with(end)).unwrap_or_else(|| panic!("no {end}")).rect;
        rt.pointer_move(on[0] + 5.0, on[1] + on[3] / 2.0);
        settle(rt);
        assert!(rt.help_tooltip().is_none(), "Rune shows one of its own");
        let tip = rt.elements().into_iter().find(|e| e.path.ends_with("/tip"))?.rect;
        let middle = |r: [f32; 4]| r[0] + r[2] / 2.0;
        assert!((middle(tip) - middle(on)).abs() < 1.0 || tip[0] + tip[2] > 1030.0, "{tip:?} isn't beside {on:?}");
        assert!((on[1] - tip[1] - tip[3]).abs() < 12.0, "{tip:?} isn't above {on:?}");
        rt.elements().into_iter().find(|e| e.path.contains("/tip/")).and_then(|e| e.text)
    };
    for size in [12.0, 16.0] {
        let mut s = machine(Hub::Accounts);
        text_size(&mut s, size);
        s.metrics.put(Metric::AccountsFullName, single(State::Ok, Value::Text(long.into())));
        let mut rt = app(s, (1040.0, 900.0));
        let name = format!("/{} value", Metric::AccountsFullName.name());
        assert_eq!(told(&mut rt, &name).as_deref(), Some(long), "{size}");
        let user = format!("/{} value", Metric::AccountsUser.name());
        assert_eq!(told(&mut rt, &user), None, "{size}: it is there in full");
    }
    // Rows of a list have the same parts, and each tells its own.
    let mut s = machine(Hub::Software);
    let row = |name: &str| json!({"name": name, "version": "1", "about": format!("{name}: {long}"), "size": 1.0, "source": "x"});
    let rows = [row("one"), row("two")];
    let rows = serde_json::from_value(json!(rows)).unwrap();
    s.metrics.put(Metric::SoftwarePackages, Reading { state: State::Ok, at: 1, rows, ..Reading::default() });
    let mut rt = app(s, (1040.0, 900.0));
    for name in ["one", "two"] {
        let hint = format!("/list software.packages {name} hint");
        assert_eq!(told(&mut rt, &hint), Some(format!("{name}: {long}")));
    }
}

/// The line under a name is made of parts: "Shows a game · process 41". Those there is no room for are left
/// out as a whole, and only those.
#[test]
fn no_part_of_a_line_is_cut_off() {
    let font = atmos::theme::type_::HINT;
    let wide = |words: &str| rune::text::advance(words, font);
    let (mut seen, mut left_out) = (0, 0);
    for &hub in Hub::ALL {
        for width in [560.0, 620.0, 700.0, 800.0, 1040.0] {
            let rt = app(machine(hub), (width, 6000.0));
            for e in rt.elements() {
                let Some(shown) = e.text.as_deref().filter(|_| e.path.ends_with(" hint")) else { continue };
                let whole = e.label.as_deref().unwrap_or(shown);
                if !whole.contains(" · ") {
                    continue;
                }
                seen += 1;
                let room = e.rect[2];
                assert!(!shown.contains(" · ") || wide(shown) <= room + 0.5, "{hub:?} {width}: {shown} in {room}");
                if shown != whole && whole.starts_with(shown) {
                    left_out += 1;
                    let next = whole[shown.len() + " · ".len()..].split(" · ").next().unwrap();
                    let more = wide(&format!("{shown} · {next}"));
                    assert!(more > room - 12.0, "{hub:?} {width}: {next} fits after {shown}: {more} in {room}");
                }
            }
        }
    }
    assert!(seen > 50 && left_out > 3, "{seen} {left_out}");
}

/// Of a path at the end of such a line, its end is shown, as long as that is more than the name of the file.
/// All of it is in the tooltip.
#[test]
fn a_path_at_the_end_of_a_line_gives_way_from_its_beginning() {
    let path = "/home/user/Work/a-project/target/deps/tool";
    let line = |width: f32| {
        let mut s = machine(Hub::Diagnostics);
        let row = json!({"name": "tool", "path": path, "times": 3.0, "notify": true, "last": 1.0});
        let table = json!({"state": "ok", "at": 1, "rows": [row]});
        s.metrics.put(Metric::DiagnosticsCrashes, serde_json::from_value(table).unwrap());
        let mut rt = app(s, (width, 3000.0));
        let hint = |rt: &Runtime<AppState>| {
            rt.elements().into_iter().find(|e| e.path.ends_with("diagnostics.crashes tool hint")).unwrap()
        };
        let shown = hint(&rt).text.unwrap();
        let on = hint(&rt).rect;
        rt.pointer_move(on[0] + 5.0, on[1] + on[3] / 2.0);
        settle(&mut rt);
        let tip = rt.elements().into_iter().find(|e| e.path.contains("/tip/")).and_then(|e| e.text);
        (shown, tip)
    };
    let (all, tip) = line(1040.0);
    assert!(all.ends_with(&format!(" · {path}")) && tip.is_none(), "{all} {tip:?}");
    let first = all.split(" · ").next().unwrap();
    let (short, tip) = line(700.0);
    assert!(short.starts_with(&format!("{first} · …/")) && short.ends_with("/deps/tool"), "{short}");
    assert_eq!(tip.as_deref(), Some(&*all));
    let (least, tip) = line(560.0);
    assert_eq!((least.as_str(), tip.as_deref()), (first, Some(&*all)));
}

/// A command after what an app is for is there as a whole or not at all, in letters of its own.
#[test]
fn a_command_after_a_description_is_whole_or_gone() {
    let command = "/usr/bin/tray --quiet --icons=small";
    let (mut whole, mut gone) = (0, 0);
    for width in (560..1000).step_by(8) {
        let mut s = machine(Hub::Applications);
        let row = json!({"id": "tray", "name": "Tray", "command": command, "icon": "", "on": true, "comment": "Shows print jobs and what became of them"});
        let table = json!({"state": "ok", "at": 1, "rows": [row]});
        s.metrics.put(Metric::AppsStartup, serde_json::from_value(table).unwrap());
        let mut rt = app(s, (width as f32, 900.0));
        let hint = |rt: &Runtime<AppState>| {
            rt.elements().into_iter().find(|e| e.path.ends_with("apps.startup tray hint")).unwrap()
        };
        let (shown, on) = (hint(&rt).text.unwrap(), hint(&rt).rect);
        rt.pointer_move(on[0] + 5.0, on[1] + on[3] / 2.0);
        settle(&mut rt);
        let tip = rt.elements().into_iter().find(|e| e.path.contains("/tip/")).and_then(|e| e.text);
        if shown.contains(" · ") {
            let before = rune::text::advance("Shows print jobs and what became of them · ", atmos::theme::type_::HINT);
            let command = rune::text::advance(command, atmos::theme::type_::CODE);
            assert!(before + command <= on[2], "{width}: {shown} in {}", on[2]);
            assert_eq!(tip, None, "{width}");
            whole += 1;
        } else {
            assert_eq!(plain(&shown), "Shows print jobs and what became of them", "{width}");
            assert!(tip.is_some_and(|tip| tip.ends_with(command)), "{width}");
            gone += 1;
        }
    }
    assert!(whole > 5 && gone > 5, "{whole} {gone}");
}

/// A sentence at the end of such a line is there as far as there is room, up to the end of a word. It is left
/// out where that would be next to nothing.
#[test]
fn a_sentence_at_the_end_of_a_line_is_cut_at_a_word() {
    let about = "The Linux kernel and modules (BORE scheduler), built for machines of every kind and tested on some";
    let line = |width: f32| {
        let mut s = machine(Hub::Software);
        let row =
            json!({"name": "linux", "version": "7.3.10-4", "available": "7.3.10-6", "restart": true, "about": about});
        let table = json!({"state": "ok", "at": 1, "rows": [row]});
        s.metrics.put(Metric::SoftwareUpdates, serde_json::from_value(table).unwrap());
        let rt = app(s, (width, 2000.0));
        let hint = rt.elements().into_iter().find(|e| e.path.ends_with("software.updates linux hint")).unwrap();
        (plain(&hint.text.unwrap()), hint.rect[2])
    };
    let mut lengths = Vec::new();
    for width in (560..1040).step_by(20) {
        let (shown, room) = line(width as f32);
        let said = shown.strip_prefix("Needs a restart · ").unwrap_or_else(|| panic!("{width}: {shown}"));
        let words = said.strip_suffix('…').unwrap_or_else(|| panic!("{width}: {said}"));
        assert!(about.starts_with(words) && words.ends_with(|c: char| c.is_alphanumeric() || c == ')'), "{said}");
        assert!(!about[words.len()..].starts_with(char::is_alphanumeric), "{width}: {said} ends within a word");
        assert!(rune::text::advance(&shown, atmos::theme::type_::HINT) <= room, "{width}: {shown}");
        lengths.push(words.len());
    }
    assert!(lengths[0] < lengths[lengths.len() - 1], "{lengths:?}");
}

/// So is one that is all there is under a name, whatever stands beside it. As much of it is there as there is
/// room for, and what is no sentence isn't taken for one.
#[test]
fn a_sentence_under_a_name_is_cut_at_a_word() {
    let about = "Takes the colors of a wallpaper and makes a theme of them for every program that is there to be seen";
    let service = json!({"name": "a", "title": "a", "about": about, "state": "active", "running": true, "failed": false,
        "at_start": true, "can_enable": true});
    let cases = [
        (
            Hub::Software,
            Metric::SoftwareUpdates,
            json!({"name": "a", "version": "5.1-1", "available": "5.1-2", "about": about}),
        ),
        (
            Hub::Software,
            Metric::SoftwarePackages,
            json!({"name": "a", "version": "5.1-1", "size": 9e6, "source": "extra", "about": about}),
        ),
        (Hub::Services, Metric::ServicesUser, service),
    ];
    let wide = |words: &str| rune::text::advance(words, atmos::theme::type_::HINT);
    for (hub, metric, row) in cases {
        let mut cut = 0;
        for width in (560..1100).step_by(20).map(|width| width as f32) {
            let mut s = machine(hub);
            let table = json!({"state": "ok", "at": 1, "rows": [row]});
            s.metrics.put(metric, serde_json::from_value(table).unwrap());
            let (all, end) = (app(s, (width, 2000.0)).elements(), format!("/list {} a", metric.name()));
            let hint =
                all.iter().find(|e| e.path.ends_with(&format!("{end} hint"))).unwrap_or_else(|| panic!("no {end}"));
            let room = all.iter().find(|e| e.path.ends_with(&format!("{end}/labels"))).unwrap().rect[2];
            let shown = plain(hint.text.as_deref().unwrap());
            assert!(wide(&shown) <= room, "{metric:?} {width}: {shown}");
            let Some(words) = shown.strip_suffix('…') else {
                assert_eq!(shown, about);
                continue;
            };
            cut += 1;
            let rest = about.strip_prefix(words).and_then(|rest| rest.strip_prefix(' '));
            let next = rest.unwrap_or_else(|| panic!("{metric:?} {width}: {shown}")).split(' ').next().unwrap();
            // No more is left out than has to be.
            let more = format!("{words} {next}…");
            assert!(wide(&more) > room - 2.0, "{metric:?} {width}: {more} would fit in {room}");
        }
        assert!(cut > 3, "{metric:?} {cut}");
    }
    let within = |words: &str, room: f32| atmos::ui::kit::code_within(&words.into(), "", room).into_owned();
    let metadata = "Virtual filesystem metadata service";
    assert_eq!(within(metadata, wide(metadata) - 20.0), "Virtual filesystem metadata…");
    // Next to nothing would be left of these.
    assert_eq!(within(metadata, wide("Virtual…")), metadata);
    assert_eq!(within("Hyprland configuration", 60.0), "Hyprland configuration");
    let command = "/usr/bin/some-program --with one --and another --that never --seems to --come to an --end";
    assert_eq!(atmos::ui::kit::code_within(&command.into(), command, 200.0), command);
    let folder = "/a folder/with some spaces/in its/rather long name";
    assert_eq!(atmos::ui::kit::code_within(&folder.into(), "", 100.0), folder);
}

/// The path of a file is shortened by the folders that it is in, whole ones, in a value as under a name. Its
/// tooltip and what is read aloud have all of it.
#[test]
fn a_path_is_shortened_by_whole_folders() {
    let (file, value) = ("~/.config/hypr/hyprland.lua", "/dev/dri/by-name/igpu/for/the/card");
    let row = json!({"name": "AQ_DRM_DEVICES", "value": value, "mine": false, "secret": false, "file": file});
    let mut cut = [0, 0];
    for width in (560..1000).step_by(20).map(|width| width as f32) {
        let mut s = machine(Hub::Environment);
        let table = json!({"state": "ok", "at": 1, "rows": [row]});
        s.metrics.put(Metric::EnvironmentVariables, serde_json::from_value(table).unwrap());
        let rt = app(s, (width, 1200.0));
        let all = rt.elements();
        for (i, (end, whole)) in [("value", file), ("hint", value)].into_iter().enumerate() {
            let key = format!("environment.variables AQ_DRM_DEVICES {end}");
            let e = all.iter().find(|e| e.path.ends_with(&key)).unwrap_or_else(|| panic!("no {key}"));
            let shown = plain(e.text.as_deref().unwrap());
            let wide = rune::text::advance(&shown, atmos::theme::type_::CODE);
            assert!(wide <= e.rect[2] + 1.0, "{width}: {shown} has {} of {wide}", e.rect[2]);
            if shown == whole {
                continue;
            }
            cut[i] += 1;
            assert!(shown.starts_with("…/") && whole.ends_with(shown.trim_start_matches('…')), "{width}: {shown}");
            assert_eq!(e.label.as_deref(), Some(whole));
        }
    }
    assert!(cut[0] > 0 && cut[1] > 0, "{cut:?}");
    let within = |path: &str| atmos::ui::kit::path_within(path, 100.0, atmos::theme::type_::CODE).into_owned();
    for path in [
        "/usr/bin:/usr/local/bin:/opt/bin",
        "/usr/bin/player --with one",
        "/a-file-whose-name-is-too-long",
        "https://example.com/a/b",
    ] {
        assert_eq!(within(path), path);
    }
}

/// A long name at the end of a sentence isn't left out whole where there is room for most of it. A long word is.
#[test]
fn a_long_name_is_shown_as_far_as_it_goes() {
    let font = atmos::theme::type_::HINT;
    let within = |words: &str, as_wide_as: &str| {
        atmos::ui::kit::parts_within(&words.into(), rune::text::advance(as_wide_as, font)).into_owned()
    };
    let wait = "Wait for WAYLAND_DISPLAY and other variables";
    assert_eq!(within(wait, "Wait for WAYLAND_DIS…"), "Wait for WAYLAND_DIS…");
    assert_eq!(within(wait, "Wait for WAYLAND_DISPLAY…"), "Wait for WAYLAND_DISPLAY…");
    // Next to nothing would be left of it.
    assert_eq!(within(wait, "Wait for WAY…"), "Wait for…");
    let event = "When a program runs “waki-webapp-install”";
    assert_eq!(within(event, "When a program runs “waki-webapp…"), "When a program runs “waki-webapp…");
    assert_eq!(
        within("Portal service of an implementation", "Portal service of an implement…"),
        "Portal service of an…"
    );
    assert_eq!(
        within("Announce crashes and out-of-memory kills", "Announce crashes and out-of-mem…"),
        "Announce crashes and…"
    );
    // On a narrow page two events that begin alike are told apart.
    let mut s = machine(Hub::Hooks);
    let hook = |event: &str| json!({"path": format!("{event}.d/a"), "name": event, "title": event, "event": event, "on": true});
    let rows = [hook("waki-webapp-install"), hook("waki-webapp-remove")];
    let table = json!({"state": "ok", "at": 1, "rows": rows});
    s.metrics.put(Metric::HooksScripts, serde_json::from_value(table).unwrap());
    let all: Vec<_> = texts(&app(s, (560.0, 1200.0))).iter().map(|t| plain(t)).collect();
    for event in ["“waki-webapp-install”", "“waki-webapp-remove”"] {
        assert!(all.iter().any(|t| t == &format!("When a program runs {event}")), "{all:?}");
    }
}
