//! How round the corners of windows are. Themes and the user's own files have a say in it, so Hyprland is asked what it
//! comes to.

use std::io::{Read, Write};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::Deserialize;

use crate::paths::var;

const PATIENCE: Duration = Duration::from_millis(500);

/// Where the Hyprland of this session is asked, if it is one.
pub(super) fn hyprland() -> Option<PathBuf> {
    let session = var("HYPRLAND_INSTANCE_SIGNATURE")?;
    Some(var("XDG_RUNTIME_DIR")?.join("hypr").join(session).join(".socket.sock"))
}

pub(super) fn rounding(hyprland: &Path) -> Option<f32> {
    #[derive(Deserialize)]
    struct Answer {
        int: f32,
    }
    let mut stream = UnixStream::connect(hyprland).ok()?;
    stream.set_read_timeout(Some(PATIENCE)).ok()?;
    stream.set_write_timeout(Some(PATIENCE)).ok()?;
    stream.write_all(b"j/getoption decoration:rounding").ok()?;
    let mut answer = String::new();
    stream.read_to_string(&mut answer).ok()?;
    Some(serde_json::from_str::<Answer>(&answer).ok()?.int)
}
