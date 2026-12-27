//! Themes, accents and icon sets.

use crate::{app, asked, machine, plain, press, reading, rect_of, settle, single, texts, unread};
use atmos::metrics::{Metric, Reading, State, Value};
use atmos::{AppState, Hub};
use rune::Runtime;
use serde_json::json;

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
    rt.state.metrics.answer(1_000_002, Ok(Default::default()));
    rt.invalidate();
    settle(&mut rt);
    assert!(!texts(&rt).contains(&reason.into()));
    still(&rt, before, "applied");
    press(&mut rt, "nav-home");
    press(&mut rt, "nav-appearance");
    let (dark, latte) = cards(&rt);
    assert!(latte[0] < dark[0]);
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
        all.map(|e| (e.path, e.fill.hex(), e.text_color.map(rune::Color::hex))).collect::<Vec<_>>()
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

    rt.state.search.query = "theme 5".into();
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
