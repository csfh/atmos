//! Pickers and the menus they open.

use std::rc::Rc;
use std::time::{Duration, Instant};

use rune::tok::space;
use rune::{Align, Color, El, GrowthSpec, Key, KeyEvent, Mods, Side, TextEdit, Tx, Vec2, col, el, icon, row, text};

use super::editing::Editing;
use super::fields::{field, glass, no_blank};
use super::rows::note_row;
use super::surfaces::{floating, pops, scrim, with_scroll_bar};
use super::tips::{TIP_DELAY, cut_off, height, show_tip, told_whole};
use super::words::{heard, marked, no_match};
use super::{CONTROL, Ringed, Ui, safe};
use crate::metrics::{Metric, Offered};
use crate::state::{AppState, Overlay};
use crate::theme::{Paint, laid, radius, type_};
use crate::ui::icons;

/// The height of an option in a menu, and how far a menu is from what opened it.
const OPTION: f32 = 28.0;

const MENU_GAP: f32 = 4.0;

/// How high the options are where a second line tells more of them.
const TALL_OPTION: f32 = 44.0;

/// The widest a menu gets, which fits the narrowest window at the largest text size, and what an
/// option has beside its name. It is at least as wide as its button.
const MENU_MAX: f32 = 340.0;

const BESIDE_NAME: f32 = 8.0 + space::S2 + space::S1 + space::S3 + 14.0;

/// With more options than this a menu can be searched.
const SEARCHED: usize = 12;

/// How high the search of a menu is.
const FIND: f32 = 36.0;

pub const MENU_FIND: &str = "menu-find";

/// A button that shows the chosen option and opens a menu of all of them.
pub fn picker(
    u: &Ui,
    key: &str,
    label: &str,
    options: &[Offered],
    now: &str,
    choose: impl Fn(&mut AppState, &str) + Clone + 'static,
) -> El {
    let p = u.p;
    let key = safe(key);
    let trigger_key = format!("{key}-trigger");
    let open = matches!(&u.s.overlay, Some(Overlay::Menu(of)) if *of == key);
    let chosen = options.iter().find(|o| o.value == now);
    let shown = chosen.map_or(now, |o| o.label.as_str());
    let picture = chosen.filter(|_| has_icons(&key, options)).map(|o| option_icon(p, u.s, &key, o));
    let (menu, many, chosen) = (key.clone(), options.len() > SEARCHED, now.to_string());
    let own = trigger_key.clone();
    // With what is typed on it, it opens where that leads. It chooses nothing by itself: one key
    // that went astray would set the time zone, or ask for a password.
    let opens = move |s: &mut AppState, typed: &str, at: Option<String>, tx: &mut Tx| {
        s.note_focus(Some(&own));
        let mut find = TextEdit::new(if many { typed } else { "" });
        find.set_selection(find.text.len(), find.text.len());
        find.focused = many;
        s.fields.insert(MENU_FIND.into(), find);
        s.word = (!typed.is_empty() && !many).then(|| (typed.to_string(), Some(Instant::now())));
        s.overlay = Some(Overlay::Menu(menu.clone()));
        if let Some(at) = &at {
            tx.scroll_center_in_instant(format!("{menu}-menu"), option_key(at));
        }
        s.pointed = at;
    };
    if open {
        open_menu(u, &key, label, options, now, choose);
    }
    let (types, names, now) = (opens.clone(), named_values(options), now.to_string());
    let from = names.iter().position(|(_, value)| *value == chosen);
    row()
        .key(trigger_key.clone())
        .h(CONTROL)
        .w(u.control_width())
        .pl(space::S3)
        .pr(space::S2)
        .gap(space::S2)
        .center_y()
        .justify_between()
        .radius(p.corner(radius::CONTROL))
        .fill(trigger_fill(p, Some(p.raised), open))
        .border(p.hair, p.t.card_border)
        .shadow(1.0, 1.0, p.t.shadow_soft)
        .role("combobox")
        .label(label)
        .a11y_value(shown)
        .expanded(open)
        .focusable(true)
        .ringed(p, &trigger_key)
        .hover(p.t.hover)
        .press(p.t.press)
        .on_press_tx(move |s: &mut AppState, tx: &mut Tx| opens(s, "", Some(chosen.clone()), tx))
        .on_key(move |s: &mut AppState, ev: &KeyEvent, tx: &mut Tx| {
            if opens_menu(ev) {
                if !tx.key_repeat() {
                    types(s, "", Some(now.clone()), tx);
                }
                return true;
            }
            let Some(typed) = letter(ev).filter(|typed| *typed != "/") else { return false };
            let at = begins(&names, typed, from);
            // A long one is searched for it.
            if !many && at.is_none() {
                return false;
            }
            types(s, typed, at.filter(|_| !many), tx);
            true
        })
        .child(row().key("now").gap(space::S2).center_y().shrink().min_w(0.0).children(picture).child(told_whole(
            u,
            text(shown).font(type_::LABEL).color(p.t.text).shrink().truncate().a11y_hidden(),
            &format!("{key} now"),
            shown,
            type_::LABEL,
        )))
        .child(icon(&icons::CHEVRON_DOWN, 14.0).key("chevron").color(p.t.text_secondary).a11y_hidden())
}

