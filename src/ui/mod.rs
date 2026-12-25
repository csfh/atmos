pub mod across;
pub(crate) mod charts;
pub mod crumbs;
mod drawings;
pub mod icons;
pub mod kit;
mod overlay;
pub mod page;
pub mod service;

use std::cell::RefCell;
use std::f32::consts::PI;
use std::time::{SystemTime, UNIX_EPOCH};

use rune::tok::space;
use rune::{
    Color, Curve, Cx, El, Key, KeyEvent, Mods, Phase, PointerButton, PointerEvent, ScrollSpec, Side, Spring, Tx, col,
    el, icon, row, text, text_input,
};

use crate::hub::{Hub, NavGroup};
use crate::metrics::Metric;
use crate::pages::{self, Found, Look};
use crate::prefs::Prefs;
use crate::state::{AppState, Landing, Overlay, Pages, Ringed, page_key};
use crate::theme::{Paint, Palette, radius, type_};
use kit::{Pressed, Ringed as _, TIP_DELAY, Ui, pointable, star, tipped, tipped_with, told_whole};

const SIDEBAR: f32 = 212.0;
const RAIL: f32 = 56.0;
/// The sidebar while it is open over the page. It takes no room from that, so what is found can say more. The
/// page is still to be seen in the narrowest window.
const OVER: f32 = 320.0;
/// What a search result has beside its words: its icon and the space around both.
const BESIDE_FOUND: f32 = 4.0 * space::S2 + 16.0 + 10.0;
const BAR: f32 = 46.0;
/// Below this width the sidebar folds to icons, so a half-tiled window keeps its page readable.
const FOLD: f32 = 760.0;
/// What a page needs to be laid out well. A window that is narrower scrolls sideways.
const LEAST: (f32, f32) = (560.0, 300.0);

/// How wide this page is in a window of this width, whose sidebar is `folded` or not, with lines as thick as `hair`. It is worked out rather
/// than measured: Rune builds a view again only twice for what it measures, so when the text size, the
/// sidebar and the page each waited for the one before, the page kept what suited the last size.
pub fn page_width(hub: Hub, window: f32, folded: bool, hair: f32) -> f32 {
    let sidebar = if folded || window < FOLD { RAIL } else { SIDEBAR };
    let room = window.max(LEAST.0) - sidebar - hair - 2.0 * space::S6;
    // Lines of text are read best when they aren't long. Charts are looked at beside each other.
    if hub == Hub::Monitor && room >= charts::PAIRED { room.min(page::WIDE) } else { room.min(page::PAGE) }
}

