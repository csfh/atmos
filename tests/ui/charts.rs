//! Charts and meters.

use rune::{Key, KeyEvent, Mods, Runtime};

use super::{app, key, machine, plain, press, reading, rect_of, settle, single, text_size, texts};
use atmos::metrics::{History, Metric, Reading, State, Value};
use atmos::state::Span;
use atmos::{AppState, Hub};

#[test]
fn threads_are_drawn_in_number_order() {
    let mut s = AppState { active_hub: Hub::Monitor, ..AppState::default() };
    s.metrics.put(Metric::CpuThreadUsage, reading(State::Ok, (0..32).map(|i| (i.to_string(), f64::from(i)))));
    let rt = app(s, (1040.0, 900.0));
    let mut bars: Vec<_> = rt
        .elements()
        .into_iter()
        .filter_map(|e| Some((e.path.rsplit('/').next()?.strip_prefix("thread-")?.parse::<u32>().ok()?, e.rect[0])))
        .collect();
    bars.sort_by(|a, b| a.1.total_cmp(&b.1));
    assert_eq!(bars.iter().map(|b| b.0).collect::<Vec<_>>(), (0..32).collect::<Vec<_>>());
}

/// The bar of a thread tells which one it is and how busy, as of now, from one to the next.
#[test]
fn a_thread_tells_how_busy_it_is() {
    for (width, count) in [(1040.0, 32), (560.0, 64), (1500.0, 4)] {
        let mut s = machine(Hub::Monitor);
        let usage = |by: f64| reading(State::Ok, (0..count).map(|i| (i.to_string(), by + f64::from(i) / 2.0)));
        s.metrics.put(Metric::CpuThreadUsage, usage(10.0));
        let mut rt = app(s, (width, 900.0));
        let tip = |rt: &Runtime<AppState>| -> Vec<String> {
            let shown = rt.elements().into_iter().filter(|e| e.path.ends_with("/tip/what") && !e.exiting);
            shown.filter_map(|e| e.text).map(|t| plain(&t)).collect()
        };
        let rest_on = |rt: &mut Runtime<AppState>, thread: i32| {
            let [x, y, w, h] = rect_of(rt, &format!("/thread-{thread}"));
            rt.pointer_move(x + w / 2.0, y + h / 2.0);
            settle(rt);
        };
        rest_on(&mut rt, 2);
        assert_eq!(tip(&rt), ["Thread 2: 11%"], "{width}");
        rest_on(&mut rt, 0);
        assert_eq!(tip(&rt), ["Thread 0: 10%"], "{width}");
        rt.state.metrics.put(Metric::CpuThreadUsage, usage(80.0));
        rt.invalidate();
        settle(&mut rt);
        assert_eq!(tip(&rt), ["Thread 0: 80%"], "{width}");
        rt.pointer_move(5.0, 5.0);
        settle(&mut rt);
        assert!(tip(&rt).is_empty(), "{width}");
    }
}

/// Load has no end as a share has, so its chart says how much is a lot, at any width and next to nothing else.
#[test]
fn load_is_measured_by_the_threads() {
    for width in [1500.0, 1040.0, 480.0] {
        let mut rt = app(machine(Hub::Monitor), (width, 6000.0));
        let remark = |rt: &Runtime<AppState>, chart: &str| {
            let end = format!("/{chart} card/head/measured/caption");
            let said = rt.elements().into_iter().find(|e| e.path.ends_with(&end))?;
            let words = said.text?;
            let needs = rune::text::advance(&words, atmos::theme::type_::CAPTION);
            assert!(said.rect[2] >= needs - 0.5, "{words:?} is cut off at {width}");
            Some(words)
        };
        assert_eq!(remark(&rt, "chart system.load").as_deref(), Some("Fully busy at 4"));
        assert_eq!(remark(&rt, "chart cpu.usage"), None);
        // Nothing moves for a machine that doesn't say how many it has.
        let place = rect_of(&rt, "/chart system.load");
        rt.state.metrics.put(Metric::CpuThreads, Reading::default());
        rt.invalidate();
        settle(&mut rt);
        assert_eq!((remark(&rt, "chart system.load"), rect_of(&rt, "/chart system.load")), (None, place));
    }
}

