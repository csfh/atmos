//! Long lists, which are only built where they are looked at.

use crate::{app, key, machine, press, rect_of, settle, text_size, texts};
use atmos::metrics::Metric;
use atmos::{AppState, Hub, view};
use rune::{Env, Key, KeyEvent, Mods, Runtime};
use serde_json::{Value as Json, json};

/// A list shows whole on request. Only the rows around the window are there, but wherever the page
/// is scrolled to, the window is full of them and the page is as long as with all.
#[test]
fn a_long_list_is_built_where_it_is_looked_at() {
    const ALL: usize = 1500;
    let mut s = machine(Hub::Software);
    let rows: Vec<_> = (0..ALL)
        .map(|i| {
            // Every third has no line under its name, so rows aren't all as high.
            let about = if i % 3 == 0 { "" } else { "What it is for" };
            json!({"name": format!("package-{i}"), "version": "1", "about": about, "size": 1, "source": "Package"})
        })
        .collect();
    let packages = json!({"state": "ok", "at": 1, "rows": rows});
    s.metrics.put(Metric::SoftwarePackages, serde_json::from_value(packages).unwrap());
    let mut rt = app(s, (1040.0, 720.0));
    let find =
        |rt: &Runtime<AppState>, end: &str| rt.elements().into_iter().find(|e| e.path.ends_with(end)).map(|e| e.rect);
    let list = "/list software.packages rows";
    for _ in 0..20 {
        if find(&rt, "list software.packages more").is_some_and(|[_, y, ..]| y < 600.0) {
            break;
        }
        rt.wheel(700.0, 400.0, -100.0);
        settle(&mut rt);
    }
    assert!(texts(&rt).contains(&format!("Show all {ALL} packages")));
    press(&mut rt, "list software.packages more");

    let long = find(&rt, list).unwrap()[3];
    let hair = 1.0;
    let whole = (0..ALL).map(|i| if i % 3 == 0 { 44.0 } else { 56.0 } + hair).sum::<f32>() - hair;
    assert!((long - whole).abs() < 1.0, "{long} high, not {whole}");
    let mut seen = std::collections::BTreeSet::new();
    let steps = (whole / 500.0) as usize + 4;
    for _ in 0..steps {
        rt.wheel(700.0, 400.0, -500.0);
        for _ in 0..3 {
            rt.frame(1.0 / 60.0);
        }
        for room in ["/list software.packages rows/above", "/list software.packages rows/below"] {
            if let Some([_, y, _, h]) = find(&rt, room) {
                assert!(y + h <= 0.0 || y >= 720.0, "{room} is in view at {y}, {h} high");
            }
        }
        let now = find(&rt, list).unwrap()[3];
        assert!((now - long).abs() < 1.0, "from {long} to {now} high");
        let built: Vec<_> = texts(&rt).into_iter().filter(|t| t.starts_with("package-")).collect();
        assert!(built.len() < 80, "{} rows", built.len());
        seen.extend(built);
    }
    assert_eq!(seen.len(), ALL);

    // Not even a jump over most of it shows a hole.
    for jump in [40_000.0, -30_000.0, 1_000_000.0] {
        rt.wheel(700.0, 400.0, jump);
        rt.frame(1.0 / 60.0);
        for room in ["/list software.packages rows/above", "/list software.packages rows/below"] {
            let [_, y, _, h] = find(&rt, room).unwrap_or([0.0, -1.0, 0.0, 0.0]);
            assert!(y + h <= 0.0 || y >= 720.0, "{room} is in view after a jump of {jump}");
        }
    }
    rt.wheel(700.0, 400.0, -40_000.0);
    settle(&mut rt);

    // A search that leaves a few shows those, though the page was far down.
    rt.state.field("list software.packages").text = "package-77".into();
    rt.invalidate();
    settle(&mut rt);
    let left = texts(&rt).into_iter().filter(|t| t.starts_with("package-77")).count();
    assert_eq!(left, 12, "package-77 and 770 to 779, and what is typed");
}

