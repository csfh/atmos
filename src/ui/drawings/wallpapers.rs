//! The wallpapers of the theme, in small.

use rune::tok::space;
use rune::{El, col, el, icon, row, text};

use super::choices::{choice_card, removing, returning};
use crate::metrics::{Action, AppearanceWallpapersRow, Call, Metric, Value};
use crate::pages::WALLPAPERS;
use crate::theme::{radius, type_};
use crate::ui::icons;
use crate::ui::kit::{
    self, CONTROL, Rest, Ui, grid, note_row, placeholder, prose, rows, safe, sentence, skeleton, skeleton_line,
};
use crate::ui::page::remark;

/// Puts first what was in use and would be cut off behind the others. What is in sight stays where
/// it is when it is chosen.
fn in_sight(all: &mut Vec<AppearanceWallpapersRow>, used: &[&str]) {
    let at = |file: &str| all.iter().position(|w| w.file == file);
    let used: Vec<usize> = used.iter().filter_map(|file| at(file)).collect();
    // Each that goes first may push out another.
    let mut first = Vec::new();
    loop {
        let room = WALLPAPERS.saturating_sub(first.len());
        let cut: Vec<usize> = used.iter().copied().filter(|at| *at >= room).collect();
        if cut.len() == first.len() {
            break;
        }
        first = cut;
    }
    let mut rest: Vec<_> = std::mem::take(all).into_iter().map(Some).collect();
    let first: Vec<_> = first.into_iter().filter_map(|at| rest[at].take()).collect();
    all.extend(first.into_iter().chain(rest.into_iter().flatten()).take(WALLPAPERS));
}

/// The wallpapers of this theme in small.
pub(super) fn wallpapers(u: &Ui) -> El {
    const TABLE: Metric = Metric::AppearanceWallpapers;
    const METRIC: Metric = Metric::AppearanceWallpaper;
    let (s, p) = (u.s, u.p);
    let columns = u.columns(3, 2);
    // As a screen is.
    let screen = || el().key("preview").w_full().aspect_ratio(16.0 / 9.0).radius(p.corner(radius::CONTROL));
    let more = |inner: El| row().key("more").w_full().justify_center().child(inner);
    // Its file may be gone. Another can be picked.
    let missing = (!u.reading(METRIC) && s.metrics.value(METRIC).is_none())
        .then(|| remark(s.metrics.get(METRIC)))
        .flatten()
        .map(|why| {
            let why = text(sentence(&why)).key("why").font(type_::HINT).color(p.t.text_secondary).wrap_anywhere();
            row().key("missing").w_full().px(space::S1).child(why.shrink().min_w(0.0))
        });
    let block = move |cards: El, rest: Option<El>| {
        let hint =
            prose(p, "Includes wallpapers from the theme and your own, which are in `~/.config/omarchy/backgrounds`.")
                .key("hint");
        let hint = hint.font(type_::HINT).color(p.t.text_secondary).wrap_anywhere().shrink().min_w(0.0);
        let hint = row().key("where").w_full().px(space::S1).child(hint);
        col().key("wallpapers-block").w_full().gap(space::S3).children(missing).child(cards).children(rest).child(hint)
    };
    if u.reading(TABLE) || u.reading(METRIC) {
        let blank = |i: usize| {
            let name = skeleton_line(p, "name", type_::LABEL, 64.0).ml(space::S1).mb(2.0);
            let card = col().key(format!("wallpaper-{i}")).padding(6.0).gap(space::S2).radius(p.corner(radius::CARD));
            card.border(p.hair, p.t.card_border).child(placeholder(p, screen())).child(name)
        };
        let count = s.prefs.lists.get(TABLE.name()).map_or(3, |room| room.rows).max(1);
        let blanks = grid("wallpapers", columns, (0..WALLPAPERS.min(count)).map(blank));
        let rest = (count > WALLPAPERS).then(|| more(skeleton(p, "reading", 120.0, CONTROL)));
        return block(blanks, rest);
    }
    let mut all = s.metrics.table::<AppearanceWallpapersRow>();
    let now = s.metrics.text(METRIC).unwrap_or_default();
    if all.is_empty() {
        let said = remark(s.metrics.get(TABLE)).or_else(|| remark(s.metrics.get(METRIC)));
        return rows(p, vec![note_row(p, "no-wallpapers", &said.unwrap_or("No wallpapers".into()))]);
    }
    let count = all.len();
    let card_key = |w: &AppearanceWallpapersRow| format!("wallpaper-{}", safe(&w.file));
    let every: Vec<_> = all.iter().map(card_key).collect();
    if !s.shown.contains_key("wallpapers") && count > WALLPAPERS {
        let mut used: Vec<_> = s.used_wallpapers.iter().map(String::as_str).collect();
        if !used.contains(&now) {
            used.insert(0, now);
            used.truncate(WALLPAPERS);
        }
        in_sight(&mut all, &used);
    }
    let attempt = s.metrics.attempt(METRIC);
    let keys: Vec<_> = all.iter().map(card_key).collect();
    let next = every.into_iter().find(|key| !keys.contains(key));
    let cards = all.into_iter().enumerate().map(|(i, w)| {
        let image = match w.preview.is_empty() {
            true => None,
            false => s.pictures.borrow_mut().of(w.preview.as_ref()),
        };
        let preview = match image {
            Some(image) if image.is_ready() => {
                screen().pixels_fit(image.pixels(), rune::SurfaceFit::Fill).border(p.hair, p.t.card_border)
            }
            // It is in a moment.
            Some(_) => screen().fill(p.t.control_track),
            None => screen()
                .fill(p.t.control_track)
                .center()
                .child(icon(&icons::APPEARANCE, 20.0).key("nothing").color(p.t.text_secondary).a11y_hidden()),
        };
        let work = attempt.filter(|(tried, _)| **tried == Value::Text(w.file.clone())).map(|(_, work)| work);
        let (key, on) = (&keys[i], w.file == now);
        let removal = Call::new(Action::AppearanceRemoveWallpaper).with("file", w.file.as_str());
        let work = removing(u, &removal, work);
        let next = if on { ", and another wallpaper is shown" } else { "" };
        let after = format!("The file is moved to the trash{next}.");
        let remove = w.own.then_some((after, removal));
        let card = choice_card(u, key, (&w.name, remove), on, preview, work, move |s| {
            if s.metrics.text(METRIC) != Some(&w.file) {
                s.metrics.set(METRIC, Value::Text(w.file.clone()));
            }
        });
        returning(u.needs_service(key, card), &keys, i)
    });
    let cards = grid("wallpapers", columns, cards).role("grid").label("Wallpaper").focus_group();
    let rest = (count > WALLPAPERS).then(|| {
        let which = next.map_or(Rest::Fewer, Rest::More);
        kit::rest(p, "wallpapers", count, "wallpapers", which)
    });
    block(cards, rest)
}

/// The wallpaper in use, in small, once there is something to see.
pub(super) fn wallpaper(u: &Ui) -> Option<rune::Image> {
    let now = u.s.metrics.text(Metric::AppearanceWallpaper)?;
    let all = u.s.metrics.table::<AppearanceWallpapersRow>();
    let used = all.iter().find(|w| w.file == now && !w.preview.is_empty())?;
    u.s.pictures.borrow_mut().of(used.preview.as_ref()).filter(rune::Image::is_ready)
}
