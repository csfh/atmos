//! How displays sit beside each other, and where one goes that is moved.

use std::collections::BTreeMap;

use crate::metrics::{Action, Call, DisplaysConnectedRow};
use crate::pages::display_name;

/// A display and its place among the others, in points.
#[derive(Clone, PartialEq, Debug)]
pub struct Screen {
    pub name: String,
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl Screen {
    fn by(&self, [dx, dy]: [i32; 2]) -> Screen {
        Screen { x: self.x + dx, y: self.y + dy, ..self.clone() }
    }

    /// How far two reach over each other to the side and down. At zero they are flush, and below
    /// that apart.
    fn shared(&self, other: &Screen) -> [i32; 2] {
        let along = |a: i32, aw: i32, b: i32, bw: i32| (a + aw).min(b + bw) - a.max(b);
        [along(self.x, self.w, other.x, other.w), along(self.y, self.h, other.y, other.h)]
    }

    fn overlaps(&self, other: &Screen) -> bool {
        self.shared(other).iter().all(|&by| by > 0)
    }

    /// Whether the pointer can go from one to the other.
    fn touches(&self, other: &Screen) -> bool {
        matches!(self.shared(other), [0, along] | [along, 0] if along > 0)
    }
}

/// The displays that have a place.
pub fn screens(all: &[DisplaysConnectedRow]) -> Vec<Screen> {
    let placed = all.iter().filter(|d| d.width > 0.0 && d.height > 0.0);
    let screen = |d: &DisplaysConnectedRow| Screen {
        name: d.name.clone(),
        x: d.x as i32,
        y: d.y as i32,
        w: d.width as i32,
        h: d.height as i32,
    };
    placed.map(screen).collect()
}

/// Asks for this arrangement.
pub fn ask(all: &[Screen]) -> Call {
    let spots: Vec<_> = all.iter().map(|s| format!("{}={}x{}", s.name, s.x, s.y)).collect();
    Call::new(Action::DisplaysArrange).with("layout", spots.join(" "))
}

/// The places in `eDP-1=0x0 DP-1=1440x0`, by the names of the displays.
fn spots(layout: &str) -> Option<BTreeMap<&str, [i32; 2]>> {
    let spot = |part: &str| -> Option<[i32; 2]> {
        let (x, y) = part.split_once('x')?;
        Some([x.parse().ok()?, y.parse().ok()?])
    };
    layout.split(' ').map(|part| part.split_once('=').and_then(|(name, at)| Some((name, spot(at)?)))).collect()
}

/// Whether the displays are arranged like this. None if they are not the same ones.
pub fn is(layout: &str, all: &[DisplaysConnectedRow]) -> Option<bool> {
    let (spots, now) = (spots(layout)?, screens(all));
    let same = spots.len() == now.len() && now.iter().all(|s| spots.contains_key(s.name.as_str()));
    same.then(|| now.iter().all(|s| spots[s.name.as_str()] == [s.x, s.y]))
}

/// Asks for a layout that was logged.
pub fn again(layout: &str) -> Call {
    Call::new(Action::DisplaysArrange).with("layout", layout)
}

/// An arrangement in words: `Dell left of Built-in display`.
pub fn told(layout: &str, all: &[DisplaysConnectedRow]) -> Option<String> {
    let spots = spots(layout)?;
    let name = |name: &str| match all.iter().find(|d| d.name == name) {
        Some(d) => display_name(d, all),
        None => name.into(),
    };
    let row = |name: &str| all.iter().find(|d| d.name == name);
    // Along one side, if none reaches past where the next begins.
    let along = |axis: usize, word: &str| {
        let mut order: Vec<_> = spots.iter().map(|(name, at)| (at[axis], *name)).collect();
        order.sort_unstable();
        let long = |of: &str| row(of).map_or(1, |d| [d.width, d.height][axis] as i32);
        let clear = order.windows(2).all(|two| two[0].0 + long(two[0].1) <= two[1].0);
        clear.then(|| order.iter().map(|(_, of)| name(of)).collect::<Vec<_>>().join(word))
    };
    let listed = || spots.keys().map(|of| name(of)).collect::<Vec<_>>().join(", ");
    Some(along(0, " left of ").or_else(|| along(1, " above ")).unwrap_or_else(listed))
}

/// What the log says about a new arrangement, `Displays: eDP-1=0x0 DP-1=1440x0 → …`, in words.
pub fn told_change(change: &str, all: &[DisplaysConnectedRow]) -> Option<String> {
    let (was, now) = change.strip_prefix("Displays: ")?.split_once(" → ")?;
    let (was, now) = (told(was, all)?, told(now, all)?);
    Some(if was == now { format!("{now}, moved along") } else { format!("{was} → {now}") })
}

/// The corners around all of them: left, top, right and bottom.
pub fn around(all: &[Screen]) -> [i32; 4] {
    let least = |of: fn(&Screen) -> i32| all.iter().map(of).min().unwrap_or(0);
    let most = |of: fn(&Screen) -> i32| all.iter().map(of).max().unwrap_or(0);
    [least(|s| s.x), least(|s| s.y), most(|s| s.x + s.w), most(|s| s.y + s.h)]
}

/// Those that can be reached from the first, and the others.
fn reached(all: &[Screen]) -> (Vec<Screen>, Vec<Screen>) {
    let mut rest = all.to_vec();
    let mut found: Vec<Screen> = rest.drain(..rest.len().min(1)).collect();
    let mut i = 0;
    while i < found.len() {
        let (near, far) = rest.into_iter().partition(|s| s.touches(&found[i]));
        found.extend::<Vec<_>>(near);
        rest = far;
        i += 1;
    }
    (found, rest)
}

/// How `group` has to move to touch `fixed` as near as can be to where it would be after `wanted`,
/// without lying over any. Within `snap` of being flush at an edge or centered, it is.
fn attach(fixed: &[Screen], group: &[Screen], wanted: [i32; 2], snap: i32) -> Option<([i32; 2], i64)> {
    // The place along the edge that they share.
    let along = |at: i32, size: i32, of: i32, whole: i32| {
        let flush = [of, of + whole - size, of + (whole - size) / 2];
        let near = flush.into_iter().min_by_key(|to| (to - at).abs()).filter(|to| (to - at).abs() <= snap);
        // A quarter of the smaller is enough to find the way.
        let least = size.min(whole) / 4;
        let mut spots = flush.to_vec();
        spots.push(near.unwrap_or(at.clamp(of - size + least, of + whole - least)));
        spots
    };
    let mut spots: Vec<[i32; 2]> = Vec::new();
    for g in group {
        for f in fixed {
            let [x, y] = [g.x + wanted[0], g.y + wanted[1]];
            for x in [f.x - g.w, f.x + f.w] {
                spots.extend(along(y, g.h, f.y, f.h).into_iter().map(|y| [x - g.x, y - g.y]));
            }
            for y in [f.y - g.h, f.y + f.h] {
                spots.extend(along(x, g.w, f.x, f.w).into_iter().map(|x| [x - g.x, y - g.y]));
            }
        }
    }
    let clear = |by: &[i32; 2]| !group.iter().any(|g| fixed.iter().any(|f| f.overlaps(&g.by(*by))));
    let far = |by: [i32; 2]| [0, 1].map(|i| i64::from(by[i] - wanted[i]).pow(2)).iter().sum::<i64>();
    spots.into_iter().filter(clear).map(|by| (by, far(by))).min_by_key(|(_, far)| *far)
}

/// Closes the gaps that one leaves behind that was between others. The first stays where it is.
fn closed(all: &[Screen]) -> Vec<Screen> {
    let (mut found, mut rest) = reached(all);
    while !rest.is_empty() {
        let (group, others) = reached(&rest);
        let Some((by, _)) = attach(&found, &group, [0, 0], 0) else { break };
        found.extend(group.iter().map(|s| s.by(by)));
        rest = others;
    }
    found
}

/// How far it is from the middle of all of them, across and down, to where any of them may go: each fits
/// on every side of the others.
pub fn reach(all: &[Screen]) -> [i32; 2] {
    let [left, top, right, bottom] = around(all);
    let (x, y) = ((left + right) / 2, (top + bottom) / 2);
    let mut far = [right - x, bottom - y];
    for one in all {
        let others: Vec<_> = all.iter().filter(|s| s.name != one.name).cloned().collect();
        let [left, top, right, bottom] = around(&others);
        far[0] = far[0].max(x - left + one.w).max(right + one.w - x);
        far[1] = far[1].max(y - top + one.h).max(bottom + one.h - y);
    }
    far
}

/// The arrangement after one is moved by this much, in the same order and from zero. It goes to the
/// nearest place where all can be reached.
pub fn moved(all: &[Screen], name: &str, wanted: [i32; 2], snap: i32) -> Vec<Screen> {
    let Some(one) = all.iter().find(|s| s.name == name) else { return all.to_vec() };
    let others: Vec<_> = all.iter().filter(|s| s.name != name).cloned().collect();
    // Between others it holds them together, so away from there they have to close up, to either side.
    let mut kept = vec![others.clone()];
    for first in 0..others.len() {
        let mut from = others.clone();
        from.swap(0, first);
        kept.push(closed(&from));
    }
    let ways = kept.iter().map(|others| {
        let (by, far) = attach(others, std::slice::from_ref(one), wanted, snap)?;
        let mut next = others.clone();
        next.push(one.by(by));
        reached(&next).1.is_empty().then_some((next, far))
    });
    let Some((next, _)) = ways.flatten().min_by_key(|(_, far)| *far) else { return all.to_vec() };
    let [left, top, ..] = around(&next);
    let place = |s: &Screen| next.iter().find(|n| n.name == s.name).map(|n| n.by([-left, -top]));
    all.iter().filter_map(place).collect()
}

/// The arrangement after one goes a step to the side or up or down, as the arrow keys have it: to
/// the next place that differs.
pub fn stepped(all: &[Screen], name: &str, [x, y]: [i32; 2]) -> Option<Vec<Screen>> {
    let one = all.iter().find(|s| s.name == name)?;
    let [left, top, right, bottom] = around(all);
    let now = moved(all, name, [0, 0], 0);
    let step = (if x != 0 { one.w } else { one.h } / 8).max(1);
    let most = 2 * (right - left).max(bottom - top);
    (1..=most / step).map(|n| moved(all, name, [x * n * step, y * n * step], step / 2)).find(|next| {
        // Relative to the others it has to have gone that way, and not only been moved over.
        let ahead = |all: &[Screen]| {
            let one = all.iter().find(|s| s.name == name).map_or(0, |s| (2 * s.x + s.w) * x + (2 * s.y + s.h) * y);
            let rest = all.iter().filter(|s| s.name != name).map(|s| (2 * s.x + s.w) * x + (2 * s.y + s.h) * y);
            i64::from(one) * (all.len() as i64 - 1) - rest.map(i64::from).sum::<i64>()
        };
        *next != now && ahead(next) > ahead(&now)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn screen(name: &str, [x, y, w, h]: [i32; 4]) -> Screen {
        Screen { name: name.into(), x, y, w, h }
    }

    fn at(all: &[Screen]) -> Vec<[i32; 2]> {
        all.iter().map(|s| [s.x, s.y]).collect()
    }

    /// A laptop of 1440 by 960, and to its right a larger screen.
    fn two() -> Vec<Screen> {
        vec![screen("a", [0, 0, 1440, 960]), screen("b", [1440, 0, 1920, 1080])]
    }

    fn row() -> Vec<Screen> {
        ["a", "b", "c"].iter().zip(0..).map(|(name, i)| screen(name, [i * 100, 0, 100, 80])).collect()
    }

    #[test]
    fn a_moved_display_goes_to_the_nearest_side() {
        let place = |dx, dy| at(&moved(&two(), "b", [dx, dy], 60));
        assert_eq!(place(0, 0), [[0, 0], [1440, 0]]);
        assert_eq!(place(200, 30), [[0, 0], [1440, 0]]);
        // To the left, and everything counts from zero again.
        assert_eq!(place(-3300, 0), [[1920, 0], [0, 0]]);
        // Above, near the middle.
        assert_eq!(place(-1700, -1000), [[240, 1080], [0, 0]]);
        // Flush at the bottom, and anywhere that isn't near an edge or the middle.
        assert_eq!(place(0, -140), [[0, 120], [1440, 0]]);
        assert_eq!(place(0, 300), [[0, 0], [1440, 300]]);
        // It can't slip past the corner.
        assert_eq!(place(0, 5000)[1][1], 960);
        assert_eq!(moved(&two(), "gone", [10, 10], 0), two());
    }

    #[test]
    fn what_was_between_others_leaves_no_gap() {
        let place = |name, dx| at(&moved(&row(), name, [dx, 0], 5));
        assert_eq!(place("b", 30), [[0, 0], [100, 0], [200, 0]]);
        assert_eq!(place("b", 100), [[0, 0], [200, 0], [100, 0]]);
        assert_eq!(place("b", -100), [[100, 0], [0, 0], [200, 0]]);
        assert_eq!(place("a", 230), [[200, 0], [0, 0], [100, 0]]);
    }

    /// Wherever one is dropped, none is over another or out of reach.
    #[test]
    fn every_arrangement_works() {
        let odd = vec![
            screen("a", [0, 0, 1440, 960]),
            screen("b", [1440, -300, 1080, 1920]),
            screen("c", [200, 960, 800, 600]),
            screen("d", [2520, 0, 2560, 1440]),
        ];
        for all in [two(), row(), odd] {
            for one in &all {
                for x in (-6000..=6000).step_by(500) {
                    for y in (-3000..=3000).step_by(375) {
                        let next = moved(&all, &one.name, [x, y], 40);
                        assert_eq!(next.len(), all.len());
                        assert!(reached(&next).1.is_empty(), "{} by {x}, {y}: {next:?}", one.name);
                        let over = |(i, s): (usize, &Screen)| next[i + 1..].iter().any(|t| s.overlaps(t));
                        assert!(!next.iter().enumerate().any(over), "{} by {x}, {y}: {next:?}", one.name);
                        assert_eq!(around(&next)[..2], [0, 0]);
                    }
                }
            }
        }
    }

    #[test]
    fn the_arrow_keys_reach_every_side() {
        let left = [-1, 0];
        let mut all = two();
        for _ in 0..20 {
            match stepped(&all, "b", left) {
                Some(next) => all = next,
                None => break,
            }
        }
        assert_eq!(all[1].x, 0);
        assert_eq!(all[0].x, 1920);
        assert_eq!(stepped(&all, "b", left), None, "it goes on without end");
        let up = stepped(&two(), "b", [0, -1]).unwrap();
        assert!(up[1].y < up[0].y, "{up:?}");
    }

    #[test]
    fn the_places_are_written_for_atmosd() {
        assert_eq!(ask(&two()).args, [("layout", "a=0x0 b=1440x0".into())]);
    }
}
