//! What atmosd can set back, by its log of changes.

use std::collections::BTreeMap;
use std::process::{Command, Stdio};

use serde::Deserialize;
use serde_json::json;

use super::Rooted;
use crate::cli::Atmosd;
use crate::metrics::{Action, Kind, Metric, Reading, Row, State, Value};
use crate::pages::{
    ControlChanged, DisplayChanged, controls_of, displays_back, label, logged, option_name, write as written,
};

/// Something atmosd sets back.
pub(super) struct Back {
    /// What it is, for the user.
    pub(super) what: String,
    pub(super) request: serde_json::Value,
    /// It would be taken back by itself unless it is kept.
    pub(super) trial: Option<String>,
}

pub(super) fn undo(rooted: &[&Rooted]) -> Result<(), String> {
    match Command::new("pkexec").args(["sh", "-c", &undoing(rooted)]).stdout(Stdio::null()).status() {
        Ok(status) if status.success() => Ok(()),
        Ok(_) => Err("permission was denied, or the command failed".into()),
        Err(e) => Err(format!("pkexec: {e}")),
    }
}

/// All of it is tried, whatever fails.
pub(super) fn undoing(rooted: &[&Rooted]) -> String {
    let each: String = rooted.iter().map(|r| format!("{{ {}; }} || failed=1; ", r.undo)).collect();
    format!("failed=0; {each}exit $failed")
}

fn read_as<T: serde::de::DeserializeOwned>(value: serde_json::Value) -> Result<T, String> {
    serde_json::from_value(value).map_err(|e| e.to_string())
}

