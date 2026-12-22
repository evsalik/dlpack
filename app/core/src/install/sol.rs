//! Project Sol: the release download (`Invoke-SolDownload`, L2252) and its map files (`Install-SolMaps`, L2380).
use super::backup::{self, Record};
use super::{Run, digest, fsops, psjson};
use crate::download::ended_early;
use crate::maps::{self, MapAction, MapClass};
use crate::plan::fixed;
use crate::ps::{self, CiMap, CiSet, eq_ci, pj};
use crate::vpk::{self, CopyError};
use serde_json::{Value, json};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

const MB: f64 = 1_048_576.0;
const GB: f64 = 1_073_741_824.0;
const RECORD_NOTE: &str =
    "Written by the Deadlock Pack installer: Project Sol maps it installed, and what it changed in them.";

fn text(v: &Value, key: &str) -> String {
    ps::str_of(ps::prop(v, key))
}

fn long(v: &Value, key: &str) -> i64 {
    ps::long_of(ps::prop(v, key)).unwrap_or(0)
}

/// .NET's "N0", "N1", "N2": thousands separated by commas.
pub fn grouped(value: f64, decimals: usize) -> String {
    let plain = fixed(value, decimals);
    let (sign, digits) = match plain.strip_prefix('-') {
        Some(rest) => ("-", rest),
        None => ("", plain.as_str()),
    };
    let (whole, part) = match digits.find('.') {
        Some(i) => digits.split_at(i),
        None => (digits, ""),
    };
    let mut out = String::new();
    for (i, c) in whole.chars().enumerate() {
        if i > 0 && (whole.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    format!("{sign}{out}{part}")
}

fn len_if_file(path: &Path) -> Option<i64> {
    path.metadata()
        .ok()
        .filter(|m| m.is_file())
        .map(|m| m.len() as i64)
}

/// `Get-SolCacheDir` (L2078): the first of the cache folders that can be written.
fn cache_dir(run: &Run) -> Result<PathBuf, String> {
    let dirs = &run.env.sol_cache_dirs;
    for d in dirs {
        let usable = || -> std::io::Result<()> {
            if !d.exists() {
                std::fs::create_dir_all(d)?;
            }
            let probe = d.join(".write-test");
            std::fs::write(&probe, "x")?;
            std::fs::remove_file(&probe)
        };
        if usable().is_ok() {
            return Ok(d.clone());
        }
    }
    let tried: Vec<String> = dirs.iter().map(|d| ps::show(d)).collect();
    Err(format!(
        "No folder could be written for the Project Sol download (tried {}).",
        tried.join(", ")
    ))
}

fn same_drive(a: &Path, b: &Path) -> bool {
    let root = |p: &Path| {
        let full = std::path::absolute(p).ok()?;
        let first = full.components().next()?;
        Some(first.as_os_str().to_string_lossy().into_owned())
    };
    matches!((root(a), root(b)), (Some(x), Some(y)) if eq_ci(&x, &y))
}

/// `Get-SolSpaceProblem` (L2227): room for Project Sol, checked before the download starts. Empty when there is
/// enough, or the system does not say.
pub fn space_problem(run: &Run) -> String {
    let mp = &run.plan.map;
    let mut need = mp.bytes + (64 << 20);
    if mp.cached.is_none()
        && let Ok(dir) = cache_dir(run)
        && same_drive(&dir, &run.ctx.addons_dir)
        && let Some(sol) = &mp.sol
    {
        let have = len_if_file(&pj(&dir, &(text(sol, "zipName") + ".part"))).unwrap_or(0);
        need += (long(sol, "zipBytes") - have).max(0);
    }
    let free = maps::free_bytes(&run.ctx.addons_dir);
    if free >= 0 && free < need {
        return format!(
            "Not enough free space on the drive Deadlock is on for Project Sol: it needs {} GB, {} GB are free. Nothing was installed.",
            grouped(need as f64 / GB, 1),
            grouped(free as f64 / GB, 1)
        );
    }
    String::new()
}

/// `^Project\.Sol\..*\.zip(\.part)?$`
fn is_sol_zip_name(name: &str) -> bool {
    let lower = name.to_lowercase();
    lower
        .strip_prefix("project.sol.")
        .is_some_and(|rest| rest.ends_with(".zip") || rest.ends_with(".zip.part"))
}

/// `Remove-OldSolZips` (L2181): downloads of versions this pack does not offer go.
fn remove_old_zips(run: &Run, sol: &Value) {
    let mut names = vec![text(sol, "zipName")];
    names.extend(
        ps::list(ps::prop(sol, "keepZips"))
            .into_iter()
            .map(|v| ps::str_of(Some(v))),
    );
    names.extend(
        ps::list(ps::prop(sol, "otherVersions"))
            .into_iter()
            .map(|v| text(v, "zipName")),
    );
    let mut keep = CiSet::new();
    for n in names.into_iter().filter(|n| !n.is_empty()) {
        keep.insert(n.clone() + ".part", ());
        keep.insert(n, ());
    }
    for d in &run.env.sol_cache_dirs {
        let Ok(items) = ps::dir_items(d) else { continue };
        for f in items {
            let path = d.join(&f.name);
            if !path.is_file() || !is_sol_zip_name(&f.name) || keep.contains(&f.name) {
                continue;
            }
            if fsops::remove(&path).is_ok() {
                run.log(&format!(
                    "Removed an older Project Sol download: {}",
                    path.display()
                ));
            }
        }
    }
}

/// `Format-TimeLeft` (L2217).
fn time_left(left_mb: f64, speed: f64, elapsed_ms: u128) -> String {
    if elapsed_ms < 2000 || speed <= 0.01 {
        return String::new();
    }
    let sec = left_mb / speed;
    if sec < 60.0 {
        ", under a minute left".into()
    } else if sec < 5400.0 {
        format!(", about {} min left", grouped((sec / 60.0).ceil(), 0))
    } else {
        format!(", about {} hours left", grouped(sec / 3600.0, 1))
    }
}

/// One request: appends to `part` what the server sends.
fn fetch(
    run: &mut Run,
    url: &str,
    part: &Path,
    mut have: i64,
    total: i64,
    version: &str,
) -> Result<(), String> {
    let downloader = run.options.downloader;
    let mut response = downloader.get(url, have as u64)?;
    if have > 0 && !response.partial {
        have = 0;
    }
    fsops::step("download", part)?;
    let mut open = std::fs::OpenOptions::new();
    if have == 0 {
        open.write(true).create(true).truncate(true);
    } else {
        open.append(true).create(true);
    }
    let mut out = open.open(part).map_err(|e| fsops::explain(part, e))?;
    let mut buf = vec![0u8; 1 << 20];
    let mut done = have;
    let start = done;
    let clock = Instant::now();
    let mut last = 0u128;
    run.enable_download_phase();
    let total_mb = total as f64 / MB;
    run.progress(
        &format!(
            "Downloading Project Sol {version} from GitHub: {} of {} MB",
            grouped(done as f64 / MB, 0),
            grouped(total_mb, 0)
        ),
        100.0 * done as f64 / total as f64,
    );
    loop {
        let n = match response.body.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => n,
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            // a download cut short is no error to Windows PowerShell 5.1: the script's read just ends
            Err(e) if ended_early(&e) && !super::powershell7() => break,
            Err(e) => return Err(e.to_string()),
        };
        out.write_all(&buf[..n]).map_err(|e| fsops::explain(part, e))?;
        done += n as i64;
        let elapsed = clock.elapsed().as_millis();
        if elapsed - last >= 250 {
            last = elapsed;
            let speed = (done - start) as f64 / MB / (last.max(250) as f64 / 1000.0);
            let percent = 100.0 * done as f64 / total as f64;
            let line = format!(
                "Downloading Project Sol {version} from GitHub: {} of {} MB ({}%), {} MB/s{}",
                grouped(done as f64 / MB, 0),
                grouped(total_mb, 0),
                grouped(percent, 0),
                grouped(speed, 1),
                time_left((total - done) as f64 / MB, speed, last)
            );
            run.progress(&line, percent);
        }
    }
    Ok(())
}

/// `Invoke-SolDownload` (L2252): the path of the release zip, saved from before or downloaded now.
pub fn download(run: &mut Run, sol: &Value) -> Result<PathBuf, String> {
    let url = text(sol, "url");
    let version = text(sol, "version");
    let dir = cache_dir(run)?;
    let path = pj(&dir, &text(sol, "zipName"));
    let total = long(sol, "zipBytes");
    let mut found = None;
    for candidate in maps::sol_zip_candidates(sol, &run.env.sol_cache_dirs) {
        // version check before a saved download is used; one that fails it is deleted
        match maps::test_sol_zip(sol, &candidate) {
            Ok(()) => {
                found = Some(candidate);
                break;
            }
            Err(why) => {
                run.log(&format!(
                    "Project Sol: the saved download {} is not the version this pack uses ({why}). Deleted; it is downloaded again.",
                    candidate.display()
                ));
                if let Err(e) = fsops::remove(&candidate) {
                    run.log_error(&format!("Deleting {}", candidate.display()), &e);
                }
            }
        }
    }
    if let Some(mut found) = found {
        if !eq_ci(&ps::show(&found), &ps::show(&path)) {
            let mut moved = || -> Result<(), String> {
                if path.exists() {
                    fsops::remove(&path)?;
                }
                run.progress(
                    &format!("Moving the saved Project Sol download to {}...", dir.display()),
                    -1.0,
                );
                move_file(&found, &path)
            };
            match moved() {
                Ok(()) => found = path.clone(),
                Err(_) => run.log(&format!(
                    "Project Sol download left where it is: {}",
                    found.display()
                )),
            }
        }
        run.log(&format!(
            "Project Sol {version}: using the saved download {} (checked: build \"{}\", map sizes and MD5s match the pack)",
            found.display(),
            text(sol, "build")
        ));
        remove_old_zips(run, sol);
        return Ok(found);
    }
    remove_old_zips(run, sol);
    let mut part = path.clone().into_os_string();
    part.push(".part");
    let part = PathBuf::from(part);
    let have = len_if_file(&part).unwrap_or(0);
    let free = maps::free_bytes(&dir);
    if free >= 0 && free < total - have + (16 << 20) {
        return Err(format!(
            "Not enough free space for the Project Sol download in {}: it needs {} GB.",
            dir.display(),
            grouped((total - have) as f64 / GB, 2)
        ));
    }
    let mut last_error = None;
    for attempt in 1..=5u64 {
        let mut have = len_if_file(&part).unwrap_or(0);
        if have > total {
            fsops::remove(&part)?;
            have = 0;
        }
        if have == total {
            break;
        }
        if let Err(e) = fetch(run, &url, &part, have, total, &version) {
            run.log(&format!("Project Sol download, try {attempt}: {e}"));
            last_error = Some(e);
        }
        if len_if_file(&part) == Some(total) {
            break;
        }
        if attempt < 5 {
            run.options
                .downloader
                .pause(Duration::from_secs((2 * attempt).min(6)));
        }
    }
    if len_if_file(&part) != Some(total) {
        let got = len_if_file(&part).unwrap_or(0);
        let why = last_error
            .filter(|e| !e.is_empty())
            .map(|e| format!("; {e}"))
            .unwrap_or_default();
        return Err(format!(
            "Project Sol could not be downloaded ({} of {} MB{why}). Nothing was installed. Click Install to try again: the download carries on where it stopped.",
            grouped(got as f64 / MB, 0),
            grouped(total as f64 / MB, 0)
        ));
    }
    if path.exists() {
        fsops::remove(&path)?;
    }
    fsops::move_item(&part, &path)?;
    if let Err(why) = maps::test_sol_zip(sol, &path) {
        if let Err(e) = fsops::remove(&path) {
            run.log_error(&format!("Deleting {}", path.display()), &e);
        }
        return Err(format!(
            "The file downloaded from GitHub is not Project Sol {version} as this pack expects: {why}. It was deleted and nothing was installed. Sol's release may have changed: check for a newer Deadlock Pack, or pick Brighter or Game default under Lighting."
        ));
    }
    run.log(&format!(
        "Project Sol {version} downloaded and checked: build \"{}\", map sizes and MD5s match the pack",
        text(sol, "build")
    ));
    Ok(path)
}

/// `Move-Item` of a file, across drives too.
fn move_file(from: &Path, to: &Path) -> Result<(), String> {
    fsops::step("move", from)?;
    if to.exists() {
        return Err("Cannot create a file when that file already exists.".into());
    }
    if std::fs::rename(from, to).is_ok() {
        return Ok(());
    }
    if let Err(e) = std::fs::copy(from, to) {
        let _ = std::fs::remove_file(to);
        return Err(fsops::explain(to, e));
    }
    std::fs::remove_file(from).map_err(|e| fsops::explain(from, e))
}

/// `Remove-SolZip` (L2200): a download that turned out damaged.
fn remove_zip(run: &Run, path: &Path) {
    if path.is_file() {
        match fsops::remove(path) {
            Ok(()) => run.log(&format!(
                "Deleted the damaged Project Sol download: {}",
                path.display()
            )),
            Err(e) => run.log_error(&format!("Deleting {}", path.display()), &e),
        }
    }
}

/// `Move-MapAside` (L2368): a map file waits as .dlp_old until the install has passed its checks.
fn move_aside(target: &Path, record: &mut Record) -> Result<(), String> {
    if !target.is_file() {
        return Ok(());
    }
    let mut old = target.as_os_str().to_owned();
    old.push(".dlp_old");
    let old = PathBuf::from(old);
    if old.exists() {
        fsops::clear_read_only(&old)?;
        fsops::remove(&old)?;
    }
    fsops::clear_read_only(target)?;
    fsops::move_item(target, &old)?;
    record.map_old.push((target.to_path_buf(), old));
    Ok(())
}

fn unhex(s: &str) -> Result<Vec<u8>, String> {
    let bad = || format!("The map record holds \"{s}\", which is not a list of bytes.");
    (0..s.len() / 2)
        .map(|i| {
            s.get(2 * i..2 * i + 2)
                .and_then(|h| u8::from_str_radix(h, 16).ok())
                .ok_or_else(bad)
        })
        .collect()
}

fn write_record(run: &Run, sol_version: &str, maps: &CiMap<Value>) -> Result<(), String> {
    let path = maps::map_record_path(&run.ctx.citadel);
    let maps: serde_json::Map<String, Value> = maps.iter().map(|(k, v)| (k.to_string(), v.clone())).collect();
    let body = psjson::to_json(&json!({"note": RECORD_NOTE, "sol": sol_version, "maps": maps})) + "\r\n";
    fsops::write(&path, &run.ctx.encode(&path, &body))
}

/// The running totals of one `install_maps`.
struct Copying {
    entries: CiMap<Value>,
    previous: Option<Value>,
    base: u64,
    total: f64,
    zip: Option<zip::ZipArchive<std::io::BufReader<std::fs::File>>>,
    bad_zip: Option<PathBuf>,
}

/// One map that is taken from the download or rewritten where it is.
fn write_map(
    run: &mut Run,
    record: &mut Record,
    state: &mut Copying,
    step: &maps::MapStep,
    sol: &Value,
) -> Result<(), String> {
    let row = &step.row;
    let map = &row.map;
    let version = text(sol, "version");
    let name = row.name.clone();
    let size = long(map, "bytes").max(0) as u64;
    let md5_wanted = text(map, "md5");
    let mut temp = row.target.clone().into_os_string();
    temp.push(".dlp_new");
    let temp = PathBuf::from(temp);
    if temp.exists() {
        fsops::remove(&temp)?;
    }
    let from_zip = step.action == MapAction::Zip;
    let mut restore = Vec::new();

    let (base, total) = (state.base, state.total);
    let copy = |run: &mut Run, record: &mut Record, source: &mut dyn Read, restore: &[(u64, Vec<u8>)]| {
        record.map_temps.push(temp.clone());
        run.progress(
            &format!("Writing Project Sol's {name} map..."),
            100.0 * base as f64 / total,
        );
        fsops::step("write", &temp).map_err(CopyError::Other)?;
        vpk::copy_original(source, &temp, size, restore, &mut |n| {
            let line = format!(
                "Writing Project Sol's {name} map: {}%",
                grouped(100.0 * n as f64 / size as f64, 0)
            );
            run.progress(&line, 100.0 * (base + n) as f64 / total);
        })
    };
    let damaged = |why: &str| {
        format!(
            "The Project Sol download is damaged, so it was deleted. Click Install to download it again. ({why})"
        )
    };

    let result = if from_zip {
        let zip_path = match &run.sol_zip {
            Some(p) if p.is_file() => p.clone(),
            _ => return Err("The Project Sol download is missing.".into()),
        };
        if state.zip.is_none() {
            let file = std::fs::File::open(&zip_path).map_err(|e| fsops::explain(&zip_path, e))?;
            let zip = zip::ZipArchive::new(std::io::BufReader::new(file))
                .map_err(|e| format!("{}: {e}", zip_path.display()))?;
            state.zip = Some(zip);
        }
        let Some(zip) = state.zip.as_mut() else {
            return Err("The Project Sol download is missing.".into());
        };
        let inside = text(map, "zipPath");
        let Some(index) = maps::sol_zip_entry(zip, &inside) else {
            state.bad_zip = Some(zip_path);
            return Err(format!(
                "The Project Sol download has no {inside}, so it was deleted. Click Install to download it again."
            ));
        };
        let mut entry = match zip.by_index(index) {
            Ok(entry) => entry,
            Err(e) => {
                state.bad_zip = Some(zip_path);
                return Err(damaged(&e.to_string()));
            }
        };
        match copy(run, record, &mut entry, &restore) {
            Err(CopyError::Damaged(why)) => {
                state.bad_zip = Some(zip_path);
                return Err(damaged(&why));
            }
            other => other,
        }
    } else {
        if row.class == MapClass::Ours {
            for entry in ps::list(row.rec.as_ref().and_then(|r| ps::prop(r, "records"))) {
                restore.push((long(entry, "pos").max(0) as u64, unhex(&text(entry, "old"))?));
            }
        }
        let mut source = std::fs::File::open(&row.target).map_err(|e| fsops::explain(&row.target, e))?;
        copy(run, record, &mut source, &restore)
    };
    let md5 = match result {
        Ok(md5) => md5,
        Err(CopyError::Damaged(why) | CopyError::Other(why)) => return Err(why),
    };
    state.base += size;
    if !eq_ci(&md5, &md5_wanted) {
        if from_zip {
            state.bad_zip = run.sol_zip.clone();
            return Err(format!(
                "Project Sol's {name} map in the download is damaged (its MD5 does not match), so the download was deleted. Click Install to download it again."
            ));
        }
        return Err(format!(
            "The Project Sol {name} map already installed is not Sol's own file any more (its MD5 does not match). Pick Game default, install, then pick Project Sol again to download it fresh."
        ));
    }

    let mut records = Vec::new();
    if !step.want.is_empty() {
        let first = step.want.split('+').next().unwrap_or("");
        let what = if first.is_empty() {
            "Setting the colours of"
        } else {
            "Adding the Low detail map's materials to"
        };
        run.progress(&format!("{what} Project Sol's {name}..."), -1.0);
        for patch in &step.patches {
            let label = patch
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            let add = std::fs::read(patch).map_err(|e| fsops::explain(patch, e))?;
            fsops::step("patch", &temp)?;
            for (pos, old) in vpk::patch(&temp, &add, &label)? {
                records.push(json!({"pos": pos, "old": digest::hex(&old)}));
            }
        }
    }
    if row.class == MapClass::Foreign {
        // another mod's map: backed up first, unless it is an older Project Sol
        let have = digest::md5(&row.target)?;
        let older = ps::list(ps::prop(sol, "olderMd5"))
            .into_iter()
            .any(|v| eq_ci(&ps::str_of(Some(v)), &have));
        if !older {
            let leaf = row
                .target
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            backup::copy_to_backup(
                &row.target,
                &record.dir,
                &format!("game\\citadel\\addons\\maps\\{leaf}"),
            )?;
            record.count += 1;
        }
    }
    move_aside(&row.target, record)?;
    fsops::move_item(&temp, &row.target)?;
    record.map_temps.retain(|t| t != &temp);
    record.map_new.push(row.target.clone());
    state.entries.insert(
        row.id.clone(),
        json!({
            "sol": version, "bytes": fsops::length(&row.target)?, "origMd5": md5_wanted, "origBytes": size,
            "patch": step.want, "records": records,
        }),
    );
    // recorded at once: an install ended before the next map is done must still know this one
    let mut so_far = CiMap::new();
    if let Some(Value::Object(old)) = state.previous.as_ref().and_then(|r| ps::prop(r, "maps")) {
        for (k, v) in old {
            so_far.insert(k.clone(), v.clone());
        }
    }
    for (k, v) in state.entries.iter() {
        so_far.insert(k, v.clone());
    }
    write_record(run, &version, &so_far)
}

/// `Install-SolMaps` (L2380): writes, rewrites or removes the maps as the plan says.
pub fn install_maps(run: &mut Run, record: &mut Record) -> Result<(), String> {
    let plan = run.plan;
    let mp = &plan.map;
    if !mp.changes {
        return Ok(());
    }
    let sol = mp.sol.clone().unwrap_or(Value::Null);
    let version = text(&sol, "version");
    let maps_dir = pj(&run.ctx.addons_dir, "maps");
    if mp.bytes > 0 {
        fsops::make_dir(&maps_dir)?;
        let free = maps::free_bytes(&maps_dir);
        if free >= 0 && free < mp.bytes + (64 << 20) {
            return Err(format!(
                "Not enough free space on the drive Deadlock is on for Project Sol: it needs {} GB.",
                grouped((mp.bytes + (64 << 20)) as f64 / GB, 1)
            ));
        }
    }
    let mut state = Copying {
        entries: CiMap::new(),
        previous: maps::read_map_record(&run.ctx.citadel),
        base: 0,
        total: mp.bytes.max(1) as f64,
        zip: None,
        bad_zip: None,
    };
    let mut all = || -> Result<(), String> {
        for step in &mp.maps {
            let row = &step.row;
            match step.action {
                MapAction::Leave => {}
                MapAction::Remove => {
                    run.progress(&format!("Taking out Project Sol's {}...", row.name), -1.0);
                    move_aside(&row.target, record)?;
                }
                MapAction::Keep => {
                    let entry = match (&row.rec, row.class) {
                        (Some(rec), MapClass::Ours) => rec.clone(),
                        _ => {
                            let bytes = long(&row.map, "bytes");
                            json!({"sol": version, "bytes": bytes, "origMd5": text(&row.map, "md5"), "origBytes": bytes, "patch": "", "records": []})
                        }
                    };
                    state.entries.insert(row.id.clone(), entry);
                }
                MapAction::Zip | MapAction::Rebuild => write_map(run, record, &mut state, step, &sol)?,
            }
        }
        Ok(())
    };
    let result = all();
    state.zip = None;
    if let Some(bad) = &state.bad_zip {
        remove_zip(run, bad);
    }
    result?;

    let record_path = maps::map_record_path(&run.ctx.citadel);
    if mp.picked {
        write_record(run, &version, &state.entries)?;
    } else if record_path.is_file() {
        fsops::remove(&record_path)?;
    }
    if let Some(own) = &mp.own_record
        && own.is_file()
    {
        // Project Sol's own installer record: its uninstaller would otherwise act on maps it no longer owns.
        fsops::clear_read_only(own)?;
        fsops::remove(own)?;
    }
    if maps_dir.exists() && !mp.picked {
        let items = ps::dir_items(&maps_dir).map_err(|e| fsops::explain(&maps_dir, e))?;
        if items.iter().all(|i| i.name.to_lowercase().ends_with(".dlp_old")) {
            // an empty maps folder is left for the end (the .dlp_old copies are still in it)
            record.maps_dir_empty = Some(maps_dir);
        }
    }
    Ok(())
}

/// `Complete-SolMaps` (L2524): after a good install the replaced map files go.
pub fn complete_maps(run: &Run, record: &Record) {
    for (_, old) in &record.map_old {
        let delete = || -> Result<(), String> {
            if old.exists() {
                fsops::clear_read_only(old)?;
                fsops::remove(old)?;
            }
            Ok(())
        };
        if let Err(e) = delete() {
            run.log_error(&format!("Deleting {}", old.display()), &e);
        }
    }
    if let Some(dir) = &record.maps_dir_empty
        && std::fs::read_dir(dir).is_ok_and(|mut d| d.next().is_none())
    {
        let _ = std::fs::remove_dir(dir);
    }
}
