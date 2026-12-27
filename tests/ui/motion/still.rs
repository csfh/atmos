//! What stays where it is while the window is used.

use crate::{
    app, asked, frames, key, machine, placeholders, press, put_changes, reading, rect_of, settle, texts, unread,
};
use atmos::metrics::{History, Metric, Reading, State, Unit, Value};
use atmos::{AppState, Hub};
use rune::{Key, KeyEvent, Mods, Runtime};
use serde_json::{Value as Json, json};

/// What is being read has a placeholder of its own size, so the page stays put as values come in.
#[test]
fn nothing_moves_when_readings_arrive() {
    for (hub, rows) in [
        (Hub::Sound, &["audio.volume", "audio.muted", "audio.microphone_muted"][..]),
        (Hub::Home, &["vital-third", "quick bluetooth.powered", "no-favorites"]),
        (Hub::Hardware, &["hero-card"]),
    ] {
        let mut rt = app(AppState { active_hub: hub, ..AppState::default() }, (1040.0, 1400.0));
        assert!(placeholders(&rt) > 0, "{hub:?}");
        let place = |rt: &Runtime<AppState>, key: &str| {
            let end = format!("/{key}");
            rt.elements().iter().find(|e| e.path.ends_with(&end)).unwrap_or_else(|| panic!("{hub:?}: no {key}")).rect
        };
        let before: Vec<_> = rows.iter().map(|key| place(&rt, key)).collect();
        rt.state.metrics = machine(hub).metrics;
        settle(&mut rt);
        for (key, before) in rows.iter().zip(before) {
            let after = place(&rt, key);
            assert!(before.iter().zip(after).all(|(a, b)| (a - b).abs() < 0.6), "{key}: {before:?} to {after:?}");
        }
    }
}

/// How a change went is told in the room its row already has, so that nothing below it moves.
#[test]
fn nothing_moves_when_a_change_has_gone_through() {
    use atmos::pages::{self, Item};
    let mut told = 0;
    for &hub in Hub::ALL {
        for width in [560.0, 1040.0] {
            let mut rt = app(machine(hub), (width, 4000.0));
            for item in pages::of(hub).iter().flat_map(|section| section.items) {
                let works = match item {
                    Item::Set(metric, ..) if metric.writable() => vec![metric.name().to_string()],
                    _ => item.runs().iter().map(|run| run.button().key()).collect(),
                };
                for work in works {
                    let places = |rt: &Runtime<AppState>| -> Vec<_> {
                        let rows = rt.elements().into_iter().filter(|e| e.path.ends_with("/labels"));
                        rows.map(|e| (e.path.clone(), e.rect[1] + e.rect[3] / 2.0)).collect()
                    };
                    let before = places(&rt);
                    rt.state.metrics.fail(&work, "It was refused".into());
                    rt.invalidate();
                    settle(&mut rt);
                    told += usize::from(texts(&rt).contains(&"It was refused.".into()));
                    for ((path, was), (_, now)) in before.iter().zip(places(&rt)) {
                        assert!(
                            (was - now).abs() < 0.6,
                            "{hub:?} at {width}: {path} went from {was} to {now} for {work}"
                        );
                    }
                    rt.state.metrics.forget(&work);
                    rt.invalidate();
                    settle(&mut rt);
                }
            }
        }
    }
    assert!(told > 100, "only {told} rows told anything");
}

