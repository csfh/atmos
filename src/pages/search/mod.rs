//! What the search in the sidebar finds.

mod index;
mod matching;
mod options;
mod query;
mod reasons;
mod settings;
mod synonyms;
#[cfg(test)]
mod tests;
mod things;

pub use matching::{nearly, resembles};
pub use options::{known_as, options};
pub use query::{telling, without_asides};
pub use reasons::{found_in, marks, told_by};
pub use settings::{MOST, any_called, find, finding, fitting};
pub use things::{Names, THINGS, is_app_before, is_named, things, things_like, things_to_do};
