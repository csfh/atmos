//! One option of a menu.

use rune::tok::space;
use rune::{El, Side, col, el, icon, row, text};

use super::MENU_MAX;
use crate::metrics::{Metric, Offered, Picture};
use crate::state::AppState;
use crate::theme::{Paint, type_};
use crate::ui::icons;
use crate::ui::kit::tips::{TIP_DELAY, cut_off, height, show_tip};
use crate::ui::kit::words::marked;
use crate::ui::kit::{Ui, safe};

/// The height of an option in a menu, and how far a menu is from what opened it.
const OPTION: f32 = 28.0;

/// How high the options are where a second line tells more of them.
const TALL_OPTION: f32 = 44.0;
pub(super) const BESIDE_NAME: f32 = 8.0 + space::S2 + space::S1 + space::S3 + 14.0;

pub(super) fn option_key(value: &str) -> String {
    format!("option-{}", safe(value))
}

fn name_key(value: &str) -> String {
    format!("{} name", option_key(value))
}

/// How large the icon of an option is.
pub(super) const OPTION_ICON: f32 = 16.0;

/// Draws an app's icon in its place, if it has one.
pub fn app_icon(s: &AppState, file: &str, place: El) -> Option<El> {
    match s.metrics.picture(file) {
        Picture::Coming => Some(place),
        Picture::Missing => None,
        Picture::There(image) => Some(place.pixels_fit(image.pixels(), rune::SurfaceFit::Fit)),
    }
}

/// Whether the options of a picker have icons. Those of apps always do, as what runs in a terminal often
/// has none, and the pickers of one card should look the same.
pub(super) fn has_icons(key: &str, options: &[Offered]) -> bool {
    key.starts_with("defaults.") || options.iter().any(|o| !o.icon.is_empty())
}

/// The icon of an option. One that has none where others do gets a plain one, so that names line up.
pub(super) fn option_icon(p: Paint, s: &AppState, key: &str, option: &Offered) -> El {
    let plain = if key == Metric::DefaultsAgent.name() { &icons::AGENTIC } else { &icons::APPLICATIONS };
    let place = || el().key("icon").size(OPTION_ICON, OPTION_ICON).a11y_hidden();
    let plain = || place().child(icon(plain, OPTION_ICON).key("glyph").color(p.t.text_secondary));
    app_icon(s, &option.icon, place()).unwrap_or_else(plain)
}

/// How high an option is that wraps its name, beside an icon or not.
pub(super) fn wrapped(label: &str, icon: bool) -> f32 {
    let beside = BESIDE_NAME + if icon { OPTION_ICON + space::S2 } else { 0.0 };
    let words = height(label, type_::LABEL, MENU_MAX - beside);
    (words + 10.0).max(OPTION)
}

/// How high each option of a menu that is searched is. All are told more of, or none.
pub(super) fn high_as(options: &[Offered]) -> f32 {
    if options.iter().any(|o| !o.about.is_empty()) { TALL_OPTION } else { OPTION }
}

/// How wide what an option says of itself is.
fn own_width(option: &Offered) -> f32 {
    let about = rune::text::advance(&option.about, type_::HINT).ceil();
    rune::text::advance(&option.label, type_::LABEL).ceil().max(about)
}

/// The least room in which the other name says something, by which an option was found.
const KNOWN_LEAST: f32 = 40.0;

/// One option of a menu, `i` of `count`. `on` is the chosen one. Its name and check mark look as those of
/// the button do, and stand right below them. A long name wraps, unless all options must be of the same height.
/// `searched` is what a menu where names don't wrap is searched for, how high each of its options is, and how
/// wide.
pub(super) fn option_row(
    p: Paint,
    option: &Offered,
    picture: Option<El>,
    on: bool,
    (i, count): (usize, usize),
    searched: Option<(&str, f32, f32)>,
) -> El {
    let wraps = searched.is_none();
    let (query, high, wide) = searched.unwrap_or_else(|| ("", wrapped(&option.label, picture.is_some()), 0.0));
    let known = (!query.is_empty()).then(|| crate::pages::known_as(option, query)).flatten();
    let beside = BESIDE_NAME + if picture.is_some() { OPTION_ICON + space::S2 } else { 0.0 };
    // In what its own names leave free, which are what is read first.
    let known_room = wide - beside - own_width(option) - space::S3 - 4.0;
    let name =
        marked(p, &option.label, query, 1).key(name_key(&option.value)).font(type_::LABEL).color(p.t.text).shrink();
    let name = if wraps { name.wrap_anywhere().min_w(0.0) } else { name.truncate() };
    let name = name.a11y_hidden();
    let about = !wraps && !option.about.is_empty();
    let line = about.then(|| {
        let about = text(option.about.clone()).key("about").font(type_::HINT).color(p.t.text_secondary);
        about.shrink().truncate().a11y_hidden()
    });
    let what = row().key("what").gap(space::S2).center_y().shrink().min_w(0.0).children(picture);
    let what = match line {
        Some(line) => what.child(col().key("words").shrink().min_w(0.0).child(name).child(line)),
        None => what.child(name),
    };
    let row = row().key(option_key(&option.value));
    let told = known.into_iter().chain(Some(option.about.as_str()).filter(|_| about)).collect::<Vec<_>>();
    let row = if told.is_empty() { row } else { row.description(told.join(" · ")) };
    let known = known.filter(|_| known_room >= KNOWN_LEAST).map(|name| {
        let wide = (rune::text::advance(name, type_::HINT).ceil() + 1.0).min(known_room);
        let name = marked(p, name, query, 1).font(type_::HINT).color(p.t.text_secondary);
        name.key("known").w(wide).truncate().a11y_hidden()
    });
    row.role("option")
        .label(option.label.clone())
        .checked(on)
        .position_in_set(i + 1, count)
        .h(high)
        .w_full()
        .pl(space::S2)
        .pr(space::S1)
        .gap(space::S3)
        .center_y()
        .justify_between()
        .radius(p.corner(5.0))
        .press(p.t.press)
        .child(if wraps { what } else { what.grow(1.0) })
        .children(known)
        .child(
            icon(&icons::CHECK, 14.0)
                .key("check")
                .color(p.accent_text)
                .opacity(if on { 1.0 } else { 0.0 })
                .a11y_hidden(),
        )
}

/// Tells the highlighted option in full if its name is cut off: beside the menu, where it hides
/// nothing, or else below the option.
pub(super) fn tell_option(u: &Ui, key: &str, options: &[Offered]) {
    /// The most a tooltip takes, and how far the name is from the edge of the menu.
    const ROOM: f32 = 280.0 + 8.0;
    const INSET: f32 = 4.0 + space::S2;
    let Some(option) = options.iter().find(|o| Some(&o.value) == u.s.menu.pointed.as_ref()) else { return };
    let name = name_key(&option.value);
    if cut_off(u, &name, &option.label, type_::LABEL) {
        let left = u.cx.window_layout_with(&format!("{key}-menu"), |[x, ..]| x).unwrap_or(0.0);
        let side = if left / u.zoom > ROOM { Side::Left } else { Side::Bottom };
        let gap = if side == Side::Left { INSET + 6.0 } else { 6.0 };
        show_tip(u, &name, (&option.label, type_::HINT), "", side, TIP_DELAY, gap);
    }
}
