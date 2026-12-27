//! Charts and meters.

use serde_json::{Value as Json, json};

use rune::{Key, KeyEvent, Mods, Runtime};

use super::{
    Atmosd, DAY, Reading, State, app, asked, charts_of, focused, grant, key, machine, plain, point, press, reading,
    recorded, rect_of, settle, text_size, texts, unknown, value,
};
use crate::ending;
use atmos::{AppState, Hub};

#[test]
fn threads_are_drawn_in_number_order() {
    let mut s = unknown(Hub::Monitor);
    s.feed.put("cpu.thread.usage", reading(State::Ok, (0..32).map(|i| (i.to_string(), f64::from(i)))));
    let rt = app(s, (1040.0, 900.0));
    let mut bars: Vec<_> = rt
        .elements()
        .into_iter()
        .filter_map(|e| Some((e.path.rsplit('/').next()?.strip_prefix("thread-")?.parse::<u32>().ok()?, e.rect[0])))
        .collect();
    bars.sort_by(|a, b| a.1.total_cmp(&b.1));
    assert_eq!(bars.iter().map(|b| b.0).collect::<Vec<_>>(), (0..32).collect::<Vec<_>>());
}

/// Every thread has a bar that tells which one it is and how busy it is.
#[test]
fn a_thread_tells_how_busy_it_is() {
    for (width, count) in [(1040.0, 32), (560.0, 64), (1500.0, 4)] {
        let mut s = machine(Hub::Monitor);
        let usage = |by: f64| reading(State::Ok, (0..count).map(|i| (i.to_string(), by + f64::from(i) / 2.0)));
        s.feed.put("cpu.thread.usage", usage(10.0));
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
        rt.state.feed.put("cpu.thread.usage", usage(80.0));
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
        rt.state.feed.put("cpu.threads", Reading::default());
        settle(&mut rt);
        assert_eq!((remark(&rt, "chart system.load"), rect_of(&rt, "/chart system.load")), (None, place));
    }
}

#[test]
fn charts_say_what_they_show() {
    let caption = |history: Option<Result<Json, &str>>| {
        let mut s = machine(Hub::Monitor);
        if let Some(history) = history {
            s.feed.put_history("cpu.usage", history);
        }
        texts(&app(s, (1040.0, 6000.0)))
    };
    assert!(!caption(None).iter().any(|t| t == "Reading" || t == "100%"));
    assert!(caption(Some(Err("no disk"))).contains(&"No disk".into()));
    // With a gap, and a reading at each end.
    let history = recorded(DAY, [("", [0, 1, 2, 50, 287].map(|i| point(i, 20.0, 10.0, 60.0)).to_vec())]);
    assert!(
        ["100%", "50%", "0", "24 hours ago", "12 hours ago", "Now"]
            .iter()
            .all(|t| caption(Some(Ok(history.clone()))).contains(&t.to_string()))
    );

    // Pointing at a chart tells the value and the time there, beside the pointer. What is said
    // of now stays.
    let mut s = machine(Hub::Monitor);
    s.feed.put_history("cpu.usage", Ok(history));
    let mut rt = app(s, (1040.0, 6000.0));
    let [x, y, w, h] = ending(&rt, "chart cpu.usage").unwrap().rect;
    let now = ending(&rt, "chart cpu.usage card/head/value").unwrap().text;
    assert_eq!(now.as_deref(), Some("25%"));
    rt.pointer_move(x + 1.0, y + h / 2.0);
    settle(&mut rt);
    // The area over the line is told as well.
    let row =
        |i: usize| ["name", "value"].map(|of| ending(&rt, &format!("chart-tip/at-{i}/{of}")).unwrap().text.unwrap());
    assert_eq!([row(0), row(1)], [["Average", "20%"], ["Highest", "60%"]].map(|row| row.map(String::from)));
    assert_eq!(ending(&rt, "chart cpu.usage card/head/value").unwrap().text, now);
    assert!(texts(&rt).contains(&"100%".into()));
    let tip = ending(&rt, "chart-tip").unwrap().rect;
    assert!(tip[0] > x && tip[0] < x + 40.0, "{tip:?} is not beside the pointer");
    // At the other end it goes to the other side, and in a gap nothing is made up.
    rt.pointer_move(x + w - 1.0, y + h / 2.0);
    settle(&mut rt);
    let tip = ending(&rt, "chart-tip").unwrap().rect;
    assert!(tip[0] + tip[2] <= 1040.0, "{tip:?} is cut off");
    rt.pointer_move(x + w / 2.0, y + h / 2.0);
    settle(&mut rt);
    assert_eq!(ending(&rt, "chart-tip/nothing").unwrap().text.as_deref(), Some("Nothing recorded"));
    assert!(ending(&rt, "chart-tip/at-0/value").is_none(), "a row for what there is nothing of");
    assert!(ending(&rt, "chart cpu.usage/dot-0").is_none());
    rt.pointer_move(x + w / 2.0, y - 100.0);
    settle(&mut rt);
    assert!(rt.state.charts.hovered.is_none());

    press(&mut rt, "span-hour");
    assert_eq!(asked(&rt), json!({"op": "metrics.set", "key": "atmos.chart_span", "value": "hour"}));
}

