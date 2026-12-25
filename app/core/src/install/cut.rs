//! An install that was cut off (no power, the program ended). Before the first change to the game, a list beside the
//! backups says what the install is going to touch, what each file was and where its copy is, and what is going to be
//! written. It goes once the install has noted how to undo it, or has put everything back itself. A list that is still
//! there at the next start means the install never ended: every file goes back from the backup (see `recover`).
//!
//! Nobody has asked for that, so whatever is in doubt stays as it is, and the install log says so.
use super::backup::Record;
use super::{Run, clock, digest, fsops, fsops::settle, journal, journal::Kind, swap};
use crate::maps::MapAction;
use crate::ps::{self, pj};
use crate::valve::{self, steam};
use crate::{variants, vpk};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

/// Each PC that shares the folder of the backups has its own.
fn list_in(root: &Path) -> PathBuf {
    root.join(match journal::this_pc().as_str() {
        "" => "installing.json".into(),
        pc => format!("installing {pc}.json"),
    })
}

fn beside(path: &Path, end: &str) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(end);
    PathBuf::from(name)
}

fn delete(path: &Path) -> Result<(), String> {
    if path.is_file() {
        fsops::remove(path)?;
    }
    Ok(())
}

fn text_of(v: &Value, key: &str) -> String {
    ps::str_of(ps::prop(v, key))
}

fn path_of(v: &Value) -> PathBuf {
    PathBuf::from(text_of(v, "path"))
}

/// Writes the list. Call it when all copies are made and before anything in the game changes.
pub(super) fn begin(run: &Run, record: &Record) -> Result<(), String> {
    let (ctx, plan, root) = (run.ctx, run.plan, &run.env.backup_root);
    // (the app sees to it before it lets an install begin)
    if unfinished(root) {
        return Err(format!(
            "{} is about another install that has not ended.",
            list_in(root).display()
        ));
    }
    let mods: Vec<(PathBuf, PathBuf)> = plan
        .mods
        .iter()
        .filter(|m| !variants::is_built(m))
        .map(|m| {
            (
                pj(&ctx.addons_dir, &m.file),
                variants::mod_source(m, &run.env.pack_dir),
            )
        })
        .collect();
    // a map mod that is built during the install has no source yet: it will be these bytes
    let built = |path: &Path| {
        let m = plan.mods.iter().find(|m| {
            variants::is_built(m) && ps::eq_ci(&ps::show(&pj(&ctx.addons_dir, &m.file)), &ps::show(path))
        })?;
        let bytes = variants::build_map_mod(m, &run.env.pack_dir).ok()?;
        Some(digest::hex(&digest::sha256_of(&bytes)))
    };
    let texts: Vec<(&Path, &str)> = std::iter::once((ctx.gameinfo_path.as_path(), plan.gameinfo.as_str()))
        .chain(
            plan.video_targets
                .iter()
                .map(|t| (t.as_path(), plan.video.as_str())),
        )
        .chain([(ctx.autoexec_path.as_path(), plan.autoexec.as_str())])
        .collect();
    // every file the install may write or take away
    let mut paths = record.touched();
    let has = |paths: &[(PathBuf, Option<PathBuf>)], p: &Path| {
        paths.iter().any(|(q, _)| ps::eq_ci(&ps::show(q), &ps::show(p)))
    };
    for p in plan
        .mods
        .iter()
        .map(|m| pj(&ctx.addons_dir, &m.file))
        .chain(plan.addons.moves.iter().map(|m| m.to.clone()))
    {
        if !has(&paths, &p) {
            paths.push((p, None));
        }
    }
    let same = |a: &Path, b: &Path| ps::eq_ci(&ps::show(a), &ps::show(b));
    let sources: Vec<Option<PathBuf>> = paths
        .iter()
        .map(|(path, _)| {
            mods.iter()
                .map(|(t, s)| (t, s))
                .chain(plan.carry.iter().map(|c| (&c.target, &c.source)))
                .chain(plan.addons.moves.iter().map(|m| {
                    let copy = paths
                        .iter()
                        .find(|(p, _)| *p == m.from)
                        .and_then(|(_, c)| c.as_ref());
                    (&m.to, copy.unwrap_or(&m.from))
                }))
                .find(|(t, _)| same(t, path))
                .map(|(_, s)| s.clone())
        })
        .collect();
    // nearly all of the time goes into the hashes. Of the files themselves, not of their copies: so a copy that went
    // wrong is found out
    let were = digest::sha256_all(
        &paths
            .iter()
            .map(|(p, copy)| copy.as_ref().map(|_| p.as_path()))
            .collect::<Vec<_>>(),
    );
    let will = digest::sha256_all(&sources.iter().map(Option::as_deref).collect::<Vec<_>>());
    let files = paths
        .iter()
        .zip(&sources)
        .zip(were.into_iter().zip(will))
        .map(|(((path, copy), source), (was, new))| -> Result<Value, String> {
            let text = texts
                .iter()
                .find(|(p, _)| same(p, path))
                .map(|(p, t)| digest::hex(&ctx.encode(p, t)));
            // (a source that can't be read stops the install itself in a moment)
            let new = match source {
                Some(_) => new.unwrap_or_default(),
                None => built(path),
            };
            Ok(json!({
                "path": ps::show(path),
                "kind": match super::back::kind_of(ctx, path) {
                    Kind::Addon => "addon",
                    Kind::Gameinfo => "gameinfo",
                    Kind::Settings => "settings",
                    Kind::Keys => "keys",
                    Kind::Note => "note",
                },
                "copy": copy.as_ref().map(|c| journal::inside(&record.dir, c)),
                "was": was?,
                "locked": fsops::read_only(path),
                "text": text,
                "source": source.as_ref().map(|s| ps::show(s)),
                "new": new,
            }))
        })
        .collect::<Result<Vec<Value>, String>>()?;

    let mut maps = Vec::new();
    for step in plan.map.maps.iter().filter(|_| plan.map.changes) {
        if matches!(
            step.action,
            MapAction::Zip | MapAction::Rebuild | MapAction::Remove
        ) {
            let target = &step.row.target;
            // one left over from an earlier time would be taken for this install's. (Without a map in its place it
            // stays: `recover` knows by "there" that it is not this install's)
            if target.is_file() {
                swap::keep_old_map(root, target)?;
            }
            maps.push(json!({ "path": ps::show(target), "there": target.is_file() }));
        }
    }

    let list = json!({
        "backup": record.dir.file_name().map(|n| n.to_string_lossy()),
        "prev": record.prev,
        "build": steam::build(&ctx.citadel),
        "files": files,
        "maps": maps,
        "made": record.made.iter().map(|p| ps::show(p)).collect::<Vec<_>>(),
    });
    // (it can be there and not surely on the disk)
    write(root, &list).inspect_err(|_| never_began(run, record))
}

