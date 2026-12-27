//! What the atmosd service reports, as the window has it. What there is to report is in `atmos-metrics`.
//!
//! [`Feed`] is the window's side. A thread holds the connection: it looks for an atmosd that is gone, asks for what
//! the open hub shows and wakes the window when a reading lands. Changes go the same way, and each is answered once
//! atmosd has read the machine back.

mod feed;
mod link;
#[cfg(test)]
mod tests;

pub use atmos_metrics::*;
pub use feed::{Feed, Picture, Turn, Turned, Work, made_with};
pub use link::{ABSENT, Chosen, Done, HANGS, Missed, Refusal};
