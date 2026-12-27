//! What stands under a list that is too long to show at once.

use rune::{El, row};

use super::{Pressed, Weight, button};
use crate::state::safe;
use crate::theme::Paint;

/// What stands under a list that is too long to show at once.
pub enum Rest {
    /// The others show at a press. The keyboard goes on with the first of them, which has this key.
    More(String),
    /// They do, and can go again.
    Fewer,
}

/// The button under the first of a list that shows the others, or under all of them that leaves the
/// first. It says how many of `what` there are.
pub fn rest(p: Paint, list: &str, count: usize, what: &str, rest: Rest) -> El {
    let (more, place) = (safe(&format!("{list} more")), safe(&format!("{list} rest")));
    let (of, held) = (list.to_string(), place.clone());
    let what = if what.is_empty() { String::new() } else { format!(" {what}") };
    let button = match rest {
        Rest::More(next) => {
            let to = next.clone();
            let label = format!("Show all {count}{what}");
            button(p, &more, &label, Weight::Quiet, true).focus_return(next).pressed_by(move |s, by_key, tx| {
                s.long.shown.insert(of.clone(), usize::MAX);
                // At once, or the rows would be there before their card has the room.
                tx.instant();
                // Nothing moves from under a pointer.
                if by_key {
                    s.scroll.to = Some(to.clone());
                }
            })
        }
        Rest::Fewer => {
            let key = safe(&format!("{list} fewer"));
            let button = button(p, &key, &format!("Show fewer{what}"), Weight::Quiet, true);
            button.focus_return(more).pressed_by(move |s, _, tx| {
                s.long.shown.remove(&of);
                // At once, or what goes would fade out over what stays.
                tx.instant();
                // The list goes from above it.
                tx.keep_on_screen(held.clone());
            })
        }
    };
    row().key(place).w_full().justify_center().child(button)
}
