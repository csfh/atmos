//! Whether atmosd records history in the background.

use serde_json::json;

use crate::cli::Atmosd;

const RECORDS: &str = "history.collecting";

pub(super) fn record(on: bool) -> Result<(), String> {
    Atmosd::running()?.ask(json!({"op": "metrics.set", "key": RECORDS, "value": on}))?;
    say!("{}", if on { "Recording history in the background." } else { "Paused. Open pages stay live." });
    Ok(())
}

/// Whether it does, in words.
pub(super) fn recording(atmosd: &mut Atmosd) -> Result<String, String> {
    let answer = atmosd.ask(json!({"op": "metrics.get", "names": [RECORDS]}))?;
    let reading = &answer["readings"][0];
    Ok(match reading["values"][""].as_bool() {
        Some(true) => "recording in the background".into(),
        Some(false) => "paused".into(),
        None => format!("not available: {}", reading["reason"].as_str().unwrap_or_default()),
    })
}