/// Whoever scrolls a long list on and then goes on with the keyboard goes on where they were.
#[test]
fn a_long_list_keeps_the_focus_when_it_scrolls_away() {
    let focused = |rt: &Runtime<AppState>| {
        let e = rt.elements().into_iter().find(|e| e.focused)?;
        let row = e.path.split("rows/list software.packages ").nth(1)?.split('/').next()?.to_string();
        Some((row, e.rect[1]))
    };
    let on = |rt: &Runtime<AppState>, row: &str| {
        let (now, y) = focused(rt).unwrap_or_else(|| panic!("the focus is not in the list, but was on {row}"));
        assert_eq!(now, row);
        y
    };
    let shift_tab = |rt: &mut Runtime<AppState>| {
        rt.key(KeyEvent { key: Key::Tab, mods: Mods { shift: true, ..Mods::default() } });
        settle(rt);
    };
    for size in [12.0, 15.0] {
        let mut s = machine(Hub::Software);
        let rows: Vec<_> = (0..1500)
            .map(|i| json!({"name": format!("package-{i}"), "version": "1", "about": "x", "size": 1, "source": "Arch"}))
            .collect();
        let packages = json!({"state": "ok", "at": 1, "rows": rows});
        s.metrics.put(Metric::SoftwarePackages, serde_json::from_value(packages).unwrap());
        s.long.shown.insert("list software.packages".into(), usize::MAX);
        text_size(&mut s, size);
        let mut rt = app(s, (1040.0, 720.0));
        rt.on_key = Some(atmos::ui::on_key);
        let mut tabs = 0;
        while focused(&rt).is_none() {
            key(&mut rt, Key::Tab);
            settle(&mut rt);
            tabs += 1;
            assert!(tabs < 60, "Tab never reaches the list");
        }
        // On the first row, which Tab came to from outside the list, and then on others.
        for (row, by) in [(0, -30_000.0), (1, -3000.0), (2, -1_000_000.0)] {
            on(&rt, &format!("package-{row}"));
            rt.wheel(700.0, 400.0, by);
            settle(&mut rt);
            assert!(on(&rt, &format!("package-{row}")) < 0.0, "still in view");
            assert!(texts(&rt).iter().filter(|t| t.starts_with("package-")).count() < 80);
            key(&mut rt, Key::Tab);
            settle(&mut rt);
            let y = on(&rt, &format!("package-{}", row + 1));
            assert!((0.0..720.0).contains(&y), "the row with the focus is at {y}");
        }
        rt.wheel(700.0, 400.0, -30_000.0);
        settle(&mut rt);
        shift_tab(&mut rt);
        on(&rt, "package-2");

        // Pressed with the pointer, too.
        rt.wheel(700.0, 400.0, -20_000.0);
        settle(&mut rt);
        let button = |e: &rune::ElementInfo| e.path.ends_with("button 0") && (200.0..500.0).contains(&e.rect[1]);
        let e = rt.elements().into_iter().find(button).unwrap();
        let row = e.path.split("rows/list software.packages ").nth(1).unwrap().split('/').next().unwrap().to_string();
        let at = (e.rect[0] + e.rect[2] / 2.0, e.rect[1] + e.rect[3] / 2.0);
        rt.pointer_down(at.0, at.1);
        rt.frame(1.0 / 60.0);
        rt.pointer_up(at.0, at.1);
        settle(&mut rt);
        key(&mut rt, Key::Escape);
        settle(&mut rt);
        on(&rt, &row);
        rt.wheel(700.0, 400.0, 10_000.0);
        settle(&mut rt);
        on(&rt, &row);
    }
}

/// What the pointer only passes doesn't draw the page again: not as it moves, and not as a list
/// scrolls under it. Where it comes to rest, a tooltip still tells the whole of a text cut off.
#[test]
fn passing_over_rows_draws_nothing_again() {
    thread_local!(static VIEWS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) });
    fn counted(s: &AppState, cx: &mut rune::Cx<AppState>) -> rune::El {
        VIEWS.set(VIEWS.get() + 1);
        view(s, cx)
    }
    let mut s = machine(Hub::Software);
    let long = "What it is for, at a length that no row has room for. ".repeat(4);
    let row =
        |i: usize| json!({"name": format!("package-{i}"), "version": "1", "about": long, "size": 1, "source": "a"});
    let rows: Vec<Json> = (0..200).map(row).collect();
    let reading = json!({"state": "ok", "at": 1, "rows": rows});
    s.metrics.put(Metric::SoftwarePackages, serde_json::from_value(reading).unwrap());
    let mut rt = Runtime::new(s, counted, (1040.0, 720.0), Env::new(true, 1.0));
    // A debug build looks now and then whether what follows the pointer by itself is right.
    rt.check_live_only(false);
    settle(&mut rt);

    let first = rt.elements().into_iter().find(|e| e.path.ends_with("package-1 hint")).unwrap().rect;
    let (x, y) = (first[0] + 20.0, first[1] + 5.0);
    // The page notes which of its sections the pointer comes to.
    rt.pointer_move(x, y);
    rt.frame(1.0 / 60.0);
    rt.frame(1.0 / 60.0);
    let before = VIEWS.get();
    for i in 0..40 {
        rt.pointer_move(x, y + 1.4 * i as f32);
        rt.frame(1.0 / 60.0);
    }
    assert_eq!(VIEWS.get(), before, "the pointer moved");

    // Rows come into reach now and then. That is all.
    rt.pointer_move(x, 400.0);
    for _ in 0..20 {
        rt.wheel(x, 400.0, -30.0);
        rt.frame(1.0 / 60.0);
    }
    let drawn = VIEWS.get() - before;
    assert!(drawn <= 4, "drawn {drawn} times in 20 frames of scrolling");

    settle(&mut rt);
    let hint = rt.elements().into_iter().find(|e| e.path.ends_with(" hint") && e.rect[1] > 300.0).unwrap().rect;
    rt.pointer_move(x, hint[1] + 5.0);
    settle(&mut rt);
    let tip = rt.elements().into_iter().find(|e| e.path.contains("/tip/")).and_then(|e| e.text);
    assert_eq!(tip.as_deref().map(str::trim), Some(long.trim()));
}

