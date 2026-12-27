//! `atmos update`.

use std::path::Path;
use std::process::Command;

use super::places::Places;
use crate::cli::programs::run_visibly;

/// Installs the newest release over this one, with the script that also installs the first.
pub fn update() -> Result<(), String> {
    let places = Places::own()?;
    let command = places.entries().into_iter().find(|path| path.parent() == Some(&places.commands));
    let name = command.as_deref().and_then(Path::file_name).and_then(|name| name.to_str());
    let name = name.ok_or("Atmos is not installed, so there is nothing to update. Run `atmos install` first")?;
    let mut script = Command::new("sh");
    script.args(["-c", include_str!("../../../install.sh")]);
    script.env("ATMOS_HAVE", env!("CARGO_PKG_VERSION")).env("ATMOS_NAME", name);
    run_visibly(&mut script, "nothing was updated")
}