/// The install stopped before its first change. A list that stayed would undo what the player does from here on.
pub(super) fn never_began(run: &Run, record: &Record) {
    if let Err(e) = end(&run.env.backup_root) {
        run.log_error("Closing the list of this install", &e);
        // then this says that there is nothing to put back
        super::backup::close_failed(run, record);
    }
}

fn write(root: &Path, note: &Value) -> Result<(), String> {
    let list = list_in(root);
    let temp = beside(&list, ".dlp_new");
    fsops::step("list", &list)?;
    std::fs::write(&temp, note.to_string()).map_err(|e| fsops::explain(&temp, e))?;
    settle(&temp)?;
    std::fs::rename(&temp, &list).map_err(|e| fsops::explain(&list, e))?;
    settle(&list)
}

/// `None`: what is in the file is no list. An error: it can't be read right now.
fn read(root: &Path) -> Result<Option<Value>, String> {
    let list = list_in(root);
    let bytes = std::fs::read(&list).map_err(|_| format!("{} can't be read.", list.display()))?;
    let note: Option<Value> = serde_json::from_str(&ps::decode(&bytes)).ok();
    let rows = |n: &Value, key: &str| {
        n.get(key)
            .and_then(Value::as_array)
            .is_some_and(|all| all.iter().all(Value::is_object))
    };
    Ok(note.filter(|n| rows(n, "files") && (n.get("maps").is_none() || rows(n, "maps"))))
}

/// To know a map again. Reading 1 GB would take too long: its length and time have to do.
fn mark(path: &Path) -> Option<String> {
    let m = path.metadata().ok().filter(|m| m.is_file())?;
    let time = m.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?;
    Some(format!("{} {}", m.len(), time.as_nanos()))
}

/// The map in `temp` is about to be moved to `target`: from here on the list knows it.
pub(super) fn placing(root: &Path, temp: &Path, target: &Path) -> Result<(), String> {
    settle(temp)?;
    let mut note = read(root)?.ok_or_else(|| format!("{} is damaged.", list_in(root).display()))?;
    let maps = note.get_mut("maps").and_then(Value::as_array_mut);
    let map = maps.into_iter().flatten().find(|m| path_of(m) == target);
    if let Some(map) = map {
        map["new"] = Value::from(mark(temp));
    }
    write(root, &note)
}

