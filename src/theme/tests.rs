use rune::Color;
use rune::color::hex;

use super::color::{PART, contrast, laid};
use super::paint::{LINES, Paint};
use super::palette::Palette;

/// Measured in a window: a segmented control's track and thumb in Nord.
#[test]
fn colors_are_laid_over_each_other_as_the_window_does() {
    let colors = [("background", "#2e3440"), ("foreground", "#d8dee9"), ("accent", "#81a1c1")];
    let p = Paint::new(Palette::from(colors.into_iter()), false, 1.0);
    let (track, seen) = (laid(p.t.control_track, p.t.card), hex("#414753").unwrap());
    // As near as the window's rounding to whole steps allows.
    for (ours, windows) in [(track.r, seen.r), (track.g, seen.g), (track.b, seen.b)] {
        assert!((ours - windows).abs() < 0.004, "{} is not #414753", track.hex());
    }
    assert_eq!(p.raised.hex(), "#4f5562ff");
}

/// Each of these with every kind of theme, and with high contrast or without.
fn in_every_theme(check: impl Fn(&str, bool, &Paint)) {
    let themes = [
        ("retro 82", "#05182e", "#f6dcac", "#faa968"),
        ("catppuccin", "#1e1e2e", "#cdd6f4", "#89b4fa"),
        ("nord", "#2e3440", "#d8dee9", "#81a1c1"),
        ("latte", "#eff1f5", "#4c4f69", "#1e66f5"),
        ("rose pine dawn", "#faf4ed", "#575279", "#56949f"),
        ("black", "#000000", "#ffffff", "#ffffff"),
        ("white", "#ffffff", "#000000", "#000000"),
        ("a dark accent", "#101010", "#bbbbbb", "#222244"),
    ];
    for (theme, background, foreground, accent) in themes {
        let palette =
            Palette::from([("background", background), ("foreground", foreground), ("accent", accent)].into_iter());
        assert_eq!(palette.dark(), hex(background).unwrap().luminance() < 0.2, "{theme}");
        for high in [true, false] {
            check(theme, high, &Paint::new(palette, high, 1.0));
        }
    }
}

/// Every readable tone keeps its contrast on every surface.
#[test]
fn text_is_readable_in_every_theme() {
    in_every_theme(|theme, _, p| {
        for (surface, on) in [("sidebar", p.sidebar), ("bg", p.t.bg), ("card", p.t.card)] {
            for (name, color, min) in [
                ("text", p.t.text, 7.0),
                ("secondary", p.t.text_secondary, 4.5),
                ("tertiary", p.text_tertiary, 4.5),
                ("accent_text", p.accent_text, 4.5),
                ("ok", p.ok, 4.5),
                ("warn", p.warn, 4.5),
                ("danger", p.danger, 4.5),
            ] {
                let got = contrast(color, on);
                assert!(got >= min, "{theme} {name} on {surface}: {got:.2}");
            }
        }
        for (surface, on) in [("sidebar", p.sidebar), ("bg", p.t.bg), ("card", p.t.card)] {
            let got = contrast(p.ring, on);
            assert!(got >= 2.95, "{theme} focus ring on {surface}: {got:.2}");
        }
    });
}

#[test]
fn controls_stand_out_in_every_theme() {
    in_every_theme(|theme, high, p| {
        let chosen = contrast(p.raised, laid(p.t.control_track, p.t.card));
        assert!(chosen >= 1.12, "{theme} the chosen one of several, high {high}: {chosen:.2}");
        for (name, edge) in [("a", p.accent), ("a resting", p.at_rest())] {
            let got = contrast(laid(edge, p.t.card), p.t.card);
            assert!(got >= 3.0, "{theme} edge of the knob of {name} slider, high {high}: {got:.2}");
        }
        let knob = contrast(p.knob_on, p.accent);
        assert!(knob >= if high { 3.0 } else { 2.0 }, "{theme} knob of a switch that is on: {knob:.2}");
        if high {
            let (edge, off) = (p.t.card_border, p.t.control_off);
            for (name, line, on) in [
                ("field", edge, p.sidebar),
                ("card", edge, p.t.bg),
                ("button", edge, p.t.card),
                ("menu", edge, p.raised),
                ("switch", off, p.t.card),
            ] {
                let got = contrast(laid(line, on), on);
                assert!(got >= 3.0, "{theme} edge of a {name}: {got:.2}");
            }
            let knob = contrast(p.t.knob, laid(off, p.t.card));
            assert!(knob >= 3.0, "{theme} knob of a switch that is off: {knob:.2}");
        }
        for (when, blank, min) in [("first", p.blank, 1.2), ("at its faintest", p.blank.alpha(p.blank.a / 2.0), 1.09)] {
            let got = contrast(laid(blank, p.t.card), p.t.card);
            assert!(got >= min, "{theme} placeholder {when}: {got:.3}");
        }
        for (place, on) in [("sidebar", p.sidebar), ("card", p.t.card)] {
            let fill = laid(p.field, on);
            let edge = laid(p.field_edge, fill);
            // A white field on a gray sidebar is seen by itself.
            let (edge, min) = match high {
                true => (contrast(edge, on), 3.0),
                false => (contrast(edge, on).max(contrast(edge, fill)), 1.3),
            };
            assert!(edge >= min, "{theme} edge of a field on the {place}: {edge:.2}");
            let typed = contrast(p.accent, fill);
            assert!(typed >= 3.0, "{theme} edge of a field that is typed in, on the {place}: {typed:.2}");
        }
        // What is left of a meter is to be seen in high contrast, and has no edge otherwise.
        assert_eq!(p.track_edge.is_some(), high);
        for (edge, on) in p.track_edge.into_iter().flat_map(|edge| [(edge, p.t.card), (edge, p.t.bg)]) {
            let edge = contrast(laid(edge, on), on);
            assert!(edge >= 3.0, "{theme} edge of a meter: {edge:.2}");
        }
    });
}

