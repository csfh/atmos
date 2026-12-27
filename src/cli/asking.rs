//! Asking a running atmosd, for commands that need no window.

use std::collections::VecDeque;
use std::io::{BufReader, ErrorKind};
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::time::Duration;

use serde_json::{Value as Json, json};

use crate::paths;
use atmos_protocol::wire;

/// How long atmosd may say nothing. It tells every five seconds that it is well, also while an answer takes longer: as
/// long as somebody needs to type a password.
const PATIENCE: Duration = Duration::from_secs(12);

/// A conversation with a running atmosd.
pub struct Atmosd {
    stream: BufReader<UnixStream>,
    /// What it told while something was asked, for whoever hears it next.
    told: VecDeque<Json>,
    /// What it said as the connection opened: its `version` and `dialect`.
    pub hello: Json,
}

impl Atmosd {
    /// None when none is running.
    pub fn connect() -> Option<Atmosd> {
        Atmosd::at(&paths::socket()?, PATIENCE)
    }

    /// The one at this socket, if it says something within this long.
    pub fn at(socket: &Path, patience: Duration) -> Option<Atmosd> {
        let stream = UnixStream::connect(socket).ok()?;
        stream.set_read_timeout(Some(patience)).ok()?;
        let mut atmosd = Atmosd { stream: BufReader::new(stream), told: VecDeque::new(), hello: Json::Null };
        atmosd.hello = atmosd.hear().ok()?["result"].take();
        atmosd.stream.get_ref().set_read_timeout(Some(PATIENCE)).ok()?;
        Some(atmosd)
    }

    pub fn running() -> Result<Atmosd, String> {
        Atmosd::connect().ok_or_else(|| "atmosd is not running. Open Atmos, or run `atmos service start`".into())
    }

    /// The next thing that it tells.
    pub fn hear(&mut self) -> Result<Json, String> {
        self.told.pop_front().map_or_else(|| self.read(), Ok)
    }

    fn read(&mut self) -> Result<Json, String> {
        wire::read(&mut self.stream).map_err(|e| match e.kind() {
            ErrorKind::UnexpectedEof => "atmosd closed the connection".into(),
            ErrorKind::InvalidData => format!("atmosd sent something unreadable: {e}"),
            _ => format!("atmosd did not answer: {e}"),
        })
    }

    /// Its other end, for whoever answers to what it says.
    pub fn answers(&self) -> std::io::Result<UnixStream> {
        self.stream.get_ref().try_clone()
    }

    pub fn ask(&mut self, mut request: Json) -> Result<Json, String> {
        request["id"] = json!(1);
        wire::write(self.stream.get_mut(), &request).map_err(|e| e.to_string())?;
        loop {
            let mut answer = self.read()?;
            if answer["id"] != 1 {
                self.told.push_back(answer);
                continue;
            }
            if answer["ok"] == true {
                return Ok(answer["result"].take());
            }
            return Err(answer["error"]["message"].as_str().unwrap_or("atmosd refused").to_string());
        }
    }
}
