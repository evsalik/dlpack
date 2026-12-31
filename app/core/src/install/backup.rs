//! New-Backup (L3695), with HOW TO RESTORE.txt, and Restore-Backup (L3823).
use super::Run;
use super::{fsops, journal};
use crate::addons::Move;
use crate::maps::MapAction;
use crate::ps::{self, CiSet, pj};
use std::path::{Path, PathBuf};

/// What the backup holds and what the install has done since, for putting it back.
#[derive(Default)]
pub struct Record {
    pub dir: PathBuf,
    /// Settings files: the file and its copy, or `None` when it was not there.
    files: Vec<(PathBuf, Option<PathBuf>)>,
    /// Addons files that are removed, replaced or moved: the file and its copy.
    addon_files: Vec<(PathBuf, PathBuf)>,
    pub moves: Vec<Move>,
    /// Pack mods the install wrote.
    pub created: Vec<PathBuf>,
    /// Map files renamed to .dlp_old: where it was, where it is.
    pub map_old: Vec<(PathBuf, PathBuf)>,
    pub map_new: Vec<PathBuf>,
    pub map_temps: Vec<PathBuf>,
    pub maps_dir_empty: Option<PathBuf>,
    pub count: usize,
    /// The backup folder made before this one.
    pub prev: String,
    /// Folders the install will make.
    pub made: Vec<PathBuf>,
}

impl Record {
    /// Every file the install may have changed, once, with its copy.
    pub fn touched(&self) -> Vec<(PathBuf, Option<PathBuf>)> {
        let copied = self.addon_files.iter().map(|(p, c)| (p.clone(), Some(c.clone())));
        let new = self.created.iter().chain(self.moves.iter().map(|m| &m.to));
        let mut seen = CiSet::new();
        let mut out = Vec::new();
        for (path, copy) in copied
            .chain(self.files.iter().cloned())
            .chain(new.map(|p| (p.clone(), None)))
        {
            if !seen.contains(&ps::show(&path)) {
                seen.insert(ps::show(&path), ());
                out.push((path, copy));
            }
        }
        out
    }
}

/// `Copy-ToBackup` (L3682): copies one file into the backup folder and checks the copy. It is on the disk then.
pub fn copy_to_backup(source: &Path, dir: &Path, relative: &str) -> Result<PathBuf, String> {
    let dst = copy_unsettled(source, dir, relative)?;
    fsops::settle(&dst)?;
    Ok(dst)
}

/// `copy_to_backup` for several files: the copies are still to be settled, all together.
pub fn copy_unsettled(source: &Path, dir: &Path, relative: &str) -> Result<PathBuf, String> {
    let dst = pj(dir, relative);
    if let Some(parent) = dst.parent() {
        fsops::make_dir(parent)?;
    }
    fsops::copy(source, &dst)?;
    if fsops::length(source)? != fsops::length(&dst)? {
        return Err(format!(
            "The backup of {} is incomplete. Nothing was installed.",
            source.display()
        ));
    }
    Ok(dst)
}

fn leaf(path: &Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// The account folder of ...\userdata\<id>\1422450\local\cfg\<file>.
pub fn account(path: &Path) -> String {
    path.ancestors().nth(4).map(leaf).unwrap_or_default()
}

/// Copies everything the install will change into `<backup_root>\<date_time>`.
pub fn new_backup(run: &mut Run) -> Result<Record, String> {
    let (dir, prev) = journal::new_folder(&run.env.backup_root)?;
    let mut record = Record {
        dir: dir.clone(),
        prev,
        ..Default::default()
    };
    // (when this fails, nothing has changed, and the install before this one can still be undone)
    copy_all(run, &mut record)?;
    super::cut::begin(run, &record)?;
    journal::copied(&dir).inspect_err(|_| super::cut::never_began(run, &record))?;
    Ok(record)
}

/// The install of this backup has changed nothing.
pub fn close_failed(run: &Run, record: &Record) {
    let note = journal::Journal::bare("failed", record.prev.clone());
    if let Err(e) = note.write(&record.dir, journal::UNDONE) {
        run.log_error("Noting the failed install", &e);
    }
}

/// The folders on the way to these files that are not there.
fn missing_dirs(files: &[PathBuf]) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = Vec::new();
    for dir in files.iter().flat_map(|f| f.ancestors().skip(1)) {
        if !dir.as_os_str().is_empty() && !dir.exists() && !out.iter().any(|d| d == dir) {
            out.push(dir.to_path_buf());
        }
    }
    out
}

