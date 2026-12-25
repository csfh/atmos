//! That everything fits, lines up, and grows with the text size.

use rune::{Env, Key, KeyEvent, Mods, Runtime};
use serde_json::json;

use super::{
    app, key, long_reason, machine, on_trial, plain, press, reading, rect_of, settle, single, spoken, text_size, texts,
    write,
};
use atmos::metrics::{Metric, Reading, State, Value};
use atmos::{AppState, Hub};

#[test]
fn every_page_fits_its_window() {
    for &hub in Hub::ALL {
        for width in [560.0, 760.0, 1040.0, 1600.0] {
            for known in [true, false] {
                let state = if known { machine(hub) } else { AppState { active_hub: hub, ..AppState::default() } };
                let rt = app(state, (width, 720.0));
                for e in rt.elements() {
                    let [x, _, w, _] = e.rect;
                    let end = x + w;
                    assert!(x >= -0.5 && end <= width + 0.5, "{hub:?} at {width}: {} spans {x}..{end}", e.path);
                }
            }
        }
    }
}

/// Names come from devices, programs and files, and can be anything. Nothing may leave its card,
/// lie over what is beside it, or lose its name.
#[test]
fn rows_hold_whatever_things_are_called() {
    let long = "averyveryverylongnamewithoutanyspaces".repeat(5);
    let names =
        [&long, "", "静かな部屋のワイヤレスイヤホン", "سماعة الرأس", "🎧👨‍👩‍👧 Pat's 🎉", "x", &"many words ".repeat(20)];
    let free =
        ["name", "about", "comment", "command", "value", "version", "reason", "state", "user", "device", "title"];
    for &hub in Hub::ALL {
        for width in [560.0, 1040.0] {
            let mut s = machine(hub);
            for metric in atmos::pages::metrics(hub) {
                let mut now = s.metrics.get(metric).clone();
                let named = matches!(now.values.get(""), Some(Value::Text(_))) && !metric.writable();
                // A size is written by atmosd, whatever the machine.
                if named && metric != Metric::MemoryTotal {
                    now.values.insert(String::new(), Value::Text(long.clone()));
                }
                // The columns are what the page reads by name, so what isn't free stays.
                let mut rows = serde_json::to_value(&now.rows).unwrap();
                for (i, row) in rows.as_array_mut().into_iter().flatten().enumerate() {
                    for (column, cell) in row.as_object_mut().unwrap() {
                        let kind = metric == Metric::DiagnosticsProblems && column == "name";
                        if cell.is_string() && free.contains(&column.as_str()) && !kind {
                            *cell = json!(names[i % names.len()]);
                        }
                    }
                }
                now.rows = serde_json::from_value(rows).unwrap();
                s.metrics.put(metric, now);
            }
            let rt = app(s, (width, 6000.0));
            let all = rt.elements();
            let page = all.iter().find(|e| e.path.ends_with("/page")).unwrap().rect;
            for e in all.iter().filter(|e| e.path.contains("/page/")) {
                let end = e.rect[0] + e.rect[2];
                assert!(end <= page[0] + page[2] + 0.5, "{hub:?} at {width}: {} ends at {end}", e.path);
                // What a row is about, and what is beside it.
                let Some(row) = e.path.strip_suffix("/labels") else { continue };
                assert!(e.rect[2] >= 100.0, "{hub:?} at {width}: {} has {}", e.path, e.rect[2]);
                for beside in ["/control", "/value-box"] {
                    let beside = format!("{row}{beside}");
                    let Some(other) = all.iter().find(|e| e.path == beside) else { continue };
                    assert!(other.rect[0] >= end, "{hub:?} at {width}: {beside} lies over the name");
                }
            }
            for name in all.iter().filter(|e| e.path.ends_with(" label")) {
                assert!(name.text.as_deref().is_none_or(|t| !t.trim().is_empty()), "{hub:?}: {} is blank", name.path);
            }
        }
    }
}

/// Commands and paths are set apart, and nobody sees how.
#[test]
fn code_in_a_note_is_set_apart() {
    for (hub, want) in [(Hub::Agentic, "which atmos mcp starts."), (Hub::Hooks, "in ~/.config/omarchy/hooks.")] {
        let rt = app(machine(hub), (1040.0, 900.0));
        assert!(texts(&rt).iter().any(|t| t.contains(want)), "{hub:?}");
    }
    // Neither is broken in two, and its fill has room beside the words around it.
    for (hub, want) in [
        (Hub::Agentic, "\u{202f}atmos\u{a0}mcp\u{202f}"),
        (Hub::Hooks, "\u{202f}~/\u{2060}.config/\u{2060}omarchy/\u{2060}hooks\u{202f}."),
    ] {
        let rt = app(machine(hub), (560.0, 900.0));
        assert!(rt.elements().iter().any(|e| e.text.as_deref().is_some_and(|t| t.contains(want))), "{hub:?}");
        // Whoever has it read out gets the words alone.
        let told = rt.accessibility_json().to_string();
        assert!(told.contains(&plain(want).trim_end_matches(['.', ' ']).to_string()), "{hub:?}: {told}");
        assert!(!told.contains(['\u{202f}', '\u{2060}']), "{hub:?}");
    }
    for &hub in Hub::ALL {
        let rt = app(machine(hub), (1040.0, 900.0));
        assert!(!texts(&rt).iter().any(|t| t.contains('`')), "{hub:?} shows a backtick");
    }
}

/// Presses `key` and stops after the first frames, while what it opened is still on its way.
fn half_open(rt: &mut Runtime<AppState>, key: &str) {
    let (x, y) = rt.find(key).unwrap_or_else(|| panic!("no {key}"));
    rt.pointer_down(x, y);
    rt.frame(1.0 / 60.0);
    rt.pointer_up(x, y);
    for _ in 0..4 {
        rt.frame(1.0 / 60.0);
    }
}

