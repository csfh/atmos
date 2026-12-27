//! `atmos install` and `atmos uninstall`: both programs, the command, the launcher entry and the
//! login service ([`service`]), for this user only.
//!
//! It touches nothing it didn't put there, but for the original Atmos, whose place it takes ([`original`]). What
//! is its own is known by pointing at the installed program, so an earlier install is found under any name.
//!
//! [`service`]: crate::cli::service
//! [`original`]: crate::cli::original

mod installing;
mod launcher;
mod places;
mod removing;
mod updating;

use std::io;
use std::path::Path;

pub use installing::install;
pub use removing::uninstall;
pub use updating::update;

/// Says which path an error is about.
pub fn at<T>(path: &Path, result: io::Result<T>) -> Result<T, String> {
    result.map_err(|e| format!("{}: {e}", path.display()))
}
