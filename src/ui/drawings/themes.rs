//! The installed themes, each in its own colors.

use rune::tok::space;
use rune::{Color, El, col, el, icon, row, text};

use super::choices::{choice_card, removing, returning};
use crate::metrics::{Action, AppearanceThemesRow, Call, Metric, Value, Work};
use crate::pages;
use crate::state::AppState;
use crate::theme::{Paint, Palette, radius, type_};
use crate::ui::icons;
use crate::ui::kit::{
    self, CONTROL, Rest, Ui, grid, note_row, placeholder, prose, rows, segmented, sentence, skeleton, skeleton_line,
};
use crate::ui::page::remark;

// Look

/// How many themes show before "Show all": whole rows, whether there are three beside each other or two.
const THEMES: (usize, usize) = (9, 8);

/// Whether all themes show, or only the light or the dark ones. Among a few, or where all are alike, there is
/// nothing to choose.
pub fn shades(u: &Ui) -> Option<El> {
    const WIDTH: f32 = 163.0;
    const SHADES: [(&str, Option<bool>); 3] = [("All", None), ("Light", Some(false)), ("Dark", Some(true))];
    let s = u.s;
    let useful = if u.reading(Metric::AppearanceThemes) || u.reading(Metric::AppearanceTheme) {
        // As the last time, so that the heading keeps its height.
        s.memory.lists.get(Metric::AppearanceThemes.name()).is_none_or(|room| room.rows > THEMES.0)
    } else {
        let all = s.metrics.table::<AppearanceThemesRow>();
        all.len() > THEMES.0 && all.iter().any(|t| t.dark) && all.iter().any(|t| !t.dark)
    };
    let now = SHADES.iter().find(|(_, dark)| *dark == s.look.dark_themes).map_or("", |(label, _)| label);
    let options = SHADES.map(|(label, _)| crate::metrics::Offered::new(label, label));
    let choose = |s: &mut AppState, label: &str| {
        s.look.dark_themes = SHADES.iter().find(|(own, _)| *own == label).and_then(|(_, dark)| *dark);
    };
    useful.then(|| segmented(u.p, "shades", "Themes to show", &options, now, WIDTH, choose))
}

/// The installed themes as small windows painted in their own colors, the active one first.
pub(super) fn themes(u: &Ui) -> El {
    let (s, p) = (u.s, u.p);
    let few = u.columns(THEMES.0, THEMES.1);
    let mut all = s.metrics.table::<AppearanceThemesRow>();
    let now = s.metrics.text(Metric::AppearanceTheme).unwrap_or_default().to_string();
    if u.reading(Metric::AppearanceThemes) || u.reading(Metric::AppearanceTheme) {
        let blank = |i: usize| {
            col()
                .key(format!("theme-{i}"))
                .padding(6.0)
                .gap(space::S2)
                .radius(p.corner(radius::CARD))
                .border(p.hair, p.t.card_border)
                .child(placeholder(p, el().key("preview").w_full().h(72.0).radius(p.corner(radius::CONTROL))))
                .child(skeleton_line(p, "name", type_::LABEL, 64.0).ml(space::S1).mb(2.0))
        };
        // As many as the last time. Omarchy comes with more than show at first.
        let count = s.memory.lists.get(Metric::AppearanceThemes.name()).map_or(few + 1, |room| room.rows);
        let blanks = grid("themes", u.columns(3, 2), (0..few.min(count.max(1))).map(blank));
        let more = || row().key("more").w_full().justify_center().child(skeleton(p, "reading", 120.0, CONTROL));
        return col().key("themes-block").w_full().gap(space::S3).child(blanks).children((count > few).then(more));
    }
    if all.is_empty() || now.is_empty() {
        let said =
            remark(s.metrics.get(Metric::AppearanceThemes)).or_else(|| remark(s.metrics.get(Metric::AppearanceTheme)));
        return rows(p, vec![note_row(p, "no-themes", &said.unwrap_or("No themes".into()))]);
    }
    // One that was removed while it was in use still colors the desktop. Another can be picked.
    let chosen = all.iter().position(|t| t.slug == now);
    let first = s.look.first_theme.as_ref().and_then(|first| all.iter().position(|t| t.slug == *first));
    let lead = first.or(chosen).unwrap_or(0);
    let first = all.remove(lead);
    let lead = first.slug.clone();
    all.insert(0, first);
    // Not where the choice is gone, as when the last light theme was removed.
    let (kept, what) = match s.look.dark_themes.filter(|dark| all.iter().any(|t| t.dark == *dark)) {
        Some(true) => (Some(true), "dark themes"),
        Some(false) => (Some(false), "light themes"),
        None => (None, "themes"),
    };
    all.retain(|t| kept.is_none_or(|dark| t.dark == dark));
    let count = all.len();
    let shown = if s.long.shown.contains_key("themes") { count } else { few.min(count) };
    let next = all.get(shown).map(|theme| format!("theme-{}", theme.slug));
    all.truncate(shown);
    // How a change went is told on the card that was picked, if it shows.
    let attempt = s.metrics.attempt(Metric::AppearanceTheme);
    let told = attempt.is_some_and(|(tried, _)| all.iter().any(|t| *tried == Value::Text(t.slug.clone())));
    let keys: Vec<_> = all.iter().map(|t| pages::theme_place(&t.slug)).collect();
    let cards = all.into_iter().enumerate().map(|(i, theme)| {
        let work = attempt.filter(|(tried, _)| **tried == Value::Text(theme.slug.clone())).map(|(_, work)| work);
        returning(theme_card(u, theme, &now, &lead, work), &keys, i)
    });
    let mut out = col().key("themes-block").w_full().gap(space::S3);
    if !told && let Some(Work::Failed(reason)) = s.metrics.work(Metric::AppearanceTheme.name()) {
        out = out.child(prose(p, &sentence(reason)).key("outcome").font(type_::HINT).color(p.danger).wrap_anywhere());
    }
    if chosen.is_none() {
        let said = format!("The current theme, {now}, is no longer installed.");
        let hint = text(said).key("gone-theme").font(type_::HINT).color(p.t.text_secondary).wrap_anywhere();
        out = out.child(row().key("gone").w_full().px(space::S1).child(hint.shrink().min_w(0.0)));
    }
    // Arrow keys press the radios they come to. Applying a theme on the way to another is too
    // much, so these are cells, which wait for Space.
    out = out.child(grid("themes", u.columns(3, 2), cards).role("grid").label("Theme").focus_group());
    // Without a next one all of them show.
    out.children((count > few).then(|| {
        let which = next.map_or(Rest::Fewer, Rest::More);
        kit::rest(p, "themes", count, what, which)
    }))
}