/// What a button that opens a menu is filled with, over its own `fill`: as under the pointer for as long as the
/// menu is open, to show where it belongs. The layer around the menu keeps the pointer from it then.
pub fn trigger_fill(p: Paint, fill: Option<Color>, open: bool) -> Color {
    match fill {
        Some(fill) if open => laid(p.t.hover, fill),
        None if open => p.t.hover,
        fill => fill.unwrap_or(Color::TRANSPARENT),
    }
}

/// Whether a key opens the menu of the button that it is pressed on. Space does too, as it presses it.
pub fn opens_menu(ev: &KeyEvent) -> bool {
    matches!(ev.key, Key::Enter | Key::Up | Key::Down) && ev.mods == Mods::default()
}

/// Opens a menu below the button `trigger`, from its left or its right edge. It is closed by all that closes others.
pub fn drop_menu(u: &Ui, trigger: &str, from: Align, menu: El) {
    let menu = menu.fill(u.p.menu).focus_return(trigger).modal(true, |s: &mut AppState| s.overlay = None);
    let origin = if matches!(from, Align::End) { 1.0 } else { 0.0 };
    let menu = pops(floating(u.p, menu), Vec2::new(origin, 0.0), -space::S2);
    let mut layer = u.layer.borrow_mut();
    layer.push(scrim(&format!("{trigger}-scrim"), Color::TRANSPARENT));
    layer.push(menu.anchored_fit(trigger, Side::Bottom, from, MENU_GAP));
}

/// One line of a menu that does things, rather than set one.
pub fn menu_item(p: Paint, key: &str, label: &str, can: bool) -> El {
    let item = row()
        .key(key)
        .role("menuitem")
        .label(label)
        .min_h(CONTROL)
        .w_full()
        .px(space::S2)
        .center_y()
        .radius(p.corner(5.0))
        .focusable(true)
        .disabled(!can);
    if can { item.focus_highlight(p.selected).press(p.t.press) } else { item.opacity(0.5) }
}

/// The letter that a key types, if it isn't part of a shortcut.
fn letter(ev: &KeyEvent) -> Option<&str> {
    let plain = !(ev.mods.ctrl || ev.mods.cmd || ev.mods.alt || ev.mods.logo);
    match &ev.key {
        Key::Text(typed) if plain && !typed.trim().is_empty() => Some(typed),
        _ => None,
    }
}

/// The name of each option in small letters, and its value.
fn named_values(options: &[Offered]) -> Rc<[(String, String)]> {
    options.iter().map(|o| (o.label.to_lowercase(), o.value.clone())).collect()
}

/// The first option that begins with what was typed, or else has a word that does: few would look for a browser
/// under its maker. A single letter leads on `from` an option to the next one.
fn begins(names: &[(String, String)], typed: &str, from: Option<usize>) -> Option<String> {
    let typed = typed.to_lowercase();
    let skip = from.filter(|_| typed.chars().count() == 1).map_or(0, |i| i + 1);
    let mut order = names.iter().skip(skip).chain(names.iter().take(skip));
    let has_word = |name: &str| name.match_indices(&typed).any(|(i, _)| !name[..i].ends_with(char::is_alphanumeric));
    let first = order.clone().find(|(name, _)| name.starts_with(&typed));
    first.or_else(|| order.find(|(name, _)| has_word(name))).map(|(_, value)| value.clone())
}

