//! Publishing: the change, the checks, one commit for pack/ and one for mods.json that pins it (see ship for how
//! the two get to GitHub).
use crate::edit::{self, Bump, Fps, Label, NewMod};
use crate::git::Git;
use crate::index::{self, Index};
use crate::pack;
use crate::previews::{self, Looks};
use crate::ship::{self, Hub, What};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};

pub enum Change {
    /// A mod's own file, or the file of one of its choices, replaced or added.
    Mod {
        which: String,
        file: PathBuf,
        variant: Option<(String, Label)>,
    },
    New {
        new: NewMod,
        file: PathBuf,
    },
    /// Files edited by hand in pack/ (configs, manifest).
    Config,
}

pub struct Job {
    pub change: Change,
    /// The mod's new FPS figure.
    pub fps: Fps,
    pub notes: Vec<String>,
    pub min_app: Option<String>,
    /// Which number a config change raises. A mod's own change says it itself.
    pub bump: Option<Bump>,
    /// Whether the setting pictures of what is changed still show it. Asked for only when there are any.
    pub looks: Option<Looks>,
    pub push: bool,
}

/// What pack/ and mods.json have that no commit has, as git lists it.
pub fn dirty(git: &Git) -> Result<String, String> {
    git.run(&[
        "status",
        "--porcelain",
        "--untracked-files=all",
        "--",
        "pack",
        index::NAME,
    ])
}

fn vpk_file(path: &Path) -> Result<Vec<u8>, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    pack::tree_of(&path.display().to_string(), &bytes)?;
    Ok(bytes)
}

/// The app reads main: publishing from anywhere else would reach nobody.
pub fn up_to_date(git: &Git) -> Result<(), String> {
    let branch = git.run(&["rev-parse", "--abbrev-ref", "HEAD"])?;
    if branch != "main" {
        return Err(format!(
            "The app reads the branch main, and this folder is on {branch}."
        ));
    }
    git.shown(&["pull", "--ff-only", "--quiet", "origin", "main"])
}

/// Writes mods.json for the newest commit of pack/ and commits it. Gives the index.
pub fn commit_index(git: &Git, min_app: Option<&str>) -> Result<Index, String> {
    let commit = git.pin("pack")?;
    let files = pack::read(git.files(&commit, "pack")?)?;
    let manifest = pack::check(&files)?;
    let history = index::history(git)?;
    // the list as it lies there counts too: after commits were squashed, the history no longer has its number
    let there = std::fs::read(git.repo.join(index::NAME))
        .ok()
        .and_then(|b| index::parse(&b).ok());
    let index = Index {
        schema: 1,
        serial: history.iter().chain(&there).map(|i| i.serial).max().unwrap_or(0) + 1,
        min_app: min_app
            .map(str::to_string)
            .or_else(|| history.first().map(|i| i.min_app.clone()))
            .unwrap_or_else(|| index::FIRST_APP.into()),
        commit,
        pack: pack::version(&manifest),
        files: index::entries(&files),
    };
    index::write(git, &index)?;
    git.run(&["add", "--", index::NAME])?;
    git.run(&["commit", "-q", "-m", &format!("index {}", index.serial)])?;
    Ok(index)
}

/// The pack's number after this change. `manifest` is the pack before it, but for a config change the edited one,
/// and `before` the number without the edits. A number set by hand stays.
pub fn number(manifest: &Value, before: &str, change: &Change, bump: Option<Bump>) -> Result<String, String> {
    let bump = match change {
        Change::New { .. } => Bump::Minor,
        Change::Mod { which, variant, .. } => {
            let m = &edit::mods(manifest)?[edit::find(manifest, which)?];
            match variant {
                Some((id, _)) if !edit::has_variant(m, id) => Bump::Minor,
                _ => Bump::Patch,
            }
        }
        Change::Config => {
            let now = pack::version(manifest);
            if now != before {
                return Ok(now);
            }
            bump.ok_or(
                "Say which pack number this gets: --bump patch (a fix or a change) or --bump minor (something new \
                 to pick).",
            )?
        }
    };
    edit::next_number(before, bump)
}