#[test]
fn what_is_on_the_accent_is_readable_in_every_theme() {
    in_every_theme(|theme, _, p| {
        let icon = contrast(p.icon_on_accent, p.accent);
        assert!(icon >= 3.0, "{theme} icon on the accent: {icon:.2}");
        // One of the two is black and the other white only where white is too faint for an icon.
        let alike = p.icon_on_accent == p.knob_on || contrast(p.t.knob, p.accent) < PART;
        assert!(alike, "{theme} an icon on the accent is not as the knob of a switch");
        let got = contrast(p.on_accent, p.accent);
        assert!(got >= 4.4, "{theme} label on the accent: {got:.2}");
        for (name, fill, ink) in [("accent", p.accent, p.on_accent), ("danger", p.danger_fill, p.on_danger)] {
            let (hover, press) = p.shades(fill, ink);
            for (state, over) in [("hovered", hover), ("pressed", press)] {
                let now = laid(over, fill);
                let (label, seen) = (contrast(ink, now), contrast(fill, now));
                assert!(label >= 4.4, "{theme} label on the {state} {name}: {label:.2}");
                assert!(seen >= 1.08, "{theme} {state} {name} looks like it does at rest: {seen:.2}");
            }
        }
    });
}

/// What the window draws on what, how much they contrast, and how much they must: 4.5 for text,
/// 3 for icons, controls and the focus ring.
fn drawn(p: &Paint) -> Vec<(String, f32, f32)> {
    let plain = [("sidebar", p.sidebar), ("page", p.t.bg), ("card", p.t.card), ("menu", p.menu)];
    let mut surfaces: Vec<(String, Color)> = plain.map(|(name, color)| (name.to_string(), color)).into();
    for (name, color) in plain {
        for (state, wash) in [("selected", p.selected), ("hovered", p.t.hover), ("field", p.t.control_track)] {
            surfaces.push((format!("{state} {name}"), laid(wash, color)));
        }
    }
    surfaces.push(("button".into(), p.raised));
    surfaces.push(("hovered button".into(), laid(p.t.hover, p.raised)));
    surfaces.push(("warning row".into(), laid(p.warn_wash(), p.t.card)));
    surfaces.push(("question".into(), laid(p.accent.alpha(0.14), p.t.bg)));
    surfaces.push(("strip".into(), laid(p.warn_wash(), p.t.bg)));

    let mut all = Vec::new();
    let mut on = |what: &str, color: Color, min: f32, places: &[&str]| {
        for (name, surface) in &surfaces {
            if places.is_empty() || places.contains(&name.as_str()) {
                all.push((format!("{what} on {name}"), contrast(laid(color, *surface), *surface), min));
            }
        }
    };
    on("text", p.t.text, 4.5, &[]);
    let read = ["sidebar", "page", "card", "menu", "selected sidebar", "selected card", "hovered card"];
    on("secondary", p.t.text_secondary, 4.5, &read);
    on(
        "secondary",
        p.t.text_secondary,
        4.5,
        &["field sidebar", "field card", "field menu", "warning row", "question", "strip"],
    );
    on("raised", p.text_raised, 4.5, &["button", "hovered button"]);
    on("secondary icon", p.t.text_secondary, 3.0, &["button", "hovered button", "hovered menu"]);
    on("tertiary", p.text_tertiary, 4.5, &["sidebar", "page", "card"]);
    on("tertiary icon", p.text_tertiary, 3.0, &["selected sidebar", "hovered card"]);
    // The letters that a search has found.
    on("accent", p.accent_text, 4.5, &["sidebar", "card", "menu", "selected sidebar", "selected menu", "field card"]);
    on("accent icon", p.accent_text, 3.0, &["page", "hovered page", "selected sidebar", "selected menu", "field card"]);
    on("danger", p.danger, 4.5, &["page", "card", "selected card", "selected sidebar", "question"]);
    on("danger icon", p.danger, 3.0, &["menu"]);
    on("danger fill", p.danger_fill, 3.0, &["card"]);
    on("warn", p.warn, 4.5, &["card", "selected card"]);
    on("ok", p.ok, 4.5, &["card", "selected card"]);
    on("ok dot", p.ok_dot, 3.0, &["page", "hovered page"]);
    on("warn dot", p.warn_dot, 3.0, &["page", "hovered page"]);
    on("ok icon", p.ok, 3.0, &["menu", "hovered card"]);
    on("ring", p.ring, 3.0, &["sidebar", "page", "card", "menu", "question", "strip"]);
    on("accent", p.accent, 3.0, &["page", "card", "field card"]);
    on("track", p.t.control_off, 3.0, &["card"]);
    all.push(("danger on menu".into(), contrast(p.danger_menu, p.menu), 4.5));
    let lit = laid(p.danger_wash(), p.menu);
    all.push(("danger on its highlight".into(), contrast(p.danger_menu, lit), 4.5));
    for (name, fill, ink) in [("accent", p.accent, p.on_accent), ("danger", p.danger_fill, p.on_danger)] {
        let (hover, press) = p.shades(fill, ink);
        for (state, over) in [("", Color::TRANSPARENT), ("hovered ", hover), ("pressed ", press)] {
            all.push((format!("label on {state}{name}"), contrast(ink, laid(over, fill)), 4.5));
        }
    }
    all
}

