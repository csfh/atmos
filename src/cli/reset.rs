//! `atmos reset`: has atmosd undo everything that Atmos has changed, after saying what that is.

use std::io::{IsTerminal, Write};

use serde_json::json;

use super::Atmosd;
use super::changes::{asked, shown, told};
use crate::metrics::{Action, AtmosResetPlanRow, Metric};

pub fn run(sure: bool) -> Result<(), String> {
    let mut atmosd = Atmosd::running()?;
    let plan = atmosd.table::<AtmosResetPlanRow>(Metric::AtmosResetPlan)?;
    if plan.is_empty() {
        say!("There is nothing to reset.");
        return Ok(());
    }
    say!("This will:\n");
    plan.iter().for_each(|step| say!("  {}", line(step)));
    say!("\nRecorded history and the installed programs stay.");
    if !sure && !confirmed()? {
        say!("Nothing was changed.");
        return Ok(());
    }
    asked(&atmosd.change(json!({"op": "actions.run", "key": Action::AtmosReset.name()}))?);
    Ok(())
}

/// One step, such as `set idle.lock back from 900 to 600`.
fn line(step: &AtmosResetPlanRow) -> String {
    if let Some(file) = &step.file {
        let password = if step.password == Some(true) { ", which asks for your password" } else { "" };
        return format!("{} {file}{password}", step.does.as_deref().unwrap_or("change"));
    }
    let name = step.name.as_deref().unwrap_or_default();
    let what = told(name, step.of.as_deref());
    let back = match (&step.now, &step.was) {
        (Some(now), Some(was)) => format!("set {what} back from {} to {}", shown(name, now), shown(name, was)),
        _ => format!("undo {what}"),
    };
    match &step.why_not {
        Some(why) => format!("not {back}: {why}"),
        None => back,
    }
}

fn confirmed() -> Result<bool, String> {
    if !std::io::stdin().is_terminal() {
        return Err("nothing was changed. Without a terminal to ask in, add --yes to go ahead".into());
    }
    print!("Go ahead? [y/N] ");
    let _ = std::io::stdout().flush();
    let mut answer = String::new();
    std::io::stdin().read_line(&mut answer).map_err(|e| e.to_string())?;
    Ok(matches!(answer.trim().to_lowercase().as_str(), "y" | "yes"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_step_says_what_it_does() {
        let step = |row| line(&serde_json::from_value(row).unwrap());
        let theme = json!({"id": "appearance.theme", "name": "appearance.theme", "was": "nord", "now": "gruvbox"});
        assert_eq!(step(theme), "set appearance.theme back from gruvbox to nord");
        let shortcut = json!({"id": "keys", "name": "keys.add_shortcut", "of": "Paint"});
        assert_eq!(step(shortcut), "undo keys.add_shortcut Paint");
        let gone = json!({"id": "scale", "name": "displays.set_scale", "of": "Dell", "was": "1×", "now": "2×", "why_not": "it is not connected"});
        assert_eq!(step(gone), "not set displays.set_scale Dell back from 2× to 1×: it is not connected");
        let file = json!({"id": "/etc/a", "file": "/etc/a", "does": "remove", "password": true});
        assert_eq!(step(file), "remove /etc/a, which asks for your password");
    }
}