/// The number in pack/manifest.json as the last commit has it.
pub fn committed_number(git: &Git) -> Result<String, String> {
    let text = git.bytes(&["show", "HEAD:pack/manifest.json"])?;
    let manifest: Value = serde_json::from_slice(text.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&text))
        .map_err(|e| format!("manifest.json: {e}"))?;
    Ok(pack::version(&manifest))
}

/// Writes the number into the manifest and the notes into the pack's changelog.
fn raise(git: &Git, manifest: &mut Value, version: &str, notes: &[String]) -> Result<(), String> {
    let dir = git.repo.join("pack");
    let (date, day) = git.today()?;
    if pack::version(manifest) != version {
        manifest["version"] = json!(format!("{version} ({date})"));
        edit::write_manifest(&dir, manifest)?;
    }
    let log = dir.join("CHANGELOG.txt");
    let old = std::fs::read_to_string(&log).unwrap_or_default();
    std::fs::write(&log, edit::changelog(&old, version, &day, notes))
        .map_err(|e| format!("CHANGELOG.txt: {e}"))
}

/// Makes the change in the working folder. Gives the title of its commit.
fn apply(git: &Git, job: &Job, notes: &[String]) -> Result<String, String> {
    let dir = git.repo.join("pack");
    let mut manifest = edit::read_manifest(&dir)?;
    let next = number(&manifest, &committed_number(git)?, &job.change, job.bump)?;
    let (at, path, bytes) = match &job.change {
        Change::Config => {
            pack::compress(&dir)?;
            raise(git, &mut manifest, &next, notes)?;
            return Ok(format!("configs, {next}"));
        }
        Change::Mod { which, file, variant } => {
            let bytes = vpk_file(file)?;
            let (at, path) = edit::target(&mut manifest, which, variant.as_ref())?;
            (at, path, bytes)
        }
        Change::New { new, file } => {
            let bytes = vpk_file(file)?;
            let (at, name) = edit::add(&mut manifest, new)?;
            (at, format!("addons/{name}"), bytes)
        }
    };
    let stored = pack::place(&dir, &format!("{path}.gz"));
    if let Ok(gz) = std::fs::read(&stored) {
        let old = pack::gunzip(&format!("{path}.gz"), &gz)?;
        if old == bytes {
            return Err("That file is the same as the one in the pack.".into());
        }
        remember_classic(&mut manifest, at, &path, &old);
    }
    pack::store(&dir, &path, &bytes)?;
    edit::set_fps(&mut manifest, at, &job.fps)?;
    let version = edit::bump(&mut manifest, at, notes)?;
    let name = pack::text(&edit::mods(&manifest)?[at], "name").to_string();
    // the pack's changelog says which mod, unless the note does
    let said: Vec<String> = notes
        .iter()
        .map(|n| {
            if n.to_lowercase().contains(&name.to_lowercase()) {
                n.clone()
            } else {
                format!("{name}: {n}")
            }
        })
        .collect();
    edit::write_manifest(&dir, &manifest)?;
    raise(git, &mut manifest, &next, &said)?;
    Ok(format!("{name} {version}, {next}"))
}

/// The engine knows an installed classic flash from before by its SHA256.
fn remember_classic(manifest: &mut Value, at: usize, path: &str, old: &[u8]) {
    let Some(m) = manifest.get_mut("mods").and_then(|m| m.get_mut(at)) else {
        return;
    };
    if m.get("flashVariants")
        .and_then(|v| v.get("classic"))
        .and_then(Value::as_str)
        != Some(path)
    {
        return;
    }
    let sha: String = Sha256::digest(old).iter().map(|b| format!("{b:02X}")).collect();
    let mut list = m["flashClassicOld"].as_array().cloned().unwrap_or_default();
    if !list.contains(&json!(sha)) {
        list.push(json!(sha));
        m["flashClassicOld"] = Value::Array(list);
    }
}

/// Takes back the commits since `orig` and what they did to the lists and the setting pictures.
fn undo_lists(git: &Git, orig: &str) -> Result<(), String> {
    git.run(&["reset", "-q", "--mixed", orig])?;
    if git.yes(&["cat-file", "-e", &format!("{orig}:{}", index::NAME)]) {
        git.run(&["checkout", "-q", orig, "--", index::NAME])?;
    } else {
        let _ = std::fs::remove_file(git.repo.join(index::NAME));
    }
    previews::restore(git, orig)
}