fn copy_all(run: &Run, record: &mut Record) -> Result<(), String> {
    let (ctx, plan) = (run.ctx, run.plan);
    let dir = record.dir.clone();
    let maps = plan.map.maps.iter().map(|m| m.row.target.clone());
    record.made = missing_dirs(
        &[ctx.addons_dir.join("a"), ctx.video_path.clone()]
            .into_iter()
            .chain(maps.filter(|_| plan.map.bytes > 0))
            .chain(plan.video_targets.iter().cloned())
            .chain(plan.carry.iter().map(|c| c.target.clone()))
            .collect::<Vec<_>>(),
    );

    // addons: files that are removed or replaced, and the player's mods that move to another number
    let mut sources: Vec<PathBuf> = plan.addons.remove.clone();
    sources.extend(plan.addons.moves.iter().map(|m| m.from.clone()));
    for m in &plan.mods {
        // a file on a pack number that is neither removed nor moved (should not happen) is still saved
        let t = pj(&ctx.addons_dir, &m.file);
        // (as in the script: letter case counts here, so on Windows a PAK06_DIR.VPK of the player's that moves away
        // is saved, listed and counted once more as pak06_dir.vpk)
        if t.is_file() && !sources.iter().any(|p| p.as_os_str() == t.as_os_str()) {
            sources.push(t);
        }
    }
    for src in sources {
        if !src.is_file() {
            continue;
        }
        let copy = copy_unsettled(&src, &dir, &format!("game\\citadel\\addons\\{}", leaf(&src)))?;
        record.addon_files.push((src, copy));
        record.count += 1;
    }

    let mut singles = vec![
        (
            ctx.gameinfo_path.clone(),
            "game\\citadel\\gameinfo.gi".to_string(),
        ),
        (
            ctx.video_path.clone(),
            "game\\citadel\\cfg\\video.txt".to_string(),
        ),
        (
            ctx.autoexec_path.clone(),
            "game\\citadel\\cfg\\autoexec.cfg".to_string(),
        ),
    ];
    for p in &ctx.userdata_videos {
        singles.push((p.clone(), format!("userdata\\{}\\video.txt", account(p))));
    }
    // Project Sol: this installer's record of the maps, and Sol's own install record when it is taken out
    singles.push((
        crate::maps::map_record_path(&ctx.citadel),
        "game\\citadel\\deadlockpack_maps.json".into(),
    ));
    singles.push((
        ctx.citadel.join("deadlockpack_install.json"),
        "game\\citadel\\deadlockpack_install.json".into(),
    ));
    if let Some(own) = &plan.map.own_record {
        singles.push((own.clone(), "game\\citadel\\project_sol_install.json".into()));
    }
    for c in &plan.carry {
        singles.push((
            c.target.clone(),
            format!("userdata\\{}\\cfg\\{}", account(&c.target), c.name),
        ));
    }
    for (src, relative) in singles {
        if !src.is_file() {
            record.files.push((src, None));
            continue;
        }
        let copy = copy_unsettled(&src, &dir, &relative)?;
        record.files.push((src, Some(copy)));
        record.count += 1;
    }

    // `journal::copied` comes after this: by then every copy is on the disk
    let copies = record.addon_files.iter().map(|(_, c)| c);
    let copies: Vec<&PathBuf> = copies
        .chain(record.files.iter().filter_map(|(_, c)| c.as_ref()))
        .collect();
    fsops::settle_all(&copies)?;

    if let Err(e) = how_to(run, record) {
        run.log_error("Writing HOW TO RESTORE.txt", &e);
    }
    Ok(())
}