/// Menus and dialogs grow and fade in as one piece.
#[test]
fn what_opens_comes_in_one_piece() {
    for (hub, open, surface, inside) in [
        (Hub::System, "system.formats-trigger", "system.formats-menu", "/options"),
        (Hub::Profiles, "profiles.save button", "dialog-layer", "/dialog-cancel"),
    ] {
        let mut rt = app(machine(hub), (1040.0, 1400.0));
        half_open(&mut rt, open);
        let look = |rt: &Runtime<AppState>, end: &str| {
            let all = rt.elements();
            let e = all.iter().find(|e| e.path.contains(surface) && e.path.ends_with(end));
            let e = e.unwrap_or_else(|| panic!("no {end} in {surface}"));
            (e.opacity, e.scale)
        };
        let ((opacity, scale), (within, _)) = (look(&rt, surface), look(&rt, inside));
        assert!((0.05..0.95).contains(&opacity) && (0.94..1.0).contains(&scale), "{surface}: {opacity} {scale}");
        assert!((opacity - within).abs() < 0.01, "{surface} is at {opacity}, what is in it at {within}");
        settle(&mut rt);
        assert_eq!(look(&rt, surface), (1.0, 1.0));
    }
}

/// The window goes with the text size of the desktop, and works the same at any of them.
#[test]
fn everything_grows_with_the_text_size() {
    let rect = |rt: &Runtime<AppState>, end: &str| {
        let all = rt.elements();
        all.iter().find(|e| e.path.ends_with(end)).unwrap_or_else(|| panic!("no {end}")).rect
    };
    for size in [9.0, 12.0, 16.0, 20.0] {
        let zoom = (size / 12.0) as f32;
        let near = |a: f32, b: f32| (a - b).abs() < 1.0;
        let mut s = machine(Hub::System);
        text_size(&mut s, size);
        let (w, h) = (1040.0, 1000.0 * zoom);
        let mut rt = app(s, (w, h));
        let [x, y, width, height] = rect(&rt, "/window-row");
        assert!(near(x, 0.0) && near(y, 0.0) && near(width, w) && near(height, h), "{size}: {x} {y} {width} {height}");

        // A menu belongs to its button, and its options can be hit.
        let button = rect(&rt, "/system.formats-trigger");
        assert!(near(button[3], 28.0 * zoom), "{size}: a button {} high", button[3]);
        press(&mut rt, "system.formats-trigger");
        settle(&mut rt);
        let menu = rect(&rt, "system.formats-menu");
        let gap = (menu[1] - button[1] - button[3]).max(button[1] - menu[1] - menu[3]);
        assert!(near(gap, 4.0 * zoom), "{size}: a menu {gap} away");
        assert!(near(menu[0] + menu[2], button[0] + button[2]), "{size}: {menu:?} beside {button:?}");
        assert!(menu[1] >= 0.0 && menu[1] + menu[3] <= h, "{size}: {menu:?} leaves the window");
        key(&mut rt, Key::Escape);
        settle(&mut rt);
        assert!(rt.state.overlay.is_none());

        // A slider goes where it is pressed.
        press(&mut rt, "nav-sound");
        settle(&mut rt);
        let [x, y, w, h] = rect(&rt, "audio.microphone_volume-slider");
        rt.pointer_down(x + w * 0.75, y + h / 2.0);
        rt.frame(1.0 / 60.0);
        rt.pointer_up(x + w * 0.75, y + h / 2.0);
        settle(&mut rt);
        let volume = rt.state.metrics.number(Metric::AudioMicrophoneVolume).unwrap();
        assert!((74.0..=79.0).contains(&volume), "{size}: {volume}%");

        // A dialog is in the middle.
        press(&mut rt, "nav-profiles");
        settle(&mut rt);
        press(&mut rt, "profiles.save button");
        settle(&mut rt);
        let [x, y, w, h] = rect(&rt, "/dialog");
        assert!(near(x + w / 2.0, 520.0) && near(y + h / 2.0, 500.0 * zoom), "{size}: {x} {y} {w} {h}");
        assert!(near(w, 400.0 * zoom), "{size}: a dialog {w} wide");
    }
    // In a small window only as far as there is room: at the smallest there is, as usual.
    for (window, high) in [((560.0, 420.0), 28.0), ((700.0, 600.0), 35.0)] {
        let mut s = machine(Hub::Profiles);
        text_size(&mut s, 20.0);
        let button = rect(&app(s, window), "/profiles.save button");
        assert!((button[3] - high).abs() < 0.5, "{window:?}: a button {} high", button[3]);
    }
    // Before atmosd has said anything, it is as large as last time.
    let mut s = AppState::default();
    assert_eq!(s.zoom(), 1.0);
    s.prefs.text_size = Some(18.0);
    assert_eq!(s.zoom(), 1.5);
}

/// Whatever else is in their rows, switches and bars stand in a line.
#[test]
fn what_is_alike_lines_up() {
    let rights = |hub: Hub, end: &str| {
        let rt = app(machine(hub), (1040.0, 2400.0));
        let page = rt.elements().into_iter().filter(|e| e.path.ends_with(end));
        let ends: Vec<_> = page.map(|e| (e.rect[0], e.rect[0] + e.rect[2])).collect();
        assert!(ends.len() > 1, "{hub:?}: {} of {end}", ends.len());
        ends
    };
    let (_, line) = rights(Hub::Accessibility, "/switch")[0];
    for hub in [Hub::Accessibility, Hub::Applications, Hub::Services, Hub::Hooks, Hub::Workspaces, Hub::Security] {
        for (_, right) in rights(hub, "/switch") {
            assert!((right - line).abs() < 0.6, "{hub:?}: a switch ends at {right}, not {line}");
        }
    }
    // On a narrow page the names of settings are whole, and on one line: they wrap rather than end
    // in an ellipsis.
    for hub in [Hub::Idle, Hub::Input] {
        let rt = app(machine(hub), (560.0, 2400.0));
        let all = rt.elements();
        let names: Vec<_> =
            all.iter().filter(|e| e.path.contains("/labels/title/") && e.path.ends_with("label")).collect();
        assert!(names.len() > 5, "{hub:?}");
        assert!(names.iter().all(|e| e.rect[3] < 24.0), "{hub:?}: a name takes two lines");
    }
    let bars = rights(Hub::Disks, "/level-box");
    assert!(bars.iter().all(|bar| *bar == bars[0]), "{bars:?}");
}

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

