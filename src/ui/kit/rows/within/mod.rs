//! Cutting what stands below a name to the room there is, where it can best do without.

mod change;
mod parts;
mod passage;
mod path;
mod sentence;

pub use change::change_within;
pub use parts::{code_within, folder_within, joined, parts_within};
pub use passage::passage;
pub use path::{is_path, path_within};