/// A note for putting things back by hand: an install that is cut off cannot restore itself.
fn how_to(run: &Run, record: &Record) -> Result<(), String> {
    let (ctx, plan) = (run.ctx, run.plan);
    let (mut put, mut del, mut maps) = (Vec::new(), Vec::new(), Vec::new());
    let mut had = CiSet::new();
    let addons = record.addon_files.iter().map(|(p, c)| (p, Some(c)));
    for (original, copy) in addons.chain(record.files.iter().map(|(p, c)| (p, c.as_ref()))) {
        match copy {
            Some(copy) => {
                had.insert(ps::show(original), ());
                put.push((copy.clone(), original.clone()));
            }
            None => del.push(original.clone()),
        }
    }
    let new = plan.mods.iter().map(|m| pj(&ctx.addons_dir, &m.file));
    del.extend(
        new.chain(plan.addons.moves.iter().map(|mv| mv.to.clone()))
            .filter(|p| !had.contains(&ps::show(p))),
    );
    if plan.map.changes {
        for x in &plan.map.maps {
            if !matches!(x.action, MapAction::Zip | MapAction::Rebuild | MapAction::Remove) {
                continue;
            }
            let t = x.row.target.clone();
            if t.is_file() { maps.push(t) } else { del.push(t) }
        }
    }
    write_how_to(&record.dir, "an install", &put, &del, &maps)
}

/// HOW TO RESTORE.txt: `put` are copies and where they were, `del` was not there, `maps` were there and are not
/// copied.
pub fn write_how_to(
    dir: &Path,
    what: &str,
    put: &[(PathBuf, PathBuf)],
    del: &[PathBuf],
    maps: &[PathBuf],
) -> Result<(), String> {
    let line = |p: &PathBuf| format!("   {}", p.display());
    let mut text: Vec<String> = vec![
        format!(
            "How to put things back by hand: only needed if {what} was cut off or could not restore everything."
        ),
        "Close Deadlock first. Do step 1, then step 2.".into(),
        String::new(),
        "1. Copy these from this folder back to where they were (replace what is there):".into(),
    ];
    text.extend(
        put.iter()
            .map(|(copy, original)| format!("   {}  ->  {}", journal::inside(dir, copy), original.display())),
    );
    text.push(String::new());
    text.push("2. Delete these if they are there (they were not there before):".into());
    text.extend(del.iter().map(line));
    if !maps.is_empty() {
        text.push(String::new());
        text.push("3. These map files were there before. If a file with .dlp_old added to the name is next to one, delete the new".into());
        text.push("   file and remove .dlp_old from the old one. A copy may also be in game\\citadel\\addons\\maps in this folder.".into());
        text.extend(maps.iter().map(line));
    }
    let path = dir.join(journal::HOW_TO);
    fsops::step("write", &path)?;
    std::fs::write(&path, text.join("\r\n") + "\r\n").map_err(|e| fsops::explain(&path, e))
}

/// `Test-SameFile` (L3816). An error is a file that is there and cannot be read.
pub fn same_file(a: &Path, b: &Path) -> Result<bool, String> {
    if !(a.is_file() && b.is_file()) || fsops::length(a)? != fsops::length(b)? {
        return Ok(false);
    }
    Ok(super::digest::sha256(a)? == super::digest::sha256(b)?)
}

fn delete(path: &Path) -> Result<(), String> {
    fsops::clear_read_only(path)?;
    fsops::remove(path)
}

/// Puts back one map file that waits as .dlp_old.
fn put_map_back(target: &Path, old: &Path) -> Result<(), String> {
    if old.is_file() {
        if target.exists() {
            delete(target)?;
        }
        fsops::move_item(old, target)?;
    }
    Ok(())
}

