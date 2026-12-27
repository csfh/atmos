//! A button that shows what is chosen, and the menu of all there is to choose from.

use atmos_protocol::view::{Offered, Pick, Place};
use rune::tok::space;
use rune::{Align, Color, El, KeyEvent, ScrollSpec, Side, Tx, Vec2, col, icon, row, text};

use super::MENU_GAP;
use super::option::{high_as, option_icon, option_key, tell_option, wrapped};
use super::placing::menu_side;
use super::search::{FIND, search_menu};
use super::short::short_menu;
use super::trigger::{opens_menu, trigger_fill};
use super::typing::{begins, letter, named_values};
use crate::state::{AppState, MANY, safe};
use crate::theme::{radius, type_};
use crate::ui::icons;
use crate::ui::kit::surfaces::{floating, pops, scrim, with_scroll_bar};
use crate::ui::kit::tips::told_whole;
use crate::ui::kit::{CONTROL, Ringed, Ui};

/// How high the options of a menu are together at most.
const TALLEST: f32 = 300.0;

/// The menu of a pick, and what it is called.
pub(super) struct Menu<'a> {
    pub(super) u: &'a Ui<'a>,
    pub(super) key: String,
    pub(super) label: &'a str,
    pub(super) pick: &'a Pick,
    /// The value that is chosen.
    pub(super) now: &'a str,
}

/// A button that shows the chosen option and opens a menu of all of them. `of` is the item or the row that has it.
pub fn picker(u: &Ui, key: &str, label: &str, pick: &Pick, of: &Place) -> El {
    let p = u.p;
    let menu = Menu { u, key: safe(key), label, pick, now: u.s.feed.picked(pick) };
    let (key, options, now) = (&menu.key, &pick.options, menu.now);
    let trigger_key = format!("{key}-trigger");
    let open = u.s.shows_menu(key);
    if open {
        menu.open();
    }
    let chosen = options.iter().find(|o| o.value == now);
    let shown = chosen.map_or(now, |o| o.label.as_str());
    let picture = chosen.filter(|_| menu.has_icons()).map(|o| option_icon(p, u.s, pick, o));
    let many = options.len() > MANY;
    // With what is typed on it, it opens where that leads. It chooses nothing by itself: one key
    // that went astray would set the time zone, or ask for a password.
    let opens = {
        let (menu, own, pick, of) = (key.clone(), trigger_key.clone(), pick.clone(), of.clone());
        move |s: &mut AppState, typed: &str, at: Option<String>, tx: &mut Tx| {
            s.note_focus(Some(&own));
            if let Some(at) = &at {
                tx.scroll_center_in_instant(format!("{menu}-menu"), option_key(at));
            }
            s.open_pick(&menu, &pick, &of, typed, at);
        }
    };
    let (types, names, pressed, now) = (opens.clone(), named_values(options), now.to_string(), now.to_string());
    let from = names.iter().position(|(_, value)| *value == now);
    let says = text(shown).font(type_::LABEL).color(p.t.text).shrink().truncate().a11y_hidden();
    let says = told_whole(u, says, &format!("{key} now"), shown, type_::LABEL);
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
        .on_press_tx(move |s: &mut AppState, tx: &mut Tx| opens(s, "", Some(pressed.clone()), tx))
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
        .child(row().key("now").gap(space::S2).center_y().shrink().min_w(0.0).children(picture).child(says))
        .child(icon(&icons::CHEVRON_DOWN, 14.0).key("chevron").color(p.t.text_secondary).a11y_hidden())
}

impl Menu<'_> {
    /// Whether its options have icons.
    pub(super) fn has_icons(&self) -> bool {
        !self.pick.plain.is_empty()
    }

    pub(super) fn icon(&self, option: &Offered) -> Option<El> {
        self.has_icons().then(|| option_icon(self.u.p, self.u.s, self.pick, option))
    }

    fn open(&self) {
        let (u, p, key) = (self.u, self.u.p, &self.key);
        let trigger = format!("{key}-trigger");
        let searched = self.pick.options.len() > MANY;
        let menu = col()
            .key(format!("{key}-menu"))
            .label(self.label)
            .fill(p.menu)
            .focus_return(&trigger)
            .modal(true, |s: &mut AppState| s.overlay = None);
        let menu = floating(p, menu);
        let menu = if searched { search_menu(self, menu) } else { short_menu(self, menu) };
        // The side is chosen for all options, so that searching them doesn't move the menu.
        let height = self.height();
        let (side, room) = menu_side(u, &trigger, height);
        // It stands on what opened it, so its top, with the search field, would sink as results go.
        let menu = if searched && side == Side::Top { menu.min_h(height.min(room)) } else { menu };
        let (edge, slide) = if side == Side::Top { (1.0, space::S2) } else { (0.0, -space::S2) };
        let menu = pops(menu, Vec2::new(1.0, edge), slide).anchored_fit(trigger, side, Align::End, MENU_GAP);
        u.layer.borrow_mut().extend([scrim(&format!("{key}-scrim"), Color::TRANSPARENT), menu]);
        if searched {
            tell_option(u, key, &self.pick.options);
        }
    }

    /// How high it is with all of its options.
    fn height(&self) -> f32 {
        let options = &self.pick.options;
        let searched = options.len() > MANY;
        let rows = if searched {
            options.len() as f32 * (high_as(options) + 1.0)
        } else {
            options.iter().map(|o| wrapped(&o.label, self.has_icons()) + 1.0).sum()
        };
        (rows - 1.0 + 8.0).min(TALLEST) + if searched { FIND + self.u.p.hair } else { 0.0 }
    }

    /// What its options are in.
    pub(super) fn listbox(&self) -> El {
        col()
            .role("listbox")
            .label(self.label)
            .w_full()
            .max_h(TALLEST)
            .min_h(0.0)
            .shrink()
            .scroll(ScrollSpec { stick_bottom: false })
            .scroll_edge_fade(12.0)
            .scroll_margin(12.0)
            // Not on the menu, whose shadow it would cut off.
            .clip_rounded(self.u.p.corner(radius::CARD))
    }

    /// The options, with a scroll bar where they are many. Pressing that leaves the keyboard where it is.
    pub(super) fn scrolling(&self, held: &str, listbox: El) -> El {
        let area = format!("{}-options-area", self.key);
        with_scroll_bar(self.u, &area, "listbox", held, listbox).shrink().preserve_focus_on_press(true)
    }
}

/// The options of a menu, one below the other.
pub(super) fn list() -> El {
    col().key("options").w_full().padding(4.0).gap(1.0)
}

/// Chooses an option.
pub(super) fn chooses(pick: &Pick, value: &str) -> impl Fn(&mut AppState) + 'static {
    let (pick, value) = (pick.clone(), value.to_string());
    move |s| s.choose(&pick, &value)
}
