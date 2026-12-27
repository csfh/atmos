//! How atmosd is doing, at the top of the window, and what can be done with it.

mod actions;
mod lost;
mod menu;

use rune::tok::space;
use rune::{Color, El, Transition, el, icon, text};

pub use lost::{LOST, REOPEN, until, why};

use crate::theme::type_;
use crate::ui::icons;
use crate::ui::kit::{self, Ui};

/// What the menu is called among those that can be open.
pub const MENU: &str = "service";
const TRIGGER: &str = "live";

/// One ring that spreads from the dot and is gone.
const SPREADS: &[rune::Beat] = &[rune::Beat::new(0.0).opacity(0.5), rune::Beat::new(0.8).opacity(0.0).scale(3.0)];

/// Whether what the pages show is current. It opens a menu.
pub fn status(u: &Ui) -> El {
    let (color, said) = now(u);
    if u.s.shows_menu(MENU) {
        menu::menu(u);
    }
    kit::menu_trigger(u, TRIGGER, MENU)
        .h(28.0)
        .px(space::S2)
        .gap(6.0)
        .center_y()
        .label(format!("Service: {said}"))
        .child(el().key("dot").size(6.0, 6.0).radius(3.0).fill(color).children(ring(u, color)).a11y_hidden())
        .child(text(said).key("status").font(type_::LABEL).color(u.p.t.text_secondary).a11y_hidden())
        .child(icon(&icons::CHEVRON_DOWN, 14.0).key("chevron").color(u.p.t.text_secondary).a11y_hidden())
}

/// The color of the dot, and what it says.
fn now(u: &Ui) -> (Color, &'static str) {
    let (s, p) = (u.s, u.p);
    // Why it is gone is told over the page, once it is gone for longer than a restart takes.
    match s.feed.lost() {
        _ if s.feed.restarting() => (p.warn_dot, "Restarting…"),
        Some(_) if s.alone() => (p.warn_dot, "Not connected"),
        Some(_) => (p.warn_dot, "Connecting…"),
        None if !s.feed.heard() => (p.text_tertiary, "Connecting…"),
        None => (p.ok_dot, "Live"),
    }
}

/// What spreads from the dot with each beat.
fn ring(u: &Ui, color: Color) -> Option<El> {
    let feed = &u.s.feed;
    let live = feed.lost().is_none() && feed.heard() && !feed.restarting();
    (live && u.s.beats > 0).then(|| {
        el().key(format!("ring-{}", u.s.beats))
            .size(6.0, 6.0)
            .absolute(0.0, 0.0)
            .radius(3.0)
            .fill(color)
            .transition(Transition::none())
            .sequence(rune::Sequence::new(SPREADS))
    })
}
