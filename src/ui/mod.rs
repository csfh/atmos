pub mod components;
pub mod hubs;
pub mod icons;

use rune::tok::space;
use rune::{Cx, El, Key, KeyEvent, ScrollSpec, Tx, col, el, icon, row, text, text_input};

use crate::state::{AppState, Hub, NavGroup};
use crate::theme::{Paint, radius, type_};

const SIDEBAR: f32 = 212.0;
const RAIL: f32 = 56.0;
const PAGE: f32 = 720.0;
const BAR: f32 = 46.0;
/// Below this width the sidebar folds to icons, so a half-tiled window keeps its page readable.
const FOLD: f32 = 760.0;

pub fn view(s: &AppState, cx: &mut Cx<AppState>) -> El {
    cx.reduced_motion(s.settings.reduce_motion);
    let p = Paint::from_settings(&s.settings, s.accent_index(), cx.env().scale);
    // Searching needs the full sidebar, so it opens for as long as it is in use.
    let searching = s.search_open || !s.search_query.is_empty();
    let folded = !searching && cx.layout_with("atmos-window", |r| r[2] < FOLD).unwrap_or(false);

    row()
        .key("atmos-window")
        .role("window")
        .fill(p.t.bg)
        .w_full()
        .h_full()
        .child(sidebar(s, p, folded))
        .child(el().key("sidebar-edge").w(p.hair).h_full().fill(p.t.separator).a11y_hidden())
        .child(
            col()
                .key("content")
                .grow(1.0)
                .min_w(0.0)
                .h_full()
                .child(titlebar(s, p))
                .child(hairline(p, "titlebar-edge"))
                .child(page(s, p, cx))
                .child(hairline(p, "statusbar-edge"))
                .child(statusbar(s, p)),
        )
}

fn hairline(p: Paint, key: &str) -> El {
    el().key(key).h(p.hair).w_full().fill(p.t.separator).a11y_hidden()
}

fn titlebar(s: &AppState, p: Paint) -> El {
    let hub = s.active_hub;
    let pinned = s.favorites.contains(&hub);
    let action = if pinned { "Remove from Favorites" } else { "Add to Favorites" };
    let mut breadcrumb = row().key("breadcrumb").gap(space::S2).center_y();
    // The Input hub is alone in saying the same thing twice.
    if hub.group().label() != hub.label() {
        breadcrumb = breadcrumb
            .child(text(hub.group().label()).key("group").font(type_::BODY).color(p.t.text_secondary))
            .child(text("/").key("slash").font(type_::BODY).color(p.text_tertiary).a11y_hidden());
    }
    row()
        .key("titlebar")
        .h(BAR)
        .w_full()
        .pl(space::S6)
        .pr(space::S3)
        .center_y()
        .justify_between()
        .window_drag()
        .child(
            breadcrumb.child(text(hub.label()).key("active-hub-label").font(type_::STRONG).color(p.t.text)),
        )
        .child(
            row()
                .key("favorite")
                .size(30.0, 30.0)
                .center()
                .radius(radius::CONTROL)
                .role("button")
                .label(action)
                .help(action)
                .focusable(true)
                .hover(p.t.hover)
                .press(p.t.press)
                .press_scale(0.92)
                .on_press(move |s: &mut AppState| s.toggle_favorite(hub))
                .child(
                    icon(if pinned { &icons::STAR_FILL } else { &icons::FAVORITES }, 16.0)
                        .key("star")
                        .color(if pinned { p.accent_text } else { p.t.text_secondary }),
                ),
        )
}

fn sidebar(s: &AppState, p: Paint, folded: bool) -> El {
    let mut list = col().key("nav").w_full().px(space::S2).pt(space::S2).pb(space::S3);
    if s.search_query.trim().is_empty() || folded {
        list = list.gap(if folded { space::S2 } else { 14.0 });
        for &group in NavGroup::ALL {
            let mut items = col().key(format!("nav-group-{}", group.label())).w_full().gap(1.0);
            if folded {
                if group != NavGroup::Overview {
                    items = items.child(hairline(p, "edge").mb(space::S2));
                }
            } else {
                items = items.child(
                    text(group.label())
                        .key("group-label")
                        .font(type_::CAPTION)
                        .color(p.text_tertiary)
                        .ml(space::S2)
                        .mb(space::S1),
                );
            }
            list = list.child(items.children(Hub::in_group(group).map(|hub| nav_item(s, p, hub, folded))));
        }
    } else {
        let found = s.filtered_hubs();
        if found.is_empty() {
            list = list.child(
                text("No matching settings").key("no-match").font(type_::HINT).color(p.t.text_secondary).ml(space::S2),
            );
        }
        list = list.gap(1.0).children(found.into_iter().map(|hub| nav_item(s, p, hub, false)));
    }

    let mut bar = col()
        .key("sidebar")
        .w(if folded { RAIL } else { SIDEBAR })
        .h_full()
        .fill(p.sidebar);
    if folded {
        bar = bar.child(
            row().key("search-row").h(BAR).w_full().px(space::S2).center_y().child(
                rail_button(p, "search-open", "Search settings", false)
                    .on_press(AppState::open_search)
                    .child(icon(&icons::SEARCH, 18.0).key("icon").color(p.t.text_secondary)),
            ),
        );
    } else {
        bar = bar.child(search_field(s, p));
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
            .child(list),
    )
}

