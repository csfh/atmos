use rune::El;

use crate::state::{AppState, Hub};
use crate::theme::Paint;
use crate::ui::components::{Num, page, section, slider_row, toggle_row, value_row};

static SENSITIVITY: Num = Num {
    key: "sensitivity",
    label: "Sensitivity",
    hint: "Pointer speed. Zero is the Hyprland default.",
    min: -1.0,
    max: 1.0,
    step: 0.05,
    get: |s| s.sensitivity,
    set: |s, v| s.sensitivity = v,
    // Adding zero turns -0.00 into 0.00.
    show: |v| format!("{:.2}", (v * 100.0).round() / 100.0 + 0.0),
};
static REPEAT_RATE: Num = whole!(repeat_rate, "repeatRate", "Repeat rate", "How often a held key repeats.", 10..=100 by 5, |v| format!("{v}/s"));
static REPEAT_DELAY: Num = whole!(repeat_delay, "repeatDelay", "Repeat delay", "How long to hold a key before it repeats.", 100..=1000 by 25, |v| format!("{v} ms"));

pub fn input(s: &AppState, p: Paint) -> El {
    page(
        p,
        Hub::Input,
        [
            section(p, "inp-pointer", "Pointer", vec![slider_row(p, s, &SENSITIVITY)]),
            section(
                p,
                "inp-touchpad",
                "Touchpad",
                vec![
                    toggle_row(
                        p,
                        "inp-nat",
                        "Natural scrolling",
                        "Content moves with your fingers, the way a phone does.",
                        s.settings.natural_scroll,
                        flip!(natural_scroll, "naturalScroll"),
                    ),
                    toggle_row(
                        p,
                        "inp-tap",
                        "Tap to click",
                        "A light tap counts as a click.",
                        s.settings.tap_to_click,
                        flip!(tap_to_click, "tapToClick"),
                    ),
                ],
            ),
            section(
                p,
                "inp-kb",
                "Keyboard",
                vec![
                    value_row(p, "inp-kb-layout", "Layout", s.settings.kb_layout.clone()),
                    slider_row(p, s, &REPEAT_RATE),
                    slider_row(p, s, &REPEAT_DELAY),
                ],
            ),
        ],
    )
}

pub fn keybindings(p: Paint) -> El {
    let list = |rows: &[(&str, &str, &str)]| rows.iter().map(|&(key, label, chord)| value_row(p, key, label, chord)).collect();
    page(
        p,
        Hub::Keybindings,
        [
            section(
                p,
                "kb-atmos",
                "In this window",
                list(&[
                    ("kb-search", "Search settings", "/ or Ctrl + F"),
                    ("kb-move", "Next and previous page", "Ctrl + J, Ctrl + K"),
                    ("kb-sheet", "Show this page", "Ctrl + /"),
                    ("kb-back", "Clear search", "Esc"),
                ]),
            ),
            section(
                p,
                "kb-hypr",
                "Omarchy",
                list(&[
                    ("kb-term", "Open a terminal", "Super + Return"),
                    ("kb-close", "Close the window", "Super + W"),
                    ("kb-launch", "Open the app launcher", "Super + Space"),
                ]),
            ),
        ],
    )
}

pub fn accessibility(s: &AppState, p: Paint) -> El {
    page(
        p,
        Hub::Accessibility,
        [section(
            p,
            "a11y-opts",
            "Vision and motion",
            vec![
                toggle_row(
                    p,
                    "a11y-motion",
                    "Reduce motion",
                    "Controls change state without sliding or springing.",
                    s.settings.reduce_motion,
                    flip!(reduce_motion, "reduceMotion"),
                ),
                toggle_row(
                    p,
                    "a11y-contrast",
                    "High contrast",
                    "Stronger text, borders, and control outlines.",
                    s.settings.high_contrast,
                    flip!(high_contrast, "highContrast"),
                ),
            ],
        )],
    )
}
