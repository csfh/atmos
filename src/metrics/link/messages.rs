//! What atmosd says over the connection.

use std::collections::BTreeMap;

use serde::de::DeserializeOwned;
use serde::{Deserialize, Deserializer};

use super::mismatch;
use super::requests::{CHARTS, JOBS, KEEP_WINDOW, LAST_WINDOW, PAST, PICTURES};
use crate::metrics::wire::Value;
use crate::metrics::{AtmosChangesRow, CATALOGUE, History, Metric, Reading};

pub(super) enum Message {
    Reading(Metric, Reading),
    History(Metric, Result<History, String>),
    Past(History),
    Pictures(BTreeMap<String, Fetched>),
    LastWindow(String),
    Answer(u32, Result<Done, Refusal>),
    Dismissed(u32),
    /// atmosd is about to become a newer build.
    Restarting,
    Other,
    /// The two sides can't work together.
    Fault(String),
}

/// What atmosd says of something that it has done.
#[derive(Clone, PartialEq, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Done {
    /// Mostly nothing.
    pub said: String,
    /// The change as it is in the list now, if it was one.
    pub change: Option<Box<AtmosChangesRow>>,
}

impl<T: Into<String>> From<T> for Done {
    fn from(said: T) -> Done {
        Done { said: said.into(), change: None }
    }
}

/// A picture as atmosd has it.
#[derive(Deserialize)]
pub struct Fetched {
    /// Another one when its file has changed, and empty when there is nothing to show.
    #[serde(default)]
    pub version: String,
    /// None is for one that this side has in this version.
    #[serde(default, deserialize_with = "bytes")]
    pub data: Option<Vec<u8>>,
}

fn bytes<'de, D: Deserializer<'de>>(from: D) -> Result<Option<Vec<u8>>, D::Error> {
    Value::deserialize(from).map(|data| data.into_bytes().ok())
}

/// What atmosd sends: an event, or the answer to the request with the same id.
#[derive(Deserialize)]
pub(super) struct Sent {
    id: Option<u32>,
    event: Option<String>,
    ok: Option<bool>,
    result: Option<Value>,
    error: Option<Refusal>,
}

impl Sent {
    fn all<T: DeserializeOwned>(&self) -> Result<T, String> {
        self.result.as_ref().unwrap_or(&Value::Null).deserialized().map_err(|e| e.to_string())
    }

    /// One part of the result.
    fn part<T: DeserializeOwned>(&self, name: &str) -> Result<T, String> {
        let mut parts = self.result.as_ref().and_then(Value::as_map).into_iter().flatten();
        let part = parts.find(|(key, _)| key.as_text() == Some(name)).map(|(_, part)| part);
        part.unwrap_or(&Value::Null).deserialized().map_err(|e| e.to_string())
    }
}

/// Why atmosd didn't do something.
#[derive(Clone, PartialEq, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Refusal {
    code: String,
    #[serde(rename = "message")]
    pub reason: String,
    /// Which of the things that it was given is wrong, if one is: the name of an argument, or "value".
    pub about: Option<String>,
}

impl<T: Into<String>> From<T> for Refusal {
    fn from(reason: T) -> Refusal {
        Refusal { reason: reason.into(), ..Refusal::default() }
    }
}

pub(super) fn understand(sent: Sent) -> Message {
    match sent.event.as_deref() {
        Some("hello") if sent.part::<String>("catalogue").as_deref() != Ok(CATALOGUE) => Message::Fault(mismatch()),
        Some("metric") => {
            let metric = sent.part::<String>("name").ok().and_then(|name| Metric::from_name(&name));
            match (metric, sent.all()) {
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
                .then(|| sent.error.clone().unwrap_or_else(|| "the Atmos service refused".into()));
            match (sent.id, refused) {
                (Some(id), Some(refusal)) if id >= JOBS => Message::Answer(id, Err(refusal)),
                // Some answers are nothing at all.
                (Some(id), None) if id >= JOBS => Message::Answer(id, Ok(sent.all().unwrap_or_default())),
                // Without a history there is nothing to say of it.
                (Some(PAST), None) => sent.part("history").map_or(Message::Other, Message::Past),
                (Some(PICTURES), None) => sent.part("pictures").map_or(Message::Other, Message::Pictures),
                (Some(LAST_WINDOW), None) => sent.part("window").map_or(Message::Other, Message::LastWindow),
                (Some(PAST | PICTURES | LAST_WINDOW | KEEP_WINDOW), _) => Message::Other,
                (Some(id), refused) if id >= CHARTS => {
                    let Some(&metric) = Metric::ALL.get((id - CHARTS) as usize) else {
                        return Message::Other;
                    };
                    Message::History(
                        metric,
                        refused.map_or_else(|| sent.part("history"), |refusal| Err(refusal.reason)),
                    )
                }
                (_, Some(refusal)) => Message::Fault(refusal.reason),
                _ => Message::Other,
            }
        }
        _ => Message::Other,
    }
}
