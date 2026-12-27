//! Displays that somebody moves among the others. Where they may stand is for atmosd to say.

use atmos_protocol::view::{Call, Placed};
use serde_json::json;

use super::AppState;
use crate::feed::Work;

/// A display that is dragged.
#[derive(Clone, PartialEq, Debug)]
pub struct Held {
    pub name: String,
    /// How far, as the displays measure it.
    pub by: [i64; 2],
    /// It was let go, and goes to where atmosd says it would be.
    pub dropped: bool,
}

/// Displays that were moved, until atmosd says where they are now.
#[derive(Clone, PartialEq, Debug)]
pub struct Arranged {
    /// The key of that change.
    pub key: String,
    pub to: Vec<Placed>,
}

impl AppState {
    /// Drags a display this far. Edges that are nearer to another than `snap` line up with it.
    pub fn hold_display(&mut self, name: &str, by: [i64; 2], snap: i64) {
        if self.hand.held.as_ref().is_some_and(|held| held.name == name && held.by == by) {
            return;
        }
        self.hand.held = Some(Held { name: name.into(), by, dropped: false });
        self.feed.move_display(name, &json!({"by": {"x": by[0], "y": by[1]}, "snap": snap}));
    }

    /// Lets go of it where it is.
    pub fn drop_display(&mut self) {
        if let Some(held) = &mut self.hand.held {
            held.dropped = true;
        }
        self.settle_display();
    }

    /// Lets go of it where it was.
    pub fn release_display(&mut self) {
        self.hand.held = None;
        self.feed.forget_moved();
    }

    /// Moves a display to another side of the others, with an arrow.
    pub fn step_display(&mut self, name: &str, to: [i64; 2]) {
        self.hand.held = Some(Held { name: name.into(), by: [0, 0], dropped: true });
        self.feed.move_display(name, &json!({"step": {"x": to[0], "y": to[1]}}));
    }

    /// Puts the displays where the one that was let go has them, once atmosd has said where that is, and forgets
    /// where they went once they are there. It may be taken back. Says whether that changed anything.
    pub fn settle_display(&mut self) -> bool {
        let there = |arranged: &mut Arranged| self.feed.work(&arranged.key) != Some(&Work::Busy);
        let there = self.hand.arranged.take_if(there).is_some();
        if !self.hand.held.as_ref().is_some_and(|held| held.dropped) || self.feed.is_moving() {
            return there;
        }
        self.hand.held = None;
        let moved = self.feed.moved().cloned();
        self.feed.forget_moved();
        if let Some((does, to)) = moved.and_then(|moved| Some((moved.does?, moved.displays))) {
            self.arrange(&does, to);
        }
        true
    }

    fn arrange(&mut self, does: &Call, to: Vec<Placed>) {
        self.run(does);
        self.hand.arranged = Some(Arranged { key: does.key.clone(), to });
    }
}
