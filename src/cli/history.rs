//! `atmos history`: how a reading went, or which values a setting had.

use std::collections::BTreeMap;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::Deserialize;
use serde_json::json;

use super::Atmosd;
use crate::metrics::{Metric, Value, since};

/// How far back it goes if nobody says, in hours, and in how many steps.
const USUAL: f64 = 24.0;
const STEPS: u32 = 24;

/// What atmosd recorded: of what is measured all the time a point for each step, of the rest when it changed.
#[derive(Default, Deserialize)]
#[serde(default)]
struct Recorded {
    /// By item: when a step begins, then its average, minimum and maximum.
    points: BTreeMap<String, Vec<[f64; 4]>>,
    changes: BTreeMap<String, Vec<Taken>>,
}

/// A value, and since when it was so.
#[derive(Deserialize)]
struct Taken {
    at: f64,
    value: Value,
}

pub(super) fn show(name: &str, hours: Option<&str>) -> Result<(), String> {
    let hours = hours.map_or(Some(USUAL), |hours| hours.parse().ok().filter(|hours: &f64| *hours > 0.0));
    let span = hours.ok_or("the hours are a number, such as 24")? * 3_600_000.0;
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_millis() as f64;
    let asked = json!({
        "op": "metrics.history", "names": [name], "since": (now - span).max(0.0) as i64, "until": now as i64, "points": STEPS,
    });
    let mut answer = Atmosd::running()?.ask(asked)?;
    let recorded = serde_json::from_value(answer["history"].take()).map_err(|e| e.to_string())?;
    let lines = lines(name, &recorded);
    if lines.is_empty() {
        say!("Nothing was recorded in that time.");
    }
    for line in lines {
        say!("{line}");
    }
    Ok(())
}

/// One line for each step or change, the oldest first: the item if there are several, when, and what it was.
fn lines(name: &str, recorded: &Recorded) -> Vec<String> {
    let shown = |value: &Value| Metric::from_name(name).map_or_else(|| format!("{value:?}"), |m| m.format(value));
    let number = |v: f64| shown(&Value::Number(v));
    let item = |key: &str| if key.is_empty() { String::new() } else { format!("{key}\t") };
    let steps = recorded.points.iter().flat_map(|(key, all)| all.iter().map(move |point| (key, point)));
    let steps = steps.map(|(key, &[at, average, least, most])| {
        let around = if least == most { String::new() } else { format!("\t{} to {}", number(least), number(most)) };
        format!("{}{}\t{}{around}", item(key), since(at), number(average))
    });
    let changes = recorded.changes.iter().flat_map(|(key, all)| all.iter().map(move |taken| (key, taken)));
    let changes = changes.map(|(key, taken)| format!("{}{}\t{}", item(key), since(taken.at), shown(&taken.value)));
    steps.chain(changes).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_history_has_a_line_for_each_step_or_change() {
        let read = |history| lines("cpu.usage", &serde_json::from_value(history).unwrap());
        let steps = json!({"name": "cpu.usage", "points": {"": [[0, 25.0, 10.0, 40.0], [1, 5.0, 5.0, 5.0]]}});
        let steps: Vec<_> = read(steps).iter().map(|line| line.split_once('\t').unwrap().1.to_string()).collect();
        assert_eq!(steps, ["25%\t10% to 40%", "5%"]);
        let changes = json!({"changes": {"a": [{"at": 0, "value": 30}], "b": [{"at": 0, "value": 40}]}});
        let changes = read(changes);
        assert!(changes[0].starts_with("a\t") && changes[1].starts_with("b\t") && changes[1].ends_with("\t40%"));
        assert!(read(json!({})).is_empty());
    }
}
