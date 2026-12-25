//! Names of settings and values, for people.

mod hints;
mod logged;
mod values;

pub use hints::{absent, hint, is_folder, may_be_empty, opens};
pub use logged::shown_as;
pub(crate) use logged::{deed, label, logged};
pub use values::{is_a_list, is_of_use_elsewhere, option_label, write, write_with_time};

/// `power-saver` as `Power saver`.
pub(super) fn titled(slug: &str) -> String {
    capital(&slug.replace(['-', '_'], " "))
}

/// Words with a capital in front.
pub(crate) fn capital(words: &str) -> String {
    let mut letters = words.chars();
    letters.next().map_or_else(String::new, |first| first.to_uppercase().chain(letters).collect())
}
