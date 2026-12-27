//! Running programs that have something to say themselves.

use std::process::Command;

/// Runs a program that prints what it has to say itself. `failed` is what to add if it fails.
pub fn run_visibly(program: &mut Command, failed: &str) -> Result<(), String> {
    match program.status() {
        Ok(status) if status.success() => Ok(()),
        Ok(_) => Err(failed.into()),
        Err(e) => Err(format!("{}: {e}", program.get_program().display())),
    }
}
