//! The windows of the small desktop.

use rune::tok::space;
use rune::{El, col, el, row};

use super::SCALE;
use super::look::Look;

/// The windows as they are laid out. Hyprland puts the inner gap on both sides of a window, so neighbours sit two
/// apart.
pub(super) fn tiles(look: &Look) -> El {
    let between = look.length("windows.gaps_in") * 2.0;
    let window = |key: &'static str, focused: bool| window(look, key, focused);
    let stack = |key: &'static str, share: f32| col().key(key).grow(share).min_w(0.0).h_full().gap(between);
    let tiles = row().key("tiles").grow(1.0).min_h(0.0).min_w(0.0);
    let tiles = tiles.padding(look.length("windows.gaps_out")).gap(between);
    match look.text("windows.layout") {
        Some("scrolling") => tiles
            .child(stack("left", 1.0).child(window("w1", true)))
            .child(stack("middle", 1.0).child(window("w2", false)))
            .child(stack("right", 0.35).child(window("w3", false))),
        Some("floating") => tiles
            .padding(26.0)
            .gap(18.0)
            .child(stack("left", 1.0).pb(40.0).child(window("w1", true)))
            .child(stack("right", 0.8).pt(34.0).child(window("w2", false))),
        _ => {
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
        }
    }
}

fn window(look: &Look, key: &'static str, focused: bool) -> El {
    let p = look.u.p;
    let (border, round) = (look.length("windows.border"), look.u.s.rounding() * SCALE);
    // Hardly any looks the same as none in so small a drawing, so there is a bit more of it here.
    let solid = match look.text("windows.transparency") {
        Some("opaque") => 1.0,
        Some("glassy") => 0.7,
        _ => 0.9,
    };
    let line = |key: &'static str, w: f32, strong: bool| {
        el().key(key).h(4.0).w_frac(w).radius(2.0).fill(if strong { p.t.text_secondary } else { p.t.control_off })
    };
    let window = col()
        .key(key)
        .grow(1.0)
        .min_h(0.0)
        .w_full()
        .padding(space::S3)
        .gap(7.0)
        .radius(round)
        .clip_rounded(round)
        // Over any wallpaper what is in it has to stand out.
        .fill(p.t.bg.alpha(solid))
        .child(line("l1", 0.35, focused))
        .child(line("l2", 0.6, false))
        .child(line("l3", 0.5, false));
    let blurs = look.flag("windows.blur") == Some(true);
    let window = if blurs { window.backdrop_blur(look.length("windows.blur_size") * 1.5) } else { window };
    if border <= 0.0 {
        return window;
    }
    // Below about 1 pt the border stops reading as one, so the preview rounds up.
    window.border(border.max(1.0), if focused { p.accent } else { p.text_tertiary.alpha(0.6) })
}
