use rune::tok::{motion, space};
use rune::{El, col, el, oklch, row};

use crate::state::{AppState, Hub};
use crate::theme::{Paint, radius};
use crate::ui::components::{
    Choice, Num, accent_row, block, choice_row, page, section, slider_row, theme_grid, toggle_row, unreported_row,
    value_row,
};

const LAYOUTS: &[Choice] = &[("dwindle", "Dwindle"), ("master", "Master")];
const BAR_POSITIONS: &[Choice] = &[("top", "Top"), ("bottom", "Bottom")];

static FONT_SIZE: Num = whole!(font_size, "fontSize", "Font size", "", 8..=24 by 1, |v| format!("{v} pt"));
static NIGHT_TEMP: Num = whole!(night_light_temp, "nightLightTemp", "Color temperature", "Lower is warmer.", 2000..=6500 by 100, |v| format!("{v} K"));
static GAPS_IN: Num = whole!(gaps_in, "gapsIn", "Inner gaps", "Space between windows.", 0..=48 by 1, |v| format!("{v} px"));
static GAPS_OUT: Num = whole!(gaps_out, "gapsOut", "Outer gaps", "Space between windows and the screen edge.", 0..=64 by 1, |v| format!("{v} px"));
static BORDER: Num = whole!(border_size, "borderSize", "Border", "Thickness of the window outline.", 0..=12 by 1, |v| format!("{v} px"));
static ROUNDING: Num = whole!(rounding, "rounding", "Corner radius", "How round the window corners are.", 0..=32 by 1, |v| format!("{v} px"));
static BLUR: Num = whole!(blur_size, "blurSize", "Blur strength", "How far the blur spreads.", 1..=20 by 1, |v| format!("{v} px"));
static BAR_HEIGHT: Num = whole!(bar_height, "barHeight", "Height", "", 20..=64 by 2, |v| format!("{v} px"));

fn dark_mode_row(s: &AppState, p: Paint) -> El {
    toggle_row(p, "app-dark", "Dark mode", "Use the dark side of the theme.", s.settings.dark_mode, flip!(dark_mode, "darkMode"))
}

pub fn appearance(s: &AppState, p: Paint) -> El {
    page(
        p,
        Hub::Appearance,
        [
            block(p, "app-theme", "Theme", theme_grid(p, s, pick!(theme, "theme"))),
            section(
                p,
                "app-color",
                "Color",
                vec![dark_mode_row(s, p), accent_row(p, s, pick!(accent_color, "accentColor"))],
            ),
            section(
                p,
                "app-type",
                "Typography",
                vec![
                    value_row(p, "app-font", "Font family", s.settings.font_family.clone()),
                    slider_row(p, s, &FONT_SIZE),
                ],
            ),
        ],
    )
}

pub fn displays(s: &AppState, p: Paint) -> El {
    page(
        p,
        Hub::Displays,
        [
            section(
                p,
                "disp-night",
                "Night light",
                vec![
                    toggle_row(
                        p,
                        "disp-nl",
                        "Night light",
                        "Warms the screen to ease your eyes in the evening.",
                        s.settings.night_light,
                        flip!(night_light, "nightLight"),
                    ),
                    slider_row(p, s, &NIGHT_TEMP),
                ],
            ),
            section(p, "disp-list", "Displays", vec![unreported_row(p, "disp-monitors", "Resolution, refresh rate, and scale")]),
        ],
    )
}

pub fn windows(s: &AppState, p: Paint) -> El {
    page(
        p,
        Hub::Windows,
        [
            block(p, "win-preview", "Preview", desktop(s, p)),
            section(p, "win-geom", "Spacing", [&GAPS_IN, &GAPS_OUT, &BORDER, &ROUNDING].map(|n| slider_row(p, s, n)).into()),
            section(
                p,
                "win-fx",
                "Layout and effects",
                vec![
                    choice_row(
                        p,
                        "win-layout",
                        "Tiling",
                        "Dwindle halves the space each time. Master keeps one main window.",
                        LAYOUTS,
                        &s.settings.layout,
                        pick!(layout, "layout"),
                    ),
                    toggle_row(
                        p,
                        "win-blur",
                        "Blur",
                        "Blur what sits behind a transparent window.",
                        s.settings.blur_enabled,
                        flip!(blur_enabled, "blurEnabled"),
                    ),
                    slider_row(p, s, &BLUR),
                    toggle_row(
                        p,
                        "win-anim",
                        "Animations",
                        "Move and fade windows as they open, close, and tile.",
                        s.settings.animations_enabled,
                        flip!(animations_enabled, "animationsEnabled"),
                    ),
                ],
            ),
        ],
    )
}

