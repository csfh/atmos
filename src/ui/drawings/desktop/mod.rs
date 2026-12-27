//! A small desktop that looks as the settings say.

mod bar;
mod dock;
mod look;
mod tiles;

use atmos_protocol::view::Screen;
use rune::tok::motion;
use rune::{El, Transition, col, el, oklch, row};

use crate::feed::Picture;
use crate::theme::radius;
use crate::ui::kit::{Ui, placeholder};
use bar::bar;
use dock::dock;
use look::Look;
use tiles::tiles;

/// How large it is, of the real one.
const SCALE: f32 = 0.4;
const HIGH: f32 = 248.0;

/// Its bar, gaps, borders, corners, tiling and blur.
pub(super) fn desktop(u: &Ui, of: &Screen) -> El {
    let p = u.p;
    // Until it is known it would show another desktop, and then change it.
    if u.awaits(of.reading) {
        return placeholder(p, el().key("screen").w_full().h(HIGH).radius(p.corner(radius::CARD)));
    }
    let look = Look::of(u, of);
    let hue = |h: f32, l: f32| oklch(if look.p.dark { l } else { l + 0.38 }, 0.06, h);
    let screen = if look.is_upright() { row() } else { col() };
    let screen = screen
        .key("screen")
        .role("image")
        .label(&*of.label)
        .w_full()
        .h(HIGH)
        .radius(p.corner(radius::CARD))
        .clip_rounded(p.corner(radius::CARD))
        .border(p.hair, p.t.card_border)
        .motion(motion::SNAPPY)
        .linear_gradient(125.0, [(0.0, hue(265.0, 0.34)), (0.55, hue(300.0, 0.38)), (1.0, hue(340.0, 0.44))])
        .children(wallpaper(u, &of.wallpaper));
    let (bar, dock) = (bar(&look), dock(&look));
    let screen = if matches!(look.position(), "bottom" | "right") {
        screen.child(tiles(&look)).children(bar)
    } else {
        screen.children(bar).child(tiles(&look))
    };
    screen.children(dock)
}

/// The wallpaper in small. It fades in over the colors, which stay for one without a preview.
fn wallpaper(u: &Ui, file: &str) -> Option<El> {
    let Picture::There(image) = u.s.feed.picture(file) else { return None };
    let layer = el().key("wallpaper").absolute(0.0, 0.0).w_full().h_full().a11y_hidden();
    // It covers the line around the screen.
    let layer = layer.radius(u.p.corner(radius::CARD)).border(u.p.hair, u.p.t.card_border);
    Some(layer.pixels_fit(image.pixels(), rune::SurfaceFit::Fill).transition(Transition::opacity()))
}