/// Whatever can be pressed shows that it is pointed at, and that it is held down. Only what is
/// chosen already doesn't, as pressing it does nothing.
#[test]
fn controls_answer_the_pointer() {
    let away = (1039.0, 2399.0);
    let look = |rt: &Runtime<AppState>, path: &str| {
        let of = rt.elements().into_iter().filter(|e| e.path.starts_with(path));
        of.map(|e| (e.fill, e.text_color, e.hover, e.press, e.scale)).collect::<Vec<_>>()
    };
    let wait = |rt: &mut Runtime<AppState>| (0..8).for_each(|_| _ = rt.frame(1.0 / 60.0));
    let mut roles = std::collections::BTreeSet::new();
    for hub in [Hub::Home, Hub::Bar, Hub::Capture, Hub::Workspaces, Hub::Bluetooth] {
        let mut rt = app(machine(hub), (1040.0, 2400.0));
        let all = rt.elements();
        let chosen = all.iter().filter(|e| e.key.as_deref() == Some("thumb")).map(|e| e.rect[0]).collect::<Vec<_>>();
        let controls =
            all.iter().filter(|e| e.focusable && matches!(e.role, "button" | "radio" | "switch" | "combobox"));
        for e in controls.filter(|e| e.role != "radio" || !chosen.contains(&e.rect[0])) {
            let (x, y) = (e.rect[0] + e.rect[2] / 2.0, e.rect[1] + e.rect[3] / 2.0);
            rt.pointer_move(away.0, away.1);
            wait(&mut rt);
            let rest = look(&rt, &e.path);
            rt.pointer_move(x, y);
            wait(&mut rt);
            let over = look(&rt, &e.path);
            rt.pointer_down(x, y);
            wait(&mut rt);
            let held = look(&rt, &e.path);
            rt.pointer_move(away.0, away.1);
            rt.pointer_up(away.0, away.1);
            assert!(rest != over, "{hub:?}: {} doesn't show that it is pointed at", e.path);
            assert!(over != held, "{hub:?}: {} doesn't show that it is held", e.path);
            roles.insert(e.role);
        }
    }
    assert_eq!(roles.len(), 4, "{roles:?}");
}

/// Of a few choices only the chosen one has a box: the name of another lights up under the pointer.
#[test]
fn one_choice_looks_chosen() {
    let mut rt = app(machine(Hub::Bar), (1040.0, 900.0));
    // What is drawn there: whether there is a box, and the color of the name.
    let drawn = |rt: &Runtime<AppState>, end: &str| {
        let [x, y, w, h] = rect_of(rt, end);
        let within = |r: &[f32; 4]| r[0] >= x - 1.0 && r[0] + r[2] <= x + w + 1.0 && r[1] >= y - 1.0 && r[1] < y + h;
        let there: Vec<_> = rt.instances.iter().filter(|i| within(&i.rect)).collect();
        let is_box = |r: &[f32; 4]| r[2] >= w - 2.0;
        let boxed = there.iter().any(|i| is_box(&i.rect) && i.fill[3] > 0.0);
        (boxed, there.iter().find(|i| !is_box(&i.rect)).unwrap().fill)
    };
    let (chosen, other) = ("bar.position-bottom", "bar.position-left");
    let (boxed, bright) = drawn(&rt, chosen);
    assert!(boxed);
    let (boxed, quiet) = drawn(&rt, other);
    assert!(!boxed && quiet != bright);
    let [x, y, w, h] = rect_of(&rt, other);
    rt.pointer_move(x + w / 2.0, y + h / 2.0);
    settle(&mut rt);
    assert_eq!(drawn(&rt, other), (false, bright));
}

/// Where a row is marked, what is chosen in it stands out as much as elsewhere.
#[test]
fn a_choice_stands_out_in_a_marked_row() {
    let track = |sought: Option<&str>| {
        let mut s = machine(Hub::Bar);
        s.sought = sought.map(Into::into);
        let rt = app(s, (1040.0, 900.0));
        let row = rt.elements().into_iter().find(|e| e.path.ends_with("bar.position-options"));
        let track = row.unwrap().fill;
        assert_eq!(track.a, 1.0, "what is behind it shows through");
        track
    };
    assert_eq!(track(Some("bar.position")), track(None));
}

/// What can be pressed in a row doesn't look like what the row tells.
#[test]
fn buttons_dont_look_like_values() {
    for (hub, value, button) in [
        (Hub::Profiles, "In use", "Use"),
        (Hub::Network, "Connected", "Disconnect"),
        (Hub::Services, "Running", "Stop"),
    ] {
        let rt = app(machine(hub), (1040.0, 2400.0));
        let all = rt.elements();
        let color = |words: &str| {
            let of = all.iter().find(|e| e.text.as_deref() == Some(words) && e.path.contains("/control/"));
            of.unwrap_or_else(|| panic!("{hub:?}: no {words}")).text_color.unwrap()
        };
        assert_ne!(color(value), color(button), "{hub:?}");
    }
}

/// Where a description wraps, its last line has more than a word.
#[test]
fn no_word_is_left_alone() {
    use atmos::ui::kit::together;
    assert_eq!(together("Lower keeps programs in memory."), "Lower keeps programs in\u{a0}memory.");
    assert_eq!(together("Save screenshots in"), "Save screenshots\u{a0}in");
    for same in [
        "",
        "One",
        "Two words",
        "Now three words",
        "Not in /home/user/a/long/folder",
        "It is in /home/user/a/long/folder now",
    ] {
        assert_eq!(together(same), same);
    }
    // Where it would be left alone, the line above gives it another.
    type Words = (String, f32);
    fn view(s: &Words, _: &mut rune::Cx<Words>) -> rune::El {
        let words = rune::text(s.0.clone()).key("words").font(atmos::theme::type_::HINT).wrap();
        rune::col().child(rune::row().w(s.1).child(words.grow(1.0).min_w(0.0)))
    }
    let height = |words: &str, width: f32| {
        let mut rt = Runtime::new((words.to_string(), width), view, (1000.0, 400.0), Env::new(true, 1.0));
        rt.frame(1.0 / 60.0);
        rt.elements().into_iter().find(|e| e.path.ends_with("words")).unwrap().rect[3]
    };
    // Nor in the name of a setting.
    for (hub, name) in [(Hub::Capture, "Save screenshots\u{a0}in"), (Hub::Idle, "Dim the screen\u{a0}after")] {
        let rt = app(machine(hub), (480.0, 2000.0));
        assert!(rt.elements().iter().any(|e| e.text.as_deref() == Some(name)), "{name}");
    }
    let words = "How much unwritten data can build up in memory before writing to disk starts.";
    for width in [200.0, 260.0, 320.0, 340.0] {
        let (before, after) = (height(words, width), height(&together(words), width));
        assert!(before > 20.0 && before == after, "{width}: {before} high, then {after}");
    }
}