pub fn view(s: &AppState, cx: &mut Cx<AppState>) -> El {
    cx.reduced_motion(s.metrics.flag(Metric::AccessibilityReduceMotion) == Some(true));
    let high = s.metrics.flag(Metric::AccessibilityHighContrast) == Some(true);
    let room = cx.layout_with("atmos", |[_, _, w, h]| (w, h));
    // As large as asked for, as long as that leaves a page enough room.
    let fits = room.map_or(1.0, |(w, h)| (w / LEAST.0).min(h / LEAST.1).max(1.0));
    let zoom = s.zoom().min(fits);
    let mut p = Paint::new(s.palette(), high, cx.env().scale * zoom).rounded(s.rounding());
    p.ringed = match (&s.ringed, &s.overlay) {
        // What a dialog or a menu was opened with gets the focus back from it. Meanwhile a dialog that only
        // asks has it on its first button, and fields and options show that by themselves.
        (Some(_), Some(Overlay::Menu(_))) => None,
        (Some(_), Some(Overlay::Dialog(dialog))) => dialog.fields.is_empty().then(|| kit::named(overlay::CANCEL)),
        (Some(Ringed::Control(key)), _) => Some(kit::named(key)),
        (Some(Ringed::In(row, _)), _) => {
            let shown = |key: &str| cx.layout_with(key, |_| ()).is_some();
            first_control(s, row, shown).map(|key| kit::named(&key))
        }
        (None, _) => None,
    };
    // Searching needs the full sidebar. Where it is folded it opens over the page for as long as it
    // is in use: beside the page it would leave it no room, and lay it out again.
    let searching = s.search_open || !s.search_query.is_empty();
    let width = room.map_or(f32::MAX, |(w, _)| w / zoom);
    s.roomy.set(width >= FOLD);
    // How much of it is out of sight.
    let hidden = room.map_or(0.0, |_| (LEAST.0 - width).max(0.0));
    let folded = width < FOLD || s.prefs.folded;
    let over = folded && searching;
    let u = Ui {
        s,
        p,
        cx,
        zoom,
        page: page_width(s.active_hub, width, folded, p.hair),
        layer: RefCell::default(),
        top: RefCell::default(),
        lines: RefCell::default(),
    };

    s.pictures.borrow_mut().turn_to(s.active_hub);
    let page = page::page(&u);
    if let Some(Overlay::Dialog(dialog)) = &s.overlay {
        overlay::dialog(&u, dialog);
    }
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_millis() as f64;
    // A page that is opened is there at once, with its path above it, and not part by part.
    let opens = s.titled.is_some_and(|last| last != s.active_hub);
    let content = col().key("content");
    let content = if opens { content.instant_changes() } else { content };
    let content = content
        .h_full()
        .child(titlebar(&u))
        .child(hairline(p, "titlebar-edge"))
        .child(overlay::gone(&u))
        .child(
            col()
                .key("page-area")
                .grow(1.0)
                .min_h(0.0)
                .w_full()
                .children(landing(&u))
                .child(page)
                .children(overlay::toasts(&u, hidden)),
        )
        .child(overlay::trials(&u, now, hidden));
    let beside = if folded { RAIL } else { SIDEBAR } + p.hair;
    let window = row()
        .key("window-row")
        .w_full()
        .h_full()
        .child(if over {
            el().key("sidebar-place").w(RAIL).h_full().fill(p.sidebar).a11y_hidden()
        } else {
            sidebar(&u, if folded { RAIL } else { SIDEBAR })
        })
        .child(el().key("sidebar-edge").w(p.hair).h_full().fill(p.t.separator).a11y_hidden())
        .child(s.across.holds(content, beside, (hidden > 0.0).then_some(LEAST.0 - beside)));
    let opened = over.then(|| {
        let away = kit::scrim("search-scrim", Color::TRANSPARENT).on_press(AppState::clear_search);
        let bar = sidebar(&u, OVER.min(width.max(SIDEBAR))).absolute(0.0, 0.0).border(p.hair, p.t.separator);
        [away, bar.shadow(4.0, 24.0, Color::BLACK.alpha(if p.dark { 0.4 } else { 0.16 }))]
    });
    let point = kit::context_menu(&u);
    let zoomed = el()
        .key("atmos-window")
        .child(window)
        .children((hidden > 0.0).then(|| s.across.bar(p)))
        .children(opened.into_iter().flatten())
        .children(u.layer.into_inner())
        .children(point)
        .children(u.top.into_inner())
        .children(fetch(s));
    // A window that changes its size is at once as it is then. Faded, the sidebar and the folded one would
    // be seen through each other.
    s.room.set(room);
    let resized = s.room_before.is_some_and(|before| Some(before) != room);
    let zoomed = if resized { zoomed.instant_changes() } else { zoomed };
    // Laid out in a window as much smaller as everything is then drawn larger, about the middle.
    let zoomed = match room {
        Some((w, h)) if zoom != 1.0 => {
            let (inner_w, inner_h) = (w / zoom, h / zoom);
            zoomed
                .size(inner_w, inner_h)
                .absolute((w - inner_w) / 2.0, (h - inner_h) / 2.0)
                .scale(zoom)
                .scale_motion(Curve::Instant)
        }
        _ => zoomed.w_full().h_full(),
    };
    let root = el().key("atmos");
    // The pointer takes over from the keyboard, as in menus.
    let taken_over = |s: &mut AppState, at: PointerEvent, _: &mut Tx| {
        s.stir((at.window_x, at.window_y));
        s.ringed = None;
        s.toasts_reached = false;
        s.reached = None;
        s.hold_rows();
        s.close_reading();
    };
    let root = if s.by_keys || s.toasts_reached || s.reached.is_some() || s.ringed.is_some() {
        root.on_pointer_move_local(taken_over)
    } else {
        root.on_pointer_move_local(|s: &mut AppState, at: PointerEvent, tx: &mut Tx| {
            let first = s.stirred.get().is_none();
            if s.stir((at.window_x, at.window_y)) && first {
                s.hold_rows();
            }
            // Nothing looks different for it.
            tx.live_only();
        })
    };
    root.role("window")
        .on_key(note_tab)
        .on_key_up(move |s: &mut AppState, ev: &KeyEvent, tx: &mut Tx| {
            // The keyboard has gone on to the page, which must not stay covered.
            let left = |key: &str| !(key == "search" || key == "clear" || key.starts_with("nav-"));
            if over && ev.key == Key::Tab && tx.focused().is_some_and(left) {
                s.clear_search();
            }
            note_arrival(s, ev, tx)
        })
        // The buttons at the side of a mouse.
        .pointer_buttons([PointerButton::Back, PointerButton::Forward])
        .on_drag(|s: &mut AppState, drag, tx| {
            if drag.phase == Phase::Down {
                match tx.button() {
                    PointerButton::Back => s.go_back(false),
                    PointerButton::Forward => s.go_back(true),
                    _ => {}
                }
            }
        })
        .fill(p.t.bg)
        .w_full()
        .h_full()
        // Much of what the pages start goes on in a terminal, and has changed things by now.
        .on_window_focus(|s: &mut AppState, here, _| {
            s.away = !here;
            if here {
                s.metrics.refresh();
            } else {
                s.settle_nudge();
            }
        })
        .child(zoomed)
}

fn hairline(p: Paint, key: &str) -> El {
    el().key(key).h(p.hair).w_full().fill(p.t.separator).a11y_hidden()
}

fn titlebar(u: &Ui) -> El {
    let s = u.s;
    let hub = s.active_hub;
    // The star shows it, but the focus is elsewhere.
    let starred = match (s.starred, s.prefs.is_favorite(hub)) {
        (false, _) => s.told_added.as_str(),
        (true, true) => "Added to Favorites",
        (true, false) => "Removed from Favorites",
    };
    row()
        .key("titlebar")
        .h(BAR)
        .w_full()
        .px(space::S3)
        .center_y()
        .justify_between()
        .window_drag()
        .child(
            row()
                .key("way")
                .center_y()
                .children(s.roomy.get().then(|| fold(u)))
                .child(way(u, false))
                .child(way(u, true))
                .child(el().key("gap").w(2.0))
                .child(crumbs::breadcrumb(u)),
        )
        // What is always there is last, so that it stays where it is from page to page. Some have no star.
        .child(
            row()
                .key("tools")
                .gap(space::S2)
                .center_y()
                .children(changes(u))
                .children(Prefs::can_be_favorite(hub).then(|| star(u, hub, "favorite", None)))
                .child(service::status(u))
                .child(kit::heard(starred.into())),
        )
}

