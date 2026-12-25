//! The drawings of the desktop, the bar and the dock.

use crate::{BLUE, app, machine, reading, settle, single};
use atmos::Hub;
use atmos::metrics::{Metric, Reading, State, Value};
use serde_json::json;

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