/// A window that has nothing new to show doesn't draw, on any page, while another one is in use. In
/// one that is, only the dot at the top does, and not all of the time.
#[test]
fn a_page_at_rest_draws_nothing() {
    for &hub in Hub::ALL {
        let mut s = machine(hub);
        for chart in atmos::pages::charts(hub, s.views.span) {
            let step_ms = 300_000;
            let history = History { from: 0, to: 86_400_000, step_ms, points: Default::default() };
            s.metrics.put_history(chart.metric, Ok(history));
        }
        let mut rt = app(s, (1040.0, 720.0));
        rt.on_key = Some(atmos::ui::on_key);
        rt.poll = Some(atmos::live::poll);
        settle(&mut rt);
        (0..5).for_each(|_| settle(&mut rt));
        // It beats twice in that time.
        let drawn = (0..1200).filter(|_| rt.frame(1.0 / 60.0)).count();
        assert!((60..=130).contains(&drawn), "{hub:?} draws {drawn} frames of 1200");
        rt.state.away = true;
        // It still wakes for the beat that was due.
        (0..8).for_each(|_| settle(&mut rt));
        let drawn = (0..120).filter(|_| rt.frame(1.0 / 60.0)).count();
        assert_eq!(drawn, 0, "{hub:?}");
        // How long ago programs crashed goes on, twice a minute.
        assert_eq!(rt.wake_deadline().is_some(), hub == Hub::Diagnostics, "{hub:?}");
    }
}

/// A value that is only shown and gets longer or shorter is there at once. The room beside it, which nobody
/// sees change, doesn't keep the window drawing.
#[test]
fn another_width_of_a_value_is_drawn_once() {
    let mut seen = 0;
    for hub in [Hub::Disks, Hub::Network, Hub::Power, Hub::System] {
        let mut s = machine(hub);
        s.away = true;
        for chart in atmos::pages::charts(hub, s.views.span) {
            let history = History { from: 0, to: 86_400_000, step_ms: 300_000, points: Default::default() };
            s.metrics.put_history(chart.metric, Ok(history));
        }
        let mut rt = app(s, (1040.0, 900.0));
        rt.poll = Some(atmos::live::poll);
        (0..4).for_each(|_| settle(&mut rt));
        for metric in atmos::pages::metrics(hub) {
            // The charge has a bar, which moves.
            if metric.writable() || metric == Metric::BatteryCharge || rt.find(metric.name()).is_none() {
                continue;
            }
            let Some(&Value::Number(now)) = rt.state.metrics.value(metric) else { continue };
            for to in [now * 13.0 + 3.0, now] {
                let before = texts(&rt);
                rt.state.metrics.put(metric, crate::single(State::Ok, Value::Number(to)));
                rt.invalidate();
                let drawn = frames(&mut rt);
                seen += usize::from(texts(&rt) != before);
                assert!(drawn <= 2, "{hub:?}: {} takes {drawn} frames", metric.name());
            }
        }
    }
    assert!(seen >= 10, "only {seen} were seen to change");
}

/// How far down a long page is shows while it moves and at its edge, where it can be dragged.
#[test]
fn a_long_page_has_a_scroll_bar() {
    let seen = |rt: &Runtime<AppState>| {
        let bar = rt.elements().into_iter().find(|e| e.key.as_deref() == Some("scroll-bar")).unwrap();
        (bar.opacity, bar.rect)
    };
    let title = |rt: &Runtime<AppState>| rect_of(rt, "page-header/title")[1];
    let mut rt = app(machine(Hub::Keybindings), (1040.0, 500.0));
    assert_eq!(seen(&rt).0, 0.0, "seen at rest");
    let top = title(&rt);

    rt.pointer_move(700.0, 300.0);
    rt.wheel(700.0, 300.0, -60.0);
    for _ in 0..20 {
        rt.frame(1.0 / 60.0);
    }
    assert!(seen(&rt).0 > 0.9, "not seen while the page moves");
    settle(&mut rt);
    for _ in 0..180 {
        rt.frame(1.0 / 60.0);
    }
    let ([x, _, w, _], moved) = (seen(&rt).1, title(&rt));
    assert!(seen(&rt).0 < 0.01 && moved < top, "still seen");

    // It is beside the cards, and takes nothing from them.
    let edge = rt.elements().into_iter().filter(|e| e.path.ends_with("/page")).map(|e| e.rect[0] + e.rect[2]);
    assert!(edge.fold(0.0, f32::max) <= x, "over the page");
    let thumb = rt.elements().into_iter().find(|e| e.key.as_deref() == Some("thumb")).unwrap().rect;
    let (x, y) = (x + w - 5.0, thumb[1] + thumb[3] / 2.0);
    rt.pointer_move(x, y);
    settle(&mut rt);
    assert!(seen(&rt).0 > 0.9, "not seen at the edge");
    rt.pointer_down(x, y);
    rt.pointer_move(x, y + 60.0);
    settle(&mut rt);
    assert!(title(&rt) < moved - 60.0, "the page didn't come along");
    rt.pointer_up(x, y + 60.0);

    let short = app(machine(Hub::Accessibility), (1040.0, 1400.0));
    assert_eq!(seen(&short).1[3], 0.0, "a page that has room for all of it has one");
}

