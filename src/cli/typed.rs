//! What atmosd does and answers: reading, changing, undoing. It gets a command as it was typed, and says what to print.

use std::io::{IsTerminal, Write};

use serde::{Deserialize, Serialize};
use serde_json::json;

use super::Atmosd;

/// The commands that are for atmosd. The help tells of them.
pub(super) const FOR_ATMOSD: [&str; 10] =
    ["list", "get", "history", "set", "run", "log", "undo", "redo", "keep", "reset"];

/// What there is to print.
#[derive(Deserialize)]
struct Printed {
    lines: Option<Vec<String>>,
    /// The command that does what those tell, once somebody has agreed to it.
    #[serde(default)]
    then: Vec<String>,
}

/// Passes on a command. What asks first goes ahead at once if somebody was `sure` already.
pub(super) fn pass_on(words: &[&str], sure: bool) -> Result<(), String> {
    let mut atmosd = Atmosd::running()?;
    let told = ask(&mut atmosd, words)?;
    if told.then.is_empty() {
        return Ok(());
    }
    if !sure && !confirmed()? {
        say!("Nothing was changed.");
        return Ok(());
    }
    ask(&mut atmosd, &told.then).map(drop)
}

/// Prints what atmosd answers to these words.
fn ask(atmosd: &mut Atmosd, words: &[impl Serialize]) -> Result<Printed, String> {
    let answer = atmosd.ask(json!({"op": "typed", "names": words}))?;
    let printed: Printed = serde_json::from_value(answer).map_err(|e| e.to_string())?;
    for line in printed.lines.iter().flatten() {
        say!("{line}");
    }
    Ok(printed)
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
