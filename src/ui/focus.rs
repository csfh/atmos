//! Where the keyboard focus goes when a page opens, and how it is shown.

use rune::{El, Key, KeyEvent, Tx, el};

use super::kit::{self, Ui};
use crate::metrics::Metric;
use crate::state::{AppState, Landing, Ringed};

/// Takes the focus from wherever it is, for [`landing`] to have it once this goes, with the next frame. Nothing was
/// pressed in this window that could hand it on.
pub(super) fn fetch(s: &AppState) -> Option<El> {
    let taker = || el().key("fetcher").size(1.0, 1.0).focusable(true).no_focus_ring();
    let fetch = || el().key("fetch").absolute(0.0, 0.0).transition(rune::Transition::none()).focus_return(LANDING);
    s.arrival.fetching.then(|| fetch().modal(true, |_: &mut AppState| ()).child(taker()))
}

/// Has the focus of what opened the page, until that goes on: to what it was opened for, as soon as that
/// has been read, or else with Tab to the first thing on the page. Rune hands the focus on when an
/// element goes, from the inside out: what has nothing to press leaves it at the start.
pub(super) fn landing(u: &Ui) -> Option<El> {
    let spot = |key| el().key(key).absolute(0.0, 0.0).size(1.0, 1.0).focus_return(LANDING);
    let holds = |spot: El| spot.focusable(true).no_focus_ring();
    Some(match u.s.arrival.landing.as_ref()? {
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
pub(super) fn focused(tx: &Tx) -> Option<&str> {
    tx.focused().filter(|&key| key != LANDING && key != ARRIVING)
}

/// The key of `landing`, and of what is in it while the page is read.
pub const LANDING: &str = "landing";
const ARRIVING: &str = "arriving";

/// Nothing is seen at the start of a page, so Tab must not come by there once the focus is elsewhere.
fn leave_start(s: &mut AppState, there: bool) {
    s.arrival.landing.take_if(|landing| *landing == Landing::Start && !there);
}

/// Tab moves the focus, and only says from where. It is heard here before it does.
pub(super) fn note_tab(s: &mut AppState, ev: &KeyEvent, tx: &mut Tx) -> bool {
    if ev.key == Key::Tab {
        leave_start(s, tx.focused() == Some(LANDING));
        s.tips.on = None;
        s.focus.moving = true;
        s.select_fields();
        s.note_focus(tx.focused());
    }
    false
}

/// Shows the tooltip of what the keys have just moved the focus to. That is known once they are
/// released. Held down, they pass by a lot that nobody needs to be told about.
pub(super) fn note_arrival(s: &mut AppState, ev: &KeyEvent, tx: &mut Tx) -> bool {
    if ev.key == Key::Tab {
        leave_start(s, tx.focused() == Some(LANDING));
    }
    if ev.key == Key::Enter && std::mem::take(&mut s.arrival.pressed) {
        // To Rune, Return isn't a key that moves the focus, but here it has.
        s.arrival.ringed = focused(tx).map(|key| Ringed::Control(key.into()));
        s.arrival.hasty = tx.focused() == Some(ARRIVING);
        return s.arrival.ringed.is_some();
    }
    let elsewhere = |ringed: &mut Ringed| match ringed {
        Ringed::Control(key) => tx.focused() != Some(key.as_str()),
        Ringed::In(row, _) => !tx.focused().is_some_and(|key| key.starts_with(row.as_str())),
    };
    let ringed = s.arrival.ringed.take_if(elsewhere).is_some();
    if ev.key == Key::Tab {
        s.toasts.reached = tx.focused().is_some_and(|key| key.starts_with("toast-"));
        // From a dialog or a menu it goes back to where it was.
        if s.overlay.is_none() {
            s.reach(tx.focused());
        }
    }
    let arrows = matches!(ev.key, Key::Left | Key::Right | Key::Up | Key::Down) && s.tips.on.is_some();
    let Some(key) = tx.focused().filter(|_| ev.key == Key::Tab || arrows) else { return ringed };
    s.tips.on = Some(key.into());
    // Or else it isn't drawn.
    true
}
