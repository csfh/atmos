//! What atmosd says over the connection.

use serde::de::DeserializeOwned;
use serde::{Deserialize, Deserializer};

use super::requests::{CHARTS, FILE, JOBS, KEEP_WINDOW, LAST_WINDOW, PAST, PICTURES};
use super::{News, mismatch};
use crate::metrics::wire::Value;
use crate::metrics::{AtmosChangesRow, CATALOGUE, Metric};

pub(super) enum Message {
    /// For the window.
    News(News),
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
    /// What of several settings it couldn't change.
    pub missed: Vec<Missed>,
    /// Which settings an action would change that was only asked about that.
    pub would: Vec<String>,
    /// The change as it is in the list now, if it was one.
    pub change: Option<Box<AtmosChangesRow>>,
}

/// Settings that couldn't be changed, all for the same reason.
#[derive(Clone, PartialEq, Debug, Default, Deserialize)]
pub struct Missed {
    pub names: Vec<String>,
    pub reason: String,
}

impl Missed {
    /// What each is called. A name that no setting has may be anything that somebody has written in a file.
    pub fn called<T: From<String>>(&self, called: impl Fn(Metric) -> T) -> Vec<T> {
        let other = |name: &String| T::from(format!("{name:?}"));
        self.names.iter().map(|name| Metric::from_name(name).map_or_else(|| other(name), &called)).collect()
    }

    /// The sentence that tells of them, with these names for them.
    pub fn told(&self, names: &str) -> String {
        format!("Couldn't change {names}: {}.", self.reason)
    }
}

impl<T: Into<String>> From<T> for Done {
    fn from(said: T) -> Done {
        Done { said: said.into(), ..Done::default() }
    }
}

/// What came of a dialog for a file or a folder.
#[derive(Clone, PartialEq, Debug)]
pub enum Chosen {
    Path(String),
    Nothing,
    /// The desktop has no such dialog.
    NoDialog,
    /// Why there is no path.
    Failed(String),
}

/// A picture as atmosd has it.
#[derive(Default, Deserialize)]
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

pub(super) fn understand(sent: &Sent) -> Message {
    match sent.event.as_deref() {
        Some("hello") if sent.part::<String>("catalogue").as_deref() != Ok(CATALOGUE) => {
            Message::Fault(mismatch(sent.part("replaced") == Ok(true)))
        }
        Some("metric") => {
            let metric = sent.part::<String>("name").ok().and_then(|name| Metric::from_name(&name));
            match (metric, sent.all()) {
                (Some(metric), Ok(reading)) => Message::News(News::Reading(metric, reading)),
                (None, _) => Message::Other,
                (_, Err(e)) => Message::Fault(format!("the Atmos service sent an unreadable reading: {e}")),
            }
        }
        Some("restarting") => Message::Restarting,
        Some(_) => Message::Other,
        None => answered(sent),
    }
}

/// What an answer is about is known by the id that was asked with.
fn answered(sent: &Sent) -> Message {
    let refused =
        (sent.ok == Some(false)).then(|| sent.error.clone().unwrap_or_else(|| "the Atmos service refused".into()));
    let news = match (sent.id, refused) {
        (Some(id), Some(refusal)) if id >= JOBS && refusal.code == "dismissed" => Some(News::Dismissed(id)),
        (Some(id), Some(refusal)) if id >= JOBS => Some(News::Answer(id, Err(refusal))),
        // Some answers are nothing at all.
        (Some(id), None) if id >= JOBS => {
            let done = sent.all::<Option<Done>>().map(Option::unwrap_or_default);
            Some(News::Answer(id, done.map_err(Refusal::from)))
        }
        (Some(FILE), None) => Some(News::File(sent.part("path").map_or_else(Chosen::Failed, Chosen::Path))),
        (Some(FILE), Some(refusal)) => Some(News::File(match refusal.code.as_str() {
            "dismissed" => Chosen::Nothing,
            "unavailable" => Chosen::NoDialog,
            _ => Chosen::Failed(refusal.reason),
        })),
        // Without a history there is nothing to say of it.
        (Some(PAST), None) => sent.part("history").map(News::Past).ok(),
        (Some(PICTURES), _) => Some(News::Pictures(sent.part("pictures").ok())),
        (Some(LAST_WINDOW), None) => sent.part("window").map(News::LastWindow).ok(),
        (Some(PAST | LAST_WINDOW | KEEP_WINDOW), _) => None,
        (Some(id), refused) if id >= CHARTS => Metric::ALL.get((id - CHARTS) as usize).map(|&metric| {
            let found = refused.map_or_else(|| sent.part("history"), |refusal| Err(refusal.reason));
            News::History(metric, found)
        }),
        (_, Some(refusal)) => return Message::Fault(refusal.reason),
        _ => None,
    };
    news.map_or(Message::Other, Message::News)
}