/// A button that has nothing left to do for now. If it was just pressed the keyboard stays on it, rather
/// than start over at the top of the window. Else Tab goes past it.
fn spent(u: &Ui, key: &str, button: El) -> El {
    // The other way around it would never have the focus.
    button.disabled(true).focusable(u.s.focused.as_deref() == Some(key)).ringed(u.p, key)
}

/// The button that folds the sidebar to icons, and opens it again.
fn fold(u: &Ui) -> El {
    const KEY: &str = "fold-sidebar";
    let folded = u.s.prefs.folded;
    let word = if folded { "Expand the sidebar" } else { "Collapse the sidebar" };
    let button =
        kit::icon_button(u.p, KEY, &icons::SIDEBAR, word, 28.0).expanded(!folded).pressed_tx(|s: &mut AppState, tx| {
            // The names and the icons alone would be seen through each other.
            tx.instant();
            s.fold_sidebar(false);
            s.note_focus(Some(KEY));
        });
    tipped_with(u, button, KEY, word, "Ctrl + B", (Side::Bottom, TIP_DELAY))
}

/// The button that goes back, or `on` again. It keeps its place while there is nowhere to go.
fn way(u: &Ui, on: bool) -> El {
    let p = u.p;
    let (key, word, to) = if on { ("forward", "Forward", &u.s.ahead) } else { ("back", "Back", &u.s.behind) };
    let glyph = |c: Color| icon(&icons::CHEVRON, 18.0).key("icon").icon_rotation(if on { 0.0 } else { PI }).color(c);
    let button = row().key(key).size(28.0, 28.0).center().radius(p.corner(radius::CONTROL)).role("button");
    let Some(visit) = to.last() else {
        return spent(u, key, button.label(word)).child(glyph(p.text_tertiary).opacity(0.5));
    };
    let said = format!("{word} to {}", visit.hub.label());
    let button = button
        .label(said.clone())
        .focusable(true)
        .ringed(p, key)
        .hover(p.t.hover)
        .press(p.t.press)
        .pressed(move |s: &mut AppState| {
            s.go_back(on);
            s.note_focus(Some(key));
        })
        .child(glyph(p.t.text_secondary).group_color(p.t.text));
    let shortcut = if on { "Alt + Right" } else { "Alt + Left" };
    tipped_with(u, button, key, &said, shortcut, (Side::Bottom, TIP_DELAY))
}

fn sidebar(u: &Ui, width: f32) -> El {
    let (s, p) = (u.s, u.p);
    let (folded, room) = (width <= RAIL, width - BESIDE_FOUND);
    let mut list = col().key("nav").w_full().px(space::S2).pt(space::S2).pb(space::S3);
    let listed = !s.searching() || folded;
    let list_at = u.cx.layout_with("nav-scroll", |[_, y, _, h]| (y, h));
    s.pages_room.set(list_at.map(|(_, h)| h));
    let open = u.cx.layout_with(&format!("nav-{}", s.active_hub.slug()), |[_, y, _, h]| (y, y + h));
    s.page_row.set(list_at.zip(open).map(|((top, _), (from, to))| (from - top, to - top)));
    s.pages_shown.set(listed.then_some(if folded { Pages::Folded } else { Pages::Named }));
    if listed {
        // Tab comes to the open page alone, and goes on from there. The arrows open the others.
        list = list.role("tablist").label("Pages").focus_group().gap(if folded { space::S2 } else { 14.0 });
        for &group in NavGroup::ALL {
            let mut items =
                col().key(format!("nav-group-{}", group.label())).role("group").label(group.label()).w_full().gap(1.0);
            if folded {
                if group != NavGroup::Overview {
                    items = items.child(hairline(p, "edge").mb(space::S2));
                }
            } else {
                items = items.child(group_label(p, group.label()).a11y_hidden());
            }
            list = list.child(
                items.children(Hub::in_group(group).map(|hub| nav_item(u, hub, s.active_hub == hub, (folded, room)))),
            );
        }
    } else {
        let found = s.found();
        if found.is_empty() {
            let (none, keys) = s.nothing_found();
            let why = if keys { format!("{none}.") } else { format!("{none}. Try another word.") };
            let packages = kit::button(p, "search-packages", "Search packages", kit::Weight::Plain, true)
                .pressed(AppState::search_packages);
            let again = kit::button(p, "search-again", "Clear search", kit::Weight::Quiet, true).pressed(clear_search);
            let words =
                kit::empty(p, &icons::SEARCH, "No results", &why, width - 4.0 * space::S2 - p.hair).a11y_hidden();
            // What there is on this machine is only now being read, and mostly there in a moment.
            let reading = pages::THINGS.iter().any(|table| u.reading(*table));
            let words = words.enter_delay(if reading { 0.4 } else { 0.0 });
            list = list.child(
                col()
                    .key("no-match")
                    .w_full()
                    .items_center()
                    .px(space::S2)
                    .py(space::S6)
                    .gap(space::S3)
                    .child(words)
                    .child(
                        col()
                            .key("ways")
                            .items_center()
                            .gap(space::S1)
                            .children((!keys).then_some(packages))
                            .child(again),
                    ),
            );
        }
        let highlighted = s.highlighted(&found);
        let many = found.iter().filter(|found| found.key.is_some() && found.thing.is_none()).count() == pages::MOST;
        // Only heard: whoever sees the list needs no count.
        let said = match found.iter().filter(|found| !found.is_all()).count() {
            0 => s.nothing_found().0,
            1 => "1 result".into(),
            n if many => format!("The {n} best matches"),
            n => format!("{n} results"),
        };
        let said = kit::heard(said);
        let (mut on_pages, mut on_settings) = (Vec::new(), Vec::new());
        let (mut on_things, mut on_keys, mut on_services) = (Vec::new(), Vec::new(), Vec::new());
        // The groups stand in the order of what was found, as the arrow keys go by that.
        let mut order = Vec::new();
        for (i, found) in found.into_iter().enumerate() {
            let (row, on, page) = (found.row(), i == highlighted, found.key.is_none());
            let (thing, keys, service) = (found.thing.is_some(), found.is_shortcut(), found.is_service());
            let item = if page { nav_item(u, found.hub, false, (false, room)) } else { found_item(u, found, room) };
            // The keyboard stays in the search field. The arrows and the pointer move one highlight.
            let item = item
                .role("option")
                .focusable(false)
                .focus_selected(on)
                .fill(if on { p.selected } else { Color::TRANSPARENT })
                .hover(Color::TRANSPARENT);
            let (name, into) = match () {
                () if page => ("Pages", &mut on_pages),
                () if keys => ("Keyboard shortcuts", &mut on_keys),
                () if service => ("Services", &mut on_services),
                () if thing => ("On this machine", &mut on_things),
                () => ("Settings", &mut on_settings),
            };
            if !order.contains(&name) {
                order.push(name);
            }
            into.push(pointable(item, |s| &mut s.found_row, row));
        }
        let group = |name: &str, rows: Vec<El>| {
            let heading = group_label(p, name).a11y_hidden();
            let group = col().key(format!("found {name}")).role("group").label(name).w_full().gap(1.0);
            let at = order.iter().position(|of| *of == name);
            at.map(|at| (at, group.child(heading).children(rows)))
        };
        let mut groups = [
            group("Pages", on_pages),
            group("Settings", on_settings),
            group("On this machine", on_things),
            group("Keyboard shortcuts", on_keys),
            group("Services", on_services),
        ];
        groups.sort_by_key(|group| group.as_ref().map(|(at, _)| *at));
        list = list
            .role("listbox")
            .label("Search results")
            .gap(14.0)
            .children(groups.into_iter().flatten().map(|(_, group)| group));
        if many {
            let more = format!("These are the {} best matches. Type more to narrow them down.", pages::MOST);
            list = list.child(
                text(more)
                    .key("many")
                    .font(type_::CAPTION)
                    .color(p.t.text_secondary)
                    .mx(space::S2)
                    .wrap()
                    .a11y_hidden(),
            );
        }
        list = list.child(said);
    }

    let mut bar = col().key("sidebar").w(width).h_full().fill(p.sidebar);
    if folded {
        bar = bar.child(
            row().key("search-row").h(BAR).w_full().px(space::S2).center_y().child(
                tipped_with(
                    u,
                    rail_button(p, "search-open", "Search settings", false),
                    "search-open",
                    "Search settings",
                    "/",
                    (Side::Right, 0.0),
                )
                .pressed(AppState::open_search)
                .child(icon(&icons::SEARCH, 18.0).key("icon").color(p.t.text_secondary).group_color(p.t.text)),
            ),
        );
    } else {
        bar = bar.child(search_field(u));
    }
    bar.child(
        col()
            .key("nav-scroll")
            .grow(1.0)
            .min_h(0.0)
            .w_full()
            .scroll(ScrollSpec { stick_bottom: false })
            .scroll_edge_fade(18.0)
            .scroll_margin(space::S6)
            .on_scroll_offset({
                let scrolled = s.pages_scrolled.clone();
                move |at| scrolled.set([at.offset[1], at.max[1]])
            })
            .child(list),
    )
}