#[test]
fn charts_say_what_they_show() {
    let caption = |history: Option<Result<History, String>>| {
        let mut s = machine(Hub::Monitor);
        if let Some(history) = history {
            s.metrics.put_history(Metric::CpuUsage, history);
        }
        texts(&app(s, (1040.0, 6000.0)))
    };
    assert!(!caption(None).iter().any(|t| t == "Reading" || t == "100%"));
    assert!(caption(Some(Err("no disk".into()))).contains(&"No disk".into()));
    // With a gap, and a reading at each end.
    let points = [0, 1, 2, 50, 287].map(|i| [f64::from(i) * 300_000.0, 20.0, 10.0, 60.0]);
    let history =
        History { from: 0, to: 86_400_000, step_ms: 300_000, points: [(String::new(), points.to_vec())].into() };
    assert!(
        ["100%", "50%", "0", "24 hours ago", "12 hours ago", "Now"]
            .iter()
            .all(|t| caption(Some(Ok(history.clone()))).contains(&t.to_string()))
    );

    // Pointing at a chart tells the value and the time there, beside the pointer. What is said
    // of now stays.
    let mut s = machine(Hub::Monitor);
    s.metrics.put_history(Metric::CpuUsage, Ok(history));
    let mut rt = app(s, (1040.0, 6000.0));
    let find = |rt: &Runtime<AppState>, end: &str| rt.elements().into_iter().find(|e| e.path.ends_with(end));
    let [x, y, w, h] = find(&rt, "chart cpu.usage").unwrap().rect;
    let now = find(&rt, "chart cpu.usage card/head/value").unwrap().text;
    assert_eq!(now.as_deref(), Some("25%"));
    rt.pointer_move(x + 1.0, y + h / 2.0);
    settle(&mut rt);
    // The area over the line is told as well.
    let row =
        |i: usize| ["name", "value"].map(|of| find(&rt, &format!("chart-tip/at-{i}/{of}")).unwrap().text.unwrap());
    assert_eq!([row(0), row(1)], [["Average", "20%"], ["Highest", "60%"]].map(|row| row.map(String::from)));
    assert_eq!(find(&rt, "chart cpu.usage card/head/value").unwrap().text, now);
    assert!(texts(&rt).contains(&"100%".into()));
    let tip = find(&rt, "chart-tip").unwrap().rect;
    assert!(tip[0] > x && tip[0] < x + 40.0, "{tip:?} is not beside the pointer");
    // At the other end it goes to the other side, and in a gap nothing is made up.
    rt.pointer_move(x + w - 1.0, y + h / 2.0);
    settle(&mut rt);
    let tip = find(&rt, "chart-tip").unwrap().rect;
    assert!(tip[0] + tip[2] <= 1040.0, "{tip:?} is cut off");
    rt.pointer_move(x + w / 2.0, y + h / 2.0);
    settle(&mut rt);
    assert_eq!(find(&rt, "chart-tip/nothing").unwrap().text.as_deref(), Some("Nothing recorded"));
    assert!(find(&rt, "chart-tip/at-0/value").is_none(), "a row for what there is nothing of");
    assert!(find(&rt, "chart cpu.usage/dot-0").is_none());
    rt.pointer_move(x + w / 2.0, y - 100.0);
    settle(&mut rt);
    assert!(rt.state.charts.hovered.is_none());

    press(&mut rt, "span-hour");
    assert_eq!(rt.state.views.span, Span::Hour);
}

