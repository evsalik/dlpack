//! New-Backup (L3695), with HOW TO RESTORE.txt, and Restore-Backup (L3823).
use super::Run;
use super::fsops;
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
}

/// `Copy-ToBackup` (L3682): copies one file into the backup folder and checks the copy.
pub fn copy_to_backup(source: &Path, dir: &Path, relative: &str) -> Result<PathBuf, String> {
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
fn account(path: &Path) -> String {
    path.ancestors().nth(4).map(leaf).unwrap_or_default()
}

/// Copies everything the install will change into `<backup_root>\<date_time>`.
pub fn new_backup(run: &mut Run) -> Result<Record, String> {
    let (ctx, plan) = (run.ctx, run.plan);
    let dir = pj(&run.env.backup_root, &super::clock::stamp());
    fsops::make_dir(&dir)?;
    let mut record = Record {
        dir: dir.clone(),
        ..Default::default()
    };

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
        let copy = copy_to_backup(&src, &dir, &format!("game\\citadel\\addons\\{}", leaf(&src)))?;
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
        let copy = copy_to_backup(&src, &dir, &relative)?;
        record.files.push((src, Some(copy)));
        record.count += 1;
    }

    if let Err(e) = write_how_to(run, &record) {
        run.log_error("Writing HOW TO RESTORE.txt", &e);
    }
    Ok(record)
}

/// A note for putting things back by hand: an install that is cut off cannot restore itself.
fn write_how_to(run: &Run, record: &Record) -> Result<(), String> {
    let (ctx, plan) = (run.ctx, run.plan);
    let inside = |p: &Path| {
        p.strip_prefix(&record.dir)
            .map(ps::show)
            .unwrap_or_else(|_| ps::show(p))
    };
    let (mut put, mut del, mut maps) = (Vec::new(), Vec::new(), Vec::new());
    let mut had = CiSet::new();
    for (original, copy) in &record.addon_files {
        had.insert(ps::show(original), ());
        put.push(format!("   {}  ->  {}", inside(copy), original.display()));
    }
    for (original, copy) in &record.files {
        match copy {
            Some(copy) => {
                had.insert(ps::show(original), ());
                put.push(format!("   {}  ->  {}", inside(copy), original.display()));
            }
            None => del.push(format!("   {}", original.display())),
        }
    }
    for m in &plan.mods {
        let t = pj(&ctx.addons_dir, &m.file);
        if !had.contains(&ps::show(&t)) {
            del.push(format!("   {}", t.display()));
        }
    }
    for mv in &plan.addons.moves {
        if !had.contains(&ps::show(&mv.to)) {
            del.push(format!("   {}", mv.to.display()));
        }
    }
    if plan.map.changes {
        for x in &plan.map.maps {
            if !matches!(x.action, MapAction::Zip | MapAction::Rebuild | MapAction::Remove) {
                continue;
            }
            let t = &x.row.target;
            let line = format!("   {}", t.display());
            if t.is_file() {
                maps.push(line)
            } else {
                del.push(line)
            }
        }
    }
    let mut text: Vec<String> = vec![
        "How to put things back by hand: only needed if an install was cut off or could not restore everything.".into(),
        "Close Deadlock first. Do step 1, then step 2.".into(),
        String::new(),
        "1. Copy these from this folder back to where they were (replace what is there):".into(),
    ];
    text.extend(put);
    text.push(String::new());
    text.push("2. Delete these if they are there (they were not there before):".into());
    text.extend(del);
    if !maps.is_empty() {
        text.push(String::new());
        text.push("3. These map files were there before. If a file with .dlp_old added to the name is next to one, delete the new".into());
        text.push("   file and remove .dlp_old from the old one. A copy may also be in game\\citadel\\addons\\maps in this folder.".into());
        text.extend(maps);
    }
    let path = record.dir.join("HOW TO RESTORE.txt");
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

/// Puts back one addons file from its copy; the answer is a problem to report.
fn put_addon_back(original: &Path, copy: &Path) -> Result<Option<String>, String> {
    // (as in the script: a file of the same length counts as the same one)
    if original.is_file() && fsops::length(original)? == fsops::length(copy)? {
        return Ok(None);
    }
    fsops::clear_read_only(original)?;
    fsops::copy(copy, original)?;
    Ok((fsops::length(original)? != fsops::length(copy)?)
        .then(|| format!("{} is not the same as its backup", original.display())))
}

/// Puts back one settings file, or deletes one that was not there before.
fn put_file_back(target: &Path, copy: Option<&Path>) -> Result<Option<String>, String> {
    if let Some(copy) = copy
        && same_file(copy, target)?
    {
        return Ok(None);
    }
    fsops::clear_read_only(target)?;
    match copy {
        Some(copy) => {
            fsops::copy(copy, target)?;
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
