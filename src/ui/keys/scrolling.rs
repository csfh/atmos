//! Scrolls the page with keys.

use rune::{Key, KeyEvent, Mods, Spring, Tx};

use crate::state::{AppState, page_key};
use crate::ui::focus::focused;
use crate::ui::kit;

/// Scrolls the page with the keys that do so in a browser. Rune does it from a control in the page,
/// but a page that was just opened has the focus nowhere, or in the sidebar.
pub(in crate::ui) fn scroll(s: &AppState, ev: &KeyEvent, tx: &mut Tx) -> bool {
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
    let ([at, most], shows) = (s.scroll.at.get(), s.scroll.height.get());
    let far = (shows - kit::LOW_ROW - kit::TALL_ROW).max(shows / 2.0);
    tx.scroll_to_instant(page_key(s.active_hub), 0.0, (at + by * far).clamp(0.0, most.max(0.0)));
}

/// Scrolls the page a little with an arrow, wherever in it the focus is. Pressed again before it is there, it
/// goes on from where it was going.
pub(super) fn nudge(s: &mut AppState, ev: &KeyEvent, tx: &mut Tx) -> bool {
    /// About a row of settings.
    const STEP: f32 = 60.0;
    if s.overlay.is_some() {
        return false;
    }
    let [at, most] = s.scroll.at.get();
    let under_way = |&(from, to): &(f32, f32)| from.min(to) < at && at < from.max(to);
    let from = s.scroll.gliding.filter(under_way).map_or(at, |(_, to)| to);
    let to = (from + if ev.key == Key::Down { STEP } else { -STEP }).clamp(0.0, most.max(0.0));
    s.scroll.gliding = Some((at, to));
    tx.scroll_to_with(page_key(s.active_hub), 0.0, to, Spring::new(0.18, 0.0));
    true
}