fn group_label(p: Paint, name: &str) -> El {
    text(name).key("group-label").font(type_::CAPTION).color(p.text_tertiary).ml(space::S2).mb(space::S1)
}

fn search_field(u: &Ui) -> El {
    let (s, p) = (u.s, u.p);
    let changed = |s: &mut AppState, tx: &mut Tx| {
        kit::no_blank(&mut s.search);
        let had = std::mem::replace(&mut s.search_query, s.search.text.clone());
        // With a space after a word it finds the same.
        if had.trim() == s.search_query.trim() {
            return;
        }
        s.found_row = None;
        tx.scroll_to_y("nav-scroll", 0.0);
    };
    let editing = kit::Editing::new("search", |s| &mut s.search, changed);
    let keys = |s: &mut AppState, ev: &KeyEvent, tx: &mut Tx| match ev.key {
        _ if ev.mods.cmd || ev.mods.ctrl => false,
        Key::Down => step(s, 1, tx),
        Key::Up => step(s, -1, tx),
        Key::PageDown => step(s, PAGE, tx),
        Key::PageUp => step(s, -PAGE, tx),
        Key::Escape => {
            s.clear_search();
            tx.blur();
            tx.instant();
            true
        }
        _ => false,
    };
    let mut input = text_input(&s.search, type_::BODY.lh(20.0))
        .key("search")
        .label("Search settings")
        .single_line()
        .grow(1.0)
        .min_w(0.0)
        .color(p.t.text)
        .placeholder("Search", p.t.text_secondary)
        .caret(p.accent, p.accent.alpha(0.3))
        .on_edit(|s: &mut AppState| &mut s.search)
        .on_submit(|s: &mut AppState, tx| {
            let found = s.found();
            if s.searching() {
                // With nothing to open, what was typed stays to be put right.
                let Some(chosen) = found.get(s.highlighted(&found)) else { return };
                if chosen.is_all() {
                    // The focus goes to the search of that list.
                    s.go(chosen);
                    return tx.instant();
                }
                to_top(s, chosen.key.is_none().then_some(chosen.hub), tx);
                // This clears the search.
                s.go(chosen);
                s.arriving = true;
                s.landing = Some(Landing::on(chosen));
            } else {
                s.clear_search();
            }
            if s.landing.is_none() {
                tx.blur();
            }
            tx.instant();
        });
    let found = if s.searching() { s.found() } else { Vec::new() };
    let on = found.get(s.highlighted(&found));
    if let Some(on) = on {
        input = input.active_descendant(on.row());
    }
    let input = editing.input(s, input, keys);
    // Hands the focus to what is opened, see `landing`.
    let handover = || el().key("handover").absolute(0.0, 0.0).a11y_hidden().focus_return(LANDING);
    let mut field = kit::find_box(p, "search-box", Some(&s.search), input, None, clear_search)
        .children(s.searching().then(handover));
    if !s.search.focused && s.search_query.is_empty() {
        field = field.child(kit::key_cap(p, "/", "").a11y_hidden());
    }
    let field = editing.menu(u, Some(&s.search), field);
    row().key("search-row").h(BAR).w_full().px(space::S2).center_y().child(field)
}

