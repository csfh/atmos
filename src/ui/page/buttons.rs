//! The buttons of rows, and what pressing them does.

use atmos_protocol::view::{Button, Entry, Switch};
use rune::{El, Side, Tx};

use crate::state::{AppState, Offer, Offering, safe};
use crate::ui::icons;
use crate::ui::kit::{CONTROL, Pressed, TIP_DELAY, Ui, Weight, button, icon_button, tipped};

/// Whether what a button does is under way.
fn is_busy(s: &AppState, b: &Button) -> bool {
    b.does.as_ref().is_some_and(|does| s.feed.is_busy(&does.key))
}

/// Whether what a button does can be done now.
fn can_press(s: &AppState, b: &Button) -> bool {
    !b.copies.is_empty() || !s.alone() && b.waits.is_empty()
}

/// A button that does something at once, or asks first.
pub(super) fn press(u: &Ui, key: &str, about: &str, b: &Button, weight: Weight) -> El {
    // Those of a page are mostly called by what they do: "Scan for networks" with "Scan" on its button. In a list
    // the name is that of a thing, and an app may be called Open Office.
    let ours = !matches!(weight, Weight::Quiet);
    let says_it = |about: &str| {
        about.strip_prefix(&*b.label).is_some_and(|rest| rest.is_empty() || ours && rest.starts_with(' '))
    };
    let spoken = if says_it(about) { about.to_string() } else { format!("{}: {about}", b.label) };
    let own = safe(key);
    let copied = u.s.copied.as_ref().is_some_and(|(of, _)| *of == own);
    let (label, spoken) = if copied { ("Copied", "Copied".into()) } else { (&*b.label, spoken) };
    if !can_press(u.s, b) {
        let button = button(u.p, &own, label, weight, false).label(spoken);
        return if u.s.alone() { u.served(&own, button) } else { button };
    }
    let busy = is_busy(u.s, b);
    let button = button(u.p, &own, label, weight, !busy).focusable(true).label(spoken);
    let button = if b.copies.is_empty() { u.served(&own, button) } else { button };
    let b = b.clone();
    button.pressed_tx(move |s: &mut AppState, tx: &mut Tx| {
        // It keeps the focus, for when what it started is done.
        if !busy {
            s.note_focus(Some(&own));
            s.press(&b, &own, tx);
        }
    })
}

/// The key of the button that opens the menu of a row.
pub(super) fn more_key(row: &str) -> String {
    safe(&format!("{row} more"))
}

/// The key of the button that leads to the page of what a row is about, and what it is called.
pub(super) fn show_key(row: &str) -> String {
    safe(&format!("{row} show"))
}

pub(super) const SHOW: &str = "Show";

/// What the buttons of an entry do, for the menu of its row, in the order that they stand there, and then what only
/// the menu has. What copies has its own line there.
pub(super) fn acts(u: &Ui, key: &str, entry: &Entry) -> Vec<Offering> {
    let act = |b: &Button, own: String| {
        (b.label.clone(), "", Offer::Press(b.clone(), own), can_press(u.s, b) && !is_busy(u.s, b))
    };
    let does = |(_, b): &(usize, &Button)| b.copies.is_empty();
    let own = entry.buttons.iter().enumerate().filter(does);
    let own = own.map(|(i, b)| act(b, safe(&format!("{key} button {i}"))));
    let show = entry.leads.iter().map(|to| (SHOW.into(), "", Offer::Lead(to.clone(), show_key(key)), true));
    // What has no button of its own is done with that of the menu.
    let others = entry.asides.iter().map(|b| act(b, more_key(key)));
    own.chain(show).chain(others).collect()
}

/// The button that mutes what a slider in the row `key` is for.
pub(super) fn mute_button(u: &Ui, key: &str, name: &str, mute: &Switch) -> El {
    const MUTE: &str = "Mute";
    let own = format!("{key} mute");
    let (on, _) = u.s.feed.flipped(mute);
    let glyph = if on { &icons::MUTED } else { &icons::SOUND };
    let (focus, mute) = (own.clone(), mute.clone());
    let button = icon_button(u.p, &own, glyph, &format!("{MUTE}: {name}"), CONTROL).role("switch").checked(on);
    let button = button.pressed(move |s: &mut AppState| {
        s.note_focus(Some(&focus));
        s.flip(&mute);
    });
    let button = tipped(u, button, &own, if on { "Unmute" } else { MUTE }, (Side::Top, TIP_DELAY));
    u.served(&own, button)
}
