//! The Atmos that comes after this one: a program of its own (branch `rune`),
//! published as a GitHub release with a build for each kind of machine. When
//! the latest release has one, `update check` offers it instead of what is on
//! the stable branch, and `update apply` puts it in the place of this app.

use super::app::{cache_home, home, say};
use crate::error::{Error, Result};
use crate::runner::Run;
use regex_lite::Regex;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// Only the release GitHub calls the latest, so a pre-release is offered to nobody.
const LATEST: &str = "https://api.github.com/repos/csfh/atmos/releases/latest";

pub struct Next {
    pub version: String,
    archive: String,
}

/// The build for `arch` in what GitHub tells of a release. Releases of this app have none.
fn build_in(release: &str, arch: &str) -> Option<Next> {
    let release: serde_json::Value = serde_json::from_str(release).ok()?;
    let version = Regex::new(&format!(
        r"/atmos-([0-9][0-9A-Za-z.-]*)-linux-{arch}\.tar\.gz$"
    ))
    .ok()?;
    release["assets"].as_array()?.iter().find_map(|asset| {
        let archive = asset["browser_download_url"].as_str()?;
        let version = version.captures(archive)?.get(1)?.as_str();
        Some(Next {
            version: version.to_string(),
            archive: archive.to_string(),
        })
    })
}

/// The next Atmos if it is out for this machine. No answer is no next Atmos:
/// the stable branch is still there to follow.
pub fn find() -> Option<Next> {
    if !["curl", "tar", "sha256sum", "systemd-run"]
        .iter()
        .all(|tool| crate::tasks::present(tool))
    {
        return None;
    }
    let from = std::env::var("ATMOS_RELEASES").unwrap_or_else(|_| LATEST.into());
    let answer = Run::new("curl")
        .args(["-fsSL", "--max-time", "10", &from])
        .output()
        .ok()
        .filter(|out| out.success())?;
    build_in(&answer.stdout_text(), std::env::consts::ARCH)
}

pub fn offer(next: &Next) {
    say("status", "behind");
    say("next", &next.version);
    say(
        "summary",
        &format!(
            "Atmos {} is a new app that replaces this one. Your settings stay.",
            next.version
        ),
    );
}

/// Where it is unpacked.
fn folder() -> PathBuf {
    cache_home().join("next")
}

/// The line of SHA256SUMS that is about `file`.
fn sum_of<'a>(sums: &'a str, file: &str) -> Option<&'a str> {
    sums.lines()
        .find(|line| line.split_whitespace().nth(1) == Some(file))
}

fn done(run: Run, failed: &str) -> Result<String> {
    let out = run.timeout(Duration::from_secs(600)).output()?;
    if out.success() {
        Ok(out.stdout_text())
    } else {
        Err(Error::from(failed.to_string()))
    }
}

/// Download it and check it, then leave the rest to a unit of its own: this
/// job ends with the app that it belongs to.
pub fn apply(next: &Next) -> Result<()> {
    let dir = folder();
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir)?;
    let (from, file) = next.archive.rsplit_once('/').unwrap_or_default();
    let archive = dir.join(file);
    let failed = "The new Atmos could not be downloaded. Nothing was changed.";
    let get = |url: &str| Run::new("curl").args(["-fsSL", url]);
    done(get(&next.archive).arg("-o").arg(&archive), failed)?;
    let sums = done(get(&format!("{from}/SHA256SUMS")), failed)?;
    let damaged = "The download is damaged. Nothing was changed.";
    let sum = sum_of(&sums, file).ok_or_else(|| Error::from(damaged.to_string()))?;
    let has = done(Run::new("sha256sum").arg(&archive), damaged)?;
    if has.split_whitespace().next() != sum.split_whitespace().next() {
        return Err(Error::from(damaged.to_string()));
    }
    done(
        Run::new("tar")
            .arg("-xzf")
            .arg(&archive)
            .arg("-C")
            .arg(&dir)
            .arg("--no-same-owner"),
        damaged,
    )?;
    let ratmos = std::env::current_exe()?.display().to_string();
    let run = [
        ratmos,
        "task".into(),
        "update-atmos".into(),
        "switch".into(),
    ];
    let env: Vec<_> = std::env::vars().collect();
    let argv = crate::sampler::jobs::unit_argv(
        "atmos-switch",
        "Atmos: put the new version in place",
        &run,
        &env,
        false,
    );
    done(
        Run::new(&argv[0]).args(&argv[1..]),
        "The new Atmos could not be installed. Nothing was changed.",
    )?;
    say("status", "current");
    say(
        "summary",
        "Installing the new Atmos. This window closes, and the new one opens.",
    );
    Ok(())
}

/// What the unit runs. The new Atmos stops this one, takes its place, and puts
/// it back if that fails, which only a notification can still tell.
pub fn switch() -> Result<i32> {
    let dir = folder();
    let out = Run::new(dir.join("atmos"))
        .arg("install")
        .timeout(Duration::from_secs(120))
        .output();
    let failed = match &out {
        Ok(out) if out.success() => None,
        Ok(out) => Some(out.stderr_text().trim().to_string()),
        Err(e) => Some(e.to_string()),
    };
    let _ = std::fs::remove_dir_all(&dir);
    if let Some(reason) = failed {
        let _ = Run::new("notify-send")
            .args(["-u", "critical", "Atmos was not updated", &reason])
            .output();
        eprintln!("{reason}");
        return Ok(1);
    }
    open(&PathBuf::from(home()).join(".local/bin/atmos"))
}

fn open(atmos: &Path) -> Result<i32> {
    use std::os::unix::process::CommandExt;
    Err(std::process::Command::new(atmos).exec().into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_build_for_this_machine_is_the_next_atmos() {
        let release = |files: &[&str]| {
            let assets: Vec<_> = files
                .iter()
                .map(|f| serde_json::json!({"browser_download_url": format!("https://x/v1/{f}")}))
                .collect();
            serde_json::json!({ "assets": assets }).to_string()
        };
        let ours = release(&["atmos-v0.4.1.tar.gz", "SHASUMS256.txt"]);
        assert!(build_in(&ours, "x86_64").is_none());
        let next = release(&[
            "atmos-0.5.0-linux-aarch64.tar.gz",
            "atmos-0.5.0-linux-x86_64.tar.gz",
            "SHA256SUMS",
        ]);
        let found = build_in(&next, "x86_64").unwrap();
        assert_eq!(found.version, "0.5.0");
        assert_eq!(
            found.archive,
            "https://x/v1/atmos-0.5.0-linux-x86_64.tar.gz"
        );
        assert!(build_in(&next, "riscv64").is_none());
        assert!(build_in("Not Found", "x86_64").is_none());
        assert!(build_in("{}", "x86_64").is_none());
    }

    #[test]
    fn a_sum_is_of_the_whole_name() {
        let sums = "aa  atmos-1-linux-x86_64.tar.gz.sig\nbb  atmos-1-linux-x86_64.tar.gz\n";
        assert_eq!(
            sum_of(sums, "atmos-1-linux-x86_64.tar.gz"),
            Some("bb  atmos-1-linux-x86_64.tar.gz")
        );
        assert!(sum_of(sums, "atmos-1").is_none());
    }
}