/// Takes the focus from wherever it is, for [`landing`] to have it once this goes, with the next frame. Nothing was
/// pressed in this window that could hand it on.
fn fetch(s: &AppState) -> Option<El> {
    let taker = || el().key("fetcher").size(1.0, 1.0).focusable(true).no_focus_ring();
    let fetch = || el().key("fetch").absolute(0.0, 0.0).transition(rune::Transition::none()).focus_return(LANDING);
    s.fetching.then(|| fetch().modal(true, |_: &mut AppState| ()).child(taker()))
}

/// Has the focus of what opened the page, until that goes on: to what it was opened for, as soon as that
/// has been read, or else with Tab to the first thing on the page. Rune hands the focus on when an
/// element goes, from the inside out: what has nothing to press leaves it at the start.
fn landing(u: &Ui) -> Option<El> {
    let spot = |key| el().key(key).absolute(0.0, 0.0).size(1.0, 1.0).focus_return(LANDING);
    let holds = |spot: El| spot.focusable(true).no_focus_ring();
    Some(match u.s.landing.as_ref()? {
        Landing::Start => spot("start").child(holds(spot(LANDING)).role("group").label(u.s.active_hub.label())),
        Landing::At(key, _) => {
            spot(LANDING).child(holds(spot(ARRIVING)).role("status").label("Loading").focus_return(key))
        }
    })
}

/// The control that Rune gives the focus of a row to, if it is one that can be told from its key. The
/// row itself is among them where that is what is pressed.
pub fn first_control(s: &AppState, row: &str, shown: impl Fn(&str) -> bool) -> Option<String> {
    let chosen =
        Metric::from_name(row).and_then(|metric| s.metrics.text(metric)).map(|now| format!("-{}", kit::safe(now)));
    let ends = ["-slider", "-trigger", " open", " count", " button", " button 0", " copy"].map(String::from);
    ends.into_iter().chain(chosen).chain([String::new()]).map(|end| format!("{row}{end}")).find(|key| shown(key))
}

/// What has the focus, if that is something to press or to type in.
fn focused(tx: &Tx) -> Option<&str> {
    tx.focused().filter(|&key| key != LANDING && key != ARRIVING)
}

/// Goes back to the top of a page that is chosen while it is open.
fn to_top(s: &AppState, page: Option<Hub>, tx: &mut Tx) {
    if page == Some(s.active_hub) {
        tx.scroll_to_y(page_key(s.active_hub), 0.0);
    }
}

/// Empties the search, to type another.
fn clear_search(s: &mut AppState) {
    s.clear_search();
    s.open_search();
}

/// The key of `landing`, and of what is in it while the page is read.
pub const LANDING: &str = "landing";
const ARRIVING: &str = "arriving";

/// How many rows Page Up and Page Down pass.
const PAGE: isize = 9;

/// Moves through what the sidebar lists: the highlight through the results of a search, or else
/// from page to page.
fn step(s: &mut AppState, by: isize, tx: &mut Tx) -> bool {
    tx.instant();
    if s.searching() {
        let found = s.found();
        let to = s.highlighted(&found).saturating_add_signed(by).min(found.len().saturating_sub(1));
        if let Some(found) = found.get(to) {
            tx.scroll_into_view_in("nav-scroll", found.row());
            s.found_row = Some(found.row());
        }
        return true;
    }
    // From the last to the first, as the arrows do in the sidebar.
    let at = Hub::ALL.iter().position(|&hub| hub == s.active_hub).unwrap_or(0) as isize;
    s.walk(Hub::ALL[(at + by).rem_euclid(Hub::ALL.len() as isize) as usize]);
    true
}

/// Nothing is seen at the start of a page, so Tab must not come by there once the focus is elsewhere.
fn leave_start(s: &mut AppState, there: bool) {
    s.landing.take_if(|landing| *landing == Landing::Start && !there);
}

/// Tab moves the focus, and only says from where. It is heard here before it does.
fn note_tab(s: &mut AppState, ev: &KeyEvent, tx: &mut Tx) -> bool {
    if ev.key == Key::Tab {
        leave_start(s, tx.focused() == Some(LANDING));
        s.tip = None;
        s.moving = true;
        s.select_fields();
        s.note_focus(tx.focused());
    }
    false
}