/// What the install wrote is on the disk before a note says that it has ended. One file that can't be is no reason to
/// leave out the others: the answer is what went wrong.
pub(super) fn settle_all(record: &Record) -> Vec<String> {
    let touched = record.touched();
    let files = touched.iter().map(|(p, _)| p).filter(|p| p.is_file());
    files
        .filter_map(|p| fsops::step("settle", p).and_then(|()| settle(p)).err())
        .collect()
}

/// The install has ended, one way or the other.
pub(super) fn end(root: &Path) -> Result<(), String> {
    delete(&list_in(root))
}

pub(super) fn unfinished(root: &Path) -> bool {
    list_in(root).is_file()
}

/// Is what is in the file only what the install wrote there, whole or as far as it came? A power cut can leave zeros
/// for what had not reached the disk.
fn written(now: &[u8], f: &Value) -> bool {
    let came = now.iter().rposition(|&b| b != 0).map_or(0, |last| last + 1);
    if came == 0 {
        return true;
    }
    let text = text_of(f, "text");
    if !text.is_empty() {
        return super::sol::unhex(&text).is_ok_and(|t| t.starts_with(&now[..came]) || t == now);
    }
    digest::hex(&digest::sha256_of(now)) == text_of(f, "new")
        || std::fs::read(text_of(f, "source")).is_ok_and(|s| s.starts_with(&now[..came]))
}

/// What happens to a file.
enum Step {
    Nothing,
    /// Only its write protection comes back.
    Lock,
    /// The copy goes in its place. True: what is there now is somebody's, and is kept first.
    Back(bool),
    /// It was not there before. True: as above.
    Gone(bool),
    /// It stays as it is, and why.
    Stays(&'static str),
}

const THEIRS: &str = "it is not what the install wrote";

/// `updated`: the game has another version since.
fn step_for(f: &Value, updated: bool) -> Result<Step, String> {
    let path = path_of(f);
    let kind = text_of(f, "kind");
    let had = !text_of(f, "copy").is_empty();
    if !path.is_file() {
        return Ok(if had { Step::Back(false) } else { Step::Nothing });
    }
    let now = std::fs::read(&path).map_err(|e| fsops::explain(&path, e))?;
    if had && digest::hex(&digest::sha256_of(&now)) == text_of(f, "was") {
        let unlocked = ps::truthy(ps::prop(f, "locked")) && !fsops::read_only(&path);
        return Ok(if unlocked { Step::Lock } else { Step::Nothing });
    }
    // (the pack's own notes are no loss)
    let ours = kind == "note" || written(&now, f);
    Ok(match (had, ours) {
        (true, true) => Step::Back(false),
        (false, true) => Step::Gone(false),
        // half a mod is nobody's: the game can't load it
        (false, false) if kind == "addon" && !vpk::is_whole(&now) => Step::Gone(true),
        (false, false) => Step::Stays(THEIRS),
        (true, false) if kind == "keys" => Step::Stays("the game has saved it since"),
        (true, false) if kind == "gameinfo" => {
            let text = ps::decode(&now);
            let whole = text.to_lowercase().contains("gameinfo") && text.trim_end().ends_with('}');
            if whole && (updated || valve::is_stock(&text)) {
                Step::Stays("a game update has put it there")
            } else {
                Step::Back(true)
            }
        }
        (true, false) => Step::Back(true),
    })
}

/// Why the copy can't go back, for good. An error: it can't be read right now.
fn copy_fault(dir: &Path, f: &Value) -> Result<Option<String>, String> {
    let copy = pj(dir, &text_of(f, "copy"));
    Ok(match journal::sha(&copy)? {
        None => Some(format!("{} is missing", copy.display())),
        Some(sha) if sha != text_of(f, "was") => Some(format!("{} is damaged", copy.display())),
        Some(_) => None,
    })
}

struct Recovery<'a> {
    root: &'a Path,
    dir: PathBuf,
    /// What stays as it is, for the log.
    stays: Vec<String>,
}

