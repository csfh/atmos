//! What has the focus on a page that was just opened.

use rune::{El, Transition, el};

use crate::state::{AppState, Landing, safe};
use crate::ui::kit::Ui;

/// The key of `landing`, and of what is in it while the page is read.
pub const LANDING: &str = "landing";
pub(super) const ARRIVING: &str = "arriving";

/// Takes the focus from wherever it is, for [`landing`] to have it once this goes, with the next frame. Nothing was
/// pressed in this window that could hand it on.
pub(in crate::ui) fn fetch(s: &AppState) -> Option<El> {
    let taker = || el().key("fetcher").size(1.0, 1.0).focusable(true).no_focus_ring();
    let fetch = || el().key("fetch").absolute(0.0, 0.0).transition(Transition::none()).focus_return(LANDING);
    s.arrival.fetching.then(|| fetch().modal(true, |_: &mut AppState| ()).child(taker()))
}

/// Has the focus of what opened the page, until that goes on: to what it was opened for, as soon as that
/// has been read, or else with Tab to the first thing on the page. Rune hands the focus on when an
/// element goes, from the inside out: what has nothing to press leaves it at the start.
pub(in crate::ui) fn landing(u: &Ui) -> Option<El> {
    let spot = |key| el().key(key).absolute(0.0, 0.0).size(1.0, 1.0).focus_return(LANDING);
    let holds = |spot: El| spot.focusable(true).no_focus_ring();
    let start = || holds(spot(LANDING)).role("group").label(u.s.active_hub.label());
    let arriving = || holds(spot(ARRIVING)).role("status").label("Loading");
    let arrival = &u.s.arrival;
    let to = match arrival.landing.as_ref()? {
        Landing::Start => return Some(spot("start").child(start())),
        Landing::Sought => arrival.sought.as_deref().filter(|_| arrival.place.is_none()).map(safe),
        Landing::At(key) => Some(key.clone()),
    };
    Some(spot(LANDING).child(match to {
        Some(key) => arriving().focus_return(key),
        None => arriving(),
    }))
}