/// While one chart is pointed at, the others mark what they had at the same time, right as the pointer
/// moves. Where one has a gap or nothing at all, it says nothing.
#[test]
fn the_other_charts_show_the_same_moment() {
    let history = |from: i64, points: &[(&str, &[(i32, f64)])]| {
        let all = |points: &[(i32, f64)]| {
            points.iter().map(|(i, v)| [f64::from(*i) * 300_000.0, *v, 0.0, 90.0]).collect::<Vec<_>>()
        };
        let points = points.iter().map(|(name, points)| (name.to_string(), all(points))).collect();
        Ok(History { from, to: from + 86_400_000, step_ms: 300_000, points })
    };
    for width in [1500.0, 1040.0, 560.0] {
        let mut s = machine(Hub::Monitor);
        s.metrics
            .put_history(Metric::CpuUsage, history(0, &[("", &[(0, 10.0), (100, 20.0), (200, 25.0), (287, 30.0)])]));
        // It was asked for a moment later.
        s.metrics.put_history(Metric::MemoryUsage, history(9_000, &[("", &[(1, 40.0), (100, 50.0), (287, 60.0)])]));
        let sensors: &[(&str, &[(i32, f64)])] = &[("CPU", &[(100, 44.0), (287, 55.0)]), ("GPU", &[(100, 66.0)])];
        s.metrics.put_history(Metric::SensorsTemperature, history(0, sensors));
        let mut rt = app(s, (width, 6000.0));
        let [x, y, w, h] = rect_of(&rt, "/chart cpu.usage");
        let told = |rt: &Runtime<AppState>, of: &str| -> Vec<String> {
            let place = format!("/chart {of}/then/");
            let all = rt.elements().into_iter().filter(|e| e.path.contains(&place) && !e.exiting);
            all.filter_map(|e| e.text).map(|t| plain(&t)).collect()
        };
        let mark = |rt: &Runtime<AppState>, of: &str, key: &str| {
            let [px, _, pw, _] = rect_of(rt, &format!("/chart {of}"));
            (rect_of(rt, &format!("/chart {of}/chart {of} {key}"))[0] - px) / pw
        };
        for (at, memory, sensors) in
            [(100, vec!["50%"], vec!["44 °C", "66 °C"]), (200, vec![], vec![]), (287, vec!["60%"], vec!["55 °C"])]
        {
            rt.pointer_move(x + w * at as f32 / 288.0, y + h / 2.0);
            // The first frame hears of it, and has it in place.
            rt.frame(1.0 / 60.0);
            assert_eq!(told(&rt, "memory.usage"), memory, "{width}, {at}");
            assert_eq!(told(&rt, "sensors.temperature"), sensors, "{width}, {at}");
            let (one, other) = (mark(&rt, "cpu.usage", "cross"), mark(&rt, "memory.usage", "then"));
            assert!((one - at as f32 / 288.0).abs() < 0.01 && (one - other).abs() < 0.01, "{width}: {one}, {other}");
            assert!(told(&rt, "cpu.usage").is_empty(), "it has its own");
            // All of it is in the plot, which would cut it off.
            for of in ["memory.usage", "sensors.temperature"] {
                let [px, py, pw, ph] = rect_of(&rt, &format!("/chart {of}"));
                let tag = format!("/chart {of}/then");
                for e in rt.elements().iter().filter(|e| e.path.ends_with(&tag) && !e.exiting) {
                    let [tx, ty, tw, th] = e.rect;
                    assert!(tx >= px - 0.6 && ty >= py - 0.6, "{width}, {at}: {tag} at {:?}", e.rect);
                    assert!(
                        tx + tw <= px + pw + 0.6 && ty + th <= py + ph + 0.6,
                        "{width}, {at}: {tag} at {:?}",
                        e.rect
                    );
                }
            }
        }
        rt.pointer_move(x, y - 200.0);
        settle(&mut rt);
        assert!(told(&rt, "memory.usage").is_empty(), "{width}");
    }
}

