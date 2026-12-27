//! The highlight of a list that the keyboard moves through, which the pointer moves too.

use rune::El;

use crate::state::AppState;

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
