//! Changing settings, running actions, and undoing that. atmosd does all of it, as for the window.

use serde_json::{Map, Value as Json, json};

use super::Atmosd;
use crate::metrics::{AtmosChangesRow, Done, Kind, Metric};

/// `atmos set idle.lock 600`
pub(super) fn set(name: &str, value: &str) -> Result<(), String> {
    let mut atmosd = Atmosd::running()?;
    let metric = atmosd.described("metrics", name)?;
    let value = match metric["kind"].as_str() {
        Some("toggle") => flag(value).map_err(|why| format!("{name} is {why}"))?,
        Some("level") => number(value).map_err(|why| format!("{name} is {why}"))?,
        _ => value.into(),
    };
    let done = atmosd.change(json!({"op": "metrics.set", "key": name, "value": value}))?;
    if done.change.is_none() && done.said.is_empty() {
        say!("{name} was that already.");
        return Ok(());
    }
    asked(&done);
    Ok(())
}

/// `atmos run hooks.set path=theme-set on=off`
pub(super) fn run(name: &str, given: &[&str]) -> Result<(), String> {
    let mut atmosd = Atmosd::running()?;
    let action = atmosd.described("actions", name)?;
    let args = arguments(name, action["takes"].as_array().map_or(&[], Vec::as_slice), given)?;
    asked(&atmosd.change(json!({"op": "actions.run", "key": name, "value": args}))?);
    Ok(())
}

/// The arguments by name, each as what it holds.
fn arguments(action: &str, takes: &[Json], given: &[&str]) -> Result<Map<String, Json>, String> {
    let names = || takes.iter().filter_map(|one| one["name"].as_str()).collect::<Vec<_>>().join(", ");
    let read = |given: &&str| {
        let (name, value) = given.split_once('=').ok_or_else(|| format!("`{given}` is not NAME=VALUE"))?;
        let Some(one) = takes.iter().find(|one| one["name"] == name) else {
            return Err(match takes {
                [] => format!("{action} takes nothing"),
                _ => format!("{action} takes no {name}, only {}", names()),
            });
        };
        let value = match one["holds"].as_str() {
            Some("flag") => flag(value),
            Some("number") => number(value),
            _ => Ok(value.into()),
        };
        Ok((name.to_string(), value.map_err(|why| format!("{name} is {why}"))?))
    };
    given.iter().map(read).collect()
}

fn flag(text: &str) -> Result<Json, String> {
    match text {
        "on" | "true" | "yes" => Ok(true.into()),
        "off" | "false" | "no" => Ok(false.into()),
        _ => Err(format!("on or off, not {text}")),
    }
}

fn number(text: &str) -> Result<Json, String> {
    text.parse::<f64>().ok().filter(|n| n.is_finite()).map(Json::from).ok_or_else(|| format!("a number, not {text}"))
}

/// `atmos undo`, `redo` and `keep`, of this change or the next one.
pub(super) fn turn(op: &str, id: Option<&str>) -> Result<(), String> {
    let done = Atmosd::running()?.change(json!({"op": format!("changes.{op}"), "key": id.unwrap_or_default()}))?;
    asked(&done);
    Ok(())
}

/// `atmos log`: the latest first, a line for each.
pub(super) fn list() -> Result<(), String> {
    let all = Atmosd::running()?.table::<AtmosChangesRow>(Metric::AtmosChanges)?;
    if all.is_empty() {
        say!("Nothing was changed yet.");
    }
    for change in &all {
        say!("{}\t{}\t{}", change.id, change.when.as_deref().unwrap_or_default(), line(change));
    }
    Ok(())
}

/// The name of a setting or an action, and which of several things it was.
pub(super) fn told(name: &str, of: Option<&str>) -> String {
    of.map_or_else(|| name.into(), |of| format!("{name} {of}"))
}

/// What a setting was or is, in the words of `atmos get`.
pub(super) fn shown<'a>(name: &str, value: &'a str) -> &'a str {
    let toggle = Metric::from_name(name).is_some_and(|metric| metric.kind() == Kind::Toggle);
    match value {
        "" => "nothing",
        "true" if toggle => "On",
        "false" if toggle => "Off",
        _ => value,
    }
}

/// What a change was, such as `idle.lock: 600 → 900, undone`.
fn line(change: &AtmosChangesRow) -> String {
    let mut line = told(&change.name, change.of.as_deref());
    let show = |value| shown(&change.name, value);
    match (&change.was, &change.now) {
        (Some(was), Some(now)) => line += &format!(": {} → {}", show(was), show(now)),
        (None, Some(now)) => line += &format!(": {}", show(now)),
        _ => {}
    }
    if change.undone == Some(true) {
        line += ", undone";
    }
    line
}

/// Says what was done.
pub(super) fn asked(done: &Done) {
    if !done.said.is_empty() {
        say!("{}", done.said);
    }
    for missed in &done.missed {
        say!("{}", missed.told(&missed.called(|metric| metric.name().to_string()).join(", ")));
    }
    if !done.would.is_empty() {
        say!("This would change {}.", done.would.join(", "));
    }
    let Some(change) = &done.change else {
        if done.said.is_empty() && done.missed.is_empty() && done.would.is_empty() {
            say!("Done.");
        }
        return;
    };
    say!("{}", line(change));
    if change.until.is_some() {
        say!("This is undone in a few seconds. To keep it: atmos keep {}", change.id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arguments_are_what_the_action_takes() {
        let takes = [
            json!({"name": "path", "holds": "text"}),
            json!({"name": "on", "holds": "flag"}),
            json!({"name": "volume", "holds": "number"}),
        ];
        let read = |given: &[&str]| arguments("a.b", &takes, given).map(Json::Object);
        assert_eq!(read(&["path=a=b", "on=off", "volume=40"]), Ok(json!({"path": "a=b", "on": false, "volume": 40.0})));
        assert_eq!(read(&["on=maybe"]), Err("on is on or off, not maybe".into()));
        assert_eq!(read(&["volume=loud"]), Err("volume is a number, not loud".into()));
        assert_eq!(read(&["path"]), Err("`path` is not NAME=VALUE".into()));
        assert_eq!(read(&["file=x"]), Err("a.b takes no file, only path, on, volume".into()));
        assert_eq!(arguments("a.b", &[], &["file=x"]), Err("a.b takes nothing".into()));
    }

    #[test]
    fn a_change_is_a_line() {
        let told = |row| line(&serde_json::from_value(row).unwrap());
        let lock = json!({"id": "3", "at": 1.0, "name": "idle.lock", "was": "600", "now": "900", "undone": true});
        assert_eq!(told(lock), "idle.lock: 600 → 900, undone");
        let awake = json!({"id": "4", "at": 1.0, "name": "idle.stay_awake", "was": "false", "now": "true"});
        assert_eq!(told(awake), "idle.stay_awake: Off → On");
        let shortcut = json!({"id": "4", "at": 1.0, "name": "keys.add_shortcut", "of": "Paint"});
        assert_eq!(told(shortcut), "keys.add_shortcut Paint");
    }
}
