//! The first control of a row.

use crate::state::{AppState, safe};

/// The control that Rune gives the focus of a row to, if it is one that can be told from its key. The
/// row itself is among them where that is what is pressed.
pub fn first_control(s: &AppState, row: &str, shown: impl Fn(&str) -> bool) -> Option<String> {
    let pick = s.feed.page().and_then(|page| page.item(row)?.pick.as_ref());
    let chosen = pick.map(|pick| format!("-{}", safe(s.feed.picked(pick))));
    let ends = ["-slider", "-trigger", " open", " count", " button", " button 0", " copy"].map(String::from);
    ends.into_iter().chain(chosen).chain([String::new()]).map(|end| format!("{row}{end}")).find(|key| shown(key))
}