/// What is being read has the room it will need: as its readings come, nothing on a page moves or
/// changes its height. A list that was never read can't know its length. All else can.
#[test]
fn nothing_moves_as_the_readings_come() {
    /// Of what is on the page, as deep as the rows of its cards: where it starts and how high it is.
    fn places(rt: &Runtime<AppState>, hub: Hub) -> std::collections::BTreeMap<String, (f32, f32)> {
        let on_page = format!("/hub-{}/", hub.slug());
        let elements = rt.elements().into_iter();
        let places = elements.filter_map(|e| {
            let (_, path) = e.path.split_once(&on_page)?;
            // The preview shows the settings themselves, and the lines are between the rows.
            let row = path.split('/').count() <= 4 && !path.contains("/screen/") && !path.contains("/sep-");
            row.then(|| (path.to_string(), (e.rect[1], e.rect[3])))
        });
        places.collect()
    }

    let mut moved = Vec::new();
    for width in [1040.0, 560.0] {
        for &hub in Hub::ALL {
            let mut rt = app(machine(hub), (width, 12000.0));
            rt.poll = Some(atmos::live::poll);
            rt.invalidate();
            settle(&mut rt);
            let read = places(&rt, hub);
            let known = places(&app(unread(hub, rt.state.memory.clone()), (width, 12000.0)), hub);
            let first = places(&app(unread(hub, AppState::default().memory), (width, 12000.0)), hub);
            for (path, (top, height)) in &read {
                if let Some((at, high)) = known.get(path)
                    && (at - top).abs().max((high - height).abs()) > 1.0
                {
                    moved.push(format!("{width} {}: {path} at {at}, {high} high, then {top}, {height}", hub.slug()));
                }
                // The rows of cards, but not those that lists bring along.
                if let Some((_, high)) =
                    first.get(path).filter(|_| path.contains("/card-") && path.split('/').count() == 4)
                    && (high - height).abs() > 1.0
                {
                    moved.push(format!("{width} {}: {path} was {high} high, then {height}", hub.slug()));
                }
            }
        }
    }
    assert!(moved.is_empty(), "{}", moved.join("\n"));
}

/// With several displays the last time, their page keeps no room for the brightness of only one.
#[test]
fn the_shared_brightness_does_not_flicker() {
    for (rows, shown) in [(2, false), (1, true)] {
        let mut s = AppState { active_hub: Hub::Displays, ..AppState::default() };
        s.memory
            .lists
            .insert("displays list displays.connected".into(), atmos::memory::Room { rows, height: 200.0, low: 0 });
        let rt = app(s, (1040.0, 1400.0));
        let light = |rt: &Runtime<AppState>| texts(rt).iter().any(|t| t == "Brightness");
        assert_eq!(light(&rt), shown, "{rows}");
    }
}

