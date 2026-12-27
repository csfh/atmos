//! What is shown of the system is what atmosd says, and the window itself looks like the desktop that it is on. Mostly
//! both are the same, so here they are not.

use atmos::desktop::Desktop;
use atmos::theme::Palette;
use atmos::{AppState, Hub};
use rune::Runtime;
use serde_json::json;

use crate::{Atmosd, app, machine, settle, showing, spoken, text_size, value};

/// Another desktop than that of a window in a test: a light one with square corners, where nothing moves.
fn another() -> Desktop {
    let colors = [("background", "#fafafa"), ("foreground", "#202020"), ("accent", "#c02040")];
    let palette = Palette::from(colors.into_iter());
    Desktop { palette, rounding: 0.0, still: true, contrast: true, ..Desktop::default() }
}

/// Every part of a page that is a picture of the system, with how it is painted. Around it is the window.
fn pictured(rt: &Runtime<AppState>) -> Vec<String> {
    let all = rt.elements().into_iter();
    let screen = all.clone().filter(|e| e.path.contains("/screen/"));
    let screen = screen.map(|e| format!("{} {:?} {} {:?}", e.path, e.fill, e.radius, e.rect));
    // The corners of a card are the window's.
    let cards = all.filter(|e| e.path.contains("/preview/") || e.path.contains("/accent-") && e.path.ends_with("/dot"));
    screen.chain(cards.map(|e| format!("{} {:?} {:?}", e.path, e.fill, e.rect))).collect()
}

#[test]
fn a_page_shows_what_atmosd_says_whatever_the_window_looks_like() {
    let mut pictures = Vec::new();
    for &hub in Hub::ALL {
        let seen = |desktop: Desktop| {
            let mut s = machine(hub);
            s.desktop = desktop;
            let mut rt = app(s, (1040.0, 6000.0));
            settle(&mut rt);
            let told: Vec<_> =
                spoken(&rt).into_iter().map(|(node, _)| format!("{} {}", node["name"], node["value"])).collect();
            let texts: Vec<_> = rt.elements().into_iter().filter_map(|e| e.text).collect();
            (told, texts, pictured(&rt))
        };
        let (usual, other) = (seen(Desktop::default()), seen(another()));
        assert_eq!(usual.0, other.0, "{hub:?} says something else");
        assert_eq!(usual.1, other.1, "{hub:?} has other texts");
        for (usual, other) in usual.2.iter().zip(&other.2) {
            assert_eq!(usual, other, "{hub:?} draws the system as the window is");
        }
        assert_eq!(usual.2.len(), other.2.len(), "{hub:?}");
        pictures.extend(usual.2);
    }
    for part in ["/screen/tiles/left/w1", "/screen/bar", "/screen/dock/shelf", "/preview/", "/accent-"] {
        assert!(pictures.iter().any(|picture| picture.contains(part)), "no {part}, so this looks for the wrong thing");
    }
}

/// The same for what a setting is: it is that of atmosd, also where the window has another.
#[test]
fn a_setting_is_what_atmosd_says() {
    let of = |hub: Hub| {
        let mut s = machine(hub);
        s.desktop = another();
        s.feed.put("appearance.text_size", value(13.0));
        text_size(&mut s, 18.0);
        s
    };
    assert_eq!(showing(&of(Hub::Appearance), "appearance.text_size"), json!(13.0));
    for setting in ["accessibility.reduce_motion", "accessibility.high_contrast"] {
        assert_eq!(showing(&of(Hub::Accessibility), setting), json!(false), "{setting}");
    }
}

/// The window looks like the desktop that it is on, and not like what atmosd says of it.
#[test]
fn the_window_looks_like_its_desktop_whatever_atmosd_says() {
    let window = |s: AppState| {
        let mut rt = app(s, (1200.0, 1600.0));
        settle(&mut rt);
        let own = rt.elements().into_iter().filter(|e| e.path.contains("/nav-") || e.path.contains("/titlebar"));
        own.map(|e| format!("{} {:?} {:?} {:?} {}", e.path, e.rect, e.fill, e.text_color, e.radius)).collect::<Vec<_>>()
    };
    for hub in [Hub::Appearance, Hub::Accessibility, Hub::Windows, Hub::Sound] {
        let mut s = machine(hub);
        s.feed.put("appearance.text_size", value(20.0));
        s.feed.put("appearance.theme", value("catppuccin-latte"));
        s.feed.put("windows.rounding", value(0.0));
        s.feed.put("accessibility.high_contrast", value(true));
        s.feed.put("accessibility.reduce_motion", value(true));
        let (usual, told) = (window(machine(hub)), window(s));
        assert!(usual.len() > 50, "{hub:?}");
        assert_eq!(usual, told, "{hub:?}");
    }
}

/// The small desktop is in the colors of the theme that atmosd says is in use, in a window of whatever colors.
#[test]
fn the_preview_is_in_the_colors_of_the_theme() {
    for hub in [Hub::Windows, Hub::Bar] {
        let light = |theme: &str| {
            let mut s = machine(hub);
            s.feed.put("appearance.theme", value(theme));
            s.feed.put("windows.transparency", value("opaque"));
            let rt = app(s, (1040.0, 2400.0));
            let all = rt.elements().into_iter();
            let window = all.into_iter().find(|e| e.path.ends_with("/screen/tiles/left/w1"));
            window.unwrap().fill.luminance()
        };
        assert!(light("tokyo-night") < 0.1 && light("catppuccin-latte") > 0.7, "{hub:?}");
    }
}
