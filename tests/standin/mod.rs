//! Stands in for atmosd: the window asks it as it would atmosd, and a test says what the machine is like and what comes
//! of a change. What pages say is made by atmosd's own code, in the program that `just standin` builds.

mod peer;
mod reading;
mod told;

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::io::{BufReader, Write};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

use atmos::feed::{News, heard};
use atmos_protocol::wire;
use serde_json::{Value as Json, json};

pub use reading::{Metric, Reading, State};
pub use told::{Atmosd, Done, Refused};

pub struct Standin(RefCell<Inner>);

pub struct Inner {
    program: Child,
    to: Option<ChildStdin>,
    from: BufReader<ChildStdout>,
    /// What the window has not taken yet.
    news: Vec<News>,
    /// Whether something was asked for or put in since it was told last.
    stale: bool,
    /// Whether atmosd is not there now.
    gone: bool,
    /// The page that is open, those that may be next, and what is searched for while somebody searches.
    page: Option<&'static str>,
    pub near: Vec<String>,
    pub query: Option<String>,
    /// What the window has asked for that changes something, until a test takes it.
    requests: Vec<Json>,
    pictures: BTreeMap<String, Option<Vec<u8>>>,
    /// The files that the window waits for.
    awaited: Vec<String>,
}

impl Standin {
    /// On the machine that atmosd's own tests have made up, or on one of which nothing is known yet.
    pub fn start(made_up: bool) -> Standin {
        const HERE: &str = env!("CARGO_MANIFEST_DIR");
        let mut program = Command::new(format!("{HERE}/bin/standin"));
        if made_up {
            program.arg(format!("{HERE}/backend/internal/metrics/testdata/expected.json"));
        }
        let program = program.stdin(Stdio::piped()).stdout(Stdio::piped()).spawn();
        let mut program = program.expect("bin/standin is built by `just standin`");
        let (to, from) = (program.stdin.take(), BufReader::new(program.stdout.take().unwrap()));
        let inner = Inner {
            program,
            to,
            from,
            news: vec![News::Connected, News::LastWindow(String::new())],
            stale: true,
            gone: false,
            page: None,
            near: Vec::new(),
            query: None,
            requests: Vec::new(),
            pictures: BTreeMap::new(),
            awaited: Vec::new(),
        };
        let standin = Standin(inner.into());
        standin.0.borrow_mut().tell(&json!({"op": "frame.open"}));
        standin
    }
}

impl Drop for Inner {
    fn drop(&mut self) {
        // It ends with what it reads.
        self.to = None;
        let _ = self.program.wait();
    }
}

impl Inner {
    /// Says something that is not answered. What it changes is told with the next [`Inner::catch_up`].
    fn tell(&mut self, body: &Json) {
        self.write(body);
        self.stale = true;
    }

    fn write(&mut self, body: &Json) {
        let to = self.to.as_mut().unwrap();
        wire::write(&mut *to, body).and_then(|()| to.flush()).expect("the stand-in for atmosd has ended");
    }

    fn read(&mut self) -> wire::Value {
        wire::read(&mut self.from).expect("the stand-in for atmosd has ended")
    }

    /// Asks what is answered at once.
    fn ask(&mut self, body: &Json) -> wire::Value {
        self.write(body);
        self.read()
    }

    /// Has all told that is new.
    fn catch_up(&mut self) {
        if self.gone || !std::mem::take(&mut self.stale) {
            return;
        }
        self.write(&json!({"op": "machine.tell"}));
        self.hear_until(|message| part(message, "event").and_then(wire::Value::as_text) == Some("told"));
    }

    /// Takes in messages up to this one.
    fn hear_until(&mut self, last: impl Fn(&wire::Value) -> bool) {
        loop {
            let message = self.read();
            self.news.extend(heard(&message));
            if last(&message) {
                return;
            }
        }
    }
}

fn part<'a>(message: &'a wire::Value, name: &str) -> Option<&'a wire::Value> {
    message.as_map()?.iter().find(|(key, _)| key.as_text() == Some(name)).map(|(_, part)| part)
}