/// Shows the tooltip of what the keys have just moved the focus to. That is known once they are
/// released. Held down, they pass by a lot that nobody needs to be told about.
fn note_arrival(s: &mut AppState, ev: &KeyEvent, tx: &mut Tx) -> bool {
    if ev.key == Key::Tab {
        leave_start(s, tx.focused() == Some(LANDING));
    }
    if ev.key == Key::Enter && std::mem::take(&mut s.arriving) {
        // To Rune, Return isn't a key that moves the focus, but here it has.
        s.ringed = focused(tx).map(|key| Ringed::Control(key.into()));
        s.hasty = tx.focused() == Some(ARRIVING);
        return s.ringed.is_some();
    }
    let elsewhere = |ringed: &mut Ringed| match ringed {
        Ringed::Control(key) => tx.focused() != Some(key.as_str()),
        Ringed::In(row, _) => !tx.focused().is_some_and(|key| key.starts_with(row.as_str())),
    };
    let ringed = s.ringed.take_if(elsewhere).is_some();
    if ev.key == Key::Tab {
        s.toasts_reached = tx.focused().is_some_and(|key| key.starts_with("toast-"));
        // From a dialog or a menu it goes back to where it was.
        if s.overlay.is_none() {
            s.reach(tx.focused());
        }
    }
    let arrows = matches!(ev.key, Key::Left | Key::Right | Key::Up | Key::Down) && s.tip.is_some();
    let Some(key) = tx.focused().filter(|_| ev.key == Key::Tab || arrows) else { return ringed };
    s.tip = Some(key.into());
    // Or else it isn't drawn.
    true
}

/// Scrolls the page with the keys that do so in a browser. Rune does it from a control in the page,
/// but a page that was just opened has the focus nowhere, or in the sidebar.
fn scroll(s: &AppState, ev: &KeyEvent, tx: &mut Tx) -> bool {
    let page = page_key(s.active_hub);
    let plain = Mods { shift: false, ..ev.mods } == Mods::default();
    if !plain || s.overlay.is_some() {
        return false;
    }
    // In the sidebar it opens a page, unless that is open.
    let nothing_to_open = focused(tx).is_none_or(|key| key.strip_prefix("nav-") == Some(s.active_hub.slug()));
    match &ev.key {
        Key::PageDown => turn_page(s, 1.0, tx),
        Key::PageUp => turn_page(s, -1.0, tx),
        Key::Text(t) if t == " " && nothing_to_open => turn_page(s, if ev.mods.shift { -1.0 } else { 1.0 }, tx),
        Key::Home => tx.scroll_to_y(page, 0.0),
        Key::End => tx.scroll_to_bottom(page),
        _ => return false,
    }
    true
}

/// Scrolls by nearly what shows of the page, so that a row that was cut off at the one end is whole at the other,
/// also below the headings of a list that stay there. Rune would leave a tenth, which in a low window is less.
fn turn_page(s: &AppState, by: f32, tx: &mut Tx) {
    let ([at, most], shows) = (s.scrolled.get(), s.page_height.get());
    let far = (shows - kit::LOW_ROW - kit::TALL_ROW).max(shows / 2.0);
    tx.scroll_to_instant(page_key(s.active_hub), 0.0, (at + by * far).clamp(0.0, most.max(0.0)));
}

/// Scrolls the page a little with an arrow, wherever in it the focus is. Pressed again before it is there, it
/// goes on from where it was going.
fn nudge(s: &mut AppState, ev: &KeyEvent, tx: &mut Tx) -> bool {
    /// About a row of settings.
    const STEP: f32 = 60.0;
    if s.overlay.is_some() {
        return false;
    }
    let [at, most] = s.scrolled.get();
    let under_way = |&(from, to): &(f32, f32)| from.min(to) < at && at < from.max(to);
    let from = s.gliding.filter(under_way).map_or(at, |(_, to)| to);
    let to = (from + if ev.key == Key::Down { STEP } else { -STEP }).clamp(0.0, most.max(0.0));
    s.gliding = Some((at, to));
    tx.scroll_to_with(page_key(s.active_hub), 0.0, to, Spring::new(0.18, 0.0));
    true
}

/// Window shortcuts, the ones the Keybindings hub lists.
pub fn on_key(s: &mut AppState, ev: &KeyEvent, tx: &mut Tx) -> bool {
    note_tab(s, ev, tx);
    let focused = focused(tx);
    let in_page = focused.is_some_and(|key| !key.contains("nav-"));
    // In the sidebar and in a search, arrows walk the list. Whoever is anywhere else reads the page.
    let in_list = !in_page && (focused.is_some() || s.searching());
    // On the page, Space presses what has the focus.
    if (!in_page || matches!(ev.key, Key::PageDown | Key::PageUp)) && scroll(s, ev, tx) {
        return true;
    }
    let plain = ev.mods == Mods::default();
    match &ev.key {
        Key::Text(t) if t == "/" => s.open_search(),
        Key::Command('f') => s.search_list(None),
        Key::Escape if s.search_open || !s.search_query.is_empty() => s.clear_search(),
        Key::Escape if s.tip.is_some() => s.tip = None,
        Key::Command('/') => s.go(&Found::own_shortcuts()),
        Key::Command('d') => return s.star_page(tx.key_repeat()),
        Key::Command('b') => {
            tx.instant();
            return s.fold_sidebar(tx.key_repeat());
        }
        Key::Left | Key::Right if ev.mods.alt => s.go_back(ev.key == Key::Right),
        Key::Command('j') => return step(s, 1, tx),
        Key::Command('k') => return step(s, -1, tx),
        // There is little time to get to the bar that asks, which is last on the page.
        Key::Enter if ev.mods.ctrl || ev.mods.cmd => return s.answer_trial(true, tx.key_repeat()),
        Key::Command('z') if ev.mods.shift => return s.take_back(true, tx.key_repeat()),
        Key::Command('z') => return s.answer_trial(false, tx.key_repeat()) || s.take_back(false, tx.key_repeat()),
        Key::Down if in_list && plain => return step(s, 1, tx),
        Key::Up if in_list && plain => return step(s, -1, tx),
        Key::Down | Key::Up if plain => return nudge(s, ev, tx),
        _ => return false,
    }
    // Whoever works from the keyboard doesn't wait for anything to move.
    tx.instant();
    true
}

