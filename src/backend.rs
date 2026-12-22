use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};

use serde_json::{Value, json};

use crate::state::{AppState, HostInfo, LiveMetrics, Settings};

pub(crate) fn atmosd_bin() -> Option<PathBuf> {
    let exe_dir = std::env::current_exe().ok()?.parent()?.to_path_buf();
    let candidate = exe_dir.join("atmosd");
    if candidate.is_file() {
        return Some(candidate);
    }
    let cwd_bin = PathBuf::from("bin/atmosd");
    if cwd_bin.is_file() {
        return Some(cwd_bin);
    }
    None
}

fn send_request(body: Value) -> Option<Value> {
    let bin = atmosd_bin()?;
    let mut child = Command::new(bin)
        .arg("request")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let payload = serde_json::to_vec(&body).ok()?;
    child.stdin.take()?.write_all(&payload).ok()?;
    let out = child.wait_with_output().ok()?;
    if !out.status.success() {
        return None;
    }
    let env: Value = serde_json::from_slice(&out.stdout).ok()?;
    if env.get("ok").and_then(Value::as_bool) != Some(true) {
        return None;
    }
    Some(env)
}

pub fn load_into(state: &mut AppState) {
    let Some(env) = send_request(json!({"id": 1, "op": "settings.snapshot", "group": "all"})) else {
        return;
    };
    state.backend_connected = true;
    if let Some(ver) = env.get("version").and_then(Value::as_str) {
        state.backend_version = ver.to_string();
    }
    let Some(result) = env.get("result") else {
        return;
    };
    if let Some(settings) = result.get("settings")
        && let Ok(parsed) = serde_json::from_value::<Settings>(settings.clone())
    {
        state.settings = parsed;
    }
    if let Some(live) = result.get("live")
        && let Ok(parsed) = serde_json::from_value::<LiveMetrics>(live.clone())
    {
        state.live = parsed;
    }
    if let Some(host) = result.get("host")
        && let Ok(parsed) = serde_json::from_value::<HostInfo>(host.clone())
    {
        state.host = parsed;
    }
    state.record_sample();
}

/// Samples load, memory and uptime. Unlike [`load_into`] it leaves `settings` alone, so it is
/// safe to call while a control is being dragged.
///
/// The exception is atmosd coming back: until then `settings` and `host` are placeholders, so
/// everything is loaded.
pub fn refresh_live(state: &mut AppState) {
    if !state.backend_connected {
        return load_into(state);
    }
    let result = send_request(json!({"id": 3, "op": "display.snapshot", "kind": "live"}))
        .and_then(|mut env| env.get_mut("result").map(Value::take));
    let live = result
        .as_ref()
        .and_then(|r| serde_json::from_value::<LiveMetrics>(r.get("live")?.clone()).ok());
    state.backend_connected = live.is_some();
    if let Some(live) = live {
        state.live = live;
        state.record_sample();
    }
}

pub fn set_setting(key: &str, value: Value) -> bool {
    send_request(json!({
        "id": 2,
        "op": "settings.set",
        "key": key,
        "value": value,
    }))
    .is_some()
}