/// What a button adds further up doesn't push what is under the pointer or has the keyboard away, also at
/// the top of the page. What it does is taken back like the switch that it adds.
#[test]
fn a_page_stays_where_it_is_pressed() {
    let table =
        |rows: Vec<Json>| -> Reading { serde_json::from_value(json!({"state": "ok", "at": 1, "rows": rows})).unwrap() };
    let starts = |names: &[&str]| {
        let row = |name: &&str| json!({"id": name, "name": name, "command": "", "icon": "", "on": true});
        table(names.iter().map(row).collect())
    };
    for (scrolled, by_key) in [(false, false), (true, false), (false, true), (true, true)] {
        let mut s = machine(Hub::Applications);
        s.metrics.put(Metric::AppsStartup, starts(&["Mail", "Tray"]));
        let row = |i: usize| json!({"id": format!("app{i:02}"), "name": format!("App {i:02}"), "comment": "", "source": "", "icon": "", "at_login": false, "command": ""});
        s.metrics.put(Metric::AppsInstalled, table((0..60).map(row).collect()));
        let mut rt = app(s, (1040.0, 700.0));
        rt.on_key = Some(atmos::ui::on_key);
        rt.poll = Some(atmos::live::poll);
        settle(&mut rt);
        if scrolled {
            rt.wheel(700.0, 400.0, -130.0);
            settle(&mut rt);
        }
        let button = "list apps.installed app02 switch";
        let top = |rt: &Runtime<AppState>| rect_of(rt, &format!("/{button}"))[1];
        press(&mut rt, button);
        if by_key {
            rt.pointer_leave();
            key(&mut rt, Key::Tab);
            rt.key_up(KeyEvent { key: Key::Tab, mods: Mods::default() });
        }
        settle(&mut rt);
        let start =
            |on: bool| json!({"op": "actions.run", "key": "apps.set_startup", "value": {"id": "app02", "on": on}});
        assert_eq!(asked(&mut rt), start(true));
        rt.state.metrics.answer(1_000_001, Ok(Default::default()));
        let before = top(&rt);
        rt.state.metrics.put(Metric::AppsStartup, starts(&["App 02", "Mail", "Tray"]));
        for _ in 0..60 {
            rt.frame(1.0 / 60.0);
            let now = top(&rt);
            assert!((now - before).abs() < 1.0, "scrolled {scrolled}, by key {by_key}: from {before} to {now}");
        }
    }
}

/// Without any change the page of the changes says how one comes to be there, in the same room as while that
/// isn't known yet.
#[test]
fn an_empty_page_keeps_its_place() {
    for width in [560.0, 1040.0] {
        let mut s = machine(Hub::Changes);
        s.metrics.put(Metric::AtmosChanges, reading(State::Ok, []));
        let mut rt = app(s, (width, 900.0));
        rt.poll = Some(atmos::live::poll);
        rt.invalidate();
        settle(&mut rt);
        assert!(texts(&rt).iter().any(|t| t == "No changes yet"), "{:?}", texts(&rt));
        let card = |rt: &Runtime<AppState>| rect_of(rt, " nothing");
        let known = card(&rt);
        let mut rt = app(unread(Hub::Changes, rt.state.memory.clone()), (width, 900.0));
        rt.invalidate();
        settle(&mut rt);
        assert!(placeholders(&rt) >= 3 && !texts(&rt).iter().any(|t| t == "No changes yet"));
        let before = card(&rt);
        assert!(before.iter().zip(known).all(|(a, b)| (a - b).abs() < 0.6), "at {width}: {before:?} and {known:?}");
    }
}