/// The readings of a chart are there for the keyboard and for who can't see them, too.
#[test]
fn a_chart_is_read_from_the_keyboard() {
    let points = [0, 1, 2, 50, 287].map(|i| [f64::from(i) * 300_000.0, f64::from(i), 0.0, 100.0]);
    let history =
        History { from: 0, to: 86_400_000, step_ms: 300_000, points: [(String::new(), points.to_vec())].into() };
    let mut s = machine(Hub::Monitor);
    s.metrics.put_history(Metric::CpuUsage, Ok(history.clone()));
    s.metrics.put_history(Metric::SystemLoad, Ok(history));
    let mut rt = app(s, (1040.0, 900.0));
    rt.on_key = Some(atmos::ui::on_key);
    let on = |rt: &Runtime<AppState>| {
        let path = rt.elements().into_iter().find(|e| e.focused)?.path;
        Some(path.rsplit('/').next()?.to_string())
    };
    let tip = |rt: &Runtime<AppState>| {
        rt.elements().into_iter().find(|e| e.path.ends_with("chart-tip/at-0/value")).and_then(|e| e.text)
    };
    let heard = |rt: &Runtime<AppState>, what: &str| rt.accessibility_json().to_string().contains(what);
    let go = |rt: &mut Runtime<AppState>, to: Key| {
        key(rt, to);
        settle(rt);
    };

    press(&mut rt, "span-day");
    go(&mut rt, Key::Tab);
    assert_eq!(on(&rt).as_deref(), Some("chart cpu.usage card"));
    assert_eq!(tip(&rt), None, "reaching it reads nothing yet");
    // The latest first, then back over the gap, and no further than the ends.
    for (to, want) in [
        (Key::Left, "287%"),
        (Key::Right, "287%"),
        (Key::Left, "50%"),
        (Key::Left, "2%"),
        (Key::Right, "50%"),
        (Key::Home, "0%"),
        (Key::Left, "0%"),
        (Key::Right, "1%"),
        (Key::End, "287%"),
    ] {
        go(&mut rt, to.clone());
        assert_eq!(tip(&rt).as_deref(), Some(want), "{to:?}");
        assert!(heard(&rt, &format!("Processor usage {want}, highest 100%")), "{to:?} isn't said");
    }
    go(&mut rt, Key::Escape);
    assert_eq!(tip(&rt), None);
    assert!(!heard(&rt, "Processor usage 287%"));
    assert_eq!(on(&rt).as_deref(), Some("chart cpu.usage card"), "it keeps the focus");

    // Up and Down go from chart to chart, and take along what is open.
    go(&mut rt, Key::Down);
    assert_eq!((on(&rt).as_deref(), tip(&rt)), (Some("chart system.load card"), None));
    go(&mut rt, Key::Up);
    go(&mut rt, Key::Left);
    go(&mut rt, Key::Left);
    go(&mut rt, Key::Down);
    assert_eq!((on(&rt).as_deref(), tip(&rt).as_deref()), (Some("chart system.load card"), Some("50.00")));
    go(&mut rt, Key::Up);
    assert_eq!((on(&rt).as_deref(), tip(&rt).as_deref()), (Some("chart cpu.usage card"), Some("50%")));
    go(&mut rt, Key::Down);
    // For Tab they are one stop, and it leads back to the same one.
    go(&mut rt, Key::Tab);
    assert!(!on(&rt).unwrap().starts_with("chart "), "{:?}", on(&rt));
    assert_eq!(tip(&rt), None);
    rt.key(KeyEvent { key: Key::Tab, mods: Mods { shift: true, ..Mods::default() } });
    settle(&mut rt);
    assert_eq!(on(&rt).as_deref(), Some("chart system.load card"));
    // The pointer takes over, wherever it moves.
    go(&mut rt, Key::Left);
    assert!(tip(&rt).is_some());
    rt.pointer_move(5.0, 5.0);
    settle(&mut rt);
    assert_eq!(tip(&rt), None);
    // Shortcuts of the window still work from here.
    go(&mut rt, Key::Left);
    go(&mut rt, Key::Text("/".into()));
    assert!(rt.state.search.field.focused && tip(&rt).is_none());
}

/// A chart without a line says why in its middle.
#[test]
fn a_blank_chart_says_why() {
    let empty = History { from: 0, to: 86_400_000, step_ms: 300_000, points: Default::default() };
    let cases = [(Ok(empty), "Nothing recorded yet"), (Err("no disk".to_string()), "No disk")];
    for (history, want) in cases {
        let mut s = machine(Hub::Monitor);
        s.metrics.put_history(Metric::CpuUsage, history);
        let mut rt = app(s, (1040.0, 6000.0));
        let find = |rt: &Runtime<AppState>, end: &str| rt.elements().into_iter().find(|e| e.path.ends_with(end));
        let plot = find(&rt, "/chart cpu.usage").unwrap().rect;
        let said = find(&rt, "/chart cpu.usage blank").unwrap();
        assert_eq!(said.text.as_deref(), Some(want));
        let middle = |r: [f32; 4]| (r[0] + r[2] / 2.0, r[1] + r[3] / 2.0);
        let (a, b) = (middle(plot), middle(said.rect));
        assert!((a.0 - b.0).abs() < 1.0 && (a.1 - b.1).abs() < 1.0, "{want}: {a:?} {b:?}");
        // There is nothing to point at.
        rt.pointer_move(a.0, a.1);
        settle(&mut rt);
        assert!(rt.state.charts.hovered.is_none() && find(&rt, "chart-tip").is_none());
    }
}