/// Names a button of the folded sidebar beside it: below, the name would cover the next one.
fn named(u: &Ui, button: El, key: &str, name: &str) -> El {
    tipped(u, button, key, name, (Side::Right, 0.0))
}

/// A sidebar row with only an icon.
fn rail_button(p: Paint, key: &str, label: &str, active: bool) -> El {
    let button = row()
        .key(key)
        .h(34.0)
        .w_full()
        .center()
        .radius(p.corner(radius::CONTROL))
        .role("button")
        .label(label)
        .focusable(true)
        .ringed(p, key)
        .press(p.t.press);
    if active { button.fill(p.selected) } else { button.hover(p.t.hover) }
}

/// How many things need attention, beside the name of the page that lists them.
fn trouble_count(p: Paint, troubles: usize) -> El {
    text(troubles.to_string()).key("count").font(type_::CAPTION).color(p.danger).a11y_hidden()
}

fn nav_item(u: &Ui, hub: Hub, active: bool, (folded, room): (bool, f32)) -> El {
    let (p, key) = (u.p, format!("nav-{}", hub.slug()));
    let item = kit::starred_page(u, &key, hub, rail_button(p, &key, hub.label(), active));
    let item = if active { item.fill(p.selected) } else { item };
    let mut item = item
        .role("tab")
        .focus_selected(active)
        .on_hover(move |s: &mut AppState| s.near = vec![hub])
        .on_press_tx(move |s: &mut AppState, tx: &mut Tx| {
            // The group presses what the arrows come to.
            if std::mem::take(&mut s.stepping) {
                s.walk(hub);
                tx.instant();
            } else {
                to_top(s, Some(hub), tx);
                s.open(hub);
                s.clear_search();
            }
        })
        .on_key(move |s: &mut AppState, ev: &KeyEvent, tx: &mut Tx| match ev.key {
            Key::Enter if ev.mods == Mods::default() => {
                s.open(hub);
                s.clear_search();
                true
            }
            // The group would take these for arrows alone.
            Key::Left | Key::Right if ev.mods.alt => on_key(s, ev, tx),
            Key::Text(ref t) if t == " " => scroll(s, ev, tx),
            _ => {
                s.stepping = matches!(ev.key, Key::Left | Key::Right | Key::Up | Key::Down | Key::Home | Key::End)
                    && !ev.mods.shift;
                false
            }
        })
        .child(
            icon(icons::hub(hub), if folded { 18.0 } else { 16.0 })
                .key("icon")
                .color(if active { p.accent_text } else { p.t.text_secondary })
                .group_color(if active { p.accent_text } else { p.t.text }),
        );
    let troubles = if hub == Hub::Sentinel { pages::troubles(u.s) } else { 0 };
    if troubles > 0 {
        item = item.description(pages::need_attention(troubles));
    }
    if folded {
        // At the corner of the icon, with a rim that sets it off. It isn't named as the number is, or it would
        // turn into that as the window gets wider: a red bar on the way.
        let dot = || el().key("trouble-dot").size(9.0, 9.0).absolute(27.0, 6.0).radius(4.5);
        let dot = (troubles > 0).then(|| dot().fill(p.danger).border(1.5, p.sidebar).a11y_hidden());
        // The dot alone doesn't say what it is for.
        let name = match troubles {
            0 => hub.label().to_string(),
            n => format!("{}: {}", hub.label(), pages::need_attention(n)),
        };
        return named(u, item.children(dot), &key, &name);
    }
    let count = (troubles > 0)
        .then(|| row().key("trouble").grow(1.0).justify_end().a11y_hidden().child(trouble_count(p, troubles)));
    let query = &u.s.search_query;
    let label = found_by(p, hub.label(), query, 3).key("label").font(type_::BODY).color(p.t.text).a11y_hidden();
    // Why a page is among the results, where its name doesn't say it.
    let fits = |words: &str| rune::text::advance(words, type_::CAPTION) <= room;
    let about = if u.s.searching() { pages::told_by(hub, query, fits) } else { None };
    item = item.h(if about.is_some() { 41.0 } else { 29.0 }).justify_start().px(space::S2).gap(10.0);
    let Some(about) = about else {
        let item = item.child(label).children(count);
        // Nor does the number.
        return match troubles {
            0 => item,
            n => tipped(u, item, &key, &pages::need_attention(n), (Side::Right, TIP_DELAY)),
        };
    };
    let below = found_by(p, &about, query, 5).font(type_::CAPTION).color(p.t.text_secondary).truncate().a11y_hidden();
    let below = told_whole(u, below, &format!("{key} about"), &about, type_::CAPTION);
    item.description(about).child(col().key("labels").shrink().min_w(0.0).child(label).child(below)).children(count)
}