/// A reading that gets longer or shorter ends at the edge at once. If its box took its time, the words would
/// stick out of it, and twitch with every reading. As the rows go down for one that has come, it goes with them.
#[test]
fn a_value_stays_at_its_edge() {
    /// All readings of a page as `v`, or as much of it as they can be.
    fn all(s: &mut AppState, hub: Hub, v: f64) {
        for metric in atmos::pages::metrics(hub).into_iter().filter(|metric| !metric.writable()) {
            let most = |name: &str| if name.contains("cpu") || name.contains("temperature") { 100.0 } else { v };
            let most = if metric.unit() == Some(Unit::Percent) { 100.0 } else { most(metric.name()) };
            let mut read = s.metrics.get(metric).clone();
            for value in read.values.values_mut() {
                if let Value::Number(number) = value {
                    *number = v.min(most);
                }
            }
            for row in &mut read.rows {
                for name in ["cpu", "memory", "size", "used", "free"] {
                    if row[name].is_number() {
                        row[name] = json!(if name == "cpu" { v.min(100.0) } else { v });
                    }
                }
            }
            s.metrics.put(metric, read);
        }
    }
    let texts = |rt: &Runtime<AppState>| -> std::collections::BTreeMap<String, (String, [f32; 4])> {
        rt.elements().into_iter().filter_map(|e| Some((e.path, (e.text?, e.rect)))).collect()
    };
    let mut changed = 0;
    for &hub in Hub::ALL {
        let mut rt = app(machine(hub), (1040.0, 6000.0));
        for v in [3.0, 987_654_321.0, 3.0] {
            let before = texts(&rt);
            // As it is when atmosd sends it.
            rt.update(move |s, tx| {
                all(s, hub, v);
                tx.animated();
            });
            rt.frame(1.0 / 60.0);
            let first = texts(&rt);
            settle(&mut rt);
            for (path, (text, last)) in texts(&rt) {
                let Some((_, first)) = first.get(&path) else { continue };
                changed += usize::from(before.get(&path).is_some_and(|(was, _)| *was != text));
                assert!((first[0] - last[0]).abs() < 0.6, "{hub:?}: “{text}” is at {first:?}, then {last:?}: {path}");
            }
        }
    }
    assert!(changed > 60, "only {changed} changed");

    let mut rt = app(machine(Hub::Disks), (1040.0, 1400.0));
    settle(&mut rt);
    let mut more = rt.state.metrics.get(Metric::DisksMounted).clone();
    let mut row = more.rows[0].clone();
    row["path"] = json!("/mnt/other");
    more.rows.push(row);
    let apart = |rt: &Runtime<AppState>| {
        let top = |key: &str| rt.presented(key).unwrap().0[1];
        (top("disk.read"), top("disk.read value") - top("disk.read"))
    };
    let (from, usual) = apart(&rt);
    rt.update(move |s, tx| {
        s.metrics.put(Metric::DisksMounted, more);
        tx.animated();
    });
    let mut on_the_way = 0;
    for _ in 0..60 {
        rt.frame(1.0 / 60.0);
        let (row, value) = apart(&rt);
        on_the_way += usize::from(row > from + 1.0);
        assert!((value - usual).abs() < 0.6, "the value is {value} below the top of its row, not {usual}");
    }
    assert!(on_the_way > 0, "nothing came above it");
}

/// The page is as dim as the dialog is there. Dimmed later, it was read through the dialog as that came, and
/// stayed dark for a moment after it had left.
#[test]
fn the_page_dims_in_step_with_its_dialog() {
    let mut rt = app(machine(Hub::Profiles), (1040.0, 900.0));
    settle(&mut rt);
    // How much of the dimming and of the dialog is there. Both are drawn over the window, which is the first.
    let there = |rt: &Runtime<AppState>| {
        let large = || rt.instances.iter().filter(|i| i.rect[2] > 900.0 && i.rect[3] > 700.0).skip(1);
        // The dialog grows, while the dimming has the size of the window.
        let dims = |i: &rune::render::Instance| i.rect[2] == 1040.0 && i.fill[3] <= 0.5;
        (large().find(|i| dims(i)).map_or(0.0, |i| i.fill[3] / 0.5), large().find(|i| !dims(i)).map(|i| i.fill[3]))
    };
    let mut seen = 0;
    let mut follow = |rt: &mut Runtime<AppState>, when: &str| {
        for frame in 0..30 {
            rt.frame(1.0 / 60.0);
            let (dim, dialog) = there(rt);
            let open = rt.elements().iter().any(|e| e.path.ends_with("/dialog-layer/dialog"));
            let dialog = dialog.unwrap_or(if open { 1.0 } else { 0.0 });
            assert!((dim - dialog).abs() < 0.05, "{when}, frame {frame}: the page is at {dim}, the dialog at {dialog}");
            seen += usize::from(dialog > 0.1 && dialog < 0.9);
        }
    };
    let (x, y) = rt.find("profiles.save button").unwrap();
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    follow(&mut rt, "opening");
    rt.key(KeyEvent { key: Key::Escape, mods: Mods::default() });
    follow(&mut rt, "closing");
    assert!(seen > 5, "{seen}");
}