fn option_key(value: &str) -> String {
    format!("option-{}", safe(value))
}

fn name_key(value: &str) -> String {
    format!("{} name", option_key(value))
}

/// How large the icon of an option is.
const OPTION_ICON: f32 = 16.0;

/// Draws an app's icon in its place, if it has one.
pub fn app_icon(s: &AppState, file: &str, place: El) -> Option<El> {
    let image = if file.is_empty() { None } else { s.pictures.borrow_mut().of(file.as_ref()) };
    // It draws nothing for the moment until it is ready.
    Some(place.pixels_fit(image?.pixels(), rune::SurfaceFit::Fit))
}

/// Whether the options of a picker have icons. Those of apps always do, as what runs in a terminal often
/// has none, and the pickers of one card should look the same.
fn has_icons(key: &str, options: &[Offered]) -> bool {
    key.starts_with("defaults.") || options.iter().any(|o| !o.icon.is_empty())
}

/// The icon of an option. One that has none where others do gets a plain one, so that names line up.
fn option_icon(p: Paint, s: &AppState, key: &str, option: &Offered) -> El {
    let plain = if key == Metric::DefaultsAgent.name() { &icons::AGENTIC } else { &icons::APPLICATIONS };
    let place = || el().key("icon").size(OPTION_ICON, OPTION_ICON).a11y_hidden();
    let plain = || place().child(icon(plain, OPTION_ICON).key("glyph").color(p.t.text_secondary));
    app_icon(s, &option.icon, place()).unwrap_or_else(plain)
}

/// How high an option is that wraps its name, beside an icon or not.
fn wrapped(label: &str, icon: bool) -> f32 {
    let beside = BESIDE_NAME + if icon { OPTION_ICON + space::S2 } else { 0.0 };
    let words = height(label, type_::LABEL, MENU_MAX - beside);
    (words + 10.0).max(OPTION)
}

