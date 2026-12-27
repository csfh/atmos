//! `atmos list`: what there is to read, set and run, as atmosd describes it.

use serde_json::{Value as Json, json};

use super::Atmosd;
use crate::pages::finding;

/// What begins with `asked`, or else what the search in the window finds for it.
pub(super) fn list(asked: &str) -> Result<(), String> {
    let mut atmosd = Atmosd::running()?;
    let mut all = atmosd.ask(json!({"op": "metrics.list"}))?;
    let mut all = ["metrics", "actions"].map(|of| match all[of].take() {
        Json::Array(all) => all,
        _ => Vec::new(),
    });
    if all.iter().flatten().any(|one| name(one).starts_with(asked)) {
        all.iter_mut().for_each(|all| all.retain(|one| name(one).starts_with(asked)));
    } else {
        let found = finding(asked);
        let is_found = |name: &str| found.iter().any(|found| found.about() == Some(name));
        // What is in a table is changed by actions.
        let of_found = |one: &Json| one["table"].as_str().is_some_and(is_found);
        all.iter_mut().for_each(|all| all.retain(|one| is_found(name(one)) || of_found(one)));
    }
    let [metrics, actions] = all;
    if metrics.is_empty() && actions.is_empty() {
        return Err(format!("nothing begins with {asked}, and a search finds nothing either"));
    }
    let (settings, readings): (Vec<_>, Vec<_>) = metrics.into_iter().partition(|metric| metric["writable"] == true);
    let mut lines = Vec::new();
    for setting in &settings {
        // What a menu offers on this machine is only known by looking, which takes a moment.
        let found = setting["kind"] == "choice" && setting["options"].is_null() && !asked.is_empty();
        let offered = if found { atmosd.offered(name(setting))? } else { Vec::new() };
        lines.push(format!("  {:<34} {}", name(setting), holds(setting, &offered)));
    }
    section("Settings, for `atmos get NAME` and `atmos set NAME VALUE`", &lines);
    let lines: Vec<_> = readings.iter().map(|one| format!("  {}", name(one))).collect();
    section("Readings, for `atmos get NAME`", &lines);
    let lines: Vec<_> = actions.iter().map(|one| format!("  {} {}", name(one), takes(one)).trim_end().into()).collect();
    section("Actions, for `atmos run NAME`", &lines);
    Ok(())
}

fn section(title: &str, lines: &[String]) {
    if !lines.is_empty() {
        say!("{title}:\n\n{}\n", lines.join("\n"));
    }
}

fn name(one: &Json) -> &str {
    one["name"].as_str().unwrap_or_default()
}

/// What a setting can be.
fn holds(setting: &Json, offered: &[String]) -> String {
    let number = |which: &str| setting[which].as_f64().unwrap_or_default();
    let fixed = setting["options"].as_array().map(|all| all.iter().filter_map(Json::as_str).collect::<Vec<_>>());
    match (setting["kind"].as_str(), fixed) {
        (Some("toggle"), _) => "on or off".into(),
        (Some("level"), _) => {
            let unit = setting["unit"].as_str().map_or(String::new(), |unit| format!(" {unit}"));
            format!("{} to {}{unit}", number("min"), number("max"))
        }
        (_, Some(options)) => options.join(", "),
        (Some("choice"), None) if offered.is_empty() => format!("see `atmos list {}`", name(setting)),
        (Some("choice"), None) => offered.join(", "),
        _ => "text".into(),
    }
}

/// What an action takes, as it is written.
fn takes(action: &Json) -> String {
    let one = |one: &Json| {
        let value = match one["holds"].as_str() {
            Some("flag") => "on|off",
            Some("number") => "NUMBER",
            _ => "TEXT",
        };
        let written = format!("{}={value}", name(one));
        if one["optional"] == true { format!("[{written}]") } else { written }
    };
    let all = action["takes"].as_array().map_or(&[][..], Vec::as_slice);
    all.iter().map(one).collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_setting_says_what_it_can_be() {
        let of =
            |setting, offered: &[&str]| holds(&setting, &offered.iter().map(ToString::to_string).collect::<Vec<_>>());
        assert_eq!(of(json!({"name": "a", "kind": "toggle"}), &[]), "on or off");
        assert_eq!(
            of(json!({"name": "a", "kind": "level", "min": 0.0, "max": 3600.0, "unit": "s"}), &[]),
            "0 to 3600 s"
        );
        assert_eq!(of(json!({"name": "a", "kind": "choice", "options": ["top", "left"]}), &[]), "top, left");
        assert_eq!(of(json!({"name": "a", "kind": "choice"}), &["mic"]), "mic");
        assert_eq!(of(json!({"name": "a", "kind": "choice"}), &[]), "see `atmos list a`");
        assert_eq!(of(json!({"name": "a", "kind": "text"}), &[]), "text");
        let action = json!({"name": "a.b", "takes": [{"name": "path", "holds": "text"}, {"name": "on", "holds": "flag", "optional": true}]});
        assert_eq!(takes(&action), "path=TEXT [on=on|off]");
    }
}
