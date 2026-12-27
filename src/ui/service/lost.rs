//! What is said while there is no atmosd to say it.

use crate::feed::Lost;

/// It may well be running.
pub const LOST: &str = "Not connected to the Atmos service";

/// For a window that is older than the service, or has none. It is started with a window.
pub const REOPEN: &str = "Reopen Atmos";

/// Why, below [`LOST`], which has named the service.
pub fn why(lost: &Lost) -> String {
    let said = match lost {
        Lost::Absent => "It isn't running.",
        Lost::Hangs => "It stopped answering. If that lasts, it is restarted.",
        Lost::Stopped => "It stopped.",
        Lost::Updated => "Atmos was updated while it was open.",
        Lost::Mismatched => {
            "It is from a different build. Reopen Atmos. If that doesn't help, run `atmos install`."
        }
        Lost::Failed(why) => return format!("The connection failed: {}.", why.trim_end_matches('.')),
    };
    said.into()
}

/// What brings the connection back, after "Until".
pub fn until(lost: &Lost) -> &'static str {
    if *lost == Lost::Updated { "you reopen it" } else { "the connection is back" }
}