/// A theme as small as an icon: its accent on its background.
fn swatch(p: Paint, palette: Palette) -> El {
    let q = Paint::new(palette, false, 1.0 / p.hair).round_as(p);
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

/// A name in the results of the search, with what it was found by standing out: all that was typed if it says
/// just that, "the" included, or else the words that tell. A name says nothing of keys.
fn found_by(p: Paint, name: &str, query: &str, least: usize) -> El {
    let query = if pages::only_keys(query).is_some() { "" } else { query };
    let whole = name.to_lowercase().contains(&query.trim().to_lowercase());
    kit::marked(p, name, &if whole { query.to_string() } else { pages::telling(query) }, least)
}

/// A setting that search found, with the page it is on.
fn found_item(u: &Ui, found: Found, room: f32) -> El {
    let (p, row_key) = (u.p, found.row());
    // Its section, too, as a page may be called the same as what is on it.
    let place = match found.section {
        section if section.is_empty() || section == found.name() || section == found.hub.label() => {
            found.hub.label().to_string()
        }
        // They are in a group that is called like the page.
        section if found.is_service() => section.to_string(),
        section => format!("{} / {section}", found.hub.label()),
    };
    let query = &u.s.search_query;
    let fits = |words: &str| rune::text::advance(words, type_::CAPTION) <= room;
    let why = pages::found_in(&found, query, fits);
    // Only one of them where there is no room for both: the page, unless the other is what was looked for. Its
    // icon is that of the page, and the tooltip has all of it.
    let by_section = || !pages::marks(found.section, &pages::telling(query), 5).is_empty();
    let shown = match &why {
        Some((part, _)) => part.clone(),
        None if fits(&place) => place.clone(),
        None if found.thing.is_none() && fits(found.section) && by_section() => found.section.to_string(),
        None => found.hub.label().to_string(),
    };
    let page = || icon(icons::hub(found.hub), 16.0).key("icon").color(p.text_tertiary);
    let picture = match found.thing.as_ref().map(|thing| &thing.look) {
        Some(Look::App(file)) => kit::app_icon(u.s, file, el().key("icon").size(16.0, 16.0).a11y_hidden()),
        Some(Look::Theme(palette)) => Some(swatch(p, *palette)),
        Some(Look::All) => Some(icon(&icons::SEARCH, 16.0).key("icon").color(p.text_tertiary)),
        Some(Look::Page | Look::Keys(_)) | None => None,
    };
    let spoken = format!("{}, in {place}", found.name());
    let place = why.as_ref().map_or(place.clone(), |(_, sentence)| format!("{place}: {sentence}."));
    // What was looked for is the keys. They are all on the same page.
    let (place, shown, spoken) = match found.thing.as_ref().map(|thing| &thing.look) {
        Some(Look::Keys(keys)) => {
            let keys = kit::keys_said(keys);
            // By itself it could be anything: that of "Volume up" is called the same.
            let alone = !keys.contains(" + ") && !keys.contains(" or ");
            let keys = if alone { format!("{keys} key") } else { keys };
            let within = found.key == Found::own_shortcuts().key;
            let keys = if within { format!("{keys} in Atmos") } else { keys };
            (keys.clone(), keys.clone(), format!("{}, {keys}", found.name()))
        }
        _ => (place, shown, spoken),
    };
    // Where it would be matters less than that there is none.
    let missing = pages::missing_here(u.s, &found);
    let (place, shown, spoken) = match &missing {
        Some(none) => (format!("{none}. In {place}"), none.clone(), format!("{spoken}: {none}")),
        None => (place, shown, spoken),
    };
    let name_color = if missing.is_some() { p.t.text_secondary } else { p.t.text };
    let by_keys = found.is_shortcut() && !found.is_all();
    // A section is found by its name, too.
    let query = if found.thing.is_some() || missing.is_some() { "" } else { &u.s.search_query };
    let below = found_by(p, &shown, query, 5).font(type_::CAPTION).color(p.t.text_secondary);
    row()
        .key(found.row())
        .w_full()
        .px(space::S2)
        .py(5.0)
        .gap(10.0)
        .center_y()
        .radius(p.corner(radius::CONTROL))
        .role("button")
        .label(spoken)
        .press(p.t.press)
        .child(picture.unwrap_or_else(page))
        .child(
            col()
                .key("labels")
                .grow(1.0)
                .min_w(0.0)
                .a11y_hidden()
                .child(told_whole(
                    u,
                    found_by(p, found.name(), if found.is_all() { "" } else { &u.s.search_query }, 3)
                        .font(type_::BODY)
                        .color(name_color)
                        .wrap()
                        .max_lines(2),
                    &format!("{row_key} label"),
                    found.name(),
                    type_::BODY,
                ))
                .child(told_whole(
                    u,
                    // Without its last key a shortcut says nothing.
                    if by_keys { below.wrap().max_lines(2) } else { below.truncate() },
                    &format!("{row_key} page"),
                    &place,
                    type_::CAPTION,
                )),
        )
        .on_press(move |s: &mut AppState| s.go(&found))
}

/// The buttons that take back the last change and make it again, once there was one. Both keep their
/// place, as the ones that go from page to page.
fn changes(u: &Ui) -> Option<El> {
    let (back, forth) = (u.s.next_over(false), u.s.next_over(true));
    if back.is_none() && forth.is_none() {
        return None;
    }
    let button = |forth: bool, what: Option<String>| {
        let (key, glyph, word, shortcut) = if forth {
            ("make-again", &icons::REDO, "Redo", "Ctrl + Shift + Z")
        } else {
            ("take-back", &icons::UNDO, "Undo", "Ctrl + Z")
        };
        // It would only fail, and not be there to be made again.
        let Some(what) = what.filter(|_| !u.s.alone()) else {
            let button =
                row().key(key).size(28.0, 28.0).center().radius(u.p.corner(radius::CONTROL)).role("button").label(word);
            let glyph = icon(glyph, 14.0).key("icon").color(u.p.text_tertiary).opacity(0.5).a11y_hidden();
            return spent(u, key, button).child(glyph);
        };
        let said = format!("{word}: {what}");
        let button = kit::icon_button(u.p, key, glyph, &said, 28.0).pressed(move |s: &mut AppState| {
            s.go_over(forth);
            s.note_focus(Some(key));
        });
        tipped_with(u, button, key, &said, shortcut, (Side::Bottom, TIP_DELAY))
    };
    // Fading out, they would be pushed over the star beside them.
    Some(row().key("changes").transition(kit::gives_way()).child(button(false, back)).child(button(true, forth)))
}
