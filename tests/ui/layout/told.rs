//! That everything is told, and each thing by a name of its own.

use super::is_one_switch;
use crate::{app, key, machine, press, rect_of, settle, single, spoken, text_size, texts};
use atmos::metrics::{Metric, State, Value};
use atmos::{AppState, Hub};
use rune::{Key, KeyEvent, Mods, Runtime};
use serde_json::json;

/// An address or a version is one press away from the clipboard, and any value or error can be
/// selected.
#[test]
fn what_is_needed_elsewhere_can_be_copied() {
    let taken = |rt: &mut Runtime<AppState>| rt.copy_request.take().map(|copy| copy.content().text().to_string());
    let mut s = machine(Hub::Network);
    s.metrics.put(Metric::NetworkAddress, single(State::Ok, Value::Text("192.0.2.7".into())));
    let mut rt = app(s, (1040.0, 2000.0));
    rt.poll = Some(atmos::live::poll);
    settle(&mut rt);
    let button = "network.address copy";
    let icon =
        |rt: &Runtime<AppState>, end: &str| rt.elements().iter().any(|e| e.path.ends_with(&format!("/{button}/{end}")));
    assert!(icon(&rt, "icon"));
    let (x, y) = rt.find(button).unwrap();
    rt.pointer_down(x, y);
    rt.frame(1.0 / 60.0);
    rt.pointer_up(x, y);
    (0..10).for_each(|_| _ = rt.frame(1.0 / 60.0));
    assert_eq!(taken(&mut rt).as_deref(), Some("192.0.2.7"));
    assert!(icon(&rt, "done"), "it doesn't say so");
    (0..180).for_each(|_| _ = rt.frame(1.0 / 60.0));
    assert!(icon(&rt, "icon"), "it says so for good");
    // From the keyboard, too.
    let on = |rt: &Runtime<AppState>| rt.elements().iter().any(|e| e.focused && e.path.ends_with(button));
    for _ in 0..90 {
        if !on(&rt) {
            key(&mut rt, Key::Tab);
        }
    }
    assert!(on(&rt));
    key(&mut rt, Key::Enter);
    assert_eq!(taken(&mut rt).as_deref(), Some("192.0.2.7"));

    // The values of all rows still end at the same edge.
    let ends: Vec<_> = rt
        .elements()
        .iter()
        .filter(|e| e.path.ends_with("network.address value") || e.path.ends_with("network.received value"))
        .map(|e| (e.rect[0] + e.rect[2]).round())
        .collect();
    assert!(ends.len() == 2 && ends[0] == ends[1], "{ends:?}");

    // A double click selects a word, and Ctrl+C copies it.
    let (x, y) = rt.find("network.received value").unwrap();
    for _ in 0..2 {
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(1.0 / 60.0);
    }
    rt.key(KeyEvent { key: Key::Command('c'), mods: Mods { cmd: true, ctrl: true, ..Mods::default() } });
    settle(&mut rt);
    let row = rt.elements().into_iter().find(|e| e.path.ends_with("network.received value")).unwrap();
    let name = row.text.unwrap();
    let copied = taken(&mut rt).expect("nothing was copied");
    assert!(name.contains(&copied) && !copied.is_empty(), "{copied:?} of {name:?}");
}

/// The caption of the processor is whole at every width, as it leaves out what there is no room for.
#[test]
fn the_load_is_told_whole() {
    let mut long = 0;
    for size in [12.0, 16.0] {
        for width in [560.0, 640.0, 700.0, 760.0, 840.0, 900.0, 1040.0] {
            let mut s = machine(Hub::Home);
            text_size(&mut s, size);
            let rt = app(s, (width, 900.0));
            let all = rt.elements();
            let caption = all.iter().find(|e| e.text.as_deref().is_some_and(|t| t.starts_with("Load "))).unwrap();
            let words = caption.text.as_deref().unwrap();
            // Text is no larger than leaves the page of a small window enough room.
            let zoom = (size as f32 / 12.0).min(width / 560.0);
            let needs = rune::text::advance(words, atmos::theme::type_::CAPTION) * zoom;
            assert!(needs <= caption.rect[2] + 1.0, "{width}, {size}: {words} takes {needs} of {}", caption.rect[2]);
            long += usize::from(words.contains("cores"));
        }
    }
    assert!((4..12).contains(&long), "{long} of 14 are long");
}