/// A file that is back is write-protected again when it was: its copy keeps that. A step that was stopped can have
/// left the protection off with every byte as before. (It is never taken off here.)
fn keep_mark(original: &Path, copy: &Path) -> Result<(), String> {
    if original.is_file() && fsops::read_only(copy) && !fsops::read_only(original) {
        fsops::set_read_only(original, true).map_err(|e| fsops::explain(original, e))?;
    }
    Ok(())
}

/// Puts back one addons file from its copy; the answer is a problem to report.
fn put_addon_back(original: &Path, copy: &Path) -> Result<Option<String>, String> {
    // (as in the script: a file of the same length counts as the same one)
    if original.is_file() && fsops::length(original)? == fsops::length(copy)? {
        return keep_mark(original, copy).map(|()| None);
    }
    fsops::clear_read_only(original)?;
    fsops::copy(copy, original)?;
    keep_mark(original, copy)?;
    Ok((fsops::length(original)? != fsops::length(copy)?)
        .then(|| format!("{} is not the same as its backup", original.display())))
}

/// Puts back one settings file, or deletes one that was not there before.
fn put_file_back(target: &Path, copy: Option<&Path>) -> Result<Option<String>, String> {
    if let Some(copy) = copy
        && same_file(copy, target)?
    {
        return keep_mark(target, copy).map(|()| None);
    }
    match copy {
        Some(copy) => {
            let locked = target.is_file() && fsops::read_only(target);
            fsops::clear_read_only(target)?;
            fsops::copy(copy, target).inspect_err(|_| fsops::relock(target, locked))?;
            keep_mark(target, copy)?;
            Ok((!same_file(copy, target)?)
                .then(|| format!("{} is not the same as its backup", target.display())))
        }
        None if target.is_file() => fsops::remove(target).map(|()| None),
        None => Ok(None),
    }
}

/// Puts everything back the way the backup recorded it. Gives the problems; none means fully restored.
pub fn restore(record: &Record) -> Vec<String> {
    let mut problems = Vec::new();
    let of = |path: &Path, e: String| format!("{}: {e}", path.display());

    // 0. Project Sol's maps: half-written copies go, written maps go, the maps they replaced come back
    for t in &record.map_temps {
        if t.exists()
            && let Err(e) = fsops::remove(t)
        {
            problems.push(of(t, e));
        }
    }
    for t in &record.map_new {
        if t.is_file()
            && let Err(e) = delete(t)
        {
            problems.push(of(t, e));
        }
    }
    for (target, old) in record.map_old.iter().rev() {
        if let Err(e) = put_map_back(target, old) {
            problems.push(of(target, e));
        }
    }
    // 1. the pack's mods this install wrote
    for p in &record.created {
        if p.is_file()
            && let Err(e) = delete(p)
        {
            problems.push(of(p, e));
        }
    }
    // 2. the player's mods that moved go back to their number
    for mv in record.moves.iter().rev() {
        if mv.to.is_file() && !mv.from.exists() {
            if let Err(e) = fsops::move_item(&mv.to, &mv.from) {
                problems.push(of(&mv.to, e));
            }
        } else if mv.to.is_file() {
            problems.push(format!(
                "{} is your own mod and was left there, because {} is still in use.",
                mv.to.display(),
                mv.from.display()
            ));
        }
    }
    // 3. every addons file that was removed or replaced comes back from the copy
    for (original, copy) in &record.addon_files {
        match put_addon_back(original, copy) {
            Ok(None) => {}
            Ok(Some(problem)) => problems.push(problem),
            Err(e) => problems.push(of(original, e)),
        }
    }
    // 4. settings files: copy back, or delete the ones that did not exist before
    for (target, copy) in &record.files {
        match put_file_back(target, copy.as_deref()) {
            Ok(None) => {}
            Ok(Some(problem)) => problems.push(problem),
            Err(e) => problems.push(of(target, e)),
        }
    }
    problems
}