/// A chart that is being read looks like all else that is, and is as high as with its lines.
#[test]
fn a_chart_keeps_its_height_when_it_is_read() {
    for (width, columns) in [(1040.0, 2), (480.0, 1)] {
        let names = ["AMD Radeon RX 6900 XT", "AMD Radeon RX 6900 XT hot spot", "WD_BLACK SN850X 1000GB"];
        let mut s = machine(Hub::Monitor);
        let now = names.iter().map(|name| (name.to_string(), 40.0));
        s.metrics.put(Metric::SensorsTemperature, reading(State::Ok, now));
        let mut rt = app(s, (width, 6000.0));
        let find = |rt: &Runtime<AppState>, end: &str| rt.elements().into_iter().find(|e| e.path.ends_with(end));
        let of = [(Metric::CpuUsage, vec![""]), (Metric::SensorsTemperature, names.to_vec())];
        let heights = |rt: &Runtime<AppState>| {
            of.each_ref().map(|(m, _)| find(rt, &format!("/chart {} card", m.name())).unwrap().rect[3])
        };
        let before = heights(&rt);
        for (metric, _) in &of {
            let plot = find(&rt, &format!("/chart {}", metric.name())).unwrap();
            assert_eq!(plot.fill.a, 0.0, "two layers");
            assert!(find(&rt, &format!("/chart {}/reading", metric.name())).unwrap().fill.a > 0.0);
            let told = find(&rt, &format!("/chart {} card", metric.name())).unwrap().label.unwrap();
            assert!(told.ends_with("Reading"), "{told}");
        }
        for (metric, names) in &of {
            let points = [0, 1, 2].map(|i| [f64::from(i) * 300_000.0, 20.0, 10.0, 60.0]).to_vec();
            let points = names.iter().map(|name| (name.to_string(), points.clone())).collect();
            let history = History { from: 0, to: 86_400_000, step_ms: 300_000, points };
            rt.state.metrics.put_history(*metric, Ok(history));
        }
        rt.invalidate();
        settle(&mut rt);
        let after = heights(&rt);
        assert!(before.iter().zip(after).all(|(a, b)| (a - b).abs() < 0.6), "{before:?} to {after:?}");

        // The names are below each other, and whole.
        let all = rt.elements();
        let entries: Vec<_> = all.iter().filter(|e| e.path.contains("/legend/") && e.path.ends_with("/name")).collect();
        let mut lefts: Vec<_> = entries.iter().map(|e| e.rect[0].round() as i32).collect();
        lefts.sort_unstable();
        lefts.dedup();
        assert_eq!((entries.len(), lefts.len()), (3, columns), "{lefts:?}");
        for e in entries {
            let needs = rune::text::advance(e.text.as_deref().unwrap(), atmos::theme::type_::HINT);
            assert!(e.rect[2] + 1.0 >= needs, "{:?} has {} of {needs}", e.text, e.rect[2]);
        }
    }
}

/// A wide window has the charts in pairs, each as high as the one beside it, and the keyboard goes
/// through all of them.
#[test]
fn charts_are_in_pairs_where_there_is_room() {
    for (width, pairs) in [(1040.0, false), (1300.0, true), (1600.0, true), (2900.0, true)] {
        let mut rt = app(machine(Hub::Monitor), (width, 3000.0));
        rt.on_key = Some(atmos::ui::on_key);
        let all = rt.elements();
        let cards: Vec<_> =
            all.iter().filter(|e| e.path.contains("/charts/") && e.path.ends_with(" card")).map(|e| e.rect).collect();
        assert!(cards.len() > 6, "{}", cards.len());
        for two in cards.chunks_exact(2) {
            let ([x, y, w, h], [x2, y2, w2, h2]) = (two[0], two[1]);
            if pairs {
                assert!(y == y2 && (h - h2).abs() < 0.1 && (w - w2).abs() < 0.1, "{width}: {two:?}");
                assert!((x2 - x - w - 12.0).abs() < 0.1, "{width}: {two:?}");
            } else {
                assert!(x == x2 && y2 > y + h, "{width}: {two:?}");
            }
        }
        press(&mut rt, "span-day");
        key(&mut rt, Key::Tab);
        settle(&mut rt);
        let mut visited = std::collections::BTreeSet::new();
        for _ in &cards {
            visited.extend(rt.elements().into_iter().find(|e| e.focused).map(|e| e.path));
            key(&mut rt, Key::Down);
            settle(&mut rt);
        }
        assert_eq!(visited.len(), cards.len(), "{width}: {visited:?}");
    }
}