/// A row that leads to another page says all of what is there, however narrow the window.
#[test]
fn a_link_is_told_whole() {
    for (window, size) in [((560.0, 1600.0), 12.0), ((560.0, 1600.0), 20.0), ((1040.0, 1600.0), 12.0)] {
        for (hub, to) in [(Hub::Security, Hub::Sentinel), (Hub::Disks, Hub::Monitor)] {
            let mut s = machine(hub);
            text_size(&mut s, size);
            let rt = app(s, window);
            let row = rect_of(&rt, &format!("/open-{}", to.slug()));
            let all = rt.elements();
            let hint = all.iter().find(|e| e.path.ends_with(&format!("/open-{}/labels/hint", to.slug()))).unwrap();
            assert_eq!(hint.text.clone().map(|text| text.replace('\u{a0}', " ")).as_deref(), Some(to.description()));
            let case = format!("{hub:?} at {window:?}, {size}: {:?} in {row:?}", hint.rect);
            assert!(hint.rect[1] >= row[1] && hint.rect[1] + hint.rect[3] <= row[1] + row[3] - 4.0, "{case}");
            // One line where there is room for it.
            assert_eq!(hint.rect[3] < 20.0, window.0 > 1000.0 || hub == Hub::Disks, "{case}");
        }
    }
}

/// Whichever of the two is flipped, the same is asked for, and neither says something else than the other
/// meanwhile.
#[test]
fn both_switches_of_an_app_are_one() {
    let mut requests = Vec::new();
    for list in ["apps.installed", "apps.startup"] {
        let mut rt = app(machine(Hub::Applications), (1040.0, 3000.0));
        let on = |rt: &Runtime<AppState>| {
            let all = crate::spoken(rt).into_iter().filter(|(node, _)| node["name"] == "Starts at login: Notes");
            all.map(|(node, _)| node["states"].to_string().contains("\"checked")).collect::<Vec<_>>()
        };
        let before = on(&rt);
        assert_eq!(before, [true, true]);
        press(&mut rt, &format!("list {list} notes switch"));
        let after = on(&rt);
        assert_eq!(after, [false, false], "{list}");
        requests.push(crate::asked(&mut rt));
    }
    assert_eq!(requests[0], requests[1]);
    assert_eq!(requests[0]["value"], json!({"id": "notes", "on": false}));
}

/// Without the row beside it, a name must say which of several things a control is for.
#[test]
fn no_two_controls_of_a_page_have_one_name() {
    for &hub in Hub::ALL {
        let mut names = std::collections::HashSet::new();
        let all = spoken(&app(machine(hub), (1040.0, 6000.0)));
        // One of several choices is told with the name of all of them, which have to differ then.
        let mut group = String::new();
        for (node, _) in all {
            if node["role"] == "radio-group" {
                group = node["name"].as_str().unwrap_or("").into();
                assert!(names.insert((node["role"].to_string(), group.clone())), "{hub:?}: {group} twice");
            }
            if !node["actions"].as_array().is_some_and(|all| all.iter().any(|action| action == "focus")) {
                continue;
            }
            let name = node["name"].as_str().unwrap_or("");
            assert!(!name.is_empty(), "{hub:?}: {} has no name", node["key"]);
            let told = if node["role"] == "radio-button" { format!("{group}: {name}") } else { name.to_string() };
            let new = names.insert((node["role"].to_string(), told));
            assert!(new || is_one_switch(hub, name), "{hub:?}: {name} twice");
        }
    }
}

