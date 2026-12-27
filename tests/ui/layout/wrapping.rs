//! Text that takes several lines, and names beside values.

use crate::{app, long_reason, machine, plain, rect_of, settle, single, texts};
use atmos::metrics::{Metric, Reading, State, Value};
use atmos::{AppState, Hub};
use rune::{Env, Runtime};
use serde_json::json;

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
        assert_eq!(captions(hub, 480.0), ["Load 1.50 · 4 threads", "3.8 GB of 15.3 GB", "2 h left"]);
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

    let disk = json!({"path": "/", "title": "System", "device": "/dev/mapper/root", "kind": "btrfs", "used": 442.7e9, "free": 556.4e9, "full": false, "size": 999.1e9});
    for (width, bar) in [(480.0, 48.0), (560.0, 48.0), (1040.0, 120.0)] {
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
        // The bar gives way.
        let drawn = all.iter().find(|e| e.path.ends_with("/level-box")).map(|e| e.rect[2]);
        assert!(drawn.is_some_and(|drawn| drawn >= bar), "{drawn:?} at {width}");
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

    let long = json!({"name": "a-service-with-a-rather-long-name.service", "title": "a-service-with-a-rather-long-name", "about": "", "state": "running",
        "running": true, "failed": false, "at_start": true, "can_enable": true});
    let mut s = machine(Hub::Services);
    let rows = json!({"state": "ok", "at": 1, "rows": [long]});
    s.metrics.put(Metric::ServicesUser, serde_json::from_value(rows).unwrap());
    let rt = app(s, (480.0, 1000.0));
    let labels = rect_of(&rt, "a-service-with-a-rather-long-name.service/labels");
    assert!((labels[2] - 180.0).abs() < 1.0, "{labels:?}");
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

/// What is said below a name stays short beside its control, also in the smallest window: a tall pillar of a few
/// words a line is hard to read. Only the default of a kernel setting has a line of its own.
#[test]
fn hints_take_two_lines_at_most() {
    const LINE: f32 = 16.0;
    let (mut seen, mut long) = (0, Vec::new());
    for &hub in Hub::ALL {
        let mut rt = app(machine(hub), (560.0, 900.0));
        settle(&mut rt);
        for e in rt.elements().into_iter().filter(|e| e.path.ends_with("/hint")) {
            let said = plain(&e.text.unwrap_or_default());
            let most = if said.contains("Linux default:") { 3.0 } else { 2.0 };
            seen += 1;
            if e.rect[3] > most * LINE + 1.0 {
                long.push(format!("{hub:?}: {} high: {said}", e.rect[3]));
            }
        }
    }
    assert!(long.is_empty(), "{}", long.join("\n"));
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
    assert!(hint[2] < line * 1.6 && hint[3] < 34.0, "two lines about this long: {hint:?}, {line}");
}