/// How far back the charts go is chosen on the line of their title, at every size.
#[test]
fn the_span_is_beside_its_title() {
    for (width, size) in [(1040.0, 12.0), (560.0, 12.0), (560.0, 16.0)] {
        let mut s = machine(Hub::Monitor);
        text_size(&mut s, size);
        let rt = app(s, (width, 2400.0));
        let all = rt.elements();
        let title = all.iter().find(|e| e.text.as_deref() == Some("Usage history")).unwrap().rect;
        let span = all.iter().find(|e| e.key.as_deref() == Some("span-options")).unwrap().rect;
        assert!(
            (title[1] + title[3] / 2.0 - span[1] - span[3] / 2.0).abs() < 1.0,
            "{width}, {size}: {title:?} {span:?}"
        );
        assert!(title[0] + title[2] < span[0] && span[0] + span[2] <= width, "{width}, {size}: {title:?} {span:?}");
    }
}

/// The scale of a chart is as high as its plot, with its lines where the labels are, and all of it
/// can be read.
#[test]
fn a_chart_has_its_scale_beside_it() {
    const MB: f64 = 1e6;
    let cases = [
        (Metric::CpuUsage, 30.0, ["100%", "50%", "0"]),
        (Metric::NetworkReceived, 880.0 * MB, ["1 GB/s", "500 MB/s", "0"]),
        (Metric::NetworkReceived, 0.0, ["1 MB/s", "500 KB/s", "0"]),
    ];
    for (metric, peak, want) in cases {
        let mut s = machine(Hub::Monitor);
        let points = [0, 1, 2].map(|i| [f64::from(i) * 300_000.0, 0.0, 0.0, peak]).to_vec();
        let points = [(String::new(), points)].into();
        s.metrics.put_history(metric, Ok(History { from: 0, to: 86_400_000, step_ms: 300_000, points }));
        let rt = app(s, (480.0, 6000.0));
        let all = rt.elements();
        let of = format!("/chart {} card/", metric.name());
        let find = |end: &str| all.iter().find(|e| e.path.contains(&of) && e.path.ends_with(end)).unwrap();
        let plot = find(&format!("/chart {}", metric.name())).rect;
        let labels = ["scale/top", "scale/middle", "scale/zero"].map(find);
        assert_eq!(labels.map(|e| e.text.clone().unwrap()), want);
        for label in labels {
            let needs = rune::text::advance(label.text.as_deref().unwrap(), atmos::theme::type_::CAPTION);
            assert!(
                label.rect[2] >= needs - 0.5 && label.rect[0] + needs < plot[0],
                "{:?} in {:?}",
                label.text,
                label.rect
            );
        }
        let grid = ["grid-1", "grid-0.5", "grid-0"].map(|line| find(line).rect[1] - plot[1]);
        assert!(grid[0] < 2.0 && (grid[1] - plot[3] / 2.0).abs() < 1.0 && grid[2] > plot[3] - 2.0, "{grid:?}");
    }
}

