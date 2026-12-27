//! What a control shows from when it is used until atmosd has done what it asks for: what it is to be then.

use super::Feed;
use atmos_protocol::view::{Call, Entry, Pick, Slide, Switch};
use serde_json::Value as Json;

impl Feed {
    /// What was asked for and isn't answered yet, the latest first.
    fn asked(&self) -> impl Iterator<Item = &Call> {
        self.ahead.iter().chain(self.jobs.values().rev().map(|job| &job.call))
    }

    /// Whether a switch is on, and what flips it.
    pub fn flipped<'a>(&self, switch: &'a Switch) -> (bool, &'a Call) {
        let turned = self.asked().find(|call| **call == switch.turns || **call == switch.back);
        match turned {
            Some(call) if *call == switch.turns => (!switch.on, &switch.back),
            _ => (switch.on, &switch.turns),
        }
    }

    /// Which of its options a menu has chosen.
    pub fn picked<'a>(&self, pick: &'a Pick) -> &'a str {
        let chooses = |call: &Call| pick.options.iter().find(|option| pick.call(&option.value) == *call);
        self.asked().find_map(chooses).map_or(&pick.now, |option| &option.value)
    }

    /// Where a slider is that nobody holds.
    pub fn level(&self, slide: &Slide) -> Option<f64> {
        let moves = |call: &Call| if call.is_like(&slide.does) { slide.asked_for(call) } else { None };
        self.asked().find_map(moves).or(slide.value)
    }

    /// What a setting is to be, if that is asked for and isn't answered yet. It is for what shows it without being its
    /// control.
    pub fn setting(&self, name: &str) -> Option<&Json> {
        self.asked().find(|call| call.op == "metrics.set" && call.name == name).map(|call| &call.value)
    }

    /// Rows in the order that was asked for last. Those that nobody can move stay in their places.
    pub fn in_order<'a>(&self, mut rows: Vec<&'a Entry>) -> Vec<&'a Entry> {
        let places: Vec<usize> = (0..rows.len()).filter(|&at| rows[at].moves.is_some()).collect();
        let mut movable: Vec<_> = places.iter().map(|&at| rows[at]).collect();
        for call in self.jobs.values().map(|job| &job.call) {
            let is_it = |row: &&Entry| row.moves.as_ref().is_some_and(|moves| call.is_like(moves));
            let (Some(from), Some(to)) = (movable.iter().position(is_it), call.value["at"].as_u64()) else { continue };
            let row = movable.remove(from);
            movable.insert((to as usize).min(movable.len()), row);
        }
        for (at, row) in places.into_iter().zip(movable) {
            rows[at] = row;
        }
        rows
    }

    /// Shows what a control is about to ask for, which isn't asked for yet.
    pub fn foresee(&mut self, call: Call) {
        self.ahead = Some(call);
    }

    /// What was foreseen last, to ask for it now.
    pub fn take_foreseen(&mut self) -> Option<Call> {
        self.ahead.take()
    }
}