/// The settings that still are as Atmos left them and once were something else, and the agents
/// that are connected. Then what to say of the displays that can't be reached.
pub(super) fn backs(atmosd: &mut Atmosd, rooted: &[&Rooted]) -> Result<(Vec<Back>, Vec<String>), String> {
    #[derive(Deserialize)]
    struct Changed {
        name: String,
        was: String,
        now: String,
        #[serde(default)]
        was_called: Option<String>,
    }
    // Without a history there is nothing to go by.
    let Ok(mut answer) = atmosd.ask(json!({"op": "metrics.changed"})) else { return Ok(Default::default()) };
    let mut settings = match answer["changed"].take() {
        serde_json::Value::Array(all) => all,
        _ => Vec::new(),
    };
    let of_control = |c: &serde_json::Value| Action::from_name(c["name"].as_str()?).and_then(controls_of);
    let controls: Vec<_> = settings.extract_if(.., |c| of_control(c).is_some()).collect();
    let controls: Vec<ControlChanged> = controls.into_iter().map(read_as).collect::<Result<_, _>>()?;
    // Those that go with a file needn't be set back one by one. What the firmware keeps is in none.
    let goes = |c: &ControlChanged| {
        let kept = c.args().is_some_and(|(id, _)| id.ends_with(" reserved_memory"));
        !kept && c.action().is_some_and(|action| rooted.iter().any(|r| r.runs.contains(&action)))
    };
    let controls: Vec<_> = controls.into_iter().filter(|c| !goes(c)).collect();
    let displays: Vec<_> = settings.extract_if(.., |c| c["of"].is_string()).collect();
    let displays: Vec<DisplayChanged> = displays.into_iter().map(read_as).collect::<Result<_, _>>()?;
    let changed: Vec<Changed> = settings.into_iter().map(read_as).collect::<Result<_, _>>()?;
    let mut found: Vec<_> = changed
        .iter()
        .filter_map(|c| {
            let metric = Metric::from_name(&c.name).filter(|m| m.writable())?;
            Some((metric, logged(metric, &c.was)?, logged(metric, &c.now)?, c.was_called.as_deref()))
        })
        .filter(|(metric, ..)| !rooted.iter().any(|r| r.holds.contains(metric)))
        .collect();
    // A theme brings a font, a wallpaper and more of its own, so it goes first.
    found.sort_by_key(|(metric, ..)| *metric != Metric::AppearanceTheme);
    let mut names: Vec<_> =
        found.iter().map(|(metric, ..)| metric.name()).chain([Metric::AgentsInstalled.name()]).collect();
    if !displays.is_empty() {
        names.extend([Metric::DisplaysConnected.name(), Metric::DisplaysLight.name()]);
    }
    let tables = controls.iter().filter_map(|c| Some(controls_of(c.action()?)?.1));
    names.extend(tables.map(Metric::name));
    names.sort_unstable();
    names.dedup();
    let mut readings: BTreeMap<_, _> = atmosd.readings(&names)?.into_iter().collect();

    let (mut backs, mut out_of_reach) = (Vec::new(), Vec::new());
    for (metric, was, now, called) in found {
        let Some(reading) = readings.get(metric.name()).filter(|r| r.state == State::Ok) else { continue };
        let Some(value) = reading.value().filter(|value| same(metric, value, &now) && !same(metric, value, &was))
        else {
            continue;
        };
        let title = label(metric.name()).unwrap_or_else(|| metric.name().into());
        let named = |value: &Value| match value {
            Value::Text(text) if metric.kind() == Kind::Choice => option_name(reading, metric, text),
            _ => written(metric, value),
        };
        // As a headset that is unplugged. A wallpaper may only be there once its theme is back.
        let stays = metric != Metric::AppearanceWallpaper;
        let missing =
            |text: &str| stays && !reading.options.is_empty() && reading.options.iter().all(|o| o.value != text);
        if let Value::Text(text) = &was
            && missing(text)
        {
            let name = called.map_or_else(|| named(&was), Into::into);
            out_of_reach.push(format!("{name} is not available, so {title} can't be set back to it."));
            continue;
        }
        backs.push(Back {
            what: format!("set {title} back from {} to {}", named(value), named(&was)),
            trial: metric.on_trial().then(|| metric.name().into()),
            request: json!({"op": "metrics.set", "key": metric.name(), "value": was}),
        });
    }
    let agents = readings.remove(Metric::AgentsInstalled.name()).unwrap_or_default();
    for agent in agents.rows.iter().filter(|agent| agent["connected"] == true) {
        backs.push(Back {
            what: format!("disconnect {}", agent["name"].as_str().unwrap_or_default()),
            trial: None,
            request: json!({"op": "actions.run", "key": "agents.connect", "value": {"id": agent["id"], "on": false}}),
        });
    }
    for control in &controls {
        let Some((_, table)) = control.action().and_then(controls_of) else { continue };
        let Some(reading) = readings.get(table.name()) else { continue };
        match control.back(&reading.rows) {
            Some(Ok((what, call, trial))) => {
                backs.push(Back { what, trial: trial.then(|| call.key()), request: call.request() });
            }
            Some(Err(why)) => out_of_reach.push(why),
            None => {}
        }
    }
    let (all, light) = (rows(&readings), rows(&readings));
    let (ours, gone) = displays_back(&displays, &all, &light);
    out_of_reach.extend(gone);
    backs.extend(ours.into_iter().map(|(what, call)| Back {
        what,
        trial: match call.action {
            Action::DisplaysSetBrightness => None,
            // It is one change, whatever the places are.
            Action::DisplaysArrange => Some(call.action.name().into()),
            _ => Some(call.key()),
        },
        request: call.request(),
    }));
    Ok((backs, out_of_reach))
}

fn rows<R: Row>(readings: &BTreeMap<String, Reading>) -> Vec<R> {
    let all = readings.get(R::METRIC.name()).into_iter().flat_map(|reading| &reading.rows);
    all.filter_map(|row| R::deserialize(row).ok()).collect()
}

/// A machine may round what it is given, so a level is the same within a step.
fn same(metric: Metric, a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(a), Value::Number(b)) => (a - b).abs() < metric.range().map_or(1e-9, |(_, _, step)| step),
        _ => a == b,
    }
}