/// Takes back what a publish that failed did, leaving what was edited by hand. `written`: the files a config change
/// gets written into, as they were.
fn undo(
    git: &Git,
    orig: &str,
    change: &Change,
    written: &[(PathBuf, Option<Vec<u8>>)],
) -> Result<(), String> {
    undo_lists(git, orig)?;
    if matches!(change, Change::Config) {
        for (path, bytes) in written {
            if let Some(bytes) = bytes {
                std::fs::write(path, bytes).map_err(|e| e.to_string())?;
            }
        }
    } else {
        // pack/ had nothing of its own before this publish
        git.run(&["checkout", "-q", orig, "--", "pack"])?;
        git.run(&["clean", "-fdq", "--", "pack"])?;
    }
    Ok(())
}

/// Whether pack/ may be as it is for this change.
pub fn allowed(change: &Change, dirty: &str) -> Result<(), String> {
    match change {
        Change::Config if dirty.is_empty() => {
            Err("Nothing in pack/ has changed: edit the files first.".into())
        }
        Change::Mod { .. } | Change::New { .. } if !dirty.is_empty() => Err(format!(
            "pack/ has changes made by hand:\n{dirty}\nPublish them as config changes first, or undo them."
        )),
        _ => Ok(()),
    }
}

/// Makes the change in a working folder and commits it, then mods.json. Gives the commit's title and its text.
pub fn commit_change(git: &Git, job: &Job, notes: &[String]) -> Result<(String, String), String> {
    allowed(&job.change, &dirty(git)?)?;
    let orig = git.run(&["rev-parse", "HEAD"])?;
    let written = ["CHANGELOG.txt", "manifest.json"].map(|f| {
        let path = git.repo.join("pack").join(f);
        let bytes = std::fs::read(&path).ok();
        (path, bytes)
    });
    let done = apply(git, job, notes).and_then(|title| {
        let files = pack::read(pack::walk(&git.repo.join("pack"))?)?;
        let manifest = pack::check(&files)?;
        let mut body: String = notes.iter().map(|n| format!("- {n}\n")).collect();
        let title = format!("pack: {title}");
        git.run(&["add", "-A", "--", "pack"])?;
        git.run(&["commit", "-q", "-m", &title, "-m", body.trim_end()])?;
        let index = commit_index(git, job.min_app.as_deref())?;
        let pictures = previews::follow(git, &manifest, &index, job.looks)?;
        if !pictures.is_empty() {
            body += &format!("\n{pictures}\n");
        }
        Ok((title, body))
    });
    done.map_err(|e| match undo(git, &orig, &job.change, &written) {
        Ok(()) => format!("{e}\nNothing was published."),
        Err(u) => format!("{e}\nNothing was published, and the folder could not be put back: {u}"),
    })
}

pub fn publish(git: &Git, job: &Job, hub: &dyn Hub) -> Result<Index, String> {
    let notes: Vec<String> = job
        .notes
        .iter()
        .map(|n| n.trim().trim_start_matches("- ").to_string())
        .filter(|n| !n.is_empty())
        .collect();
    previews::no_hand_edits(git)?;
    if notes.is_empty() {
        return Err("Say what changed (--note \"...\"). Nothing was published.".into());
    }
    if let Change::Mod { file, .. } | Change::New { file, .. } = &job.change {
        vpk_file(file)?;
    }
    if job.push {
        return ship::ship(git, &What::Change(job, &notes), hub);
    }
    commit_change(git, job, &notes)?;
    index::parse(&git.bytes(&["show", &format!("HEAD:{}", index::NAME)])?)
}

