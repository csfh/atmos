//! What atmosd says over the connection.

use serde::Deserialize;
use serde_json::Value as Json;

use super::mismatch;
use super::requests::{CHARTS, JOBS, PAST};
use crate::metrics::{CATALOGUE, History, Metric, Reading};

pub(super) enum Message {
    Reading(Metric, Reading),
    History(Metric, Result<History, String>),
    Past(History),
    Answer(u32, Result<String, String>),
    Dismissed(u32),
    /// atmosd is about to become a newer build.
    Restarting,
    Other,
    /// The two sides can't work together.
    Fault(String),
}

/// What atmosd sends: an event, or the answer to the request with the same id.
#[derive(Deserialize)]
pub(super) struct Sent {
    id: Option<u32>,
    event: Option<String>,
    ok: Option<bool>,
    #[serde(default)]
    result: Json,
    error: Option<Refusal>,
}

#[derive(Deserialize)]
struct Refusal {
    #[serde(default)]
    code: String,
    message: String,
}

pub(super) fn understand(mut sent: Sent) -> Message {
    match sent.event.as_deref() {
        Some("hello") if sent.result["catalogue"] != CATALOGUE => Message::Fault(mismatch()),
        Some("metric") => {
            let metric = sent.result["name"].as_str().and_then(Metric::from_name);
            match (metric, serde_json::from_value(sent.result)) {
                (Some(metric), Ok(reading)) => Message::Reading(metric, reading),
                (None, _) => Message::Other,
                (_, Err(e)) => Message::Fault(format!("the Atmos service sent an unreadable reading: {e}")),
            }
        }
        Some("restarting") => Message::Restarting,
        None => {
            if let (Some(id), Some(Refusal { code, .. })) = (sent.id, &sent.error)
                && id >= JOBS
                && code == "dismissed"
            {
                return Message::Dismissed(id);
            }
            let refused = (sent.ok == Some(false))
                .then(|| sent.error.map_or_else(|| "the Atmos service refused".into(), |e| e.message));
            match (sent.id, refused) {
                (Some(id), Some(reason)) if id >= JOBS => Message::Answer(id, Err(reason)),
                (Some(id), None) if id >= JOBS => {
                    Message::Answer(id, Ok(sent.result["said"].as_str().unwrap_or_default().to_string()))
                }
                // Without a history there is nothing to say of it.
                (Some(PAST), refused) => match refused {
                    None => serde_json::from_value(sent.result["history"].take()).map_or(Message::Other, Message::Past),
                    Some(_) => Message::Other,
                },
                (Some(id), refused) if id >= CHARTS => {
                    let Some(&metric) = Metric::ALL.get((id - CHARTS) as usize) else {
                        return Message::Other;
                    };
                    Message::History(
                        metric,
                        match refused {
                            Some(reason) => Err(reason),
                            None => serde_json::from_value(sent.result["history"].take()).map_err(|e| e.to_string()),
                        },
                    )
                }
                (_, Some(reason)) => Message::Fault(reason),
                _ => Message::Other,
            }
        }
        _ => Message::Other,
    }
}
