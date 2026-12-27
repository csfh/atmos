//! Pages in windows of all sizes, with all sizes of text.

use crate::{app, key, machine, plain, press, rect_of, settle, text_size, texts, write};
use atmos::metrics::{Metric, Value};
use atmos::{AppState, Hub};
use rune::{Key, KeyEvent, Mods, Runtime};
use serde_json::json;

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
    s.memory.text_size = Some(18.0);
    assert_eq!(s.zoom(), 1.5);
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
                s.views.folded = folded;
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
    assert!(!named(&rt) && rt.state.views.folded);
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
    assert!(!rt.state.views.folded, "it is open again in a wide window");
}