/// A new index for the pack as committed: after the commits were moved or squashed.
pub fn reindex(
    git: &Git,
    min_app: Option<&str>,
    looks: Option<Looks>,
    push: bool,
    hub: &dyn Hub,
) -> Result<Index, String> {
    previews::no_hand_edits(git)?;
    if push {
        return ship::ship(git, &What::Reindex(min_app, looks), hub);
    }
    let dirty = dirty(git)?;
    if !dirty.is_empty() {
        return Err(format!("pack/ has changes that are not committed:\n{dirty}"));
    }
    let orig = git.run(&["rev-parse", "HEAD"])?;
    commit_lists(git, min_app, looks)
        .map(|(index, _)| index)
        .map_err(|e| match undo_lists(git, &orig) {
            Ok(()) => format!("{e}\nNothing was published."),
            Err(u) => format!("{e}\nNothing was published, and the folder could not be put back: {u}"),
        })
}

/// Commits new lists for the pack as it is. Gives the index, and what was done to the setting pictures.
pub fn commit_lists(
    git: &Git,
    min_app: Option<&str>,
    looks: Option<Looks>,
) -> Result<(Index, String), String> {
    let index = commit_index(git, min_app)?;
    let manifest = edit::read_manifest(&git.repo.join("pack"))?;
    let pictures = previews::follow(git, &manifest, &index, looks)?;
    Ok((index, pictures))
}

/// That mods.json and pack/ as committed belong together, and the setting pictures with them, for the checks on
/// GitHub.
pub fn check(git: &Git) -> Result<(Index, Option<previews::List>), String> {
    let text = git
        .bytes(&["show", &format!("HEAD:{}", index::NAME)])
        .map_err(|_| "mods.json is not in the last commit: run dlp-ship --reindex.".to_string())?;
    let index = index::parse(&text)?;
    let files = pack::read(git.files("HEAD", "pack")?)?;
    let manifest = pack::check(&files)?;
    let mut problems = Vec::new();
    if index.schema != 1 {
        problems.push("mods.json: the schema is not 1.".to_string());
    }
    if !git.in_history(&index.commit) {
        problems.push(format!(
            "mods.json names commit {}, which is not in this history.",
            index.commit
        ));
    } else if git.run(&["rev-parse", &format!("{}:pack", index.commit)])?
        != git.run(&["rev-parse", "HEAD:pack"])?
    {
        problems.push("pack/ changed after mods.json was written.".into());
    }
    if index.files != index::entries(&files) {
        problems.push("mods.json does not match the files in pack/.".into());
    }
    if index.pack != pack::version(&manifest) {
        problems.push("mods.json names another pack version than manifest.json.".into());
    }
    let history = index::history(git)?;
    let newer = |old: &Index| {
        (old.serial, &old.commit) != (index.serial, &index.commit) && old.serial >= index.serial
    };
    if index.serial == 0 || history.iter().any(newer) {
        problems.push("mods.json: the serial must be higher than every earlier one.".into());
    }
    if !problems.is_empty() {
        problems.push("Run dlp-ship and publish the change (or dlp-ship --reindex).".into());
    }
    let (pictures, more) = previews::check(git, &manifest, &index)?;
    problems.extend(more);
    if problems.is_empty() {
        Ok((index, pictures))
    } else {
        Err(problems.join("\n"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The app knows a classic flash installed before by its checksum: one that is replaced has to stay listed.
    #[test]
    fn a_replaced_classic_flash_stays_known() {
        let mut manifest = json!({"mods": [{"flashVariants": {"classic": "flash/c.vpk"}}]});
        remember_classic(&mut manifest, 0, "addons/pak08_dir.vpk", b"abc");
        assert_eq!(
            manifest["mods"][0].get("flashClassicOld"),
            None,
            "the mod's own file is not the classic one"
        );
        remember_classic(&mut manifest, 0, "flash/c.vpk", b"abc");
        remember_classic(&mut manifest, 0, "flash/c.vpk", b"abc");
        // the SHA-256 of "abc" as FIPS 180 gives it, in its eight words
        let words: [u32; 8] = [
            0xBA7816BF, 0x8F01CFEA, 0x414140DE, 0x5DAE2223, 0xB00361A3, 0x96177A9C, 0xB410FF61, 0xF20015AD,
        ];
        let sum: String = words.iter().map(|w| format!("{w:08X}")).collect();
        assert_eq!(manifest["mods"][0]["flashClassicOld"], json!([sum]));
    }
}