impl Recovery<'_> {
    fn stays(&mut self, path: &Path, why: &str) {
        self.stays.push(format!("  {} stays: {why}.", path.display()));
    }

    fn keep(&self, path: &Path) -> Result<(), String> {
        let to = swap::set_aside(self.root, path)?;
        let text = format!(
            "{} was not what the cut off install wrote. It is kept as {}.",
            path.display(),
            to.display()
        );
        log(self.root, &text);
        Ok(())
    }

    /// One file back to how it was before the install.
    fn put_back(&mut self, f: &Value, step: Step) -> Result<(), String> {
        let path = path_of(f);
        let lock = || fsops::set_read_only(&path, true).map_err(|e| fsops::explain(&path, e));
        match step {
            Step::Nothing => {}
            Step::Lock => lock()?,
            Step::Stays(why) => self.stays(&path, why),
            Step::Gone(false) => delete(&path)?,
            Step::Gone(true) => self.keep(&path)?,
            Step::Back(keep) => {
                if let Some(parent) = path.parent() {
                    fsops::make_dir(parent)?;
                }
                // beside it first, so that a second cut can't leave it half written
                let temp = beside(&path, ".dlp_new");
                fsops::copy(&pj(&self.dir, &text_of(f, "copy")), &temp)?;
                fsops::clear_read_only(&temp)?;
                if journal::sha(&temp)?.unwrap_or_default() != text_of(f, "was") {
                    return Err(format!("{} was not written whole.", temp.display()));
                }
                settle(&temp)?;
                if keep {
                    self.keep(&path)?;
                }
                fsops::clear_read_only(&path)?;
                fsops::step("move", &temp)?;
                std::fs::rename(&temp, &path).map_err(|e| fsops::explain(&path, e))?;
                // (the game can be on another disk than the list, which must not say more than is true there)
                settle(&path)?;
                if ps::truthy(ps::prop(f, "locked")) {
                    lock()?;
                }
            }
        }
        Ok(())
    }

    /// Maps are renamed, not copied. One that is not what the install put there stays.
    fn put_map_back(&mut self, m: &Value) -> Result<(), String> {
        let target = path_of(m);
        let old = beside(&target, ".dlp_old");
        delete(&beside(&target, ".dlp_new"))?;
        let there = ps::truthy(ps::prop(m, "there"));
        // (without a map before, one that waits is from an earlier time)
        let waits = there && old.is_file();
        if target.is_file() {
            let ours = mark(&target).is_some_and(|now| now == text_of(m, "new"));
            match (ours, there) {
                (true, false) => return delete(&target),
                (true, true) if waits => delete(&target)?,
                (true, true) => {
                    self.stays(&target, "the map from before is gone");
                    return Ok(());
                }
                // not touched yet, or back already
                (false, true) if !waits => return Ok(()),
                (false, _) => {
                    self.stays(&target, THEIRS);
                    if waits {
                        self.stays(&old, "it is the map from before the install");
                    }
                    return Ok(());
                }
            }
        }
        if waits {
            fsops::move_item(&old, &target)?;
        } else if there {
            self.stays(&target, "it is gone, and so is the map from before");
        }
        Ok(())
    }
}

pub(super) fn log(root: &Path, text: &str) {
    super::log_to(&root.join(super::LOG_NAME), text);
}

/// Has a later install, undo or removal changed the game? (An older app knows nothing of the list.) By what the notes
/// say, not by the names' order: the PC's clock can go back an hour. One that failed or never began changed nothing.
fn went_on(root: &Path, name: &str) -> bool {
    let mut later: Vec<(String, journal::Journal)> = journal::folders(root)
        .into_iter()
        .filter_map(|n| {
            let dir = root.join(&n);
            let note = journal::Journal::read(&dir, journal::UNDO)
                .or_else(|| journal::Journal::read(&dir, journal::UNDONE))?;
            Some((n, note))
        })
        .collect();
    let mut after = vec![name.to_string()];
    while let Some(i) = later.iter().position(|(_, j)| after.contains(&j.prev)) {
        let (n, j) = later.remove(i);
        if !["failed", "unfinished"].contains(&j.what.as_str()) {
            return true;
        }
        after.push(n);
    }
    false
}

/// Nothing is changed. The list gets another name, so that the app can go on, and the log says why.
fn give_up(root: &Path, why: &str) -> Result<bool, String> {
    let list = list_in(root);
    let to = list.with_extension(format!("{}.json", clock::stamp()));
    std::fs::rename(&list, &to).map_err(|e| fsops::explain(&list, e))?;
    let text = format!(
        "An install had been cut off. Nothing was put back: {why}. What it was doing is in {}.",
        to.display()
    );
    log(root, &text);
    Ok(false)
}