/// Palettes of Omarchy themes that are hard in some way, and the one before any is read.
#[test]
fn what_is_drawn_stands_out_in_every_theme() {
    let themes = [
        ("everforest", "#2d353b", "#d3c6aa", "#7fbbb3"),
        ("nord", "#2e3440", "#d8dee9", "#81a1c1"),
        ("starship", "#1c1c1e", "#f5f5f7", "#ff9f0a"),
        ("mushrooms", "#121212", "#ffffff", "#7675d2"),
        ("solitude", "#101315", "#cacccc", "#798186"),
        ("anduril bluechip", "#0a0b0c", "#d6d4cd", "#3d7bff"),
        ("lumon", "#16242d", "#d6e2ee", "#8bc9eb"),
        ("vantablack", "#000000", "#ffffff", "#8d8d8d"),
        ("roman republic", "#f6efe0", "#2b241c", "#3d5c9a"),
        ("dazzle dawn", "#f5f1ea", "#111111", "#00c2ee"),
        ("flexoki light", "#fffcf0", "#100f0f", "#205ea6"),
        ("white", "#ffffff", "#000000", "#6e6e6e"),
    ];
    let read = |(name, background, foreground, accent): (&'static str, _, _, _)| {
        let colors = [("background", background), ("foreground", foreground), ("accent", accent)];
        (name, Palette::from(colors.into_iter()))
    };
    for (theme, palette) in themes.map(read).into_iter().chain([("no theme", Palette::default())]) {
        for high in [false, true] {
            let p = Paint::new(palette, high, 1.0);
            for (pair, got, min) in drawn(&p) {
                assert!(got >= min, "{theme}, high {high}: {pair} has {got:.2} of {min}");
            }
            // The filled part of a slider is told from the rest of it.
            let filled = contrast(p.accent, laid(p.groove, p.t.card));
            assert!(high || filled >= 1.5, "{theme}: a slider's filled part has {filled:.2} against the rest");
            // Also of one that has no effect for now.
            let resting = contrast(p.at_rest(), laid(p.groove, p.t.card));
            assert!(resting >= 1.5, "{theme}, high {high}: a resting slider has {resting:.2} against the rest");
            // The lines of a chart are seen on it, and still told apart. So are full levels.
            let plot = laid(p.t.control_track, p.t.card);
            for ratio in [0.1, 0.8, 1.0] {
                let got = contrast(p.level(ratio), plot);
                assert!(got >= 3.0, "{theme}, high {high}: a level of {ratio} has {got:.2}");
            }
            for i in 0..LINES {
                let (line, next) = (p.series(i), p.series((i + 1) % LINES));
                let got = contrast(line, plot).min(contrast(line, p.t.card));
                assert!(got >= PART, "{theme}, high {high}: line {i} has {got:.2} of {PART}");
                let ([l, a, b, _], [m, c, d, _]) = (line.to_oklab(), next.to_oklab());
                let apart = 100.0 * ((l - m).powi(2) + (a - c).powi(2) + (b - d).powi(2)).sqrt();
                assert!(apart >= 15.0, "{theme}, high {high}: line {i} is {apart:.1} from the next");
            }
            // What floats still lies above the cards.
            let above = |surface: Color| contrast(surface, p.t.bg);
            assert!(!p.dark || above(p.menu) > above(p.t.card), "{theme}: a menu sinks into the page");
        }
    }
}

#[test]
fn a_theme_without_its_colors_stays_readable() {
    assert_eq!(Palette::from([("accent", "#ff0000")].into_iter()), Palette::default());
    assert_eq!(Palette::from([("background", "what"), ("foreground", "#ffffff")].into_iter()), Palette::default());
}