/// Each color in the key of the memory bar is in the bar, and the two parts are all there is.
#[test]
fn the_memory_bar_and_its_key_agree() {
    let mut s = machine(Hub::Monitor);
    let gib = |n: f64| single(State::Ok, Value::Number(n * 1024.0 * 1024.0 * 1024.0));
    s.metrics.put(Metric::MemoryUsage, single(State::Ok, Value::Number(37.5)));
    s.metrics.put(Metric::MemoryUsed, gib(6.0));
    s.metrics.put(Metric::MemoryFree, gib(10.0));
    let rt = app(s, (1040.0, 1200.0));
    let all = rt.elements();
    let at = |end: &str| all.iter().find(|e| e.path.ends_with(&format!("/memory-card/{end}")));
    let text = |end: &str| at(end).and_then(|e| e.text.clone()).unwrap().replace('\u{a0}', " ");
    assert_eq!((text("legend/used/value"), text("legend/free/value")), ("6.0 GB".into(), "10.0 GB".into()));
    assert_eq!(at("legend/used/dot").unwrap().fill, at("bar/used").unwrap().fill);
    assert_eq!(at("legend/free/dot").unwrap().fill, at("bar").unwrap().fill);
    assert!(at("legend/swap/value").is_some() && at("legend/swap/dot").is_none());

    // Nothing in it moves as the readings change.
    let mut rt = rt;
    let swap = rect_of(&rt, "/legend/swap");
    rt.state.metrics.put(Metric::MemoryUsage, single(State::Ok, Value::Number(60.0)));
    rt.state.metrics.put(Metric::MemoryUsed, gib(9.6));
    rt.state.metrics.put(Metric::MemoryFree, gib(6.4));
    rt.invalidate();
    settle(&mut rt);
    assert_eq!(rect_of(&rt, "/legend/swap"), swap);

    // Of the swap no bar shows how much there is, so that is told.
    let said = |rt: &Runtime<AppState>| {
        let all = rt.elements();
        all.iter().find(|e| e.path.ends_with("/legend/swap/value")).and_then(|e| e.text.clone()).map(|t| plain(&t))
    };
    rt.state.metrics.put(Metric::MemorySwapUsed, gib(13.6));
    rt.state.metrics.put(Metric::MemorySwapTotal, single(State::Ok, Value::Text("133 GB".into())));
    rt.invalidate();
    settle(&mut rt);
    assert_eq!(said(&rt).as_deref(), Some("13.6 GB of 133 GB"));
    let none = || Reading { reason: Some("no swap".into()), ..reading(State::Unavailable, []) };
    rt.state.metrics.put(Metric::MemorySwapUsed, none());
    rt.state.metrics.put(Metric::MemorySwapTotal, none());
    rt.invalidate();
    settle(&mut rt);
    assert!(!said(&rt).unwrap().contains("of"), "{:?}", said(&rt));
}

/// The small chart of the processor begins with what atmosd recorded before the page was open, and
/// never joins what is far apart.
#[test]
fn the_small_chart_knows_what_was_before() {
    use atmos::metrics::History;
    let mut rt = app(machine(Hub::Home), (1040.0, 720.0));
    rt.poll = Some(atmos::live::poll);
    let now = 1_800_000_000_000_i64;
    let read = |rt: &mut Runtime<AppState>, at: i64, v: f64| {
        rt.state.metrics.put(Metric::CpuUsage, Reading { at, ..reading(State::Ok, [(String::new(), v)]) });
        rt.invalidate();
        settle(rt);
    };
    let past = |ago: &[i64]| {
        let points = ago.iter().map(|ago| [(now - ago * 1000 - 5000) as f64, 10.0, 5.0, 20.0]).collect();
        History { step_ms: 10_000, points: [(String::new(), points)].into(), ..History::default() }
    };
    let ages = |rt: &Runtime<AppState>, now: i64| -> Vec<i64> {
        rt.state.charts.recent.iter().map(|(at, _)| (now - at) / 1000).collect()
    };
    read(&mut rt, now, 30.0);
    assert_eq!(ages(&rt, now), [0]);
    // Nothing from before a gap.
    rt.state.metrics.put_past(past(&[130, 110, 100, 40, 20, 10]));
    read(&mut rt, now + 2000, 40.0);
    assert_eq!(ages(&rt, now), [40, 20, 10, 0, -2]);
    // The usual pace, with what is too old let go.
    (2..=50).for_each(|i| read(&mut rt, now + i * 2000, 35.0));
    assert_eq!(ages(&rt, now)[..3], [40, 20, 10], "the last that is too old says where the line comes from");
    // Back after a while on other pages.
    read(&mut rt, now + 400_000, 50.0);
    assert_eq!(rt.state.charts.recent.len(), 1);
    // No more than one of what is older than the chart is long.
    rt.state.metrics.put_past(past(&(-39..=0).rev().map(|i| i * 10).collect::<Vec<_>>()));
    read(&mut rt, now + 402_000, 50.0);
    // Two seconds have passed since, so that is the first of these.
    assert_eq!(ages(&rt, now + 400_000)[..2], [120, 110]);
}

