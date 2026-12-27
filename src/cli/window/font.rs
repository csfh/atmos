//! The font that the window writes code in. Rune takes fonts only as a window opens, so it is asked for before that.

use atmos_protocol::wire::Value;
use serde::Deserialize;
use serde_json::json;

use crate::cli::Atmosd;
use crate::theme::Font;

/// The one that is set for terminals. Without it the window has another.
pub fn code_font(atmosd: &mut Atmosd) -> Option<Font> {
    #[derive(Deserialize)]
    struct Sent {
        family: String,
        data: Value,
    }
    let sent: Sent = atmosd.ask_for(json!({"op": "fonts.code"})).ok()?;
    Some(Font { family: sent.family, data: sent.data.into_bytes().ok()? })
}