/// The desktop these settings describe, at about 40% scale: bar, gaps, borders, corners, tiling
/// and blur. Hyprland puts the inner gap on both sides of a window, so neighbours sit two apart.
fn desktop(s: &AppState, p: Paint) -> El {
    const SCALE: f32 = 0.4;
    let set = &s.settings;
    let px = |v: i32| v.max(0) as f32 * SCALE;
    let between = px(set.gaps_in) * 2.0;

    let window = |key: &'static str, focused: bool| {
        let line = |key: &'static str, w: f32, strong: bool| {
            el().key(key).h(4.0).w_frac(w).radius(2.0).fill(if strong { p.t.text_secondary } else { p.t.control_off })
        };
        let mut w = col()
            .key(key)
            .grow(1.0)
            .min_h(0.0)
            .w_full()
            .padding(space::S3)
            .gap(7.0)
            .radius(px(set.rounding))
            .clip_rounded(px(set.rounding))
            .fill(p.t.bg.alpha(0.78))
            .child(line("l1", 0.35, focused))
            .child(line("l2", 0.6, false))
            .child(line("l3", 0.5, false));
        if set.blur_enabled {
            w = w.backdrop_blur(px(set.blur_size) * 1.5);
        }
        if set.border_size > 0 {
            // Below about 1 pt the border stops reading as one, so the preview rounds up.
            let width = (set.border_size as f32 * SCALE).max(1.0);
            w = w.border(width, if focused { p.accent } else { p.text_tertiary.alpha(0.6) });
        }
        w
    };

    let stack = |key: &'static str, share: f32| col().key(key).grow(share).min_w(0.0).h_full().gap(between);
    let tiles = row().key("tiles").grow(1.0).min_h(0.0).w_full().padding(px(set.gaps_out)).gap(between);
    let tiles = if set.layout == "master" {
        tiles
            .child(stack("left", 1.2).child(window("w1", true)))
            .child(stack("right", 1.0).child(window("w2", false)).child(window("w3", false)).child(window("w4", false)))
    } else {
        let split = row()
            .key("split")
            .grow(1.0)
            .min_h(0.0)
            .w_full()
            .gap(between)
            .child(stack("split-a", 1.0).child(window("w3", false)))
            .child(stack("split-b", 1.0).child(window("w4", false)));
        tiles
            .child(stack("left", 1.0).child(window("w1", true)))
            .child(stack("right", 1.0).child(window("w2", false)).child(split))
    };

    let bar = row()
        .key("bar")
        .w_full()
        .h(px(set.bar_height))
        .px(space::S2)
        .gap(space::S1)
        .center_y()
        .fill(p.sidebar.alpha(if set.bar_transparent { 0.35 } else { 1.0 }))
        .children((0..4).map(|i| {
            el().key(format!("ws-{i}")).size(if i == 0 { 12.0 } else { 5.0 }, 5.0).radius(2.5).fill(if i == 0 {
                p.accent
            } else {
                p.t.text_secondary
            })
        }));

    let hue = |h: f32, l: f32| oklch(if p.dark { l } else { l + 0.38 }, 0.06, h);
    let screen = col()
        .key("screen")
        .role("image")
        .label("Preview of window spacing, borders, and tiling")
        .w_full()
        .h(248.0)
        .radius(radius::CARD)
        .clip_rounded(radius::CARD)
        .border(p.hair, p.t.card_border)
        .motion(motion::SNAPPY)
        .linear_gradient(125.0, [(0.0, hue(265.0, 0.34)), (0.55, hue(300.0, 0.38)), (1.0, hue(340.0, 0.44))]);
    if set.bar_position == "bottom" { screen.child(tiles).child(bar) } else { screen.child(bar).child(tiles) }
}

pub fn workspaces(p: Paint) -> El {
    page(
        p,
        Hub::Workspaces,
        [section(
            p,
            "ws-defaults",
            "Defaults",
            vec![unreported_row(p, "ws-rules", "Workspace rules"), unreported_row(p, "ws-swipe", "Touchpad swipe")],
        )],
    )
}

pub fn bar(s: &AppState, p: Paint) -> El {
    page(
        p,
        Hub::Bar,
        [
            block(p, "bar-preview", "Preview", desktop(s, p)),
            section(
                p,
                "bar-layout",
                "Layout",
                vec![
                    choice_row(p, "bar-pos", "Position", "", BAR_POSITIONS, &s.settings.bar_position, pick!(bar_position, "barPosition")),
                    slider_row(p, s, &BAR_HEIGHT),
                    toggle_row(
                        p,
                        "bar-trans",
                        "Transparent background",
                        "Let the wallpaper show through the bar.",
                        s.settings.bar_transparent,
                        flip!(bar_transparent, "barTransparent"),
                    ),
                ],
            ),
        ],
    )
}

pub fn notifications(s: &AppState, p: Paint) -> El {
    page(
        p,
        Hub::Notifications,
        [section(
            p,
            "notif-opts",
            "Delivery",
            vec![
                toggle_row(
                    p,
                    "notif-en",
                    "Allow notifications",
                    "Show a banner when an app has something to say.",
                    s.settings.notifications,
                    flip!(notifications, "notifications"),
                ),
                toggle_row(p, "notif-dnd", "Do Not Disturb", "Hold banners until you turn this off.", s.settings.dnd, flip!(dnd, "dnd")),
            ],
        )],
    )
}

pub fn profiles(s: &AppState, p: Paint) -> El {
    page(
        p,
        Hub::Profiles,
        [
            section(
                p,
                "prof-current",
                "Current setup",
                vec![
                    value_row(p, "prof-theme", "Theme", s.settings.theme.clone()),
                    super::device::power_profile(p, s, "prof-power"),
                ],
            ),
            section(p, "prof-list", "Saved", vec![unreported_row(p, "prof-saved", "Saved profiles")]),
        ],
    )
}
