//! Which of many wallpapers show at first.

use atmos_protocol::view::Choice;

use crate::state::WALLPAPERS;

/// Puts first what was in use and would be cut off behind the others. What is in sight stays where it is when it is
/// chosen.
pub(super) fn in_sight<'a>(all: &[&'a Choice], used: &[&str]) -> Vec<&'a Choice> {
    let used: Vec<usize> = used.iter().filter_map(|key| all.iter().position(|one| one.key == **key)).collect();
    // Each that goes first may push out another.
    let mut first = Vec::new();
    loop {
        let room = WALLPAPERS.saturating_sub(first.len());
        let cut: Vec<usize> = used.iter().copied().filter(|at| *at >= room).collect();
        if cut.len() == first.len() {
            break;
        }
        first = cut;
    }
    let rest = (0..all.len()).filter(|at| !first.contains(at));
    first.iter().copied().chain(rest).take(WALLPAPERS).map(|at| all[at]).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_was_in_use_stays_in_sight() {
        let all: Vec<_> = ('a'..='j').map(|key| Choice { key: key.into(), ..Choice::default() }).collect();
        let all: Vec<_> = all.iter().collect();
        let shown = |used: &[&str]| in_sight(&all, used).iter().map(|one| &*one.key).collect::<String>();
        assert_eq!(shown(&[]), "abcdef");
        assert_eq!(shown(&["b"]), "abcdef");
        assert_eq!(shown(&["h"]), "habcde");
        // The first of them pushes the other out of sight.
        assert_eq!(shown(&["h", "f"]), "hfabcd");
        assert_eq!(shown(&["gone"]), "abcdef");
    }
}