/// Another time span is chosen at once. The times under a chart are those of its line, also until the new one
/// is there.
#[test]
fn a_chart_is_labelled_with_the_time_it_shows() {
    let mut s = machine(Hub::Monitor);
    let points = [(String::new(), vec![[0.0, 20.0, 10.0, 60.0], [3e5, 20.0, 10.0, 60.0]])];
    let history = |to| History { from: 0, to, step_ms: 300_000, points: points.clone().into() };
    s.metrics.put_history(Metric::CpuUsage, Ok(history(86_400_000)));
    let mut rt = app(s, (1040.0, 6000.0));
    let from = |rt: &Runtime<AppState>| {
        let from =
            rt.elements().into_iter().find(|e| e.path.contains("chart cpu.usage card") && e.path.ends_with("/from"));
        from.unwrap().text.unwrap()
    };
    assert_eq!(from(&rt), "24 hours ago");
    press(&mut rt, "span-month");
    assert_eq!((rt.state.views.span, from(&rt).as_str()), (Span::Month, "24 hours ago"));
    rt.update(|s, _| s.metrics.put_history(Metric::CpuUsage, Ok(history(30 * 86_400_000))));
    settle(&mut rt);
    assert_eq!(from(&rt), "30 days ago");
}

/// Shift goes ten readings along, as on a slider. The chart that Up and Down lead to has the focus and tells the
/// same moment, down to the last, and one without a line tells nothing.
#[test]
fn a_moment_is_kept_from_chart_to_chart() {
    let points: Vec<_> = (0..288).map(|i| [f64::from(i) * 300_000.0, f64::from(i) / 10.0, 0.0, 100.0]).collect();
    let blank = Metric::MemoryUsage;
    for width in [1040.0, 1700.0] {
        let mut s = machine(Hub::Monitor);
        let charts = atmos::pages::charts(Hub::Monitor, atmos::state::Span::Day);
        for chart in &charts {
            let points = if chart.metric == blank { vec![] } else { vec![(String::new(), points.clone())] };
            let points = points.into_iter().collect();
            let history = History { from: 0, to: 86_400_000, step_ms: 300_000, points };
            s.metrics.put_history(chart.metric, Ok(history));
        }
        let mut rt = app(s, (width, 900.0));
        rt.on_key = Some(atmos::ui::on_key);
        let read = |rt: &Runtime<AppState>| {
            let all = rt.elements();
            let focused = all.iter().find(|e| e.focused).and_then(|e| e.key.clone()).unwrap();
            (focused, all.iter().find(|e| e.path.ends_with("chart-tip/when")).and_then(|e| e.text.clone()))
        };
        let go = |rt: &mut Runtime<AppState>, to: Key, shift: bool| {
            rt.key(KeyEvent { key: to, mods: Mods { shift, ..Mods::default() } });
            settle(rt);
            read(rt)
        };
        press(&mut rt, "span-day");
        go(&mut rt, Key::Tab, false);
        go(&mut rt, Key::Left, true);
        assert_eq!(rt.state.charts.hovered.unwrap().1, 287.0 / 288.0, "the first leads to the latest");
        go(&mut rt, Key::Left, true);
        assert_eq!(rt.state.charts.hovered.unwrap().1, 277.0 / 288.0);
        go(&mut rt, Key::Left, true);
        let (first, moment) = go(&mut rt, Key::Right, true);
        assert_eq!(rt.state.charts.hovered.unwrap().1, 277.0 / 288.0);
        let mut seen = vec![first];
        loop {
            let (focused, when) = go(&mut rt, Key::Down, false);
            if seen.last() == Some(&focused) {
                assert_eq!(when, moment, "{width}: it closed at the last");
                break;
            }
            let none = focused == format!("chart {} card", blank.name());
            assert_eq!(when, moment.clone().filter(|_| !none), "{width}: {focused}");
            seen.push(focused);
            if none {
                // From there it starts anew.
                go(&mut rt, Key::Down, false);
                go(&mut rt, Key::Left, false);
                let (focused, when) = go(&mut rt, Key::Left, true);
                assert_eq!(when, moment);
                seen.push(focused);
            }
        }
        let want = charts.iter().map(|c| format!("chart {} card", c.metric.name()));
        assert_eq!(seen, want.collect::<Vec<_>>(), "{width}");
    }
}
