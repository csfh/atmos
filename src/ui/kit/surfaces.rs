//! Cards and what lies in them or over them.

use rune::tok::space;
use rune::{Align, Color, El, Icon, Shadow, Spring, SpringPair, Transition, Vec2, col, el, icon, row, text};

use super::rows::ICON;
use super::skeletons::{placeholder, skeleton_line};
use super::words::balanced;
use super::{ROW_PAD, Ui};
use crate::state::AppState;
use crate::theme::{Paint, radius, type_};

/// The surface everything on a page sits on.
pub fn card(p: Paint) -> El {
    col().w_full().fill(p.t.card).radius(p.corner(radius::CARD)).border(p.hair, p.t.card_border).shadow(
        1.0,
        2.0,
        p.t.shadow_soft,
    )
}

/// A titled block with free-form content. `aside` is a control for all of it, at the end of the
/// title's line. The title is marked when a search led here.
pub fn block(p: Paint, key: &str, (title, marked): (&str, bool), aside: Option<El>, content: El) -> El {
    /// How far the mark reaches out to the sides.
    const MARKED: f32 = 6.0;
    let block = col().key(key).w_full().gap(space::S2);
    if title.is_empty() {
        return block.child(content);
    }
    let heading = text(title).key("heading").role("heading").level(2).font(type_::SECTION).color(p.t.text_secondary);
    let heading = match marked {
        // The mark reaches out around the words, which stay where they are.
        true => heading
            .color(p.t.text)
            .px(MARKED)
            .ml(space::S1 - MARKED)
            .py(2.0)
            .my(-2.0)
            .self_start()
            .radius(p.corner(6.0))
            .fill(p.selected),
        false => heading.ml(space::S1),
    };
    let heading = match aside {
        Some(aside) => row()
            .key("title-row")
            .w_full()
            .gap(space::S3)
            .center_y()
            .justify_between()
            .child(heading.min_w(0.0).shrink())
            .child(aside),
        None => heading,
    };
    block.child(heading).child(content)
}

/// A line across all of what it is in.
pub fn hairline(p: Paint, key: &str) -> El {
    el().key(key).h(p.hair).w_full().fill(p.t.separator).a11y_hidden()
}

/// A card of rows with hairlines between them.
pub fn rows(p: Paint, rows: Vec<El>) -> El {
    rows_between(p, rows, &[])
}

/// [`rows`] with the lines above the last of them this far from their own places.
pub fn rows_between(p: Paint, rows: Vec<El>, lines: &[f32]) -> El {
    let first = rows.len().saturating_sub(lines.len());
    let mut body = card(p).key("card").padding(space::S1);
    for (i, r) in rows.into_iter().enumerate() {
        if i > 0 {
            let by = i.checked_sub(first).and_then(|i| lines.get(i)).copied().unwrap_or(0.0);
            body = body.child(makes_way(separator(p, &format!("sep-{i}")).offset(0.0, by)));
        }
        body = body.child(makes_way(r));
    }
    body
}

/// The line between two rows.
pub fn separator(p: Paint, key: &str) -> El {
    el().key(key).h(p.hair).mx(ROW_PAD).fill(p.t.separator).a11y_hidden()
}

/// Lays tiles out in `n` equal columns.
pub fn grid(key: &str, n: usize, tiles: impl IntoIterator<Item = El>) -> El {
    el().key(key).w_full().equal_columns(n).gap(space::S3).children(tiles.into_iter().map(|t| t.min_w(0.0)))
}

/// The edge and shadow of what floats over the page: menus, dialogs and toasts. A tight shadow
/// marks the edge, and a wide one lifts it. Don't clip `e` itself: that takes the shadow too.
pub fn floating(p: Paint, e: El) -> El {
    let shadow = |y, blur, spread| Shadow { y, blur, spread, color: p.lift, ..Shadow::default() };
    e.radius(p.corner(radius::CARD))
        .border(p.hair, p.t.card_border)
        .box_shadow(shadow(10.0, 24.0, -4.0))
        .box_shadow(shadow(3.0, 6.0, -2.0))
}

/// `scrolled`, which gets the key `key`, with a bar at its right edge that shows while it moves and with the
/// pointer there. Size what this returns as `scrolled` would be. It is kept by `area`, so nothing else has that.
/// `held` is the key of the one element in it, which holds all the rest.
pub fn with_scroll_bar(u: &Ui, area: &str, key: &str, held: &str, scrolled: El) -> El {
    let mut kit = rune_kit::Kit::neutral(u.p.dark);
    let room = u.cx.layout_with(&format!("{area}/{key}"), |[.., h]| h).unwrap_or(f32::MAX);
    // Rune's has no height where all fits, but is drawn as a dash if it comes to lie on half a point.
    let more = u.cx.layout_with(&format!("{key}/{held}"), move |[.., h]| h > room + 0.5);
    let clear = [Color::TRANSPARENT; 2];
    [kit.c.border_base, kit.c.border_strong] = if more == Some(true) { u.p.scroll_bar } else { clear };
    // It is there as soon as what it is a part of, which may come in its own way.
    rune_kit::scroll_bar(&kit, area, key, scrolled).transition(Transition::none()).w_full().min_h(0.0)
}

