//! Themes, wallpapers, displays, workspaces and profiles.

use rune::{Key, KeyEvent, Mods, Runtime};
use serde_json::{Value as Json, json};

use super::{
    BLUE, app, asked, key, machine, plain, press, reading, rect_of, settle, single, spoken, texts, unread, write,
};
use atmos::metrics::{Metric, Reading, State, Value};
use atmos::state::Lever;
use atmos::{AppState, Hub};

#[test]
fn themes_and_accents_are_chosen_by_their_picture() {
    let mut rt = app(machine(Hub::Appearance), (1040.0, 1600.0));
    press(&mut rt, "theme-catppuccin-latte");
    assert_eq!(asked(&mut rt), json!({"op": "metrics.set", "key": "appearance.theme", "value": "catppuccin-latte"}));
    press(&mut rt, "accent-green");
    assert_eq!(asked(&mut rt), json!({"op": "metrics.set", "key": "appearance.accent", "value": "green"}));
}

/// The card that was picked stays under the pointer, says how it is going, and grows no taller.
#[test]
fn a_theme_card_tells_how_picking_it_went() {
    let mut rt = app(machine(Hub::Appearance), (1040.0, 1600.0));
    let place = |rt: &Runtime<AppState>, end: &str| rt.elements().iter().find(|e| e.path.ends_with(end)).unwrap().rect;
    let cards = |rt: &Runtime<AppState>| (place(rt, "/theme-tokyo-night"), place(rt, "/theme-catppuccin-latte"));
    let still = |rt: &Runtime<AppState>, was: ([f32; 4], [f32; 4]), when: &str| {
        let now = cards(rt);
        let near = |a: [f32; 4], b: [f32; 4]| a.iter().zip(b).all(|(a, b)| (a - b).abs() < 0.6);
        assert!(near(was.0, now.0) && near(was.1, now.1), "{when}: {was:?} to {now:?}");
    };
    let before = cards(&rt);

    press(&mut rt, "theme-catppuccin-latte");
    assert!(rt.elements().iter().any(|e| e.path.ends_with("theme-catppuccin-latte/caption/busy")));
    still(&rt, before, "being applied");

    let reason = "omarchy-theme-set: the theme could not be read, because its folder is gone";
    rt.state.metrics.answer(1_000_001, Err(reason.into()));
    rt.invalidate();
    settle(&mut rt);
    let told: Vec<_> = rt
        .elements()
        .into_iter()
        .filter(|e| e.text.as_deref().is_some_and(|t| plain(t) == format!("{reason}.")))
        .collect();
    assert_eq!(told.len(), 1);
    assert!(told[0].path.contains("theme-catppuccin-latte/"));
    still(&rt, before, "refused");

    // Once it is applied, the next visit has it first.
    press(&mut rt, "theme-catppuccin-latte");
    rt.state.metrics.answer(1_000_002, Ok(String::new()));
    rt.invalidate();
    settle(&mut rt);
    assert!(!texts(&rt).contains(&reason.into()));
    still(&rt, before, "applied");
    press(&mut rt, "nav-home");
    press(&mut rt, "nav-appearance");
    let (dark, latte) = cards(&rt);
    assert!(latte[0] < dark[0]);
}

/// Displays have the names of the page Displays in the menus of Workspaces, too.
#[test]
fn a_display_has_one_name() {
    let shown = |titles: [&str; 2]| {
        let mut s = machine(Hub::Workspaces);
        let mut both = s.metrics.get(Metric::DisplaysConnected).clone();
        let mut second = both.rows[0].clone();
        both.rows[0]["title"] = json!(titles[0]);
        second["name"] = json!("DP-1");
        second["title"] = json!(titles[1]);
        both.rows.push(second);
        s.metrics.put(Metric::DisplaysConnected, both);
        let mut rt = app(s, (1040.0, 1400.0));
        // The fourth is the one that has a display.
        press(&mut rt, "list workspaces.rules 4 Display-trigger");
        settle(&mut rt);
        texts(&rt)
    };
    let two = shown(["Built-in display", "Dell U2723QE"]);
    assert!(["Built-in display", "Dell U2723QE"].iter().all(|name| two.iter().any(|t| t == name)), "{two:?}");
    let alike = shown(["Dell U2723QE", "Dell U2723QE"]);
    assert!(
        ["Dell U2723QE (eDP-1)", "Dell U2723QE (DP-1)"].iter().all(|name| alike.iter().any(|t| t == name)),
        "{alike:?}"
    );
}

/// Wallpapers are chosen by their looks, one without a preview by its name. The one in use is among
/// the first, and the rest are a press away.
#[test]
fn wallpapers_are_chosen_by_their_picture() {
    let row =
        |i: usize| json!({"file": format!("/w/{i}.jpg"), "name": format!("Number {i}"), "preview": "", "own": false});
    let mut s = machine(Hub::Appearance);
    s.metrics.put(Metric::AppearanceWallpapers, Reading { rows: (0..10).map(row).collect(), ..reading(State::Ok, []) });
    s.metrics.put(Metric::AppearanceWallpaper, single(State::Ok, Value::Text("/w/8.jpg".into())));
    let mut rt = app(s, (1040.0, 2000.0));
    let names = |rt: &Runtime<AppState>| texts(rt).into_iter().filter(|t| t.starts_with("Number")).collect::<Vec<_>>();
    assert_eq!(names(&rt), ["Number 8", "Number 0", "Number 1", "Number 2", "Number 3", "Number 4"]);
    press(&mut rt, "wallpapers more");
    settle(&mut rt);
    assert_eq!(names(&rt), (0..10).map(|i| format!("Number {i}")).collect::<Vec<_>>());

    let card = |rt: &Runtime<AppState>| rect_of(rt, "/wallpaper-∕w∕2.jpg");
    let before = card(&rt);
    press(&mut rt, "wallpaper-∕w∕2.jpg");
    assert_eq!(asked(&mut rt), json!({"op": "metrics.set", "key": "appearance.wallpaper", "value": "/w/2.jpg"}));
    assert!(texts(&rt).contains(&"Applying…".into()));
    rt.state.metrics.answer(1_000_001, Err("File does not exist: /w/2.jpg".into()));
    rt.invalidate();
    settle(&mut rt);
    let told: Vec<_> =
        rt.elements().into_iter().filter(|e| e.text.as_deref().is_some_and(|t| t.contains("not exist"))).collect();
    assert!(told.len() == 1 && told[0].path.contains("2.jpg/"), "{told:?}");
    assert_eq!(card(&rt), before);

    // Where to put one's own is told in full in the narrowest window.
    let rt = app(machine(Hub::Appearance), (480.0, 2000.0));
    let (hint, page) = (rect_of(&rt, "/where/hint"), rect_of(&rt, "/wallpapers-block"));
    assert!(hint[0] + hint[2] <= page[0] + page[2] + 0.5 && hint[3] > 20.0, "{hint:?} in {page:?}");
}