/// `lead` is the theme that comes first, and `work` how picking this one is going.
fn theme_card(u: &Ui, theme: AppearanceThemesRow, now: &str, lead: &str, work: Option<&Work>) -> El {
    let p = u.p;
    let q = Paint::new(Palette::of(&theme), false, 1.0 / p.hair).round_as(p);
    let line = |key: &'static str, w: f32, c: Color| el().key(key).size(w, 4.0).radius(2.0).fill(c);
    let side = col()
        .key("side")
        .w(34.0)
        .h_full()
        .fill(q.sidebar)
        .px(7.0)
        .pt(10.0)
        .gap(6.0)
        .child(line("s1", 20.0, q.accent))
        .child(line("s2", 16.0, q.t.control_off))
        .child(line("s3", 18.0, q.t.control_off));
    let main = col()
        .key("main")
        .grow(1.0)
        .padding(10.0)
        .gap(7.0)
        .child(line("m1", 44.0, q.t.text))
        .child(line("m2", 64.0, q.t.text_secondary))
        .child(
            el().key("mcard").w_full().grow(1.0).radius(p.corner(4.0)).fill(q.t.card).border(p.hair, q.t.card_border),
        );
    let preview =
        row().key("preview").w_full().h(72.0).radius(p.corner(radius::CONTROL)).border(p.hair, p.t.card_border);
    let preview = if theme.background.is_some() && theme.foreground.is_some() {
        preview.fill(q.t.bg).clip_rounded(p.corner(radius::CONTROL)).child(side).child(main)
    } else {
        // It doesn't say which colors it has, so none are made up.
        let nothing = icon(&icons::APPEARANCE, 20.0).key("nothing").color(p.t.text_secondary).a11y_hidden();
        preview.fill(p.t.control_track).center().child(nothing)
    };
    let (slug, lead) = (theme.slug.clone(), lead.to_string());
    let (key, on) = (pages::theme_place(&theme.slug), theme.slug == now);
    let removal = Call::new(Action::AppearanceRemoveTheme).with("slug", theme.slug.as_str());
    let work = removing(u, &removal, work);
    // The one in use stays.
    let remove = (theme.own && !on).then(|| ("The theme's folder is moved to the trash.".into(), removal));
    let card = choice_card(u, &key, (&theme.name, remove), on, preview, work, move |s| {
        if s.metrics.text(Metric::AppearanceTheme) != Some(&slug) {
            s.look.first_theme.get_or_insert(lead.clone());
            s.metrics.set(Metric::AppearanceTheme, Value::Text(slug.clone()));
        }
    });
    u.needs_service(&key, card)
}