/// What stands below a list of its own section stays under the pointer too, as others come into reach.
#[test]
fn a_row_below_a_list_stays() {
    let (table, button) = (Metric::NetworkWifiNetworks, "network.wifi_join button");
    // The list in full, its beginning out of sight, and nearly all of it.
    for scrolled in [0.0, -100.0, -200.0, -300.0] {
        for more in [1, 3] {
            let s = machine(Hub::Network);
            let mut reading = s.metrics.get(table).clone();
            let one = reading.rows[0].clone();
            for i in 0..more {
                let mut row = one.clone();
                row["name"] = json!(format!("new{i}"));
                reading.rows.push(row);
            }
            let mut rt = app(s, (1040.0, 760.0));
            rt.poll = Some(atmos::live::poll);
            settle(&mut rt);
            rt.wheel(700.0, 400.0, scrolled);
            settle(&mut rt);
            let (x, y) = rt.find(button).unwrap_or_else(|| panic!("no {button}"));
            rt.pointer_move(x, y);
            settle(&mut rt);
            assert!(rt.state.still.over_row.is_some(), "{button} is out of sight at {y}");
            rt.state.metrics.put(table, reading);
            for _ in 0..60 {
                rt.frame(1.0 / 60.0);
                let now = rt.find(button).unwrap().1;
                assert!((now - y).abs() < 1.0, "{button}, {more} more, scrolled {scrolled}: from {y} to {now}");
            }
        }
    }
}

/// "Show all" goes once it is pressed. The keyboard goes on with the first of what it brings, rather than
/// at the top of the window.
#[test]
fn show_all_leads_on_to_what_it_shows() {
    let focused = |rt: &Runtime<AppState>| {
        rt.elements().into_iter().find(|e| e.focused).and_then(|e| e.key).map(|key| key.to_string()).unwrap_or_default()
    };
    let packages = |s: &mut AppState| {
        let row =
            |i| json!({"name": format!("package-{i}"), "version": "1", "about": "x", "size": 1, "source": "Arch"});
        let rows: Vec<_> = (0..90).map(row).collect();
        let packages = json!({"state": "ok", "at": 1, "rows": rows});
        s.metrics.put(Metric::SoftwarePackages, serde_json::from_value(packages).unwrap());
    };
    let themes = |s: &mut AppState| {
        let mut themes = s.metrics.get(Metric::AppearanceThemes).clone();
        let more = (0..20).map(|i| {
            let mut theme = themes.rows[0].clone();
            theme["slug"] = json!(format!("theme-{i}"));
            theme["name"] = json!(format!("Theme {i}"));
            theme
        });
        let more: Vec<_> = more.collect();
        themes.rows.extend(more);
        s.metrics.put(Metric::AppearanceThemes, themes);
    };
    let wallpapers = |s: &mut AppState| {
        let mut all = s.metrics.get(Metric::AppearanceWallpapers).clone();
        let more = (0..20).map(|i| {
            let mut one = all.rows[0].clone();
            one["file"] = json!(format!("/walls/{i}.png"));
            one["name"] = json!(format!("Wall {i}"));
            one
        });
        let more: Vec<_> = more.collect();
        all.rows.extend(more);
        s.metrics.put(Metric::AppearanceWallpapers, all);
    };
    type Fill<'a> = &'a dyn Fn(&mut AppState);
    let cases: [(Hub, &str, Fill); 3] = [
        (Hub::Software, "list software.packages more", &packages),
        (Hub::Appearance, "themes more", &themes),
        (Hub::Appearance, "wallpapers more", &wallpapers),
    ];
    for (hub, more, fill) in cases {
        for by in [Key::Enter, Key::Text(" ".into())] {
            let mut s = machine(hub);
            fill(&mut s);
            let mut rt = app(s, (1040.0, 700.0));
            rt.on_key = Some(atmos::ui::on_key);
            rt.poll = Some(atmos::live::poll);
            for _ in 0..60 {
                if focused(&rt) == more {
                    break;
                }
                key(&mut rt, Key::Tab);
                settle(&mut rt);
            }
            assert_eq!(focused(&rt), more);
            let had: Vec<_> = rt.elements().into_iter().map(|e| e.path).collect();
            key(&mut rt, by.clone());
            settle(&mut rt);
            let on = rt.elements().into_iter().find(|e| e.focused).unwrap_or_else(|| panic!("{more}: nothing has it"));
            assert!(!had.contains(&on.path), "{more}: {} was there", on.path);
            // It is in the window.
            assert!(on.rect[1] >= 0.0 && on.rect[1] + on.rect[3] <= 700.0, "{more}: {on:?}");

            // Under all of them they can go again. The button stays where it is, and the keyboard on it.
            let fewer = more.replace(" more", " fewer");
            let by_key = by == Key::Enter;
            let at = |rt: &Runtime<AppState>, key: &str| rt.find(key).unwrap().1;
            rt.wheel(600.0, 500.0, -100_000.0);
            rt.wheel(600.0, 500.0, 100_000.0);
            for _ in 0..200 {
                if rt.find(&fewer).is_some_and(|(_, y)| y < 690.0) {
                    break;
                }
                rt.wheel(600.0, 500.0, -300.0);
                settle(&mut rt);
            }
            let (y, long) = (at(&rt, &fewer), rt.state.scroll.at.get()[1]);
            assert!((60.0..690.0).contains(&y), "{fewer} is at {y}");
            if by_key {
                for _ in 0..200 {
                    if focused(&rt) == fewer {
                        break;
                    }
                    key(&mut rt, Key::Tab);
                    settle(&mut rt);
                }
            }
            // Once the page has come to rest.
            (0..120).for_each(|_| _ = rt.frame(1.0 / 60.0));
            let y = at(&rt, &fewer);
            if by_key {
                key(&mut rt, Key::Enter)
            } else {
                press(&mut rt, &fewer)
            }
            rt.frame(1.0 / 60.0);
            // They are gone at once, rather than fade out over what stays.
            assert!(!rt.elements().iter().any(|e| e.key.as_deref() == Some(&fewer)), "{fewer} lingers");
            settle(&mut rt);
            settle(&mut rt);
            assert!(rt.find(&fewer).is_none() && rt.state.scroll.at.get()[1] < long, "{fewer}");
            // Unless that is above the top of the page.
            let [scrolled, _] = rt.state.scroll.at.get();
            let went = at(&rt, more) - y;
            assert!(went.abs() < 2.0 || scrolled == 0.0 && went < 0.0, "{more} went from {y} by {went}");
            assert_eq!(focused(&rt), more);
            press(&mut rt, more);
            settle(&mut rt);
            assert!(rt.find(more).is_none() && rt.elements().iter().any(|e| e.key.as_deref() == Some(&fewer)));
        }
    }
}