/// The preview of the desktop has the wallpaper in use behind the bar and the windows, or colors
/// where there is no picture of it.
#[test]
fn the_desktop_is_drawn_on_its_wallpaper() {
    let folder = std::env::temp_dir().join(format!("atmos-desktop-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let small = folder.join("small");
    std::fs::write(&small, BLUE).unwrap();
    for hub in [Hub::Bar, Hub::Windows] {
        let drawn = |preview: &str, used: &str| {
            let mut s = machine(hub);
            let rows = vec![json!({"file": "/w/sea.webp", "name": "Sea", "preview": preview, "own": false})];
            s.metrics.put(Metric::AppearanceWallpapers, Reading { rows, ..reading(State::Ok, []) });
            s.metrics.put(Metric::AppearanceWallpaper, single(State::Ok, Value::Text(used.into())));
            let mut rt = app(s, (1040.0, 1000.0));
            rt.poll = Some(atmos::live::poll);
            for _ in 0..40 {
                settle(&mut rt);
                let all = rt.elements();
                if let Some(layer) = all.iter().find(|e| e.path.ends_with("/screen/wallpaper")) {
                    let of = |end: &str| all.iter().position(|e| e.path.ends_with(end)).unwrap();
                    assert!(of("/screen/wallpaper") < of("/screen/tiles"), "it hides the windows");
                    return Some((layer.rect, all[of("/screen")].rect));
                }
                std::thread::sleep(std::time::Duration::from_millis(2));
            }
            None
        };
        let (layer, screen) = drawn(small.to_str().unwrap(), "/w/sea.webp").expect("the wallpaper");
        assert!(layer.iter().zip(screen).all(|(a, b)| (a - b).abs() <= 1.0), "{hub:?}: {layer:?} on {screen:?}");
        assert_eq!(drawn("", "/w/sea.webp"), None);
        assert_eq!(drawn(small.to_str().unwrap(), "/w/other.webp"), None);
    }
    std::fs::remove_dir_all(&folder).unwrap();
}

/// The preview has the widgets of the bar in their places, on the page that has their switches. Those that are off, or in
/// the drawer of the tray, aren't on it.
#[test]
fn the_widgets_are_drawn_on_the_bar() {
    let row = |id: &str, section: &str, at: usize| json!({"id": id, "name": id, "about": "", "replaces": "", "on": !section.is_empty(), "section": section, "at": at, "own": false});
    let rows = vec![
        row("a.off", "", 0),
        row("b.right", "right", 1),
        row("c.right", "right", 0),
        row("d.clock", "centerEnd", 0),
        row("e.hidden", "tray", 0),
        row("f.workspaces", "left", 1),
        row("g.menu", "left", 0),
    ];
    let drawn = |hub: Hub, state: State, side: &str| {
        let mut s = machine(hub);
        s.metrics.put(Metric::BarWidgets, Reading { rows: rows.clone(), ..reading(state, []) });
        s.metrics.put(Metric::BarPosition, single(State::Ok, Value::Text(side.into())));
        let rt = app(s, (1040.0, 1000.0));
        let all = rt.elements();
        let bar = all.iter().find(|e| e.path.ends_with("/screen/bar")).unwrap();
        let on_it = all.iter().filter(|e| e.path.starts_with(&format!("{}/", bar.path)));
        let marks = on_it.filter_map(|e| Some((e.key.clone()?, e.rect)));
        let marks = marks.filter(|(key, _)| !["begin", "middle", "end"].contains(&key.as_str()));
        (bar.rect, marks.collect::<Vec<_>>())
    };
    const DOTS: [&str; 4] = ["ws-0", "ws-1", "ws-2", "ws-3"];
    for (side, along) in [("top", 0), ("bottom", 0), ("left", 1), ("right", 1)] {
        let (bar, marks) = drawn(Hub::Bar, State::Ok, side);
        let keys: Vec<&str> = marks.iter().map(|(key, _)| key.as_str()).collect();
        assert_eq!(keys, [&["g.menu"], &DOTS[..], &["d.clock", "c.right", "b.right"]].concat(), "{side}");
        let middle = |r: [f32; 4]| r[along] + r[along + 2] / 2.0;
        assert!(marks.windows(2).all(|two| middle(two[0].1) < middle(two[1].1)), "{side}: {marks:?}");
        assert!((middle(marks[5].1) - middle(bar)).abs() < 1.0, "{side}: the clock is off the middle");
        let (first, last) = (marks[0].1[along] - bar[along], marks[7].1);
        let end = bar[along] + bar[along + 2] - last[along] - last[along + 2];
        assert!((first - 8.0).abs() < 1.0 && (end - 8.0).abs() < 1.0, "{side}: {first} and {end} from its ends");
    }
    let keys = |marks: Vec<(String, [f32; 4])>| marks.into_iter().map(|(key, _)| key).collect::<Vec<_>>();
    assert_eq!(keys(drawn(Hub::Windows, State::Ok, "top").1), DOTS);
    assert_eq!(keys(drawn(Hub::Bar, State::Unavailable, "top").1), DOTS);
}

/// The preview has the dock at its edge, inside of a bar that is there too, and only on the page of its settings.
#[test]
fn the_dock_is_drawn_where_it_comes_out() {
    let drawn = |hub: Hub, shown: &str, dock: &str, bar: &str| {
        let mut s = machine(hub);
        let text = |value: &str| single(State::Ok, Value::Text(value.into()));
        s.metrics.put(Metric::DockVisibility, text(shown));
        s.metrics.put(Metric::DockPosition, text(dock));
        s.metrics.put(Metric::BarPosition, text(bar));
        let rt = app(s, (1040.0, 1000.0));
        let all = rt.elements();
        let of = |end: &str| all.iter().find(|e| e.path.ends_with(end)).map(|e| e.rect);
        Some((of("/dock/shelf")?, of("/screen")?, of("/screen/bar")?))
    };
    for bar in ["top", "bottom", "left", "right"] {
        for at in ["top", "bottom", "left", "right"] {
            let (dock, screen, bar_at) = drawn(Hub::Bar, "always", at, bar).expect("the dock");
            // How far each side of it is from that of the screen.
            let left = dock[0] - screen[0];
            let top = dock[1] - screen[1];
            let right = screen[2] - left - dock[2];
            let bottom = screen[3] - top - dock[3];
            let (own, across, upright) = match at {
                "top" => (top, left - right, false),
                "bottom" => (bottom, left - right, false),
                "left" => (left, top - bottom, true),
                _ => (right, top - bottom, true),
            };
            let thick = bar_at[2].min(bar_at[3]);
            let expected = if bar == at { 2.0 + thick } else { 2.0 };
            assert!((own - expected).abs() < 1.0, "{at}, with the bar {bar}: {own} and not {expected}");
            assert!(across.abs() < 1.0, "{at}: it is {across} off the middle");
            assert_eq!(dock[3] > dock[2], upright, "{at}");
        }
    }
    assert!(drawn(Hub::Bar, "hidden", "left", "top").is_some());
    assert!(drawn(Hub::Bar, "off", "left", "top").is_none());
    assert!(drawn(Hub::Windows, "always", "left", "top").is_none());
}

/// Displays are dragged to where they stand, and atmosd is asked once, as one is let go.
#[test]
fn displays_are_arranged_by_dragging() {
    let displays = |rows: &[(&str, [i32; 4])]| {
        let first = machine(Hub::Displays).metrics.get(Metric::DisplaysConnected).rows[0].clone();
        let row = |(name, [x, y, w, h]): &(&str, [i32; 4])| {
            let mut row = first.clone();
            let own = json!({"name": name, "title": format!("Screen {name}"), "x": x, "y": y, "width": w, "height": h});
            own.as_object().unwrap().iter().for_each(|(key, value)| row[key] = value.clone());
            row
        };
        Reading { rows: rows.iter().map(row).collect(), ..reading(State::Ok, []) }
    };
    const A: (&str, [i32; 4]) = ("A", [0, 0, 1440, 960]);
    const B: (&str, [i32; 4]) = ("B", [1440, 0, 1920, 1080]);
    let open = |rows: &[(&str, [i32; 4])]| {
        let mut s = machine(Hub::Displays);
        s.metrics.put(Metric::DisplaysConnected, displays(rows));
        let mut rt = app(s, (1040.0, 1200.0));
        rt.poll = Some(atmos::live::poll);
        rt.on_key = Some(atmos::ui::on_key);
        rt.state.metrics.put(Metric::DisplaysConnected, displays(rows));
        rt.invalidate();
        settle(&mut rt);
        rt
    };
    let there = |rt: &Runtime<AppState>, key: &str| rt.elements().iter().any(|e| e.path.ends_with(key));
    let to = |layout: &str| json!({"op": "actions.run", "key": "displays.arrange", "value": {"layout": layout}});
    assert!(!there(&open(&[A]), "/arrangement"), "one alone has nothing to be beside");

    let mut rt = open(&[A, B]);
    let (a, b) = (rect_of(&rt, "display A"), rect_of(&rt, "display B"));
    assert!(a[0] + a[2] <= b[0] && b[2] > a[2] && (a[1] - b[1]).abs() < 0.6, "{a:?} {b:?}");
    let ground = rect_of(&rt, "/displays-ground");
    assert!(a[0] > ground[0] && b[0] + b[2] < ground[0] + ground[2]);

    // To the left of the other. The others make room as it is held, and nothing is asked yet.
    let from = [b[0] + b[2] / 2.0, b[1] + b[3] / 2.0];
    rt.state.metrics.unsent.clear();
    let drag = |rt: &mut Runtime<AppState>, by: [f32; 2]| {
        rt.pointer_down(from[0], from[1]);
        rt.pointer_move(from[0] + by[0], from[1] + by[1]);
        settle(rt);
    };
    let left = -(a[2] + b[2]);
    rt.pointer_move(from[0], from[1]);
    assert_eq!(rt.cursor(), rune::Cursor::Grab);
    drag(&mut rt, [left, 0.0]);
    assert_eq!(rt.cursor(), rune::Cursor::Grabbing);
    assert!((rect_of(&rt, "display B")[0] - (b[0] + left)).abs() < 1.5, "it isn't under the pointer");
    assert!(there(&rt, "/landing") && rt.state.metrics.unsent.is_empty());
    rt.pointer_up(from[0] + left, from[1]);
    settle(&mut rt);
    assert_eq!(asked(&mut rt), to("A=1920x0 B=0x0"));
    assert!(!there(&rt, "/landing"));
    let (a2, b2) = (rect_of(&rt, "display A"), rect_of(&rt, "display B"));
    assert!(b2[0] + b2[2] <= a2[0], "it went back before atmosd answered: {a2:?} {b2:?}");

    // Refused, it goes back and says why.
    rt.state.metrics.fail("displays.arrange A=1920x0 B=0x0", "the displays did not move".into());
    rt.invalidate();
    settle(&mut rt);
    assert_eq!(rect_of(&rt, "display B"), b);
    assert!(texts(&rt).contains(&"The displays did not move.".into()), "{:?}", texts(&rt));

    // A press alone, or a drag that ends where it began, changes nothing.
    rt.state.metrics.unsent.clear();
    drag(&mut rt, [12.0, 3.0]);
    rt.pointer_up(from[0] + 12.0, from[1] + 3.0);
    settle(&mut rt);
    assert!(rt.state.metrics.unsent.is_empty() && rt.state.held.is_none());

    // Once it is there and is taken back, it is shown where it was.
    let mut rt = open(&[A, B]);
    rt.state.metrics.unsent.clear();
    drag(&mut rt, [left, 0.0]);
    rt.pointer_up(from[0] + left, from[1]);
    settle(&mut rt);
    for (key, answer) in [("moved", [("A", [1920, 0, 1440, 960]), ("B", [0, 0, 1920, 1080])]), ("back", [A, B])] {
        rt.state.metrics.put(Metric::DisplaysConnected, displays(&answer));
        let id = 1_000_000;
        (id..id + 3).for_each(|id| rt.state.metrics.answer(id, Ok(String::new())));
        rt.invalidate();
        settle(&mut rt);
        let first = rect_of(&rt, "display A")[0] < rect_of(&rt, "display B")[0];
        assert_eq!(first, key == "back", "{key}");
    }

    // Wherever one is taken, there is room to show where it will go.
    const TALL: (&str, [i32; 4]) = ("B", [1440, 0, 1080, 1920]);
    const C: (&str, [i32; 4]) = ("C", [3360, 0, 1920, 1080]);
    for (size, set) in [(1040.0, vec![A, B]), (520.0, vec![A, B]), (1040.0, vec![A, TALL]), (520.0, vec![A, B, C])] {
        for (name, _) in &set {
            for [x, y] in [[-1.0, 0.0], [1.0, 0.0], [0.0, -1.0], [0.0, 1.0]] {
                let mut rt = open(&set);
                rt.set_viewport((size, 1200.0), 1.0);
                settle(&mut rt);
                let [left, top, w, h] = rect_of(&rt, &format!("display {name}"));
                let from = (left + w / 2.0, top + h / 2.0);
                rt.pointer_down(from.0, from.1);
                rt.pointer_move(from.0 + x * 900.0, from.1 + y * 900.0);
                settle(&mut rt);
                let ([gx, gy, gw, gh], [x0, y0, w, h]) = (rect_of(&rt, "/displays-ground"), rect_of(&rt, "/landing"));
                let within = x0 > gx && y0 > gy && x0 + w < gx + gw && y0 + h < gy + gh;
                assert!(within, "{name} by {x} {y} of {} at {size}: {:?}", set.len(), [x0 - gx, y0 - gy, w, h]);
                let [x0, y0, w, h] = rect_of(&rt, &format!("display {name}"));
                let within = x0 >= gx && y0 >= gy && x0 + w <= gx + gw && y0 + h <= gy + gh;
                assert!(within, "{name} by {x} {y} of {} at {size} is out of sight", set.len());
                rt.pointer_up(from.0 + x * 900.0, from.1 + y * 900.0);
            }
        }
    }
}

/// The arrow keys do the same.
#[test]
fn displays_are_arranged_with_the_arrow_keys() {
    let mut s = machine(Hub::Displays);
    let mut both = s.metrics.get(Metric::DisplaysConnected).clone();
    let mut second = both.rows[0].clone();
    second["name"] = json!("DP-1");
    second["title"] = json!("Dell U2723QE");
    second["x"] = json!(1440);
    both.rows.push(second);
    s.metrics.put(Metric::DisplaysConnected, both);
    let mut rt = app(s, (1040.0, 1200.0));
    rt.on_key = Some(atmos::ui::on_key);
    let on = |rt: &Runtime<AppState>| rt.elements().iter().any(|e| e.focused && e.path.ends_with("display DP-1"));
    for _ in 0..90 {
        if !on(&rt) {
            key(&mut rt, Key::Tab);
        }
    }
    assert!(on(&rt));
    rt.state.metrics.unsent.clear();
    key(&mut rt, Key::Right);
    settle(&mut rt);
    assert!(rt.state.metrics.unsent.is_empty(), "it is at the right already");
    key(&mut rt, Key::Left);
    settle(&mut rt);
    let said = asked(&mut rt)["value"]["layout"].as_str().unwrap().to_string();
    assert!(said.starts_with("eDP-1=") && said.contains(" DP-1="), "{said}");
    assert!(on(&rt), "it lost the focus");
}

/// A profile says what it would change, before it does, and is only replaced when that is asked for.
#[test]
fn a_profile_says_what_it_changes() {
    let mut s = machine(Hub::Profiles);
    let row = |name: &str, settings: u32, differs: &str| json!({"name": name, "settings": settings, "active": differs.is_empty(), "differs": differs});
    let many = "appearance.dark windows.border bar.position idle.lock idle.dim";
    let rows = [row("Day", 52, ""), row("Night", 52, many), row("Talk", 1, "notifications.do_not_disturb")];
    let table = json!({"state": "ok", "at": 1, "rows": rows});
    s.metrics.put(Metric::ProfilesSaved, serde_json::from_value(table).unwrap());
    let mut rt = app(s, (1040.0, 900.0));
    let all = texts(&rt);
    for want in [
        "52 settings",
        "Changes 5 settings in Appearance, Windows, and 2 more",
        "Changes Do Not Disturb in Notifications",
    ] {
        assert!(all.iter().any(|t| t == want), "no {want}: {all:?}");
    }
    // The one in use is as things are now already.
    assert_eq!(all.iter().filter(|t| *t == "Use").count(), 2);
    press(&mut rt, "list profiles.saved Night › Update");
    assert!(rt.state.metrics.unsent.is_empty(), "it asks first");
    press(&mut rt, "dialog-accept");
    assert_eq!(asked(&mut rt), json!({"op": "actions.run", "key": "profiles.update", "value": {"name": "Night"}}));
}

/// A picture of one's own becomes the wallpaper, also one that a camera has named in capitals.
#[test]
fn a_wallpaper_can_be_added() {
    let mut rt = app(machine(Hub::Appearance), (1040.0, 1400.0));
    press(&mut rt, "appearance.add_wallpaper button");
    let kinds = rt.file_dialog().expect("it asks for a file").1.filters[0].1.clone();
    assert!(["jpg", "JPG", "webm"].iter().all(|kind| kinds.iter().any(|k| k == kind)), "{kinds:?}");
    // Nothing happens without one.
    rt.resolve_file_dialog(None).unwrap();
    settle(&mut rt);
    assert!(rt.state.metrics.attempt(Metric::AppearanceWallpaper).is_none());
    press(&mut rt, "appearance.add_wallpaper button");
    rt.resolve_file_dialog(Some("/data/IMG_1.JPG".into())).unwrap();
    settle(&mut rt);
    let want = json!({"op": "actions.run", "key": "appearance.add_wallpaper", "value": {"file": "/data/IMG_1.JPG"}});
    assert_eq!(asked(&mut rt), want);
}

/// What was added can be removed, which asks first. What came with the theme can't.
#[test]
fn an_added_wallpaper_can_be_removed() {
    let row =
        |i: usize| json!({"file": format!("/w/{i}.jpg"), "name": format!("Number {i}"), "preview": "", "own": i > 1});
    let mut s = machine(Hub::Appearance);
    s.metrics.put(Metric::AppearanceWallpapers, Reading { rows: (0..4).map(row).collect(), ..reading(State::Ok, []) });
    s.metrics.put(Metric::AppearanceWallpaper, single(State::Ok, Value::Text("/w/3.jpg".into())));
    let mut rt = app(s, (1040.0, 1400.0));
    let of = |i: usize| format!("wallpaper-∕w∕{i}.jpg remove");
    assert_eq!((0..4).map(|i| rt.find(&of(i)).is_some()).collect::<Vec<_>>(), [false, false, true, true]);
    let height = |rt: &Runtime<AppState>, i: usize| rect_of(rt, &format!("/wallpaper-∕w∕{i}.jpg"))[3];
    let first = height(&rt, 0);
    assert!((1..4).all(|i| height(&rt, i) == first), "a card is higher than another");
    let name = |i: usize| rect_of(&rt, &format!("/wallpaper-∕w∕{i}.jpg name"))[1];
    assert_eq!(name(1), name(2), "their names are in line");

    // The arrow keys come by it, and it is pressed as any button.
    press(&mut rt, "wallpaper-∕w∕3.jpg");
    key(&mut rt, Key::Right);
    key(&mut rt, Key::Enter);
    assert!(texts(&rt).iter().any(|t| t.contains("another wallpaper is shown")), "{:?}", texts(&rt));
    key(&mut rt, Key::Escape);
    press(&mut rt, &of(2));
    assert!(texts(&rt).contains(&"Remove the wallpaper Number 2?".into()));
    assert!(texts(&rt).contains(&"The file is moved to the trash.".into()));
    press(&mut rt, "dialog-accept");
    let want = json!({"op": "actions.run", "key": "appearance.remove_wallpaper", "value": {"file": "/w/2.jpg"}});
    assert_eq!(asked(&mut rt), want);
    assert!(texts(&rt).contains(&"Removing…".into()));
    assert_eq!(height(&rt, 2), first);
    rt.state.metrics.answer(1_000_001, Err("the wallpaper is still in use, so it wasn't removed".into()));
    rt.invalidate();
    settle(&mut rt);
    assert!(texts(&rt).iter().any(|t| t.contains("still in use")));
    assert_eq!(height(&rt, 2), first);
}

/// A theme that was added can be removed, which asks first. The one in use can't, nor what comes with Omarchy.
#[test]
fn an_added_theme_can_be_removed() {
    let mut s = machine(Hub::Appearance);
    let row = |i: usize| json!({"slug": format!("t{i}"), "name": format!("Theme {i}"), "dark": true, "own": i > 0});
    s.metrics.put(Metric::AppearanceThemes, Reading { rows: (0..4).map(row).collect(), ..reading(State::Ok, []) });
    s.metrics.put(Metric::AppearanceTheme, single(State::Ok, Value::Text("t1".into())));
    let mut rt = app(s, (1040.0, 1400.0));
    let there = (0..4).map(|i| rt.find(&format!("theme-t{i} remove")).is_some()).collect::<Vec<_>>();
    assert_eq!(there, [false, false, true, true]);
    let height = |rt: &Runtime<AppState>, i: usize| rect_of(rt, &format!("/theme-t{i}"))[3];
    let first = height(&rt, 0);
    assert!((1..4).all(|i| height(&rt, i) == first), "a card is higher than another");

    press(&mut rt, "theme-t2 remove");
    assert!(texts(&rt).contains(&"Remove the theme Theme 2?".into()));
    assert!(texts(&rt).contains(&"The theme's folder is moved to the trash.".into()));
    press(&mut rt, "dialog-accept");
    let want = json!({"op": "actions.run", "key": "appearance.remove_theme", "value": {"slug": "t2"}});
    assert_eq!(asked(&mut rt), want);
    assert!(texts(&rt).contains(&"Removing…".into()));
    rt.state.metrics.answer(1_000_001, Err("this theme is in use".into()));
    rt.invalidate();
    settle(&mut rt);
    assert!(texts(&rt).contains(&"This theme is in use.".into()), "{:?}", texts(&rt));
    assert_eq!(height(&rt, 2), first);
}

/// The preview shows how much of what is behind them windows let through.
#[test]
fn the_preview_shows_how_transparent_windows_are() {
    let solid = |transparency: &str| {
        let mut s = machine(Hub::Windows);
        s.metrics.put(Metric::WindowsTransparency, single(State::Ok, Value::Text(transparency.into())));
        let rt = app(s, (1040.0, 900.0));
        rt.elements().into_iter().find(|e| e.path.ends_with("/screen/tiles/left/w1")).unwrap().fill.a
    };
    let (opaque, transparent, glassy) = (solid("opaque"), solid("transparent"), solid("glassy"));
    assert!(opaque == 1.0 && transparent < opaque && glassy < transparent, "{opaque} {transparent} {glassy}");
}

/// Each display has a card of its own, in the order of the drawing, and all is as high while it is
/// being read as it will be.
#[test]
fn each_display_has_a_card() {
    let mut s = machine(Hub::Displays);
    let mut both = s.metrics.get(Metric::DisplaysConnected).clone();
    let mut second = both.rows[0].clone();
    let own = json!({"name": "DP-1", "title": "Dell", "x": -1920, "y": 0, "width": 1920, "height": 1080});
    own.as_object().unwrap().iter().for_each(|(key, value)| second[key] = value.clone());
    both.rows.push(second);
    s.metrics.put(Metric::DisplaysConnected, both.clone());
    let mut rt = app(s, (1040.0, 1400.0));
    rt.poll = Some(atmos::live::poll);
    rt.state.metrics.put(Metric::DisplaysConnected, both);
    rt.invalidate();
    settle(&mut rt);
    let (left, right) = (rect_of(&rt, "/card DP-1"), rect_of(&rt, "/card eDP-1"));
    assert!(left[1] + left[3] < right[1], "{left:?} {right:?}");
    // The first has the row that search leads to.
    for (row, card) in [("Scale", left), ("eDP-1 Scale row", right)] {
        let scale = rect_of(&rt, &format!("/list displays.connected {row}"));
        assert!(scale[1] > card[1] && scale[1] + scale[3] <= card[1] + card[3], "{scale:?} isn't in {card:?}");
    }
    let identify = rect_of(&rt, "/displays.identify button");
    assert!(right[1] + right[3] < identify[1]);

    let mut s = machine(Hub::Displays);
    s.prefs = rt.state.prefs.clone();
    s.metrics.put(Metric::DisplaysConnected, reading(State::Pending, []));
    let reading = app(s, (1040.0, 1400.0));
    let while_read = rect_of(&reading, "/displays.identify button");
    assert!((while_read[1] - identify[1]).abs() < 4.0, "{while_read:?} becomes {identify:?}");
}

/// One display alone needs no telling apart, so there is no button for it, and a search leads to the page. The
/// note on what is undone stands on the page itself, as it is about all cards.
#[test]
fn one_display_has_nothing_to_identify() {
    let mut s = machine(Hub::Displays);
    assert_eq!(s.metrics.get(Metric::DisplaysConnected).rows.len(), 1);
    let has = |rt: &Runtime<AppState>| texts(rt).iter().any(|t| t == "Identify displays");
    let found = |s: &mut AppState| {
        s.search_query = "identify".into();
        let found = s.found().iter().map(|f| f.label).collect::<Vec<_>>();
        s.search_query.clear();
        found
    };
    assert_eq!(found(&mut s), ["Displays"]);
    let mut second = s.metrics.get(Metric::DisplaysConnected).clone();
    let rt = app(s, (1040.0, 1400.0));
    assert!(!has(&rt));
    let (card, note) = (rect_of(&rt, "/card eDP-1"), rect_of(&rt, "note Changes are undone after"));
    assert!(note[1] >= card[1] + card[3], "{note:?} is in {card:?}");

    // Until it is read, it is as it was the last time.
    let mut s = machine(Hub::Displays);
    s.prefs = rt.state.prefs.clone();
    s.metrics.put(Metric::DisplaysConnected, reading(State::Pending, []));
    assert!(!has(&app(s, (1040.0, 1400.0))));

    let mut other = second.rows[0].clone();
    other["name"] = json!("DP-1");
    second.rows.push(other);
    let mut s = machine(Hub::Displays);
    s.metrics.put(Metric::DisplaysConnected, second);
    assert_eq!(found(&mut s), ["Identify displays"]);
    assert!(has(&app(s, (1040.0, 1400.0))));
}

/// With several displays each has its own brightness in its card. One alone has it further down.
#[test]
fn each_display_has_its_own_brightness() {
    let two = |s: &mut AppState| {
        let mut rows = s.metrics.get(Metric::DisplaysConnected).rows.clone();
        let more =
            [("name", json!("DP-2")), ("title", json!("Dell U2720Q")), ("x", json!(1440)), ("focused", json!(false))];
        let mut other = rows[0].clone();
        more.into_iter().for_each(|(name, value)| other[name] = value);
        rows.push(other);
        s.metrics.put(Metric::DisplaysConnected, Reading { rows, ..reading(State::Ok, []) });
    };
    let light = |s: &mut AppState, rows: Json| {
        let rows = rows.as_array().unwrap().clone();
        s.metrics.put(Metric::DisplaysLight, Reading { rows, ..reading(State::Ok, []) });
    };
    let (first, second) = ("displays.brightness eDP-1-slider", "displays.brightness DP-2-slider");
    let rt = app(machine(Hub::Displays), (1040.0, 1600.0));
    assert!(rt.find("displays.brightness-slider").is_some() && rt.find(first).is_none());

    let mut s = machine(Hub::Displays);
    two(&mut s);
    light(&mut s, json!([{"name": "eDP-1", "brightness": 62}, {"name": "DP-2", "brightness": 30}]));
    let mut rt = app(s, (1040.0, 1600.0));
    assert!(rt.find("displays.brightness-slider").is_none(), "of which display?");
    let card = |rt: &Runtime<AppState>, name: &str| rect_of(rt, &format!("/card {name}"));
    for (key, name) in [(first, "eDP-1"), (second, "DP-2")] {
        let (y, card) = (rt.find(key).unwrap().1, card(&rt, name));
        assert!(card[1] < y && y < card[1] + card[3], "{key} is not in its card");
    }
    let height = card(&rt, "DP-2")[3];
    assert!(texts(&rt).contains(&"62%".into()) && texts(&rt).contains(&"30%".into()));

    // Who searches for the setting is led to the first.
    let fill = |rt: &Runtime<AppState>, end: &str| rt.elements().iter().find(|e| e.path.ends_with(end)).unwrap().fill.a;
    let rows = ["/displays.brightness", "/displays.brightness DP-2"];
    assert_eq!(rows.map(|row| fill(&rt, row) > 0.0), [false, false]);
    rt.state.sought = Some("displays.brightness".into());
    rt.invalidate();
    settle(&mut rt);
    assert_eq!(rows.map(|row| fill(&rt, row) > 0.0), [true, false]);
    rt.state.sought = None;

    // It sets that one, and shows it at once.
    let set = |to: f64| json!({"op": "actions.run", "key": "displays.set_brightness", "value": {"display": "DP-2", "brightness": to}});
    press(&mut rt, second);
    let to = asked(&mut rt)["value"]["brightness"].as_f64().unwrap();
    assert!((45.0..=55.0).contains(&to), "{to}");
    assert_eq!(rt.state.level(&Lever::of(Metric::DisplaysBrightness, "DP-2")), Some(to));
    assert!(texts(&rt).contains(&"62%".into()) && texts(&rt).contains(&format!("{to:.0}%")));
    key(&mut rt, Key::Right);
    assert_eq!(asked(&mut rt), set(to + 1.0));

    // It can be typed, too.
    press(&mut rt, "displays.brightness DP-2 type");
    assert!(texts(&rt).contains(&"Brightness: Dell U2720Q".into()), "{:?}", texts(&rt));
    write(&mut rt, "400");
    press(&mut rt, "dialog-accept");
    assert!(
        rt.state.metrics.unsent.is_empty() && texts(&rt).contains(&"The highest value is 100%.".into()),
        "{:?}",
        texts(&rt)
    );
    write(&mut rt, "\u{8}");
    key(&mut rt, Key::Escape);
    press(&mut rt, "displays.brightness DP-2 type");
    write(&mut rt, "25");
    key(&mut rt, Key::Enter);
    assert_eq!(asked(&mut rt), set(25.0));

    // One that can't tell says so, and its card is no smaller.
    light(&mut rt.state, json!([{"name": "eDP-1", "brightness": 62}]));
    rt.state.overlay = None;
    rt.invalidate();
    settle(&mut rt);
    assert!(rt.find(second).is_none() && texts(&rt).contains(&"Not reported by this display".into()));
    assert!((card(&rt, "DP-2")[3] - height).abs() < 0.6);
}

/// Two displays of one model are told apart in what is heard, and where a brightness is typed.
#[test]
fn twin_displays_are_told_apart() {
    let mut s = machine(Hub::Displays);
    let one = s.metrics.get(Metric::DisplaysConnected).rows[0].clone();
    let twin = |(i, name): (usize, &str)| {
        let mut row = one.clone();
        for (column, value) in [("name", json!(name)), ("title", json!("Dell U2720Q")), ("x", json!(i * 1440))] {
            row[column] = value;
        }
        row
    };
    let rows = ["DP-1", "DP-2"].into_iter().enumerate().map(twin).collect();
    s.metrics.put(Metric::DisplaysConnected, Reading { rows, ..reading(State::Ok, []) });
    let rows = ["DP-1", "DP-2"].map(|name| json!({"name": name, "brightness": 40})).to_vec();
    s.metrics.put(Metric::DisplaysLight, Reading { rows, ..reading(State::Ok, []) });
    let mut rt = app(s, (1040.0, 1600.0));
    let named: Vec<_> = rt.elements().into_iter().filter(|e| e.role == "slider").filter_map(|e| e.label).collect();
    for name in ["DP-1", "DP-2"] {
        assert_eq!(named.iter().filter(|label| label.contains(name)).count(), 1, "{named:?}");
    }
    press(&mut rt, "displays.brightness DP-2 type");
    assert!(texts(&rt).iter().any(|t| t.starts_with("Brightness") && t.contains("DP-2")), "{:?}", texts(&rt));
}

/// A workspace has a layout of its own until it is given the default again, and one above ten is there only then.
#[test]
fn a_workspace_has_a_layout_of_its_own() {
    let mut s = machine(Hub::Windows);
    let rows = json!({"state": "ok", "rows": [{"workspace": "12", "layout": "floating"}, {"workspace": "3", "layout": "scrolling"}]});
    s.metrics.put(Metric::WorkspacesLayouts, serde_json::from_value(rows).unwrap());
    let mut rt = app(s, (1040.0, 2400.0));
    let shown: Vec<_> = texts(&rt).iter().map(|t| plain(t)).filter(|t| t.starts_with("Workspace ")).collect();
    assert_eq!((shown.len(), shown[2].as_str(), shown[10].as_str()), (11, "Workspace 3", "Workspace 12"));
    let set = |layout: &str| json!({"op": "actions.run", "key": "workspaces.set_layout", "value": {"workspace": "3", "layout": layout}});
    press(&mut rt, "list workspaces.layouts 3 Tiling layout-trigger");
    press(&mut rt, "option-default");
    settle(&mut rt);
    assert_eq!(asked(&mut rt), set("default"));
    rt.state.metrics.answer(1_000_001, Ok(String::new()));
    rt.state.tell(1.0);
    rt.on_key = Some(atmos::ui::on_key);
    rt.invalidate();
    settle(&mut rt);
    rt.key(KeyEvent { key: Key::Command('z'), mods: Mods { ctrl: true, cmd: true, ..Mods::default() } });
    settle(&mut rt);
    assert_eq!(asked(&mut rt), set("scrolling"));
}

/// The display of a workspace is chosen for good: one that is kept when empty stays so, what fails is
/// said in its row, and all of it can be taken back.
#[test]
fn a_workspace_moves_with_all_it_has() {
    let undo = |rt: &mut Runtime<AppState>| {
        rt.key(KeyEvent { key: Key::Command('z'), mods: Mods { ctrl: true, cmd: true, ..Mods::default() } });
        settle(rt);
    };
    let mut s = machine(Hub::Workspaces);
    let mut both = s.metrics.get(Metric::DisplaysConnected).clone();
    both.rows.truncate(1);
    let mut second = both.rows[0].clone();
    (second["name"], second["title"]) = (json!("DP-9"), json!("Desk"));
    both.rows.push(second);
    s.metrics.put(Metric::DisplaysConnected, both);
    let first = s.metrics.get(Metric::DisplaysConnected).rows[0]["name"].clone();
    let rule = json!({"workspace": "4", "display": first, "persistent": true, "removable": true});
    let rules = json!({"state": "ok", "at": 1, "rows": [rule]});
    s.metrics.put(Metric::WorkspacesRules, serde_json::from_value(rules).unwrap());
    let mut rt = app(s, (1040.0, 1400.0));
    rt.on_key = Some(atmos::ui::on_key);
    let assign = |display: &Json| {
        let value = json!({"workspace": "4", "display": display, "persistent": true});
        json!({"op": "actions.run", "key": "workspaces.assign", "value": value})
    };
    let release = json!({"op": "actions.run", "key": "workspaces.release", "value": {"workspace": "4"}});
    let choose = |rt: &mut Runtime<AppState>, option: &str| {
        press(rt, "list workspaces.rules 4 Display-trigger");
        press(rt, &format!("option-{option}"));
        settle(rt);
        asked(rt)
    };
    let mut answered = 0;
    let mut answer = |rt: &mut Runtime<AppState>, how: Result<String, String>| {
        answered += 1;
        rt.state.metrics.answer(1_000_000 + answered, how);
        rt.state.tell(1.0);
        rt.invalidate();
        settle(rt);
    };
    let says = |rt: &Runtime<AppState>, what: &str| texts(rt).iter().any(|t| t == what);

    assert_eq!(choose(&mut rt, "DP-9"), assign(&json!("DP-9")));
    answer(&mut rt, Ok(String::new()));
    undo(&mut rt);
    assert_eq!(asked(&mut rt), assign(&first));
    answer(&mut rt, Ok(String::new()));
    let said = rt.state.toasts.iter().map(|t| t.text.clone()).collect::<Vec<_>>();
    assert!(said.len() == 1 && said[0].starts_with("Display of Workspace 4 is back to "), "{said:?}");

    assert_eq!(choose(&mut rt, "-"), release);
    answer(&mut rt, Err("Hyprland is busy".into()));
    assert!(says(&rt, "Hyprland is busy."), "{:?}", texts(&rt));
    // It is no news once something else was chosen.
    assert_eq!(choose(&mut rt, "DP-9"), assign(&json!("DP-9")));
    answer(&mut rt, Ok(String::new()));
    assert!(!says(&rt, "Hyprland is busy."));
    assert_eq!(choose(&mut rt, "-"), release);
    answer(&mut rt, Ok(String::new()));
    // It goes back to where it was right before that.
    undo(&mut rt);
    assert_eq!(asked(&mut rt), assign(&json!("DP-9")));
    answer(&mut rt, Ok(String::new()));

    // The switch is flipped for the display that was chosen just now, though the row says another still.
    assert_eq!(choose(&mut rt, "eDP-1"), assign(&first));
    assert_eq!(choose(&mut rt, "DP-9"), assign(&json!("DP-9")));
    press(&mut rt, "list workspaces.rules 4 switch");
    let let_go = json!({"workspace": "4", "display": "DP-9", "persistent": false});
    assert_eq!(asked(&mut rt)["value"], let_go);
}

/// Tab goes through the drawn displays as they stand, whichever the machine lists first.
#[test]
fn displays_are_reached_from_left_to_right() {
    let mut s = machine(Hub::Displays);
    let one = s.metrics.get(Metric::DisplaysConnected).rows[0].clone();
    let at = |(name, x): (&str, i32)| {
        let mut row = one.clone();
        (row["name"], row["x"]) = (json!(name), json!(x));
        row
    };
    let rows = [("RIGHT", 1440), ("LEFT", 0)].map(at).to_vec();
    s.metrics.put(Metric::DisplaysConnected, Reading { rows, ..reading(State::Ok, []) });
    let mut rt = app(s, (1040.0, 900.0));
    let mut order = Vec::new();
    for _ in 0..8 {
        key(&mut rt, Key::Tab);
        settle(&mut rt);
        let on = rt.elements().into_iter().find(|e| e.focused).and_then(|e| e.key).unwrap_or_default();
        order.extend(on.strip_prefix("display ").map(String::from));
    }
    assert_eq!(order, ["LEFT", "RIGHT"]);
}

/// A theme may be removed while it is in use. Another can still be picked, and the page says why none is marked.
#[test]
fn a_theme_that_is_gone_leaves_the_others() {
    let mut s = machine(Hub::Appearance);
    s.metrics.put(Metric::AppearanceTheme, single(State::Ok, Value::Text("old-one".into())));
    let mut rt = app(s, (560.0, 1600.0));
    assert!(texts(&rt).contains(&"The current theme, old-one, is no longer installed.".into()), "{:?}", texts(&rt));
    press(&mut rt, "theme-catppuccin-latte");
    assert_eq!(asked(&mut rt), json!({"op": "metrics.set", "key": "appearance.theme", "value": "catppuccin-latte"}));
}

/// A theme that doesn't say which colors it has isn't shown in others.
#[test]
fn a_theme_without_colors_shows_none() {
    let mut s = machine(Hub::Appearance);
    let mut themes = s.metrics.get(Metric::AppearanceThemes).clone();
    themes.rows.push(json!({"slug": "plain", "name": "Plain", "dark": true, "own": false}));
    s.metrics.put(Metric::AppearanceThemes, themes);
    let rt = app(s, (1040.0, 1600.0));
    let has = |end: &str| rt.elements().iter().any(|e| e.path.ends_with(end));
    assert!(has("theme-plain/picture/preview/nothing") && !has("theme-plain/picture/preview/main"));
    assert!(has("theme-catppuccin-latte/picture/preview/main"));
}

/// The file of a wallpaper may be deleted while it is shown. Another can still be picked.
#[test]
fn a_wallpaper_that_is_gone_leaves_the_others() {
    let mut s = machine(Hub::Appearance);
    let gone = Reading { reason: Some("the current wallpaper is missing".into()), ..reading(State::Unavailable, []) };
    s.metrics.put(Metric::AppearanceWallpaper, gone);
    let first = s.metrics.get(Metric::AppearanceWallpapers).rows[0]["file"].as_str().unwrap().to_string();
    let mut rt = app(s, (560.0, 1600.0));
    assert!(texts(&rt).contains(&"The current wallpaper is missing.".into()), "{:?}", texts(&rt));
    press(&mut rt, &format!("wallpaper-{}", first.replace('/', "∕")));
    assert_eq!(asked(&mut rt), json!({"op": "metrics.set", "key": "appearance.wallpaper", "value": first}));
}

/// Hyprland has more layouts than are on offer. Whoever set another sees which, and can still pick one of these.
#[test]
fn a_layout_set_elsewhere_can_be_changed() {
    for width in [560.0, 1040.0] {
        let mut s = machine(Hub::Windows);
        s.metrics.put(Metric::WindowsLayout, single(State::Ok, Value::Text("master".into())));
        let mut rt = app(s, (width, 2000.0));
        let says = "Set to “master” outside Atmos.";
        assert!(texts(&rt).contains(&says.into()), "{width}: {:?}", texts(&rt));
        if width > 600.0 {
            press(&mut rt, "windows.layout-dwindle");
            assert_eq!(asked(&mut rt), json!({"op": "metrics.set", "key": "windows.layout", "value": "dwindle"}));
        }
    }
}

/// The themes that show at first fill their rows at any width, also while they are being read.
#[test]
fn no_place_stays_empty_among_the_first_themes() {
    for (width, first) in [(1040.0, 9), (560.0, 8)] {
        let previews = |s: AppState| {
            let all = app(s, (width, 1600.0)).elements();
            all.iter().filter(|e| e.path.contains("/themes/theme-") && e.path.ends_with("/preview")).count()
        };
        assert_eq!(previews(unread(Hub::Appearance, Default::default())), first, "{width}, being read");

        let mut s = machine(Hub::Appearance);
        let theme =
            |i: usize| json!({"slug": format!("t{i:02}"), "name": format!("Theme {i}"), "dark": true, "own": false});
        let table = json!({"state": "ok", "at": 1, "rows": (0..20).map(theme).collect::<Vec<_>>()});
        s.metrics.put(Metric::AppearanceThemes, serde_json::from_value(table).unwrap());
        s.metrics.put(Metric::AppearanceTheme, single(State::Ok, Value::Text("t00".into())));
        assert_eq!(previews(s), first, "{width}");
    }
}

/// Another theme is there at once, as in the rest of the desktop. Halfway from dark to light, the text would be
/// as gray as what is under it.
#[test]
fn another_theme_is_there_at_once() {
    let colors = |rt: &Runtime<AppState>| {
        // The dot at the top beats all the time.
        let all = rt.elements().into_iter().filter(|e| e.opacity > 0.0 && !e.path.contains("/live/dot/"));
        all.map(|e| (e.path, e.fill.hex(), e.text_color.map(|c| c.hex()))).collect::<Vec<_>>()
    };
    for hub in [Hub::Home, Hub::Windows, Hub::Monitor, Hub::Appearance] {
        let mut rt = app(machine(hub), (1040.0, 900.0));
        rt.poll = Some(atmos::live::poll);
        settle(&mut rt);
        for (background, foreground, accent) in [("#eff1f5", "#4c4f69", "#1e66f5"), ("#1a1b26", "#c0caf5", "#7aa2f7")] {
            let before = colors(&rt);
            rt.update(|s, _| {
                let rows = [("background", background), ("foreground", foreground), ("accent", accent)];
                let rows = rows.map(|(name, value)| json!({"name": name, "value": value})).into();
                s.metrics.put(Metric::AppearanceColors, Reading { rows, ..reading(State::Ok, []) });
            });
            (0..2).for_each(|_| _ = rt.frame(1.0 / 60.0));
            let at_once = colors(&rt);
            settle(&mut rt);
            let then = colors(&rt);
            assert_ne!(before, then, "{hub:?}");
            let differs = at_once.iter().zip(&then).find(|(got, want)| got != want);
            assert!(differs.is_none(), "{hub:?} in {background}: {differs:?}");
        }
    }
}

/// Among many themes, only the light or the dark ones can be shown. What search leads to shows in any case.
#[test]
fn light_and_dark_themes_can_be_looked_at_apart() {
    let mut s = machine(Hub::Appearance);
    let theme =
        |i: usize| json!({"slug": format!("t{i:02}"), "name": format!("Theme {i}"), "dark": i % 6 != 5, "own": false});
    let table = |n: usize| {
        let rows: Vec<_> = (0..n).map(theme).collect();
        serde_json::from_value(json!({"state": "ok", "at": 1, "rows": rows})).unwrap()
    };
    s.metrics.put(Metric::AppearanceThemes, table(30));
    s.metrics.put(Metric::AppearanceTheme, single(State::Ok, Value::Text("t07".into())));
    let mut rt = app(s, (1040.0, 1600.0));
    let cards = |rt: &Runtime<AppState>| -> Vec<String> {
        let all =
            rt.elements().into_iter().filter(|e| e.path.contains("/themes/theme-") && e.path.ends_with("/preview"));
        all.map(|e| e.path.rsplit('/').nth(2).unwrap().to_string()).collect()
    };
    let says = |rt: &Runtime<AppState>, what: &str| texts(rt).iter().any(|t| t == what);
    assert!(cards(&rt).len() == 9 && says(&rt, "Show all 30 themes"));

    press(&mut rt, "shades-Light");
    settle(&mut rt);
    assert_eq!(cards(&rt), ["theme-t05", "theme-t11", "theme-t17", "theme-t23", "theme-t29"]);
    assert!(!texts(&rt).iter().any(|t| t.starts_with("Show all") && t.ends_with("themes")), "all of them show");

    // The one in use still comes first where it belongs, also after another kind was looked at.
    press(&mut rt, "theme-t11");
    press(&mut rt, "shades-Dark");
    settle(&mut rt);
    assert_eq!((cards(&rt).len(), cards(&rt)[0].as_str()), (9, "theme-t07"));
    assert!(says(&rt, "Show all 25 dark themes"));

    rt.state.search_query = "theme 5".into();
    let found = rt.state.found().into_iter().find(|f| f.place().as_deref() == Some("theme-t05")).unwrap();
    rt.state.go(&found);
    rt.invalidate();
    settle(&mut rt);
    assert!(cards(&rt).contains(&"theme-t05".into()));

    // Among a few there is nothing to choose.
    rt.state.metrics.put(Metric::AppearanceThemes, table(8));
    rt.invalidate();
    settle(&mut rt);
    assert!(!rt.elements().iter().any(|e| e.path.contains("shades")));
}

/// A set of app icons is chosen by its looks. One whose pictures can't be had is still there by its name.
#[test]
fn icon_sets_are_chosen_by_their_looks() {
    let mut s = machine(Hub::Appearance);
    /// One red dot.
    const PNG: &[u8] = b"\x89PNG\x0d\x0a\x1a\x0a\x00\x00\x00\x0dIHDR\x00\x00\x00\x01\x00\x00\x00\x01\x08\x02\x00\x00\x00\x90wS\xde\x00\x00\x00\x0cIDATx\xdac\xf8\xcf\xc0\x00\x00\x03\x01\x01\x00\xf7\x03AC\x00\x00\x00\x00IEND\xaeB`\x82";
    let picture = std::env::temp_dir().join(format!("atmos-icon-{}.png", std::process::id()));
    std::fs::write(&picture, PNG).unwrap();
    let picture = picture.to_str().unwrap();
    let row = json!({"name": "Arcade", "examples": format!("{picture}\n{picture}"), "own": false});
    let row = serde_json::from_value(row).unwrap();
    s.metrics.put(Metric::AppearanceIconSets, Reading { rows: vec![row], ..reading(State::Ok, []) });
    let now = s.metrics.text(Metric::AppearanceIcons).unwrap().to_string();
    assert_eq!(now, "Arcade");
    let mut rt = app(s, (1040.0, 2400.0));
    let within = |rt: &Runtime<AppState>, end: &str| rt.elements().iter().any(|e| e.path.ends_with(end));
    assert!(within(&rt, "icon-set-Arcade/picture/examples/example-1"));
    assert!(!within(&rt, "icon-set-Arcade/picture/examples/nothing"));
    assert!(within(&rt, "icon-set-Papercraft/picture/examples/nothing"));
    std::fs::remove_file(picture).unwrap();
    // All cards are as high.
    assert_eq!(rect_of(&rt, "/icon-set-Arcade")[3], rect_of(&rt, "/icon-set-Papercraft")[3]);

    // The one in use has nothing to do.
    press(&mut rt, "icon-set-Arcade");
    press(&mut rt, "icon-set-Papercraft");
    assert_eq!(asked(&mut rt), json!({"op": "metrics.set", "key": "appearance.icons", "value": "Papercraft"}));
    assert!(within(&rt, "icon-set-Papercraft/caption/busy"));
}

/// An icon set that was added can be removed, unless it is in use. Without any there is nothing to update.
#[test]
fn an_added_icon_set_can_be_removed() {
    let sets = |own: [bool; 2]| {
        let rows = [("Arcade", own[0]), ("Papercraft", own[1])];
        let rows = rows.map(|(name, own)| json!({"name": name, "examples": "", "own": own}));
        Reading { rows: rows.to_vec(), ..reading(State::Ok, []) }
    };
    let mut s = machine(Hub::Appearance);
    s.metrics.put(Metric::AppearanceIconSets, sets([false, false]));
    let mut rt = app(s, (1040.0, 2400.0));
    assert!(texts(&rt).contains(&"No icon sets were added.".into()), "{:?}", texts(&rt));
    assert!(rt.find("icon-set-Papercraft remove").is_none());
    let height = |rt: &Runtime<AppState>| rect_of(rt, "/icon-set-Papercraft")[3];
    let was = height(&rt);
    rt.state.metrics.put(Metric::AppearanceIconSets, sets([true, true]));
    rt.invalidate();
    settle(&mut rt);
    assert!(!texts(&rt).contains(&"No icon sets were added.".into()));
    assert_eq!(height(&rt), was);
    assert!(rt.find("icon-set-Arcade remove").is_none(), "it is in use");
    press(&mut rt, "icon-set-Papercraft remove");
    assert!(texts(&rt).contains(&"The icon set's folder is moved to the trash.".into()));
    press(&mut rt, "dialog-accept");
    let want = json!({"op": "actions.run", "key": "appearance.remove_icon_set", "value": {"name": "Papercraft"}});
    assert_eq!(asked(&mut rt), want);
}

/// A program can be muted without losing how loud it was. That shows at once, and can be taken back.
#[test]
fn a_program_can_be_muted() {
    let of = |rt: &Runtime<AppState>, key: &str| {
        let e = rt.elements().into_iter().find(|e| e.key.as_deref() == Some(key));
        e.unwrap_or_else(|| panic!("no {key}")).label.unwrap_or_default()
    };
    let on = |rt: &Runtime<AppState>, name: &str| {
        let has = |all: &Json| all.as_array().is_some_and(|all| all.iter().any(|state| state == "checked"));
        let node = spoken(rt).into_iter().find(|(node, _)| node["name"] == name).unwrap_or_else(|| panic!("no {name}"));
        has(&node.0["states"])
    };
    let mut rt = app(machine(Hub::Sound), (1040.0, 1200.0));
    let button = "list audio.programs Firefox mute";
    assert_eq!(of(&rt, button), "Mute: Firefox");
    assert!(!on(&rt, "Mute: Firefox") && on(&rt, "Mute: mpv"));
    assert!(texts(&rt).contains(&"100%".into()), "that mpv is muted doesn't hide how loud it would be");
    press(&mut rt, button);
    let call =
        |on: bool| json!({"op": "actions.run", "key": "audio.mute_program", "value": {"program": "Firefox", "on": on}});
    assert_eq!(asked(&mut rt), call(true));
    assert!(on(&rt, "Mute: Firefox") && texts(&rt).contains(&"80%".into()));
    press(&mut rt, button);
    assert_eq!(asked(&mut rt), call(false));
}

/// Each program that plays sound has a slider beside its name, which is that program's alone.
#[test]
fn a_program_has_a_volume_of_its_own() {
    let playing = |rows: Json| Reading { rows: rows.as_array().unwrap().clone(), ..reading(State::Ok, []) };
    let mut s = machine(Hub::Sound);
    s.metrics.put(Metric::AudioPrograms, playing(json!([])));
    let mut rt = app(s, (1040.0, 1200.0));
    assert!(texts(&rt).contains(&"No programs are playing sound".into()));
    let more = json!([{"name": "Firefox", "volume": 80, "muted": false, "icon": ""}, {"name": "mpv", "volume": 35, "muted": false, "icon": ""}]);
    rt.state.metrics.put(Metric::AudioPrograms, playing(more));
    rt.invalidate();
    settle(&mut rt);
    let left = |rt: &Runtime<AppState>, key: &str| rt.find(key).unwrap().0;
    assert_eq!(left(&rt, "audio.volume mpv-slider"), left(&rt, "audio.volume-slider"), "in line with the machine's");

    press(&mut rt, "audio.volume mpv-slider");
    let body = asked(&mut rt);
    let to = body["value"]["volume"].as_f64().unwrap();
    assert_eq!(body["key"], "audio.set_program_volume");
    assert!(body["value"]["program"] == "mpv" && (45.0..=55.0).contains(&to), "{body}");
    assert!(texts(&rt).contains(&"80%".into()) && texts(&rt).contains(&format!("{to:.0}%")), "{:?}", texts(&rt));
    press(&mut rt, "list audio.programs mpv type");
    assert!(texts(&rt).contains(&"Volume of mpv".into()), "{:?}", texts(&rt));
    press(&mut rt, "dialog-cancel");

    // It can be taken back, too.
    rt.on_key = Some(atmos::ui::on_key);
    rt.key(KeyEvent { key: Key::Command('z'), mods: Mods { ctrl: true, cmd: true, ..Mods::default() } });
    settle(&mut rt);
    assert_eq!(asked(&mut rt)["value"], json!({"program": "mpv", "volume": 35.0}));
    let said: Vec<_> = rt.state.taken.values().map(|(hub, said)| (*hub, said.as_str())).collect();
    assert_eq!(said, [(Hub::Sound, "Volume of mpv is back to 35%")]);
}

/// Programs choose their names themselves. Whatever they are, each stays on one line and beside its slider.
#[test]
fn a_long_name_stays_beside_its_slider() {
    let names =
        ["mpv", "com.example.unbreakable.application.identifier.without.spaces.Player", &"Long name ".repeat(12)];
    let rows = names.map(|name| json!({"name": name, "volume": 40, "muted": false, "icon": ""})).to_vec();
    for width in [1040.0, 560.0, 480.0] {
        let mut s = machine(Hub::Sound);
        s.metrics.put(Metric::AudioPrograms, Reading { rows: rows.clone(), ..reading(State::Ok, []) });
        let rt = app(s, (width, 1200.0));
        let row = |name: &str, part: &str| rect_of(&rt, &format!("/list audio.programs {name}{part}"));
        for name in names {
            let (label, slider) = (row(name, " label"), rt.find(&format!("audio.volume {name}-slider")).unwrap());
            assert_eq!(row(name, "")[3], row("mpv", "")[3], "{width}: {name}");
            // It has the icon of its app in front, as in every list of apps.
            let icon = row(name, "/icon");
            assert_eq!((icon[2], icon[3], label[0] - icon[0]), (28.0, 28.0, 40.0), "{width}: {name}");
            assert!(label[0] + label[2] < slider.0, "{width}: {name}: {label:?} {slider:?}");
        }
    }
}