/// How fast what floats over the page comes and goes. Leaving is quicker.
const POP: SpringPair = SpringPair::new(Spring::new(0.18, 0.0), Spring::new(0.13, 0.0));

/// How menus and dialogs come and go: they fade and grow a little from `origin`, a fraction of
/// their size, and `slide` in from that many points away. Leaving, they stay in place.
pub fn pops(e: El, origin: Vec2, slide: f32) -> El {
    let zoom = Transition::scale_anchor(0.95, origin);
    let enter = zoom.combined(Transition::offset(0.0, slide));
    // What is inside comes along. By itself each part would fade in once more, and lag behind.
    e.transition(Transition::asymmetric(enter, zoom).springs(POP)).instant_changes()
}

/// Fades in, and is gone at once: for what something else takes the place of. Two lines over each other
/// can't be read.
pub fn gives_way() -> Transition {
    Transition::opacity().springs(SpringPair::new(POP.enter, Spring::NONE))
}

/// A part of the page that others are below. When it goes, they move up into its place, and when it comes,
/// they make room for it first. Fading meanwhile, it would lie under them.
pub fn makes_way(e: El) -> El {
    e.transition(gives_way()).enter_delay(0.15)
}

/// Catches presses beside what is open, and dims the page in step with it.
pub fn scrim(key: &str, color: Color) -> El {
    el().key(key)
        .role("none")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .fill(color)
        .transition(Transition::opacity().springs(POP))
        .a11y_hidden()
        .on_press(AppState::press_outside)
}

/// An icon in a soft square, tinted when what it stands for is on.
pub fn icon_badge(p: Paint, glyph: &'static Icon, on: bool) -> El {
    let (color, fill) = if on { (p.icon_on_accent, p.accent) } else { (p.t.text_secondary, p.t.control_track) };
    badge(p, glyph, color, fill)
}

/// An icon in a soft square, as large as the icons of lists.
pub fn badge(p: Paint, glyph: &'static Icon, color: Color, fill: Color) -> El {
    square(ICON, p.corner(radius::CONTROL), fill).child(icon(glyph, 16.0).key("glyph").color(color))
}

fn square(size: f32, corners: f32, fill: Color) -> El {
    row().key("badge").size(size, size).center().radius(corners).fill(fill).a11y_hidden()
}

/// A page with nothing on it yet, and how something comes to be on it.
pub fn nothing(p: Paint, key: &str, glyph: &'static Icon, title: &str, how: &str) -> El {
    card(p).key(key).w_full().px(space::S6).py(40.0).child(empty(p, glyph, title, how, 270.0))
}

/// What stands for that while it isn't known yet whether there is nothing, as high with a line for each.
pub fn maybe_nothing(p: Paint, key: &str) -> El {
    let words = col().key("words").items_center().gap(space::S1);
    let words = words.child(skeleton_line(p, "title", type_::HEADING, 120.0));
    let words = words.child(skeleton_line(p, "how", type_::BODY, 200.0));
    let glyph = placeholder(p, el().key("badge").size(40.0, 40.0).radius(p.corner(radius::CARD)));
    let empty = col().key("empty").w_full().items_center().gap(space::S3).child(glyph).child(words);
    card(p).key(key).w_full().px(space::S6).py(40.0).child(empty)
}

/// What stands where there is nothing: why, and what helps, in lines of at most `room`.
pub fn empty(p: Paint, glyph: &'static Icon, title: &str, how: &str, room: f32) -> El {
    let glyph = icon(glyph, 24.0).key("glyph").color(p.t.text_secondary);
    col()
        .key("empty")
        .w_full()
        .items_center()
        .gap(space::S3)
        .child(square(40.0, p.corner(radius::CARD), p.t.control_track).child(glyph))
        .child(
            col()
                .key("words")
                .items_center()
                .max_w(room)
                .gap(space::S1)
                .child(text(title).key("title").font(type_::HEADING).color(p.t.text).wrap().align(Align::Center))
                .child(
                    text(how)
                        .key("how")
                        .font(type_::BODY)
                        .color(p.t.text_secondary)
                        .wrap_anywhere()
                        .max_w(balanced(how, type_::BODY, room))
                        .align(Align::Center),
                ),
        )
}