/// How high each option of a menu that is searched is. All are told more of, or none.
fn high_as(options: &[Offered]) -> f32 {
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
fn option_row(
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

fn open_menu(
    u: &Ui,
    key: &str,
    label: &str,
    options: &[Offered],
    now: &str,
    choose: impl Fn(&mut AppState, &str) + Clone + 'static,
) {
    let p = u.p;
    let trigger = format!("{key}-trigger");
    let searched = options.len() > SEARCHED;
    let pictures = has_icons(key, options);
    let pick = move |s: &mut AppState, value: &str| {
        s.overlay = None;
        choose(s, value);
    };
    let menu = col()
        .key(format!("{key}-menu"))
        .label(label)
        .fill(p.menu)
        .focus_return(&trigger)
        .modal(true, |s: &mut AppState| s.overlay = None);
    let menu = floating(p, menu);
    let listbox = col()
        .role("listbox")
        .label(label)
        .w_full()
        .max_h(300.0)
        .min_h(0.0)
        .shrink()
        .scroll(rune::ScrollSpec { stick_bottom: false })
        .scroll_edge_fade(12.0)
        .scroll_margin(12.0)
        // Not on the menu, whose shadow it would cut off.
        .clip_rounded(p.corner(radius::CARD));
    let list = col().key("options").w_full().padding(4.0).gap(1.0);
    let menu = if searched {
        search_menu(u, (key, label, options), now, menu, listbox, list, pick)
    } else {
        // It opens with the highlight on what is chosen, or on what was typed. Rune would show that
        // only at the first arrow, which then wouldn't move it, so it is drawn here until something
        // else has it.
        let start = u.s.pointed.as_deref();
        let names = named_values(options);
        let rows = options.iter().enumerate().map(|(i, option)| {
            let on = option.value == now;
            let (pick, value) = (pick.clone(), option.value.clone());
            let row =
                option_row(p, option, pictures.then(|| option_icon(p, u.s, key, option)), on, (i, options.len()), None)
                    .focusable(true)
                    .focus_selected(option.value == start.unwrap_or(now))
                    .on_press(move |s: &mut AppState| pick(s, &value));
            if start == Some(option.value.as_str()) {
                return row.fill(p.selected);
            }
            row.focus_highlight(p.selected).on_hover(|s: &mut AppState| s.pointed = None)
        });
        // The letters that opened it. When more follow, its options are built again: then the focus,
        // which can't be sent anywhere, goes to the one that they lead to.
        let typed = u.s.word.as_ref().map_or("", |(typed, _)| typed);
        let held = if typed.is_empty() { "options".to_string() } else { safe(&format!("options {typed}")) };
        let list = list.key(held.clone());
        let listbox = listbox.focus_return(option_key(start.unwrap_or(now)));
        let listbox = listbox.focus_group().on_key(move |s: &mut AppState, ev: &KeyEvent, tx: &mut Tx| {
            /// Letters that follow each other this fast are one word.
            const PAUSE: Duration = Duration::from_secs(1);
            let typed = s.word.as_ref().filter(|(_, at)| at.is_some_and(|at| at.elapsed() < PAUSE));
            let typed = typed.map_or(String::new(), |(typed, _)| typed.clone());
            // In the middle of a name a space is a part of it, and chooses nothing.
            let space = matches!(&ev.key, Key::Text(key) if key == " ") && !typed.is_empty();
            if let Some(more) = letter(ev).or(space.then_some(" ")) {
                let whole = format!("{typed}{more}");
                // The same one again leads on to the next option.
                let again = !space
                    && typed.to_lowercase().ends_with(&more.to_lowercase())
                    && begins(&names, &whole, None).is_none();
                let on = tx.focused().map(|key| key.to_string());
                let on = |value: &str| match &s.pointed {
                    Some(pointed) => pointed == value,
                    None => on.as_ref().is_some_and(|key| *key == option_key(value)),
                };
                let now = names.iter().position(|(_, value)| on(value));
                match begins(&names, if again { more } else { &whole }, now) {
                    Some(to) => {
                        s.pointed = Some(to);
                        s.word = Some((whole, Some(Instant::now())));
                        tx.instant();
                    }
                    // What was typed until then still counts.
                    None if !typed.is_empty() => s.word = Some((typed, Some(Instant::now()))),
                    None => {}
                }
                return true;
            }
            if let Some((_, at)) = &mut s.word {
                *at = None;
            }
            // Enter and Space choose it, and Escape closes the menu.
            let moves = match &ev.key {
                Key::Up | Key::Down | Key::Home | Key::End | Key::PageUp | Key::PageDown => true,
                Key::Text(typed) => !typed.trim().is_empty(),
                _ => false,
            };
            if moves {
                s.pointed = None;
                tx.instant();
            }
            false
        });
        menu.min_w(u.control_width()).max_w(MENU_MAX).child(scrolling(
            u,
            key,
            &held,
            listbox.child(list.children(rows)),
        ))
    };
    // The side is chosen for all options, so that searching them doesn't move the menu.
    let rows = if searched {
        options.len() as f32 * (high_as(options) + 1.0)
    } else {
        options.iter().map(|o| wrapped(&o.label, pictures) + 1.0).sum()
    };
    let rows = rows - 1.0 + 8.0;
    let find = if searched { FIND + p.hair } else { 0.0 };
    let height = rows.min(300.0) + find;
    let (side, room) = menu_side(u, &trigger, height);
    // It stands on what opened it, so its top, with the search field, would sink as results go.
    let menu = if searched && side == Side::Top { menu.min_h(height.min(room)) } else { menu };
    let (edge, slide) = if side == Side::Top { (1.0, space::S2) } else { (0.0, -space::S2) };
    let menu = pops(menu, Vec2::new(1.0, edge), slide).anchored_fit(trigger, side, Align::End, MENU_GAP);
    let mut layer = u.layer.borrow_mut();
    layer.push(scrim(&format!("{key}-scrim"), Color::TRANSPARENT));
    layer.push(menu);
    drop(layer);
    if searched {
        tell_option(u, key, options);
    }
}

/// The options of the menu of `key`, with a scroll bar where they are many. Pressing that leaves the keyboard
/// where it is.
fn scrolling(u: &Ui, key: &str, held: &str, listbox: El) -> El {
    with_scroll_bar(u, &format!("{key}-options-area"), "listbox", held, listbox).shrink().preserve_focus_on_press(true)
}

/// Tells the highlighted option in full if its name is cut off: beside the menu, where it hides
/// nothing, or else below the option.
fn tell_option(u: &Ui, key: &str, options: &[Offered]) {
    /// The most a tooltip takes, and how far the name is from the edge of the menu.
    const ROOM: f32 = 280.0 + 8.0;
    const INSET: f32 = 4.0 + space::S2;
    let Some(option) = options.iter().find(|o| Some(&o.value) == u.s.pointed.as_ref()) else { return };
    let name = name_key(&option.value);
    if cut_off(u, &name, &option.label, type_::LABEL) {
        let left = u.cx.window_layout_with(&format!("{key}-menu"), |[x, ..]| x).unwrap_or(0.0);
        let side = if left / u.zoom > ROOM { Side::Left } else { Side::Bottom };
        let gap = if side == Side::Left { INSET + 6.0 } else { 6.0 };
        show_tip(u, &name, (&option.label, type_::HINT), "", side, TIP_DELAY, gap);
    }
}

/// Lets the pointer take the highlight, which is what `highlight` holds, to `e`. Only by moving:
/// rows that scroll by under a pointer at rest must not take it from the arrow keys.
pub fn pointable(e: El, highlight: fn(&mut AppState) -> &mut Option<String>, to: String) -> El {
    e.on_pointer_move_local(move |s: &mut AppState, _, tx| {
        let now = highlight(s);
        if now.as_ref() == Some(&to) {
            tx.live_only();
        } else {
            *now = Some(to.clone());
        }
    })
}

/// What the search of a menu says, from the name of its setting: "Search time zones".
fn searches(label: &str) -> String {
    // In a list the name of its row follows.
    let one = label.split(':').next().unwrap_or(label);
    let mut letters = one.chars();
    let first = letters.next().map(|first| first.to_lowercase().to_string()).unwrap_or_default();
    let rest = letters.as_str();
    format!("Search {first}{rest}{}", if one.ends_with('s') { "" } else { "s" })
}

/// Fills a menu that is searched. The keyboard stays in its field, where the arrows move a
/// highlight through the options, the pointer moves the same one, and Enter chooses it. Only the
/// options in view are built: there are hundreds of time zones.
fn search_menu(
    u: &Ui,
    (key, label, options): (&str, &str, &[Offered]),
    now: &str,
    menu: El,
    listbox: El,
    list: El,
    pick: impl Fn(&mut AppState, &str) + Clone + 'static,
) -> El {
    /// How many options Page Up and Page Down pass.
    const PAGE: isize = 9;
    let p = u.p;
    let pictures = has_icons(key, options);
    let query = u.s.typed(MENU_FIND).trim().to_lowercase();
    let found: Rc<[Offered]> = crate::pages::options(options, &query).into_iter().cloned().collect();
    // The highlighted option, which is the first one after the search has changed.
    let at =
        |s: &AppState, found: &[Offered]| found.iter().position(|o| Some(&o.value) == s.pointed.as_ref()).unwrap_or(0);
    let pointed = found.get(at(u.s, &found)).map(|o| o.value.clone());

    let what = searches(label);
    let (by_key, by_enter, choose) = (found.clone(), found.clone(), pick.clone());
    let editing = Editing::of(MENU_FIND, |s: &mut AppState, tx: &mut Tx| {
        no_blank(s.field(MENU_FIND));
        s.pointed = None;
        tx.scroll_to_y("listbox", 0.0);
    });
    let input = field(p, u.s, MENU_FIND, &what, &what);
    let input = if let Some(value) = &pointed { input.active_descendant(option_key(value)) } else { input };
    let input = editing
        .input(u.s, input, move |s: &mut AppState, ev: &KeyEvent, tx: &mut Tx| {
            let by = match ev.key {
                _ if ev.mods.cmd || ev.mods.ctrl => return false,
                Key::Down => 1,
                Key::Up => -1,
                Key::PageDown => PAGE,
                Key::PageUp => -PAGE,
                Key::Home if !ev.mods.shift => isize::MIN,
                Key::End if !ev.mods.shift => isize::MAX,
                _ => return false,
            };
            tx.instant();
            let last = by_key.len().saturating_sub(1);
            if let Some(option) = by_key.get(at(s, &by_key).saturating_add_signed(by).min(last)) {
                s.pointed = Some(option.value.clone());
                tx.scroll_into_view_in("listbox", option_key(&option.value));
            }
            true
        })
        .on_submit(move |s: &mut AppState, _: &mut Tx| {
            if let Some(option) = by_enter.get(at(s, &by_enter)) {
                choose(s, &option.value);
            }
        });
    let clear = |s: &mut AppState| {
        s.empty_field(MENU_FIND);
        s.pointed = None;
    };
    let edit = u.s.fields.get(MENU_FIND);
    // The keyboard is in it for as long as the menu is open, so it needs no box and no ring to say so. Its glass
    // stands above the names of the options, and its cross above their check marks.
    let bar = row().key("menu-find-box").w_full().h(FIND).px(space::S3).center_y();
    let find = editing.menu(u, edit, glass(p, bar, edit, input, None, clear));
    // Only heard, as the keyboard stays in the field: how many options are left.
    let said = match found.len() {
        _ if query.trim().is_empty() => String::new(),
        0 => no_match(u.s.typed(MENU_FIND)),
        1 => "1 option".into(),
        n => format!("{n} options"),
    };
    // What scrolls goes under the line, and not under what is typed.
    let line = el().key("find-edge").w_full().h(p.hair).fill(p.t.separator).a11y_hidden();
    let find = col().key("find").w_full().child(find).child(line).child(heard(said));

    // As wide as the longest of all options needs, so that it doesn't change with those in view. Of hundreds
    // only those of nearly as many letters are measured.
    let letters = |o: &Offered| o.label.chars().count();
    let most = options.iter().map(letters).max().unwrap_or(0);
    let long = options.iter().filter(|o| letters(o) * 10 >= most * 9);
    let longest = long.map(|o| rune::text::advance(&o.label, type_::LABEL).ceil()).fold(0.0, f32::max);
    let told = options.iter().filter(|o| !o.about.is_empty());
    let longest = told.map(|o| rune::text::advance(&o.about, type_::HINT).ceil()).fold(longest, f32::max);
    // What the search says would go on a second line, out of its field. It has a glass before it, and the edges
    // of the field and the menu around it.
    const AROUND: f32 = 52.0;
    let said = rune::text::advance(&what, type_::BODY).ceil() + AROUND;
    let beside = BESIDE_NAME + if pictures { OPTION_ICON + space::S2 } else { 0.0 };
    let width = (longest + beside + 4.0).max(said).clamp(u.control_width(), MENU_MAX);

    let listbox = if found.is_empty() {
        listbox.child(
            list.child(note_row(p, "none", &no_match(u.s.typed(MENU_FIND))).px(space::S2).py(space::S2).a11y_hidden()),
        )
    } else {
        let (count, now, keys) = (found.len(), now.to_string(), found.clone());
        let (of, high) = (key.to_string(), high_as(options));
        listbox.child(list.growth(GrowthSpec::default()).virtual_rows(
            count,
            high,
            move |_: &AppState, i| option_key(&keys[i].value).into(),
            move |s: &AppState, i| {
                let option = &found[i];
                let picture = pictures.then(|| option_icon(p, s, &of, option));
                let highlighted = pointed.as_ref() == Some(&option.value);
                let (pick, value, over) = (pick.clone(), option.value.clone(), option.value.clone());
                let row = option_row(p, option, picture, option.value == now, (i, count), Some((&query, high, width)))
                    .focus_selected(highlighted)
                    .fill(if highlighted { p.selected } else { Color::TRANSPARENT })
                    .on_press(move |s: &mut AppState| pick(s, &value));
                pointable(row, |s| &mut s.pointed, over)
            },
        ))
    };
    menu.w(width).child(find).child(scrolling(u, key, "options", listbox.preserve_focus_on_press(true)))
}

/// Below the trigger, unless a menu this high only fits above it, or fits neither way and has
/// more room there.
fn menu_side(u: &Ui, trigger: &str, height: f32) -> (Side, f32) {
    let [_, top, _, window] = u.cx.layout_with("atmos-window", |r| r).unwrap_or([0.0, 0.0, 0.0, f32::MAX]);
    let side = u.cx.window_layout_with(trigger, move |[_, y, _, h]| {
        let y = y - top;
        let (above, below) = (y - MENU_GAP - 8.0, window - 8.0 - (y + h + MENU_GAP));
        let up = below < height && (above >= height || above > below);
        if up { (Side::Top, above) } else { (Side::Bottom, below) }
    });
    side.unwrap_or((Side::Bottom, height))
}