/// The numbers at the top of a page say less in a narrow window, but no caption is cut off.
#[test]
fn the_captions_of_the_vitals_are_whole() {
    let captions = |hub, width| {
        let rt = app(machine(hub), (width, 1000.0));
        ["vital-cpu", "vital-memory", "vital-third"].map(|tile| {
            let all = rt.elements();
            let caption = all.iter().find(|e| e.path.ends_with(&format!("{tile} caption"))).unwrap();
            let words = caption.text.clone().unwrap();
            let needs = rune::text::advance(&words, atmos::theme::type_::CAPTION);
            assert!(caption.rect[2] >= needs - 0.5, "{words:?} is {} wide of {needs}", caption.rect[2]);
            words
        })
    };
    for hub in [Hub::Home, Hub::Monitor] {
        assert_eq!(captions(hub, 1040.0), ["Load 1.50 · 2 cores, 4 threads", "3.8 GB of 15.3 GB", "2 h left"]);
        for width in [480.0, 620.0, 760.0, 800.0] {
            captions(hub, width);
        }
        // Of what it runs on, the threads say the most about its load.
        let cpu = [640.0, 680.0, 720.0].map(|width| captions(hub, width)[0].clone());
        assert!(cpu.contains(&"Load 1.50 · 4 threads".into()), "{cpu:?}");
        assert_eq!(captions(hub, 480.0), ["Load 1.50", "of 15.3 GB", "2 h left"]);
    }
}

/// The name of a machine is all there in a narrow window too, and nothing moves when it comes.
#[test]
fn the_name_of_the_machine_is_whole() {
    for width in [560.0, 1040.0] {
        let named = |name: &str| {
            let mut s = machine(Hub::Hardware);
            s.metrics.put(Metric::HardwareModel, single(State::Ok, Value::Text(name.into())));
            app(s, (width, 1200.0))
        };
        let long = "Framework Desktop (AMD Ryzen AI Max 300 Series)";
        let rt = named(long);
        let needs = rune::text::advance(long, atmos::theme::type_::HEADING);
        let [_, _, wide, high] = rect_of(&rt, "/identity/model");
        assert!(wide * (high / 20.0).round() >= needs, "{wide} by {high} for {needs} at {width}");
        // It breaks before the brackets, so its lines are no longer than what is in them.
        let brackets = rune::text::advance("(AMD Ryzen AI Max 300 Series)", atmos::theme::type_::HEADING);
        assert!(high < 30.0 || wide >= brackets, "{wide} for {brackets} at {width}");
        let card = rect_of(&rt, "/hero-card");
        assert_eq!(card, rect_of(&named("ThinkPad"), "/hero-card"), "at {width}");
        let mut s = machine(Hub::Hardware);
        s.metrics.put(Metric::HardwareModel, Reading::default());
        assert_eq!(card, rect_of(&app(s, (width, 1200.0)), "/hero-card"), "while it is being read, at {width}");
    }
}

/// A value that is cut off either way isn't worth a name on two lines.
#[test]
fn a_long_value_leaves_a_name_on_one_line() {
    for width in [560.0, 700.0, 1040.0] {
        let mut s = machine(Hub::Capture);
        let folder = "/home/someone/Pictures/Of everything/That was on the screen/Screenshots".to_string();
        s.metrics.put(Metric::CaptureScreenshotFolder, single(State::Ok, Value::Text(folder)));
        let mut rt = app(s, (width, 1200.0));
        let same = |rt: &Runtime<AppState>| {
            let [x, _, wide, high] = rect_of(rt, "capture.screenshot_folder/labels/title/label");
            assert_eq!(high, rect_of(rt, "capture.screenshot_format/labels/title/label")[3], "at {width}");
            let button = rect_of(rt, "capture.screenshot_folder button");
            assert!(button[0] > x + wide, "the button is below the name at {width}");
        };
        same(&rt);
        // Also when it says below that a change failed.
        rt.state.metrics.fail("capture.screenshot_folder", long_reason());
        rt.invalidate();
        settle(&mut rt);
        same(&rt);
    }
}

/// However narrow the window, values end where the switches and buttons of other rows do, and how
/// full a disk is can be read beside its bar.
#[test]
fn values_stay_in_their_rows() {
    for &hub in Hub::ALL {
        for width in [480.0, 560.0, 640.0] {
            let rt = app(machine(hub), (width, 3000.0));
            let all = rt.elements();
            for row in all.iter().filter_map(|e| e.path.strip_suffix("/labels")) {
                let [x, _, w, _] = all.iter().find(|e| e.path == row).unwrap().rect;
                let within =
                    |e: &&rune::ElementInfo| e.path.starts_with(&format!("{row}/")) && e.path.ends_with("/value-box");
                for value in all.iter().filter(within) {
                    let end = value.rect[0] + value.rect[2];
                    assert!(
                        end <= x + w - atmos::ui::kit::ROW_PAD + 0.5,
                        "{hub:?} at {width}: {} ends at {end} of {}",
                        value.path,
                        x + w
                    );
                }
            }
        }
    }

    let disk = json!({"path": "/", "device": "/dev/mapper/root", "kind": "btrfs", "used": 442.7e9, "free": 556.4e9, "size": 999.1e9});
    for (width, bar) in [(480.0, None), (560.0, Some(48.0)), (1040.0, Some(120.0))] {
        let mut s = machine(Hub::Disks);
        let mut now = serde_json::to_value(&s.metrics.get(Metric::DisksMounted).rows).unwrap();
        now[0].as_object_mut().unwrap().extend(disk.as_object().unwrap().clone());
        let rows = json!({"state": "ok", "at": 1, "rows": now});
        s.metrics.put(Metric::DisksMounted, serde_json::from_value(rows).unwrap());
        let rt = app(s, (width, 1000.0));
        let all = rt.elements();
        let value = all.iter().find(|e| e.text.as_deref().is_some_and(|t| t.ends_with("GB free"))).unwrap();
        let needs = rune::text::advance(value.text.as_deref().unwrap(), atmos::theme::type_::VALUE);
        assert!(value.rect[2] >= needs - 0.5, "{:?} has {} of {needs} at {width}", value.text, value.rect[2]);
        // The bar gives way, and goes when there would be next to nothing of it.
        let drawn = all.iter().find(|e| e.path.ends_with("/level-box")).map(|e| e.rect[2]);
        assert!(drawn.is_some() == bar.is_some() && drawn >= bar, "{drawn:?} at {width}");
    }
}

