//! The two lists that announce a new app, written from the built program. Nothing is committed or pushed: the program
//! has to be on the release page first.
//!
//! release.json is what the app reads since 1.0.0. app.json is what 7.0.0-beta.3 reads: it lists the same program
//! under a number beta.3 takes as newer than its own, and the program answers beta.3's updater with that number.
use crate::git::Git;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::path::Path;

/// What app.json calls the program, for beta.3.
const BRIDGE: &str = "7.0.0-beta.4";
const RELEASES: &str = "https://github.com/evsalik/dlpack/releases/download/";
const FILE: &str = "DeadlockPack.exe";
/// The app takes no program larger than this.
const LIMIT: usize = 200 * 1024 * 1024;

fn read(repo: &Path, path: &str) -> Result<String, String> {
    std::fs::read_to_string(repo.join(path)).map_err(|e| format!("{path} could not be read: {e}."))
}

/// The app's version, from the one place it is written.
fn version(repo: &Path) -> Result<String, String> {
    read(repo, "app/shell/Cargo.toml")?
        .lines()
        .find_map(|l| l.strip_prefix("version = \""))
        .and_then(|v| v.split('"').next())
        .map(str::to_string)
        .ok_or_else(|| "app/shell/Cargo.toml names no version.".into())
}

fn entry_of(git: &Git, exe: &Path) -> Result<(String, Value), String> {
    let version = version(&git.repo)?;
    let changelog = read(&git.repo, "app/CHANGELOG.txt")?;
    if changelog.split_whitespace().next() != Some(version.as_str()) {
        return Err(format!(
            "app/CHANGELOG.txt does not start with an entry for {version}."
        ));
    }
    let bytes = std::fs::read(exe).map_err(|e| format!("{} could not be read: {e}.", exe.display()))?;
    // the program carries the changelog it was built with, so an older build is not announced under this number
    let built_from_this =
        bytes.starts_with(b"MZ") && bytes.windows(changelog.len()).any(|w| w == changelog.as_bytes());
    if !built_from_this {
        return Err(format!(
            "{} is not the app built from this folder (version {version}). Build it again, then run this.",
            exe.display()
        ));
    }
    if bytes.len() > LIMIT {
        return Err("The program is larger than the app accepts.".into());
    }
    let sha: String = Sha256::digest(&bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    let date = git.run(&["log", "-1", "--format=%cs"])?;
    let entry = json!({
        "version": version,
        "date": date,
        "file": FILE,
        "url": format!("{RELEASES}app-v{version}/{FILE}"),
        "size": bytes.len(),
        "sha256": sha,
    });
    Ok((version, entry))
}

fn write(repo: &Path, name: &str, list: &Value) -> Result<(), String> {
    let text = serde_json::to_string_pretty(list).map_err(|e| e.to_string())? + "\n";
    std::fs::write(repo.join(name), text).map_err(|e| format!("{name} could not be written: {e}."))
}

/// Writes release.json and app.json for `exe` and gives the version they announce.
pub fn release(git: &Git, exe: &Path) -> Result<String, String> {
    let (version, entry) = entry_of(git, exe)?;
    // a beta keeps the stable version that is listed, and a stable one takes the beta's place
    let stable = !version.contains('-');
    let kept = read(&git.repo, "release.json")
        .ok()
        .and_then(|t| serde_json::from_str::<Value>(&t).ok())
        .map(|v| v["stable"].clone())
        .filter(|_| !stable)
        .unwrap_or_default();
    let list = if stable {
        json!({ "schema": 1, "stable": entry, "beta": null })
    } else {
        json!({ "schema": 1, "stable": kept, "beta": entry })
    };
    write(&git.repo, "release.json", &list)?;
    let mut bridge = entry;
    bridge["version"] = BRIDGE.into();
    write(
        &git.repo,
        "app.json",
        &json!({ "schema": 1, "stable": null, "beta": bridge }),
    )?;
    Ok(version)
}