/// While one chart is pointed at, the others mark what they had at the same time, right as the pointer
/// moves. Where one has a gap or nothing at all, it says nothing.
#[test]
fn the_other_charts_show_the_same_moment() {
    let went = |later: i64, points: &[(&'static str, &[(i32, f64)])]| {
        let all = |points: &[(i32, f64)]| points.iter().map(|(i, v)| point(*i, *v, 0.0, 90.0)).collect::<Vec<_>>();
        Ok(recorded(DAY + later, points.iter().map(|(name, points)| (*name, all(points)))))
    };
    for width in [1500.0, 1040.0, 560.0] {
        let mut s = machine(Hub::Monitor);
        s.feed.put_history("cpu.usage", went(0, &[("", &[(0, 10.0), (100, 20.0), (200, 25.0), (287, 30.0)])]));
        // It was asked for a moment later.
        s.feed.put_history("memory.usage", went(9_000, &[("", &[(1, 40.0), (100, 50.0), (287, 60.0)])]));
        let sensors: &[(&str, &[(i32, f64)])] = &[("CPU", &[(100, 44.0), (287, 55.0)]), ("GPU", &[(100, 66.0)])];
        s.feed.put_history("sensors.temperature", went(0, sensors));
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
    let history = recorded(DAY, [("", [0, 1, 2, 50, 287].map(|i| point(i, f64::from(i), 0.0, 100.0)).to_vec())]);
    let mut s = machine(Hub::Monitor);
    s.feed.put_history("cpu.usage", Ok(history.clone()));
    s.feed.put_history("system.load", Ok(history));
    let mut rt = app(s, (1040.0, 900.0));
    let on = |rt: &Runtime<AppState>| {
        let path = focused(rt)?.path;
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
    let cases = [(Ok(recorded(DAY, [])), "Nothing recorded yet"), (Err("no disk"), "No disk")];
    for (history, want) in cases {
        let mut s = machine(Hub::Monitor);
        s.feed.put_history("cpu.usage", history);
        let mut rt = app(s, (1040.0, 6000.0));
        let plot = ending(&rt, "/chart cpu.usage").unwrap().rect;
        let said = ending(&rt, "/chart cpu.usage blank").unwrap();
        assert_eq!(said.text.as_deref(), Some(want));
        let middle = |r: [f32; 4]| (r[0] + r[2] / 2.0, r[1] + r[3] / 2.0);
        let (a, b) = (middle(plot), middle(said.rect));
        assert!((a.0 - b.0).abs() < 1.0 && (a.1 - b.1).abs() < 1.0, "{want}: {a:?} {b:?}");
        // There is nothing to point at.
        rt.pointer_move(a.0, a.1);
        settle(&mut rt);
        assert!(rt.state.charts.hovered.is_none() && ending(&rt, "chart-tip").is_none());
    }
}

/// A chart that is being read looks like all else that is, and is as high as with its lines.
#[test]
fn a_chart_keeps_its_height_when_it_is_read() {
    for (width, columns) in [(1040.0, 2), (480.0, 1)] {
        let names = ["AMD Radeon RX 6900 XT", "AMD Radeon RX 6900 XT hot spot", "WD_BLACK SN850X 1000GB"];
        let mut s = machine(Hub::Monitor);
        let now = names.iter().map(|name| (name.to_string(), 40.0));
        s.feed.put("sensors.temperature", reading(State::Ok, now));
        let mut rt = app(s, (width, 6000.0));
        let of = [("cpu.usage", vec![""]), ("sensors.temperature", names.to_vec())];
        let heights = |rt: &Runtime<AppState>| {
            of.each_ref().map(|(m, _)| ending(rt, &format!("/chart {m} card")).unwrap().rect[3])
        };
        let before = heights(&rt);
        for (metric, _) in &of {
            let plot = ending(&rt, &format!("/chart {metric}")).unwrap();
            assert_eq!(plot.fill.a, 0.0, "two layers");
            assert!(ending(&rt, &format!("/chart {metric}/reading")).unwrap().fill.a > 0.0);
            let told = ending(&rt, &format!("/chart {metric} card")).unwrap().label.unwrap();
            assert!(told.ends_with("Reading"), "{told}");
        }
        for (metric, names) in &of {
            let points = || [0, 1, 2].map(|i| point(i, 20.0, 10.0, 60.0)).to_vec();
            let went = recorded(DAY, names.iter().map(|name| (*name, points())));
            rt.state.feed.put_history(metric, Ok(went));
        }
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
            visited.extend(focused(&rt).map(|e| e.path));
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
        ("cpu.usage", 30.0, ["100%", "50%", "0"]),
        ("network.received", 880.0 * MB, ["1 GB/s", "500 MB/s", "0"]),
        ("network.received", 0.0, ["1 MB/s", "500 KB/s", "0"]),
    ];
    for (metric, peak, want) in cases {
        let mut s = machine(Hub::Monitor);
        let points = [0, 1, 2].map(|i| point(i, 0.0, 0.0, peak)).to_vec();
        s.feed.put_history(metric, Ok(recorded(DAY, [("", points)])));
        let rt = app(s, (480.0, 6000.0));
        let all = rt.elements();
        let of = format!("/chart {metric} card/");
        let find = |end: &str| all.iter().find(|e| e.path.contains(&of) && e.path.ends_with(end)).unwrap();
        let plot = find(&format!("/chart {metric}")).rect;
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
    let gib = |n: f64| value(n * 1024.0 * 1024.0 * 1024.0);
    s.feed.put("memory.usage", value(37.5));
    s.feed.put("memory.used", gib(6.0));
    s.feed.put("memory.free", gib(10.0));
    let rt = app(s, (1040.0, 1200.0));
    let all = rt.elements();
    let at = |end: &str| all.iter().find(|e| e.path.ends_with(&format!("/memory-card/{end}")));
    let text = |end: &str| plain(&at(end).and_then(|e| e.text.clone()).unwrap());
    assert_eq!((text("legend/used/value"), text("legend/free/value")), ("6.0 GB".into(), "10.0 GB".into()));
    assert_eq!(at("legend/used/dot").unwrap().fill, at("bar/used").unwrap().fill);
    assert_eq!(at("legend/free/dot").unwrap().fill, at("bar").unwrap().fill);
    assert!(at("legend/swap/value").is_some() && at("legend/swap/dot").is_none());

    // Nothing in it moves as the readings change.
    let mut rt = rt;
    let swap = rect_of(&rt, "/legend/swap");
    rt.state.feed.put("memory.usage", value(60.0));
    rt.state.feed.put("memory.used", gib(9.6));
    rt.state.feed.put("memory.free", gib(6.4));
    settle(&mut rt);
    assert_eq!(rect_of(&rt, "/legend/swap"), swap);

    // Of the swap no bar shows how much there is, so that is told.
    let said = |rt: &Runtime<AppState>| {
        let all = rt.elements();
        all.iter().find(|e| e.path.ends_with("/legend/swap/value")).and_then(|e| e.text.clone()).map(|t| plain(&t))
    };
    rt.state.feed.put("memory.swap_used", gib(13.6));
    rt.state.feed.put("memory.swap_total", value("133 GB"));
    settle(&mut rt);
    assert_eq!(said(&rt).as_deref(), Some("13.6 GB of 133 GB"));
    let none = || Reading { reason: Some("no swap".into()), ..reading(State::Unavailable, []) };
    rt.state.feed.put("memory.swap_used", none());
    rt.state.feed.put("memory.swap_total", none());
    settle(&mut rt);
    assert!(!said(&rt).unwrap().contains("of"), "{:?}", said(&rt));
}

/// Another time span is chosen at once. The times under a chart are those of its line, also until the new one
/// is there.
#[test]
fn a_chart_is_labelled_with_the_time_it_shows() {
    let mut s = machine(Hub::Monitor);
    let went = |days: i64| {
        let points = [0, 1].map(|i| point(i, 20.0, 10.0, 60.0)).to_vec();
        let mut went = recorded(days * DAY, [("", points)]);
        went["from"] = json!(0);
        Ok(went)
    };
    s.feed.put_history("cpu.usage", went(1));
    let mut rt = app(s, (1040.0, 6000.0));
    let from = |rt: &Runtime<AppState>| {
        let from =
            rt.elements().into_iter().find(|e| e.path.contains("chart cpu.usage card") && e.path.ends_with("/from"));
        from.unwrap().text.unwrap()
    };
    assert_eq!(from(&rt), "24 hours ago");
    press(&mut rt, "span-month");
    assert_eq!(rt.state.feed.requests()[0]["value"], "month");
    assert_eq!(from(&rt), "24 hours ago");
    grant(&mut rt);
    rt.state.feed.put_history("cpu.usage", went(30));
    settle(&mut rt);
    assert_eq!(from(&rt), "30 days ago");
}

/// Shift goes ten readings along, as on a slider. The chart that Up and Down lead to has the focus and tells the
/// same moment, down to the last, and one without a line tells nothing.
#[test]
fn a_moment_is_kept_from_chart_to_chart() {
    let points: Vec<_> = (0..288).map(|i| point(i, f64::from(i) / 10.0, 0.0, 100.0)).collect();
    let blank = "memory.usage";
    for width in [1040.0, 1700.0] {
        let mut s = machine(Hub::Monitor);
        let charts = charts_of(&s);
        for chart in &charts {
            let points = (chart != blank).then(|| ("", points.clone()));
            s.feed.put_history(chart, Ok(recorded(DAY, points)));
        }
        let mut rt = app(s, (width, 900.0));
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
        assert_eq!(rt.state.charts.hovered.as_ref().unwrap().1, 287.0 / 288.0, "the first leads to the latest");
        go(&mut rt, Key::Left, true);
        assert_eq!(rt.state.charts.hovered.as_ref().unwrap().1, 277.0 / 288.0);
        go(&mut rt, Key::Left, true);
        let (first, moment) = go(&mut rt, Key::Right, true);
        assert_eq!(rt.state.charts.hovered.as_ref().unwrap().1, 277.0 / 288.0);
        let mut seen = vec![first];
        loop {
            let (focused, when) = go(&mut rt, Key::Down, false);
            if seen.last() == Some(&focused) {
                assert_eq!(when, moment, "{width}: it closed at the last");
                break;
            }
            let none = focused == format!("chart {blank} card");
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
        let want = charts.iter().map(|metric| format!("chart {metric} card"));
        assert_eq!(seen, want.collect::<Vec<_>>(), "{width}");
    }
}