/// In a narrow window a short name takes no more than it needs, so that the value beside it is whole.
/// A long one keeps its share.
#[test]
fn a_short_name_leaves_room_for_its_value() {
    let rt = app(machine(Hub::Services), (480.0, 1000.0));
    let wide = app(machine(Hub::Services), (1040.0, 1000.0));
    for end in ["usr-ok.service value", "usr-ok.service label"] {
        assert!((rect_of(&rt, end)[2] - rect_of(&wide, end)[2]).abs() < 1.0, "{end} is cut off");
    }

    let hint = rune::text::advance("Fine", atmos::theme::type_::HINT);
    assert!(rect_of(&rt, "usr-ok.service hint")[2] >= hint);

    let long = json!({"name": "a-service-with-a-rather-long-name.service", "about": "", "state": "running",
        "running": true, "failed": false, "at_start": true, "can_enable": true});
    let mut s = machine(Hub::Services);
    let rows = json!({"state": "ok", "at": 1, "rows": [long]});
    s.metrics.put(Metric::ServicesUser, serde_json::from_value(rows).unwrap());
    let rt = app(s, (480.0, 1000.0));
    let labels = rect_of(&rt, "a-service-with-a-rather-long-name.service/labels");
    assert!((labels[2] - 120.0).abs() < 1.0, "{labels:?}");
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

/// An app that starts at login is in both lists of apps, with the same switch.
fn is_one_switch(hub: Hub, name: &str) -> bool {
    hub == Hub::Applications && name.starts_with("Starts at login: ")
}

/// Whichever of the two is flipped, the same is asked for, and neither says something else than the other
/// meanwhile.
#[test]
fn both_switches_of_an_app_are_one() {
    let mut requests = Vec::new();
    for list in ["apps.installed", "apps.startup"] {
        let mut rt = app(machine(Hub::Applications), (1040.0, 3000.0));
        let on = |rt: &Runtime<AppState>| {
            let all = super::spoken(rt).into_iter().filter(|(node, _)| node["name"] == "Starts at login: Notes");
            all.map(|(node, _)| node["states"].to_string().contains("\"checked")).collect::<Vec<_>>()
        };
        let before = on(&rt);
        assert_eq!(before, [true, true]);
        press(&mut rt, &format!("list {list} notes switch"));
        let after = on(&rt);
        assert_eq!(after, [false, false], "{list}");
        requests.push(super::asked(&mut rt));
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

/// Letters of an Arabic word are joined, also once a text with a symbol has been drawn, which has
/// Rune load a font that has the letters one by one. Those are wider.
#[test]
fn a_symbol_leaves_arabic_joined() {
    let (sans, mono) = atmos::theme::FAMILIES;
    let _families = rune::text::with_families(sans, mono);
    let word = "شبكة المنزل الرئيسية";
    for font in [atmos::theme::type_::STRONG, atmos::theme::type_::HINT, atmos::theme::type_::CODE] {
        // Another text each time, as a width is remembered.
        let wide = |end: &str| rune::text::advance(&format!("{word}{end}"), font) - rune::text::advance(end, font);
        let before = wide(" 1");
        rune::text::advance("☕️ Café ← ⌘", font);
        let after = wide(" 2");
        assert!((before - after).abs() < 2.0, "{before} wide, then {after}");
    }
}

/// The window goes by the text size of the desktop on every page, also when something else changes it.
#[test]
fn every_page_follows_the_text_size() {
    for hub in Hub::ALL {
        let mut rt = app(AppState { active_hub: *hub, ..AppState::default() }, (1040.0, 900.0));
        rt.poll = Some(atmos::live::poll);
        settle(&mut rt);
        assert_eq!(rt.state.zoom(), 1.0);
        text_size(&mut rt.state, 15.0);
        rt.invalidate();
        settle(&mut rt);
        assert_eq!(rt.state.zoom(), 1.25, "{hub:?}");
    }
}

/// A tiling desktop resizes a window in one step. What a page looks like then is no different from
/// one that was opened at that size.
#[test]
fn a_page_looks_the_same_however_it_got_its_size() {
    let seen = |rt: &Runtime<AppState>| {
        rt.elements().into_iter().map(|e| (e.path, e.rect.map(f32::round), e.text)).collect::<Vec<_>>()
    };
    let mut wrong = Vec::new();
    // With larger text a window has less room than its size says.
    for (size, widths) in [(13.0, [520.0, 1040.0]), (15.0, [510.0, 720.0]), (20.0, [790.0, 1200.0])] {
        for &hub in Hub::ALL {
            let opened = |width| {
                let mut s = machine(hub);
                text_size(&mut s, size);
                app(s, (width, 720.0))
            };
            let mut rt = opened(1600.0);
            for width in widths {
                rt.set_viewport((width, 720.0), 1.0);
                settle(&mut rt);
                let (got, want) = (seen(&rt), seen(&opened(width)));
                if let Some((got, want)) = got.iter().zip(&want).find(|(got, want)| got != want) {
                    wrong.push(format!("{hub:?} at {size} in {width}: {got:?}, not {want:?}"));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{} differ\n{}", wrong.len(), wrong.join("\n"));
}

/// It is so at once: nothing fades or moves there, or the sidebar and the folded one would be seen through
/// each other.
#[test]
fn a_window_that_changes_its_size_lands_at_once() {
    let seen = |rt: &Runtime<AppState>| {
        // The dot at the top beats all the time.
        let all = rt.elements().into_iter().filter(|e| e.opacity > 0.0 && !e.path.contains("/live/dot/"));
        // The colors too: the red dot of the folded sidebar was a red bar on its way to a number.
        let tone = |c: rune::Color| (c.a > 0.02).then(|| c.hex());
        all.map(|e| (e.path, e.rect.map(f32::round), (e.opacity * 100.0).round(), tone(e.fill))).collect::<Vec<_>>()
    };
    let mut wrong = Vec::new();
    for hub in [Hub::Home, Hub::Windows, Hub::Appearance, Hub::Services] {
        let mut rt = app(machine(hub), (1040.0, 720.0));
        rt.poll = Some(atmos::live::poll);
        settle(&mut rt);
        for width in [620.0, 1040.0, 800.0, 560.0, 1300.0] {
            rt.set_viewport((width, 720.0), 1.0);
            // The sidebar goes to the open page with the second frame, without a glide.
            (0..2).for_each(|_| _ = rt.frame(1.0 / 60.0));
            let at_once = seen(&rt);
            settle(&mut rt);
            let then = seen(&rt);
            if let Some((got, want)) = at_once.iter().zip(&then).find(|(got, want)| got != want) {
                wrong.push(format!("{hub:?} in {width}: {got:?}, later {want:?}"));
            }
        }
    }
    assert!(wrong.is_empty(), "{} differ\n{}", wrong.len(), wrong.join("\n"));
}

/// How wide the page is said to be is how wide it is.
#[test]
fn the_width_of_the_page_is_known() {
    for hub in [Hub::Home, Hub::Monitor] {
        for width in [480.0, 759.0, 760.0, 900.0, 1200.0, 1300.0, 1600.0] {
            for folded in [false, true] {
                let mut s = machine(hub);
                s.prefs.folded = folded;
                let rt = app(s, (width, 720.0));
                let said = atmos::ui::page_width(hub, width, folded, 1.0);
                let is = rect_of(&rt, "/page-gutter/page")[2];
                assert!((said - is).abs() < 0.1, "{hub:?} in {width}, {folded}: {said}, but it is {is}");
            }
        }
    }
}

/// The sidebar is folded to icons with its button or the keyboard, and stays so. A search opens it over the page.
/// In a narrow window it is folded anyway, and nothing offers what couldn't be done.
#[test]
fn the_sidebar_can_be_folded() {
    let mut rt = app(machine(Hub::Network), (1040.0, 720.0));
    rt.on_key = Some(atmos::ui::on_key);
    rt.poll = Some(atmos::live::poll);
    settle(&mut rt);
    let wide = |rt: &Runtime<AppState>| rect_of(rt, "/window-row/sidebar")[2];
    let button = |rt: &Runtime<AppState>| {
        rt.elements().into_iter().find(|e| e.key.as_deref() == Some("fold-sidebar")).and_then(|e| e.label)
    };
    let fold = |rt: &mut Runtime<AppState>| {
        rt.key(KeyEvent { key: Key::Command('b'), mods: Mods { ctrl: true, cmd: true, ..Mods::default() } });
        settle(rt);
    };
    let named = |rt: &Runtime<AppState>| texts(rt).iter().any(|t| t == "Keybindings");
    assert!(named(&rt));
    assert_eq!((wide(&rt), button(&rt).as_deref()), (212.0, Some("Collapse the sidebar")));
    press(&mut rt, "fold-sidebar");
    settle(&mut rt);
    assert!(!named(&rt) && rt.state.prefs.folded);
    assert_eq!((wide(&rt), button(&rt).as_deref()), (56.0, Some("Expand the sidebar")));
    // The page stays where it is when a search opens over it.
    let page = rect_of(&rt, "/page-gutter/page");
    press(&mut rt, "search-open");
    write(&mut rt, "firewall");
    settle(&mut rt);
    assert!(texts(&rt).iter().any(|t| plain(t) == "Firewall"), "{:?}", texts(&rt));
    assert_eq!(rect_of(&rt, "/page-gutter/page"), page);
    key(&mut rt, Key::Escape);
    settle(&mut rt);
    assert!(!named(&rt));
    press(&mut rt, "nav-sound");
    settle(&mut rt);
    assert_eq!((rt.state.active_hub, wide(&rt)), (Hub::Sound, 56.0));
    fold(&mut rt);
    assert!(named(&rt) && wide(&rt) == 212.0);

    rt.set_viewport((700.0, 720.0), 1.0);
    settle(&mut rt);
    assert_eq!((wide(&rt), button(&rt)), (56.0, None));
    fold(&mut rt);
    assert!(!rt.state.prefs.folded, "it is open again in a wide window");
}

/// Every text on every page can be read on what is drawn under it, in themes that make it hard.
#[test]
fn every_text_can_be_read_on_what_is_under_it() {
    use atmos::theme::{Paint, contrast, laid};
    let mut poor = std::collections::BTreeMap::new();
    for (theme, colors) in [
        ("everforest", ["#2d353b", "#d3c6aa", "#7fbbb3"]),
        ("starship", ["#1c1c1e", "#f5f5f7", "#ff9f0a"]),
        ("vantablack", ["#000000", "#ffffff", "#8d8d8d"]),
        ("latte", ["#eff1f5", "#4c4f69", "#1e66f5"]),
        ("dazzle dawn", ["#f5f1ea", "#111111", "#00c2ee"]),
    ] {
        let themed = |hub: Hub| {
            let mut s = machine(hub);
            let names = ["background", "foreground", "accent"];
            let rows = names.iter().zip(colors).map(|(name, value)| json!({"name": name, "value": value})).collect();
            s.metrics.put(Metric::AppearanceColors, Reading { rows, ..reading(State::Ok, []) });
            s
        };
        let mut look = |rt: &Runtime<AppState>, place: String| {
            let all = rt.elements();
            let page = Paint::new(rt.state.palette(), false, 1.0).t.bg;
            for e in all.iter().filter(|e| e.opacity > 0.99 && !e.exiting) {
                let (Some(words), Some(color)) = (&e.text, e.text_color) else { continue };
                if words.trim().is_empty() {
                    continue;
                }
                let mut fills = vec![e.fill];
                let mut up = e.parent;
                while let Some(i) = up {
                    fills.push(all[i].fill);
                    up = all[i].parent;
                }
                let under = fills.iter().rev().fold(page, |under, fill| laid(*fill, under));
                let got = contrast(laid(color, under), under);
                if got < 4.49 {
                    poor.entry(format!(
                        "{place}: {words:?} {}",
                        e.path.split('/').rev().take(3).collect::<Vec<_>>().join("<")
                    ))
                    .or_insert_with(Vec::new)
                    .push(format!("{theme} {got:.2}"));
                }
            }
        };
        for hub in Hub::ALL {
            look(&app(themed(*hub), (1040.0, 4000.0)), format!("{hub:?}"));
        }
        let mut s = themed(Hub::Sound);
        on_trial(&mut s);
        look(&app(s, (1040.0, 900.0)), "bar".into());
        let mut s = themed(Hub::Sound);
        s.metrics.lose(Some("the Atmos service stopped"));
        s.gone = Some((0.0, true));
        look(&app(s, (1040.0, 900.0)), "strip".into());
        let mut s = themed(Hub::Sound);
        s.open_search();
        look(&app(s, (1040.0, 900.0)), "search".into());
        let mut rt = app(themed(Hub::Displays), (1040.0, 900.0));
        press(&mut rt, "list displays.connected eDP-1 Scale-trigger");
        look(&rt, "menu".into());
        let mut rt = app(themed(Hub::System), (1040.0, 2400.0));
        press(&mut rt, "system.hostname button");
        look(&rt, "dialog".into());
    }
    let poor: Vec<_> = poor.iter().map(|(what, where_)| format!("{what}: {}", where_.join(", "))).collect();
    assert!(poor.is_empty(), "\n{}", poor.join("\n"));
}

/// Corners are as those of the desktop's windows: square on all pages where those are, apart from what
/// is round by nature.
#[test]
fn corners_follow_those_of_windows() {
    let rounded = |hub: Hub, px: f64| {
        let mut s = machine(hub);
        s.metrics.put(Metric::WindowsRounding, reading(State::Ok, [(String::new(), px)]));
        app(s, (1040.0, 2400.0))
    };
    let of = |rt: &Runtime<AppState>, end: &str| {
        let all = rt.elements();
        all.iter().find(|e| e.path.ends_with(end)).unwrap_or_else(|| panic!("no {end}")).radius
    };
    for &hub in Hub::ALL.iter() {
        for e in rounded(hub, 0.0).elements() {
            // A switch with the room around it, a knob, a dot, a level, a line, or a picture of somebody.
            let [_, _, w, h] = e.rect;
            let part = e.path.rsplit('/').next().unwrap();
            let pill =
                e.radius >= w.min(h) / 2.0 - 0.1 || part.ends_with("switch") || part == "level" || part == "halo";
            // Omarchy's dock and the icons on it are round everywhere, and drawn as they are.
            let pill = pill || e.path.contains("/screen/dock/shelf");
            assert!(e.radius == 0.0 || pill, "{hub:?}: {} has corners of {}", e.path, e.radius);
        }
    }
    for (px, button, segment) in [(0.0, 0.0, 0.0), (6.0, 6.0, 4.0), (7.0, 7.0, 5.0), (40.0, 10.0, 8.0)] {
        let rt = rounded(Hub::Windows, px);
        assert!((of(&rt, "/nav-windows") - button).abs() < 0.01, "{px}: {}", of(&rt, "/nav-windows"));
        assert!((of(&rt, "/thumb") - segment).abs() < 0.01, "{px}: {}", of(&rt, "/thumb"));
        // The preview shows a window as it is, at its scale.
        assert!((of(&rt, "/w1") - px as f32 * 0.4).abs() < 0.01, "{px}: {}", of(&rt, "/w1"));
    }
    // Before atmosd has said anything they are as the last time.
    let mut s = AppState::default();
    assert_eq!(s.rounding(), 7.0);
    s.prefs.rounding = Some(0.0);
    assert_eq!(s.rounding(), 0.0);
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
        s.metrics.put(Metric::AccountsGroups, single(State::Ok, Value::Text("someone, wheel, docker, club".into())));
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

/// What can be pressed is at least as large as accessibility guidelines ask for, however small it is drawn, and
/// has a name that nothing else on its page has.
#[test]
fn all_that_is_pressed_is_large_enough_and_has_its_own_name() {
    const LEAST: f32 = 24.0;
    let roles = ["button", "switch", "slider", "combobox", "link", "radio"];
    let mut seen = 0;
    for width in [1040.0, 560.0] {
        for &hub in Hub::ALL {
            let rt = app(machine(hub), (width, 6000.0));
            for e in rt.elements().into_iter().filter(|e| roles.contains(&e.role)) {
                let [_, _, w, h] = e.rect;
                assert!(w >= LEAST && h >= LEAST, "{hub:?} at {width}: {:?} is {w} by {h}", e.key);
            }
            let mut names = std::collections::BTreeSet::new();
            for (node, _) in super::spoken(&rt) {
                let role = node["role"].as_str().unwrap_or_default().to_lowercase();
                if roles.contains(&role.as_str()) {
                    let name = node["name"].as_str().unwrap_or_default().to_string();
                    assert!(!name.trim().is_empty(), "{hub:?} at {width}: a {role} has no name: {node}");
                    let new = names.insert((role, name.clone()));
                    assert!(new || is_one_switch(hub, &name), "{hub:?} at {width}: “{name}” is there twice");
                    seen += 1;
                }
            }
        }
    }
    assert!(seen > 600, "only {seen} names");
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
                row["name"] =
                    json!(if i == 0 { "dbus-broker.service".into() } else { format!("{}-{i}.service", table.name()) });
                (row["running"], row["failed"], row["state"]) = (json!(true), json!(false), json!("running"));
                row
            })
            .collect();
        s.metrics.put(table, read);
        s.shown.insert(format!("list {}", table.name()), usize::MAX);
    }
    let mut rt = app(s, (1040.0, 8000.0));
    let mut names = std::collections::BTreeSet::new();
    let said = super::spoken(&rt).into_iter().filter(|(node, _)| node["role"] == "button");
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

/// What is said below a name stays short beside its control, also in the smallest window: a tall pillar of a few
/// words a line is hard to read. Only the default of a kernel setting has a line of its own.
#[test]
fn hints_take_two_lines_at_most() {
    const LINE: f32 = 16.0;
    let mut seen = 0;
    for &hub in Hub::ALL {
        let mut rt = app(machine(hub), (560.0, 900.0));
        settle(&mut rt);
        for e in rt.elements().into_iter().filter(|e| e.path.ends_with("/hint")) {
            let said = plain(&e.text.unwrap_or_default());
            let most = if said.contains("Linux default:") { 3.0 } else { 2.0 };
            seen += 1;
            assert!(e.rect[3] <= most * LINE + 1.0, "{hub:?}: {} high: {said}", e.rect[3]);
        }
    }
    assert!(seen > 80, "only {seen} were seen");
}

/// What only says something has the room around its words that a setting has around its two lines.
#[test]
fn notes_have_the_room_of_other_rows() {
    let mut seen = 0;
    for &hub in Hub::ALL {
        let rt = app(machine(hub), (1040.0, 12000.0));
        let all = rt.elements();
        for note in all.iter().filter(|e| e.key.as_deref() == Some("note") && e.path.contains("/card-")) {
            let (path, _) = note.path.rsplit_once('/').unwrap();
            // Notes in rows of their own: with nothing else in there but a mark.
            let row = all.iter().find(|e| e.path == path).unwrap();
            let above = note.rect[1] - row.rect[1];
            let below = row.rect[1] + row.rect[3] - note.rect[1] - note.rect[3];
            assert!((above - 10.0).abs() < 1.0 && (below - 10.0).abs() < 1.0, "{path}: {above} above, {below} below");
            seen += 1;
        }
    }
    assert!(seen > 10, "only {seen} notes");
}

/// Beside a slider or a picker a narrow page has little room for the line under a name. Its lines are about
/// equally long, or a word would be left by itself.
#[test]
fn hints_beside_controls_have_even_lines() {
    for width in [480.0, 560.0] {
        let rt = app(machine(Hub::Bar), (width, 2000.0));
        let hint = |key: &str| rect_of(&rt, &format!("/{key}/labels/about/hint"));
        let [background, shown] = [hint("bar.background"), hint("dock.visibility")];
        let room = rect_of(&rt, "/bar.background/labels")[2];
        assert!(background[2] < room - 8.0 || background[3] < 20.0, "{width}: {background:?} of {room}");
        assert!(shown[2] <= room && shown[3] < 50.0, "{width}: {shown:?} of {room}");
    }
}

/// On a narrow page no word of a hint is left between two lines that would have had room for it.
#[test]
fn no_word_of_a_hint_is_alone_in_the_middle() {
    let rt = app(machine(Hub::Idle), (480.0, 2400.0));
    let hint = rect_of(&rt, "/idle.dim/labels/about/hint");
    let line = rune::text::advance("is restored when", atmos::theme::type_::HINT);
    assert!(hint[2] < line * 1.4 && hint[3] < 50.0, "three lines about this long: {hint:?}, {line}");
}

/// A filled row at the end of a card with round corners would cut a piece out of its edge.
#[test]
fn nothing_lies_over_the_round_corners_of_a_card() {
    let mut cards = 0;
    for &hub in Hub::ALL {
        let mut s = machine(hub);
        s.metrics.put(Metric::WindowsRounding, reading(State::Ok, [(String::new(), 40.0)]));
        let rt = app(s, (1040.0, 6000.0));
        let all = rt.elements();
        for card in all.iter().filter(|e| e.path.split('/').next_back().is_some_and(|key| key.starts_with("card-"))) {
            let [x, y, w, h] = card.rect;
            assert!(card.radius > 12.0, "{hub:?}: {} has corners of {}", card.path, card.radius);
            cards += 1;
            let within = format!("{}/", card.path);
            for e in all.iter().filter(|e| e.path.starts_with(&within) && e.fill.a > 0.0) {
                // How far the round corner of the one reaches beyond that of the other, on the diagonal.
                let [left, top] = [e.rect[0] - x, e.rect[1] - y];
                let [right, bottom] = [x + w - e.rect[0] - e.rect[2], y + h - e.rect[1] - e.rect[3]];
                for side in [left, right] {
                    for end in [top, bottom] {
                        let (own, of) = (e.radius, card.radius);
                        let [a, b] = [of - own - side, of - own - end];
                        if a > 0.0 && b > 0.0 {
                            assert!(a.hypot(b) + own <= of, "{hub:?}: {} is over the corner of its card", e.path);
                        }
                    }
                }
            }
        }
    }
    assert!(cards > 40, "{cards}");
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
    let service = json!({"name": "a", "about": about, "state": "active", "running": true, "failed": false,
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
    let within = |words: &str, room: f32| atmos::ui::kit::code_within(words, "", room).into_owned();
    let metadata = "Virtual filesystem metadata service";
    assert_eq!(within(metadata, wide(metadata) - 20.0), "Virtual filesystem metadata…");
    // Next to nothing would be left of these.
    assert_eq!(within(metadata, wide("Virtual…")), metadata);
    assert_eq!(within("Hyprland configuration", 60.0), "Hyprland configuration");
    let command = "/usr/bin/some-program --with one --and another --that never --seems to --come to an --end";
    assert_eq!(atmos::ui::kit::code_within(command, command, 200.0), command);
    let folder = "/a folder/with some spaces/in its/rather long name";
    assert_eq!(atmos::ui::kit::code_within(folder, "", 100.0), folder);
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
        atmos::ui::kit::parts_within(words, rune::text::advance(as_wide_as, font)).into_owned()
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
    let hook = |event: &str| json!({"path": format!("{event}.d/a"), "name": event, "event": event, "on": true});
    let rows = [hook("waki-webapp-install"), hook("waki-webapp-remove")];
    let table = json!({"state": "ok", "at": 1, "rows": rows});
    s.metrics.put(Metric::HooksScripts, serde_json::from_value(table).unwrap());
    let all: Vec<_> = texts(&app(s, (560.0, 1200.0))).iter().map(|t| plain(t)).collect();
    for event in ["“waki-webapp-install”", "“waki-webapp-remove”"] {
        assert!(all.iter().any(|t| t == &format!("When a program runs {event}")), "{all:?}");
    }
}