fn search_field(s: &AppState, p: Paint) -> El {
    let mut field = row()
        .key("search-box")
        .h(28.0)
        .w_full()
        .px(space::S2)
        .gap(6.0)
        .center_y()
        .radius(radius::CONTROL)
        .fill(p.t.control_track)
        .border(p.hair, if s.search.focused { p.accent } else { p.t.card_border })
        .child(icon(&icons::SEARCH, 14.0).key("glass").color(p.t.text_secondary).a11y_hidden())
        .child(
            text_input(&s.search, type_::BODY.lh(20.0))
                .key("search")
                .label("Search settings")
                .single_line()
                .grow(1.0)
                .min_w(0.0)
                .color(p.t.text)
                .placeholder("Search", p.t.text_secondary)
                .caret(p.accent, p.accent.alpha(0.3))
                .on_edit(|s: &mut AppState| &mut s.search)
                .on_input_change(|s: &mut AppState, _| s.search_query = s.search.text.clone())
                .on_input_key(|s: &mut AppState, ev: &KeyEvent, tx| match ev.key {
                    Key::Down => step_hub(s, 1),
                    Key::Up => step_hub(s, -1),
                    Key::Escape => {
                        s.clear_search();
                        tx.blur();
                        true
                    }
                    _ => false,
                })
                .on_submit(|s: &mut AppState, tx| {
                    let found = s.filtered_hubs();
                    if !found.contains(&s.active_hub)
                        && let Some(&first) = found.first()
                    {
                        s.active_hub = first;
                    }
                    s.clear_search();
                    tx.blur();
                }),
        );
    if !s.search.focused && s.search_query.is_empty() {
        field = field.child(text("/").key("hint").font(type_::VALUE).color(p.text_tertiary).a11y_hidden());
    }
    row().key("search-row").h(BAR).w_full().px(space::S2).center_y().child(field)
}

/// Moves through the hubs the sidebar lists.
fn step_hub(s: &mut AppState, by: isize) -> bool {
    let hubs = s.filtered_hubs();
    if hubs.is_empty() {
        return true;
    }
    let last = hubs.len() - 1;
    let next = match hubs.iter().position(|&h| h == s.active_hub) {
        Some(i) => i.saturating_add_signed(by).min(last),
        None => 0,
    };
    s.active_hub = hubs[next];
    true
}

/// Window shortcuts, the ones the Keybindings hub lists.
pub fn on_key(s: &mut AppState, ev: &KeyEvent, tx: &mut Tx) -> bool {
    // Arrows walk the list unless a control in the page has them.
    let in_list = tx.focused().is_none_or(|key| key.contains("nav-"));
    match &ev.key {
        Key::Text(t) if t == "/" => s.open_search(),
        Key::Command('f') => s.open_search(),
        Key::Escape if s.search_open || !s.search_query.is_empty() => s.clear_search(),
        Key::Command('/') => s.active_hub = Hub::Keybindings,
        Key::Command('j') => return step_hub(s, 1),
        Key::Command('k') => return step_hub(s, -1),
        Key::Down if in_list => return step_hub(s, 1),
        Key::Up if in_list => return step_hub(s, -1),
        _ => return false,
    }
    true
}

/// An icon-only sidebar row, named by its tooltip.
fn rail_button(p: Paint, key: &str, label: &str, active: bool) -> El {
    let button = row()
        .key(key)
        .h(34.0)
        .w_full()
        .center()
        .radius(radius::CONTROL)
        .role("button")
        .label(label)
        .help(label)
        .focusable(true)
        .press(p.t.press);
    if active { button.fill(p.selected) } else { button.hover(p.t.hover) }
}

fn nav_item(s: &AppState, p: Paint, hub: Hub, folded: bool) -> El {
    let active = s.active_hub == hub;
    let mut item = rail_button(p, &format!("nav-{}", hub.slug()), hub.label(), active)
        .role("tab")
        .checked(active)
        .on_press(move |s: &mut AppState| {
            s.active_hub = hub;
            s.clear_search();
        })
        .child(
            icon(icons::hub(hub), if folded { 18.0 } else { 16.0 })
                .key("icon")
                .color(if active { p.accent_text } else { p.t.text_secondary }),
        );
    if folded {
        return item;
    }
    item = item.h(29.0).justify_start().px(space::S2).gap(10.0).help("");
    item.child(
        text(hub.label())
            .key("label")
            .font(if active { type_::STRONG } else { type_::BODY })
            .color(p.t.text)
            .a11y_hidden(),
    )
}

fn page(s: &AppState, p: Paint, cx: &Cx<AppState>) -> El {
    // Keyed by hub, so each one opens at its top.
    col()
        .key(format!("page-scroll-{}", s.active_hub.slug()))
        .grow(1.0)
        .min_h(0.0)
        .w_full()
        .scroll(ScrollSpec { stick_bottom: false })
        .scroll_edge_fade(16.0)
        .child(
            col().key("page-gutter").w_full().px(space::S6).pt(space::S6).pb(40.0).items_center().child(
                col().key("page").w_full().max_w(PAGE).child(hubs::render_hub(s, p, cx)),
            ),
        )
}

fn statusbar(s: &AppState, p: Paint) -> El {
    let (dot, backend) = if s.backend_connected {
        (p.ok, format!("atmosd {}", s.backend_version))
    } else {
        (p.warn, "atmosd is not running".into())
    };
    row()
        .key("statusbar")
        .h(28.0)
        .w_full()
        .px(space::S6)
        .gap(space::S6)
        .center_y()
        .justify_between()
        .child(
            text(s.status_message.as_deref().unwrap_or_default())
                .key("status-message")
                .font(type_::CAPTION)
                .color(p.t.text_secondary)
                .shrink()
                .truncate(),
        )
        .child(
            row()
                .key("backend")
                .gap(6.0)
                .center_y()
                .child(el().key("dot").size(6.0, 6.0).radius(3.0).fill(dot).a11y_hidden())
                .child(text(backend).key("backend-label").font(type_::CAPTION).color(p.t.text_secondary)),
        )
}