/// Puts back what an install that was cut off had changed. True when all of it is done; what stays as it is, and why
/// nothing was done, is in the install log. An error: some of it could not be done now, and the list waits for the next
/// time. Never while an install is under way or the game runs. `game` is the game folder, once it is known: when files
/// are out of reach the list waits for them, unless the game is elsewhere now.
pub(super) fn recover(root: &Path, game: Option<&Path>) -> Result<bool, String> {
    let list = list_in(root);
    delete(&beside(&list, ".dlp_new"))?;
    if !list.is_file() {
        return Ok(false);
    }
    let Some(note) = read(root)? else {
        return give_up(root, "its list is damaged");
    };
    let name = text_of(&note, "backup");
    let dir = root.join(&name);
    let files = ps::list(ps::prop(&note, "files"));
    let maps = ps::list(ps::prop(&note, "maps"));

    if !journal::is_backup(&name) {
        return give_up(root, "the list names no backup");
    }
    // it had put everything back itself, or was undone since ("unfinished" is from before the first change, and can
    // come back with the power)
    if journal::Journal::read(&dir, journal::UNDONE).is_some_and(|j| j.what != "unfinished") {
        end(root)?;
        return Ok(false);
    }
    // all of it was written, checked and noted: only the maps that were replaced still wait. One that can't be deleted
    // now either is no reason to keep the player from anything
    if journal::Journal::read(&dir, journal::UNDO).is_some() {
        for m in maps.iter().filter(|m| ps::truthy(ps::prop(m, "there"))) {
            let old = beside(&path_of(m), ".dlp_old");
            if let Err(e) = delete(&old) {
                let text = format!(
                    "{} is an old map that nothing needs. It could not be deleted: {e}",
                    old.display()
                );
                log(root, &text);
            }
        }
        end(root)?;
        return Ok(false);
    }
    if went_on(root, &name) {
        return give_up(root, "the game was changed by a later install, undo or removal");
    }
    let away = files
        .iter()
        .map(|f| (path_of(f), !text_of(f, "copy").is_empty()))
        .find(|(p, had)| *had && !p.parent().is_some_and(Path::is_dir));
    if let Some((path, _)) = away {
        match game.filter(|g| g.is_dir()) {
            None => return Err(format!("{} can't be reached.", path.display())),
            Some(game) if !files.iter().any(|f| swap::below(&path_of(f), game)) => {
                return give_up(root, "the game is in another folder now");
            }
            Some(_) => {}
        }
    }

    // first what each file needs, with nothing changed: without a copy that is needed there is no way back
    let mut problems = Vec::new();
    let mut steps = Vec::new();
    let citadel = files
        .iter()
        .find(|f| text_of(f, "kind") == "gameinfo")
        .map(|f| path_of(f));
    let build = citadel
        .and_then(|p| p.parent().map(steam::build))
        .unwrap_or_default();
    let updated = !build.is_empty() && ![String::new(), build].contains(&text_of(&note, "build"));
    for f in &files {
        let step = step_for(f, updated).and_then(|step| match step {
            Step::Back(_) => Ok((copy_fault(&dir, f)?, step)),
            _ => Ok((None, step)),
        });
        match step {
            Ok((Some(fault), _)) => return give_up(root, &fault),
            Ok((None, step)) => steps.push((*f, step)),
            Err(e) => problems.push(e),
        }
    }

    // one file that is held does not keep the others from going back
    let mut run = Recovery {
        root,
        dir,
        stays: Vec::new(),
    };
    for m in &maps {
        problems.extend(run.put_map_back(m).err());
    }
    // (what goes for good comes last)
    steps.sort_by_key(|(_, step)| matches!(step, Step::Gone(_)));
    for (f, step) in steps {
        let done = delete(&beside(&path_of(f), ".dlp_new")).and_then(|()| run.put_back(f, step));
        problems.extend(done.err());
    }
    if !problems.is_empty() {
        return Err(problems.join("\n"));
    }
    // the folders the install made, the innermost first; one that is not empty stays
    let mut made: Vec<PathBuf> = ps::list(ps::prop(&note, "made"))
        .into_iter()
        .map(|p| PathBuf::from(ps::str_of(Some(p))))
        .collect();
    made.sort_by_key(|d| std::cmp::Reverse(d.components().count()));
    for d in made.iter().filter(|d| !journal::is_link(d)) {
        let _ = std::fs::remove_dir(d);
    }
    // half a note would end what can be undone
    delete(&run.dir.join(journal::UNDO))?;
    journal::Journal::bare("failed", text_of(&note, "prev")).write(&run.dir, journal::UNDONE)?;
    end(root)?;
    if run.stays.is_empty() {
        log(
            root,
            "An install had been cut off. Your files are back as they were.",
        );
    } else {
        log(
            root,
            "An install had been cut off. Your files are back as they were, but for these:",
        );
        run.stays.iter().for_each(|line| log(root, line));
    }
    Ok(true)
}