/// What takes the place of something else is alone there from the first frame. With both half there, neither
/// the hint nor why the change failed could be read, and an arrow was pushed over the star beside it.
#[test]
fn nothing_is_drawn_over_what_it_replaces() {
    let mut rt = app(machine(Hub::Windows), (1040.0, 1600.0));
    settle(&mut rt);
    let star = rect_of(&rt, "/star");
    let arrows = [star[0] - 90.0, star[1], 90.0, star[3]];
    let count = |rt: &Runtime<AppState>, [x, y, w, h]: [f32; 4]| {
        let middle = |i: &&rune::render::Instance| (i.rect[0] + i.rect[2] / 2.0, i.rect[1] + i.rect[3] / 2.0);
        let inside = |(a, b): (f32, f32)| a > x && a < x + w && b > y && b < y + h;
        // The row is much wider than the letters in it.
        rt.instances.iter().filter(|i| i.rect[2] < 30.0 && inside(middle(i))).count()
    };
    let line = rect_of(&rt, "windows.blur/labels/about/hint");
    let line = [line[0], line[1], 400.0, line[3]];
    let hint = count(&rt, line);
    assert_eq!(count(&rt, arrows), 0);
    press(&mut rt, "windows.blur");
    let change =
        json!({"id": "1", "name": "windows.blur", "was": "true", "now": "false", "undo": true, "next": "undo"});
    put_changes(&mut rt.state, [change]);
    rt.invalidate();
    settle(&mut rt);
    assert!(count(&rt, arrows) > 0);
    rt.update(|s, _| {
        s.metrics.answer(1_000_001, Err("it broke".into()));
        put_changes(s, []);
    });
    // Something this faint isn't drawn in the very first frame.
    (0..3).for_each(|_| _ = rt.frame(1.0 / 60.0));
    let (failed, left) = (count(&rt, line), count(&rt, arrows));
    settle(&mut rt);
    assert_eq!((failed, left), (count(&rt, line), 0));
    assert!(failed > 0 && failed != hint, "{failed} {hint}");
    // Another try takes the message away.
    let (x, y) = rt.find("windows.blur").unwrap();
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    (0..3).for_each(|_| _ = rt.frame(1.0 / 60.0));
    assert_eq!(count(&rt, line), hint);
}

/// A line that goes with a switch is gone before the ones below move up, and comes once they have made room.
#[test]
fn lines_that_come_and_go_are_not_moved_over() {
    let mut s = machine(Hub::Network);
    s.metrics.put(Metric::NetworkWifiNetworks, reading(State::Ok, []));
    let mut rt = app(s, (1040.0, 2000.0));
    let find = |rt: &Runtime<AppState>, words: &str| {
        let is = |text: &str| text.replace('\u{a0}', " ") == words;
        let line = rt.elements().into_iter().find(|e| e.text.as_deref().is_some_and(is));
        line.map(|e| (e.rect[1], e.rect[1] + e.rect[3], e.opacity))
    };
    let (none, below) = ("No networks nearby", "Connect to another network");
    let (_, end, _) = find(&rt, none).expect("the list is empty");
    let place = find(&rt, below).unwrap().0;
    let mut flip = |goes: bool| {
        let (x, y) = rt.find("network.wifi").unwrap();
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        let mut moved = 0;
        for frame in 0..40 {
            rt.frame(1.0 / 60.0);
            let (top, ..) = find(&rt, below).unwrap();
            moved += usize::from(top > end - 10.0 && top < place - 1.0);
            let seen = find(&rt, none).map_or(0.0, |(.., opacity)| opacity);
            assert!(seen < 0.05 || (!goes && top > end), "frame {frame}: {seen} with the next line at {top}");
        }
        assert!(moved > 3, "it still glides");
        settle(&mut rt);
        find(&rt, none).map(|(.., opacity)| opacity)
    };
    assert_eq!(flip(true), None);
    assert_eq!(flip(false), Some(1.0));
}
