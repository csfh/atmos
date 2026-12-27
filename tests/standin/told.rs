//! What a test says of the machine, and of what the window has asked for.

use std::cell::RefMut;

use atmos::Hub;
use atmos::feed::{Feed, Lost, News, Picture};
use atmos_protocol::{view::Dialog, wire};
use serde::Serialize;
use serde_json::{Value as Json, json};

use super::{Inner, Metric, Reading, Standin, part};

/// What atmosd has done, as it knows it itself. What it says of that to the window is made of this.
#[derive(Clone, Default, Debug, Serialize)]
pub struct Done {
    #[serde(skip_serializing_if = "String::is_empty")]
    pub said: String,
    /// What of several settings it couldn't change: objects with `names` and a `reason`.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub missed: Vec<Json>,
    /// Which settings an action would change that was only asked about that.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub would: Vec<String>,
    /// Its row in the list of changes.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub change: Option<Json>,
}

impl<T: Into<String>> From<T> for Done {
    fn from(said: T) -> Done {
        Done { said: said.into(), ..Done::default() }
    }
}

/// Why it wasn't done, and which of the things that it was given is wrong, if one is.
pub struct Refused(String, String);

impl From<&str> for Refused {
    fn from(why: &str) -> Refused {
        Refused(why.into(), String::new())
    }
}

impl From<String> for Refused {
    fn from(why: String) -> Refused {
        Refused(why, String::new())
    }
}

impl From<(&str, &str)> for Refused {
    fn from((why, about): (&str, &str)) -> Refused {
        Refused(why.into(), about.into())
    }
}

/// The other end of a window. All that is said here the window has heard afterwards.
pub trait Atmosd {
    fn standin(&self) -> RefMut<'_, Inner>;

    /// Has a metric read like this from now on.
    fn put(&mut self, metric: &str, reading: Reading);

    /// How a metric is read now.
    fn reading(&self, metric: &str) -> Reading {
        let answer = self.standin().ask(&json!({"op": "machine.get", "key": metric}));
        part(&answer, "result").unwrap_or(&wire::Value::Null).deserialized().unwrap()
    }

    /// The metrics that a page shows, or all that there are.
    fn metrics(&self, page: Option<Hub>) -> Vec<Metric> {
        let page = page.map_or("", Hub::slug);
        let answer = self.standin().ask(&json!({"op": "machine.metrics", "key": page}));
        part(&answer, "result").unwrap().deserialized().unwrap()
    }

    /// What the window asks where the desktop has no dialog for this file.
    fn by_path(&self, file: &Json) -> Dialog {
        let answer = self.standin().ask(&json!({"op": "machine.typed", "value": file}));
        part(&answer, "result").unwrap().deserialized().unwrap()
    }

    /// Says how a metric went over time, as `metrics.history` has it, or why that can't be read.
    fn put_history(&mut self, metric: &str, history: Result<Json, &str>);

    /// Has a file be this picture, or missing.
    fn put_picture(&mut self, file: &str, picture: Option<&[u8]>);

    /// The changes and the like that the window has asked for, until a test takes them out.
    fn requests(&self) -> RefMut<'_, Vec<Json>> {
        RefMut::map(self.standin(), |inner| &mut inner.requests)
    }

    /// Answers the request with this id: it was done, or it wasn't.
    fn answer(&mut self, id: u32, how: Result<Done, Refused>);

    /// Has the window hear this, and nothing of what it is about.
    fn hear(&mut self, news: News);

    /// atmosd is gone.
    fn lose(&mut self, why: Lost);

    /// It is back.
    fn find(&mut self);
}

impl Atmosd for Feed {
    fn standin(&self) -> RefMut<'_, Inner> {
        let peer = self.peer().expect("this window has nobody to talk to");
        let peer: &dyn std::any::Any = peer;
        peer.downcast_ref::<Standin>().expect("a stand-in").0.borrow_mut()
    }

    fn put(&mut self, metric: &str, reading: Reading) {
        self.standin().tell(&json!({"op": "machine.put", "key": metric, "value": reading}));
        self.catch_up();
    }

    fn put_history(&mut self, metric: &str, history: Result<Json, &str>) {
        let had = history.unwrap_or_else(|why| json!({"error": why}));
        self.standin().tell(&json!({"op": "machine.history", "key": metric, "value": had}));
        self.catch_up();
    }

    fn put_picture(&mut self, file: &str, picture: Option<&[u8]>) {
        {
            let mut standin = self.standin();
            standin.pictures.insert(file.into(), picture.map(Into::into));
        }
        // Whatever is told may mean that its file is another one now.
        self.hear(News::Frame(self.frame().clone().into()));
        self.receive();
        self.picture(file);
        self.follow_pictures();
        self.standin().hand_out();
        self.catch_up();
        // It is made ready in the background.
        while matches!(self.picture(file), Picture::Coming) {
            self.follow_pictures();
            self.catch_up();
            std::thread::yield_now();
        }
    }

    fn answer(&mut self, id: u32, how: Result<Done, Refused>) {
        {
            let mut standin = self.standin();
            standin.catch_up();
            let body = match how {
                Ok(done) => json!({"id": id, "op": "machine.done", "value": done}),
                Err(Refused(why, about)) => {
                    let why = json!({"code": "failed", "message": why, "about": about});
                    json!({"id": id, "op": "machine.failed", "value": why})
                }
            };
            standin.write(&body);
            standin.hear_until(|message| part(message, "id").is_some_and(|id| !id.is_null()));
            standin.stale = true;
        }
        self.catch_up();
    }

    fn hear(&mut self, news: News) {
        self.standin().news.push(news);
        self.catch_up();
    }

    fn lose(&mut self, why: Lost) {
        {
            let mut standin = self.standin();
            standin.gone = true;
            standin.news.extend([News::Dropped, News::Lost(why)]);
        }
        self.catch_up();
    }

    fn find(&mut self) {
        {
            let mut standin = self.standin();
            standin.gone = false;
            standin.news.push(News::Connected);
            standin.tell(&json!({"op": "frame.open"}));
            if let Some(page) = standin.page {
                standin.tell(&json!({"op": "pages.open", "key": page}));
            }
        }
        self.catch_up();
    }
}