/// Far down a list nothing else says what a switch is for. The headings go when the last row does.
#[test]
fn the_headings_of_a_list_stay_in_view() {
    let app_row = |i: usize| json!({"id": format!("app{i:02}"), "name": format!("App {i:02}"), "comment": "", "source": "You", "icon": "", "at_login": i == 19});
    let mut s = machine(Hub::Applications);
    let rows: Vec<_> = (0..20).map(app_row).collect();
    let table = json!({"state": "ok", "at": 1, "rows": rows});
    s.metrics.put(Metric::AppsInstalled, serde_json::from_value(table).unwrap());
    let mut rt = app(s, (1040.0, 700.0));
    let heads = "list apps.installed heads";
    let row = |rt: &Runtime<AppState>, i: usize| rect_of(rt, &format!("app{i:02} label"));
    let page = rect_of(&rt, &format!("{}-scroll-area", atmos::state::page_key(Hub::Applications)));
    let natural = rect_of(&rt, heads)[1] - row(&rt, 0)[1];

    let scrolled = |rt: &mut Runtime<AppState>, by: f32| {
        rt.wheel(700.0, 400.0, by);
        settle(rt);
    };
    let down = row(&rt, 8)[1] - 300.0;
    scrolled(&mut rt, -down);
    let [_, top, _, high] = rect_of(&rt, heads);
    assert!((top - page[1]).abs() < 1.0, "it is at {top}, and the page at {}", page[1]);
    assert!(row(&rt, 0)[1] < top);
    // What is below it isn't reached through it.
    let (x, y) = rt.find("list apps.installed order-Starts at login").unwrap();
    assert!(y > top && y < top + high);

    // Sorted by the other column, the first of the new order is right below it, and it is where it was.
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    settle(&mut rt);
    let after = rect_of(&rt, heads);
    assert!((after[1] - top).abs() < 1.0, "from {top} to {}", after[1]);
    let first = row(&rt, 19)[1];
    assert!((after[1] - first - natural).abs() < 1.5, "the first is at {first}, and the headings at {}", after[1]);

    scrolled(&mut rt, -5000.0);
    let last = rect_of(&rt, "app18 label");
    assert!(rect_of(&rt, heads)[1] <= last[1], "it goes with the last row");
}
