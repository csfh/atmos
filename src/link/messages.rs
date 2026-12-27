//! What atmosd says over the connection.

use serde::de::DeserializeOwned;
use serde::{Deserialize, Deserializer};

use super::requests::{FILE, JOBS, KEEP_WINDOW, LAST_WINDOW, PICTURES, QUESTIONS};
use super::{Lost, News};
use atmos_protocol::DIALECT;
use atmos_protocol::view::{Dialog, Outcome};
use atmos_protocol::wire::Value;

pub(super) enum Message {
    /// For the window.
    News(News),
    /// atmosd is about to become a newer build.
    Restarting,
    Other,
    /// The two sides can't work together.
    Fault(Lost),
}

/// What atmosd says of something that it has done.
#[derive(Clone, PartialEq, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Done {
    /// What to say of it, if anything.
    pub outcome: Option<Box<Outcome>>,
}

/// What came of a dialog for a file or a folder.
#[derive(Clone, PartialEq, Debug)]
pub enum Chosen {
    Path(String),
    Nothing,
    /// The desktop has no such dialog. This is one to type the path in.
    Typed(Dialog),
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
    /// Why, as a sentence.
    #[serde(rename = "says")]
    pub reason: String,
    /// Which of the things that it was given is wrong, if one is: the name of an argument, or "value".
    pub about: Option<String>,
}

impl<T: Into<String>> From<T> for Refusal {
    fn from(reason: T) -> Refusal {
        Refusal { reason: reason.into(), ..Refusal::default() }
    }
}

/// What a message has to tell, if anything.
pub fn heard(message: &Value) -> Option<News> {
    match understand(&message.deserialized().ok()?) {
        Message::News(news) => Some(news),
        Message::Fault(why) => Some(News::Lost(why)),
        Message::Restarting | Message::Other => None,
    }
}

pub(super) fn understand(sent: &Sent) -> Message {
    match sent.event.as_deref() {
        Some("hello") if sent.part::<String>("dialect").as_deref() != Ok(DIALECT) => {
            Message::Fault(Lost::mismatched(sent.part("replaced") == Ok(true)))
        }
        Some("page") => told(sent, News::Page),
        Some("charts") => told(sent, News::Charts),
        Some("frame") => told(sent, |frame| News::Frame(Box::new(frame))),
        Some("found") => told(sent, |found| News::Found(Box::new(found))),
        Some("sought") => told(sent, News::Sought),
        Some("restarting") => Message::Restarting,
        Some(_) => Message::Other,
        None => answered(sent),
    }
}

/// What was chosen, or what to choose it with instead.
fn chosen(sent: &Sent) -> Chosen {
    match (sent.part::<Option<Dialog>>("asks"), sent.part("path")) {
        (Ok(Some(dialog)), _) => Chosen::Typed(dialog),
        (_, Ok(path)) => Chosen::Path(path),
        (_, Err(why)) => Chosen::Failed(why),
    }
}

/// What there is to show, all of which this event has.
fn told<T: DeserializeOwned>(sent: &Sent, news: fn(T) -> News) -> Message {
    match sent.all() {
        Ok(all) => Message::News(news(all)),
        Err(e) => Message::Fault(Lost::Failed(e)),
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
        (Some(id), refused) if id >= QUESTIONS => {
            Some(News::Told(id, refused.map_or_else(|| sent.all(), |refusal| Err(refusal.reason))))
        }
        (Some(FILE), None) => Some(News::File(chosen(sent))),
        (Some(FILE), Some(refusal)) => Some(News::File(match refusal.code.as_str() {
            "dismissed" => Chosen::Nothing,
            _ => Chosen::Failed(refusal.reason),
        })),
        (Some(PICTURES), _) => Some(News::Pictures(sent.part("pictures").ok())),
        (Some(LAST_WINDOW), None) => sent.part("window").map(News::LastWindow).ok(),
        (Some(LAST_WINDOW | KEEP_WINDOW), _) => None,
        (_, Some(refusal)) => return Message::Fault(Lost::Failed(refusal.reason)),
        _ => None,
    };
    news.map_or(Message::Other, Message::News)
}