/// All the DNS servers can be read, and nothing moves when they are.
#[test]
fn every_dns_server_is_told() {
    let four = "1.1.1.1, 1.0.0.1, 2606:4700:4700::1111, 2606:4700:4700::1001";
    let metric = Metric::NetworkDnsServers;
    for width in [1040.0, 560.0] {
        let mut rt = app(machine(Hub::Network), (width, 2400.0));
        let height = |rt: &Runtime<AppState>| {
            rt.elements().iter().find(|e| e.path.ends_with(&format!("/{}", metric.name()))).unwrap().rect[3]
        };
        let before = height(&rt);
        for servers in ["192.168.1.1", four] {
            rt.state.metrics.put(metric, single(State::Ok, Value::Text(servers.into())));
            rt.invalidate();
            settle(&mut rt);
            assert!((height(&rt) - before).abs() < 0.6, "{width}, {servers}: {before} to {}", height(&rt));
            let all = rt.elements();
            let end = format!("/{} value", metric.name());
            let value = all.iter().find(|e| e.path.ends_with(&end)).unwrap();
            assert_eq!(value.text.as_deref(), Some(servers));
            // In code letters, as the other addresses of the page, unless they take a second line.
            let [plain, code] =
                [atmos::theme::type_::HINT, atmos::theme::type_::CODE].map(|font| rune::text::advance(servers, font));
            let needs = if servers == four && width < 760.0 { plain } else { code };
            assert!(value.rect[2] + 1.0 >= needs, "{width}: {} of {needs}", value.rect[2]);
            let [x, y, w, h] = value.rect;
            let within =
                |r: &[f32; 4]| r[0] >= x - 2.0 && r[0] < x + w && r[1] >= y - 4.0 && r[1] + r[3] <= y + h + 4.0;
            let ends = rt.instances.iter().map(|i| i.rect).filter(within).map(|r| r[0] + r[2] - x);
            let drawn = ends.fold(0.0, f32::max);
            assert!((drawn - needs).abs() < 6.0, "{width}, {servers}: {drawn} wide, and not {needs}");
        }
        let all = rt.elements();
        let end = |of: &str| all.iter().find(|e| e.path.ends_with(of)).map(|e| e.rect[0] + e.rect[2]).unwrap();
        let (icon, row) = (end("network.dns_servers copy/icon"), end("/network.dns_servers"));
        assert!((row - atmos::ui::kit::ROW_PAD - icon).abs() < 0.6, "{width}: {icon} in {row}");
    }
}

/// Each group of an account has a row that says what it allows. One that nobody knows here has only its name.
#[test]
fn every_group_is_told() {
    for width in [1040.0, 560.0] {
        let mut s = machine(Hub::Accounts);
        s.metrics.put(Metric::AccountsUser, single(State::Ok, Value::Text("someone".into())));
        let groups = ["someone", "wheel", "docker", "club"].map(|name| json!({"name": name}));
        let groups = json!({"state": "ok", "at": 1, "rows": groups});
        s.metrics.put(Metric::AccountsGroups, serde_json::from_value(groups).unwrap());
        let all = texts(&app(s, (width, 1200.0)));
        let from = all.iter().position(|t| t == "Your groups").unwrap();
        let want = [
            "someone",
            "Your own group, for the files you create.",
            "wheel",
            "Can make changes as an administrator.",
            "docker",
            "Can control Docker, which gives full access to this machine.",
            "club",
            "Related",
        ];
        assert_eq!(all[from + 1..][..want.len()], want, "{width}");
    }
}

/// A service of the same name may run for the machine and for the user. Neither the controls nor the question
/// leave open which one is meant.
#[test]
fn services_of_one_name_are_told_apart() {
    let mut s = machine(Hub::Services);
    for (table, count) in [(Metric::ServicesUser, 30), (Metric::ServicesSystem, 40)] {
        let mut read = s.metrics.get(table).clone();
        let row = read.rows[0].clone();
        read.rows = (0..count)
            .map(|i| {
                let mut row = row.clone();
                let title = if i == 0 { "dbus-broker".into() } else { format!("{}-{i}", table.name()) };
                (row["name"], row["title"]) = (json!(format!("{title}.service")), json!(title));
                (row["running"], row["failed"], row["state"]) = (json!(true), json!(false), json!("running"));
                row["stopping"] = json!("Programs stop.");
                row
            })
            .collect();
        s.metrics.put(table, read);
        s.long.shown.insert(format!("list {}", table.name()), usize::MAX);
    }
    let mut rt = app(s, (1040.0, 8000.0));
    let mut names = std::collections::BTreeSet::new();
    let said = crate::spoken(&rt).into_iter().filter(|(node, _)| node["role"] == "button");
    for (node, _) in said {
        let name = node["name"].as_str().unwrap_or_default().to_string();
        assert!(names.insert(name.clone()), "“{name}” is there twice");
    }
    for name in ["Show fewer services", "Show fewer system services", "Stop: dbus-broker, system service"] {
        assert!(names.contains(name), "{name}: {names:?}");
    }
    for (list, title) in [
        ("services.user", "Restart your service dbus-broker?"),
        ("services.system", "Restart the system service dbus-broker?"),
    ] {
        press(&mut rt, &format!("list {list} dbus-broker.service button 0"));
        assert!(texts(&rt).contains(&title.into()), "{:?}", texts(&rt));
        rt.state.overlay = None;
        rt.invalidate();
        settle(&mut rt);
    }
}
