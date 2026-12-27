//! A result of the search in the sidebar.

use atmos_protocol::Hub;
use atmos_protocol::view::{Colors, Result, Why};
use rune::tok::{TextStyle, space};
use rune::{El, col, el, icon, row};

use super::attention::count_at_end;
use super::pages::page_button;
use crate::state::{AppState, result_key};
use crate::theme::{Paint, Palette, radius, type_};
use crate::ui::icons;
use crate::ui::kit::{self, Ui, marks, passage, told_whole};

/// A page, with why it is among the results where its name doesn't say it.
pub(super) fn found_page(u: &Ui, hub: Hub, why: Option<&Why>, room: f32) -> El {
    let (p, key) = (u.p, format!("nav-{}", hub.slug()));
    let label = found_by(u, hub.label(), 3, type_::BODY).key("label").color(p.t.text).a11y_hidden();
    let item = page_button(u, hub, 16.0, false).justify_start().px(space::S2).gap(10.0);
    let count = u.s.feed.frame().attention.get(hub.slug()).map(|of| count_at_end(p, of));
    let Some(why) = why else { return item.h(29.0).child(label).children(count) };
    // The part that tells where all of it is too long.
    let about = if fits(&why.sentence, room) || why.part.is_empty() { &why.sentence } else { &why.part };
    let below = found_by(u, about, 5, type_::CAPTION).color(p.t.text_secondary).truncate().a11y_hidden();
    let below = told_whole(u, below, &format!("{key} about"), about, type_::CAPTION);
    let labels = col().key("labels").shrink().min_w(0.0).child(label).child(below);
    item.h(41.0).description(about.clone()).child(labels).children(count)
}

/// A setting or a thing of this machine, with where it is.
pub(super) fn found_item(u: &Ui, found: &Result, room: f32) -> El {
    let (p, key) = (u.p, result_key(found));
    let told = Told::of(u, found, room);
    let missing = !found.missing.is_empty();
    // One that leads to a list was found by nothing in its name.
    let name = if found.all { plain(&found.label, type_::BODY) } else { found_by(u, &found.label, 3, type_::BODY) };
    let name = name.color(if missing { p.t.text_secondary } else { p.t.text }).wrap().max_lines(2);
    // A section is found by its name, too.
    let by_section = found.kind == "setting" && !missing;
    let below = match by_section {
        true => found_by(u, &told.shown, 5, type_::CAPTION),
        false => plain(&told.shown, type_::CAPTION),
    };
    let below = below.color(p.t.text_secondary);
    // Without its last key a shortcut says nothing.
    let below = if found.keys.is_empty() { below.truncate() } else { below.wrap().max_lines(2) };
    let labels = col()
        .key("labels")
        .grow(1.0)
        .min_w(0.0)
        .a11y_hidden()
        .child(told_whole(u, name, &format!("{key} label"), &found.label, type_::BODY))
        .child(told_whole(u, below, &format!("{key} page"), &told.whole, type_::CAPTION));
    let own = found.clone();
    row()
        .key(key)
        .w_full()
        .px(space::S2)
        .py(5.0)
        .gap(10.0)
        .center_y()
        .radius(p.corner(radius::CONTROL))
        .role("button")
        .label(told.spoken)
        .press(p.t.press)
        .child(picture(u, found))
        .child(labels)
        .on_press(move |s: &mut AppState| s.go(&own))
}

/// What a result says below its name: as much as there is room for, all of it, and what is heard of both.
struct Told {
    shown: String,
    whole: String,
    spoken: String,
}

impl Told {
    fn of(u: &Ui, found: &Result, room: f32) -> Told {
        let (name, place) = (&found.label, &found.place);
        let page = Hub::from_slug(&place.page).map_or("", Hub::label);
        let at = &found.at;
        // Where it would be matters less than that there is none.
        if !found.missing.is_empty() {
            let why = &found.missing;
            let whole = format!("{why}. In {at}");
            return Told { shown: why.clone(), whole, spoken: format!("{name}, in {at}: {why}") };
        }
        // What was looked for is the keys. They are all on the same page.
        if !found.keys.is_empty() {
            let keys = &found.keys;
            return Told { shown: keys.clone(), whole: keys.clone(), spoken: format!("{name}, {keys}") };
        }
        let spoken = format!("{name}, in {at}");
        if let Some(why) = &found.why {
            let part = passage(&why.sentence, &[], &why.asked, room, type_::CAPTION);
            let shown = part.unwrap_or_else(|| why.sentence.clone());
            return Told { shown, whole: format!("{at}: {}.", why.sentence), spoken };
        }
        // Only one of them where there is no room for both: the page, unless the section is what was looked for. Its
        // icon is that of the page, and the tooltip has all of it.
        let by_section = || !marks(&found.section, &u.s.feed.found().asked, 5).is_empty();
        let shown = match () {
            () if fits(at, room) => at,
            () if found.kind == "setting" && fits(&found.section, room) && by_section() => &found.section,
            () => page,
        };
        Told { shown: shown.to_string(), whole: at.clone(), spoken }
    }
}

fn fits(words: &str, room: f32) -> bool {
    rune::text::advance(words, type_::CAPTION) <= room
}

fn plain(words: &str, font: TextStyle) -> El {
    rune::text(words).font(font)
}

/// A text with what it was found by standing out: all that was typed if it says just that, "the" included, or else the
/// words that tell. Keys are no words.
fn found_by(u: &Ui, words: &str, least: usize, font: TextStyle) -> El {
    let found = u.s.feed.found();
    let query = found.query.trim();
    let whole = !found.asked.is_empty() && words.to_lowercase().contains(&query.to_lowercase());
    kit::marked(u.p, words, if whole { query } else { &found.asked }, least).font(font)
}

/// What a result is known by beside its name.
fn picture(u: &Ui, found: &Result) -> El {
    let p = u.p;
    let glyph = |of| icon(of, 16.0).key("icon").color(p.text_tertiary);
    let page = || glyph(Hub::from_slug(&found.page).map_or(&icons::HOME, icons::hub));
    if found.all {
        return glyph(&icons::SEARCH);
    }
    if let Some(colors) = &found.colors {
        return swatch(p, colors);
    }
    let app = found.mark.as_ref().filter(|mark| mark.kind == "app");
    let place = el().key("icon").size(16.0, 16.0).a11y_hidden();
    app.and_then(|mark| kit::app_icon(u.s, &mark.of, place)).unwrap_or_else(page)
}

/// A theme as small as an icon: its accent on its background.
fn swatch(p: Paint, colors: &Colors) -> El {
    let q = Paint::new(Palette::of(colors), false, 1.0 / p.hair).round_as(p);
    row()
        .key("icon")
        .size(16.0, 16.0)
        .center()
        .radius(p.corner(5.0))
        .fill(q.t.bg)
        .border(p.hair, p.t.card_border)
        .a11y_hidden()
        .child(el().key("accent").size(8.0, 8.0).radius(4.0).fill(q.accent))
}
