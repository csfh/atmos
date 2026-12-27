//! From what to what something went.

use atmos_protocol::view::Went;

use super::parts::joined;
use crate::theme::type_;

fn change(was: &str, now: &str) -> String {
    format!("{was} → {now}")
}

/// `Old → New` in this room. Both are cut off where they are too long, as the end alone would lose what is
/// new. A part after that, such as whether it is undone, stays.
pub fn change_within(parts: &[String], went: &Went, room: f32) -> String {
    let wide = |words: &str| rune::text::advance(words, type_::HINT);
    let whole = joined(parts);
    let Some(rest) = whole.strip_prefix(&change(&went.was, &went.now)).filter(|_| wide(&whole) > room) else {
        return whole;
    };
    let both = (room - wide(&change("", "")) - wide(rest)).max(0.0);
    // What one of them doesn't need is for the other.
    let share = |own: &str, other: &str| (both - wide(other)).max(both / 2.0).min(wide(own));
    let cut = |words: &str, room: f32| {
        if wide(words) <= room {
            return words.to_string();
        }
        let ends: Vec<usize> = words.char_indices().map(|(at, _)| at).collect();
        let short = |at: usize| format!("{}…", words[..at].trim_end());
        let fits = ends.partition_point(|at| wide(&short(*at)) <= room);
        short(ends[fits.saturating_sub(1)])
    };
    let [was, now] = [&went.was, &went.now];
    change(&cut(was, share(was, now)), &cut(now, share(now, was))) + rest
}
