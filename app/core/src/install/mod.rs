//! The install itself: `Start-Install` (L5994) and `Install-Pack` (L3896). It executes a `Plan`: backs up, removes,
//! renames and copies the mods, writes the settings files, writes Project Sol's maps, reads everything back, and puts
//! it all back if anything went wrong.
//!
//! `install` blocks until it is done: a window calls it on a worker thread, must not close while it runs, and reads
//! the game folder again (`context::read`) afterwards.

pub mod back;
mod backup;
mod clock;
mod cut;
mod digest;
mod fsops;
pub mod journal;
mod mapback;
mod psjson;
mod sol;
mod swap;
mod switched_off;
mod time_left;

use crate::context::Context;
use crate::download::Downloader;
use crate::env::Env;
use crate::maps::{self, MapAction};
use crate::plan::Plan;
use crate::ps::{self, CiSet, pj};
use crate::variants;
use backup::Record;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

pub use clock::log_time;
pub use fsops::explain;
pub use psjson::to_json;

/// What is happening, for a window. Sent from the thread `install` runs on.
#[derive(Clone, Copy, Debug)]
pub enum Event<'a> {
    /// The status line at the start of a part of the install. Like the text of a step it is a headline in the
    /// window: one short line, without a number in it, or the line moves while the number runs.
    Status(&'a str),
    /// A step of the install. `percent` is one bar over the whole install, 0 to 100, and never goes back. `left` is
    /// how many minutes a long download still takes, 0 for less than one, when that can be told.
    Progress {
        text: &'a str,
        percent: f64,
        left: Option<u32>,
    },
}

pub struct Options<'a> {
    pub downloader: &'a dyn Downloader,
    /// `Test-GameRunning`; `game_running` is the real one.
    pub game_running: &'a dyn Fn() -> bool,
    /// The log file that lines are appended to (the script's install-log.txt).
    pub log_path: Option<PathBuf>,
}

/// Why an install did not start. Nothing in the game or Steam folder was changed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StopReason {
    GameRunning,
    /// Project Sol could not be downloaded.
    Download,
    /// Something stopped it before the first change (most often the backup).
    Install,
}

#[derive(Clone, Debug)]
pub struct Stopped {
    pub reason: StopReason,
    /// The message box's title and text.
    pub title: String,
    pub body: String,
    /// The status line, when the script sets one.
    pub status: Option<String>,
}

#[derive(Clone, Debug)]
pub struct Check {
    pub name: String,
    pub ok: bool,
    /// The file that was looked at.
    pub detail: PathBuf,
}

#[derive(Clone, Debug)]
pub struct Note {
    pub text: String,
    /// Shown in the colour for errors.
    pub bad: bool,
}

/// The result window.
#[derive(Clone, Debug)]
pub struct Finished {
    pub failed: bool,
    /// The install failed and everything was put back.
    pub restored: bool,
    /// The install failed, not everything could be put back, and undoing it can.
    pub undo: bool,
    pub error: Option<String>,
    pub backup_dir: PathBuf,
    pub backup_count: usize,
    pub checks: Vec<Check>,
    pub restore_problems: Vec<String>,
    pub title: String,
    pub sub: String,
    /// A check mark, or a cross.
    pub ok: bool,
    /// One line per setting, "label: value" (see `split_row`). Empty when the install failed.
    pub rows: Vec<String>,
    pub notes: Vec<Note>,
    /// The backup folder and how many files it holds.
    pub backup_text: String,
    pub status: String,
}

#[derive(Clone, Debug)]
pub enum Outcome {
    /// The plan has errors; the window should not have offered Install.
    Refused(Vec<String>),
    Stopped(Stopped),
    Finished(Box<Finished>),
}

/// A result row as the window shows it: label left, value right.
pub fn split_row(row: &str) -> (&str, &str) {
    match row.find(": ") {
        Some(k) if k > 0 => (&row[..k], &row[k + 2..]),
        _ => ("", row),
    }
}

/// Is this the game's program? The app itself is called DeadlockPack.exe.
#[cfg_attr(not(windows), allow(dead_code))]
fn is_game(program: &str) -> bool {
    ps::eq_ci(program, "deadlock.exe") || ps::eq_ci(program, "project8.exe")
}

/// `Test-GameRunning`: is a process called deadlock or project8 running? (Always false anywhere but Windows.)
pub fn game_running() -> bool {
    #[cfg(windows)]
    {
        #[repr(C)]
        struct ProcessEntry {
            size: u32,
            usage: u32,
            process_id: u32,
            default_heap_id: usize,
            module_id: u32,
            threads: u32,
            parent_process_id: u32,
            priority: i32,
            flags: u32,
            exe_file: [u16; 260],
        }
        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn CreateToolhelp32Snapshot(flags: u32, process_id: u32) -> isize;
            fn Process32FirstW(snapshot: isize, entry: *mut ProcessEntry) -> i32;
            fn Process32NextW(snapshot: isize, entry: *mut ProcessEntry) -> i32;
            fn CloseHandle(handle: isize) -> i32;
        }
        // SAFETY: `entry` is a PROCESSENTRY32W with its size set, and the handle is closed once.
        unsafe {
            let snapshot = CreateToolhelp32Snapshot(2, 0);
            if snapshot == -1 {
                return false;
            }
            let mut entry: ProcessEntry = std::mem::zeroed();
            entry.size = std::mem::size_of::<ProcessEntry>() as u32;
            let mut more = Process32FirstW(snapshot, &mut entry);
            let mut found = false;
            while more != 0 && !found {
                let len = entry
                    .exe_file
                    .iter()
                    .position(|&c| c == 0)
                    .unwrap_or(entry.exe_file.len());
                let name = String::from_utf16_lossy(&entry.exe_file[..len]);
                found = is_game(&name);
                more = Process32NextW(snapshot, &mut entry);
            }
            CloseHandle(snapshot);
            found
        }
    }
    #[cfg(not(windows))]
    false
}

/// Failure injection for the tests. Not part of a release build.
#[cfg(any(test, feature = "test-hooks"))]
pub mod hooks {
    use std::cell::{Cell, RefCell};
    use std::path::Path;

    type Hook = Box<dyn FnMut(&str, &Path) -> Result<(), String>>;

    thread_local! {
        static HOOK: RefCell<Option<Hook>> = const { RefCell::new(None) };
        static POWERSHELL7: Cell<bool> = const { Cell::new(false) };
    }

    /// `hook` is called on this thread before every step that changes the disk, with the step's name and path. An
    /// error it returns is the step's error.
    pub fn set(hook: impl FnMut(&str, &Path) -> Result<(), String> + 'static) {
        HOOK.with(|h| *h.borrow_mut() = Some(Box::new(hook)));
    }

    pub fn clear() {
        HOOK.with(|h| *h.borrow_mut() = None);
    }

    pub(super) fn run(what: &str, path: &Path) -> Result<(), String> {
        let Some(mut hook) = HOOK.with(|h| h.borrow_mut().take()) else {
            return Ok(());
        };
        let result = hook(what, path);
        HOOK.with(|h| {
            h.borrow_mut().get_or_insert(hook);
        });
        result
    }

    /// Do as the script does in PowerShell 7, not in Windows PowerShell 5.1, to compare the app with the script run
    /// by PowerShell 7: the two records, a download the server cuts short (PowerShell 7 logs an error) and the words
    /// for a file that cannot be read.
    pub fn set_powershell7(on: bool) {
        POWERSHELL7.with(|n| n.set(on));
    }

    pub(super) fn powershell7() -> bool {
        POWERSHELL7.with(Cell::get)
    }
}

/// Whether to do as the script does in PowerShell 7. Never in a release build: the app follows Windows PowerShell
/// 5.1, which the script is installed with.
#[cfg(not(any(test, feature = "test-hooks")))]
fn powershell7() -> bool {
    false
}
#[cfg(any(test, feature = "test-hooks"))]
use hooks::powershell7;

/// `side::by_side` for what must not call `fsops::step`: the tests count those on their own thread.
fn by_side<T: Sync, R: Send>(items: &[T], work: impl Fn(&T) -> R + Sync) -> Vec<R> {
    #[cfg(any(test, feature = "test-hooks"))]
    let like = powershell7();
    #[cfg(any(test, feature = "test-hooks"))]
    let work = |item: &T| {
        hooks::set_powershell7(like);
        work(item)
    };
    crate::side::by_side(items, work)
}

#[derive(Clone, Copy)]
enum Phase {
    Download = 0,
    Prep = 1,
    Maps = 2,
    Finish = 3,
}

/// `Start-InstallProgress` (L2030): one bar in phases that each own a share of it.
struct Bar {
    start: [f64; 4],
    weight: [f64; 4],
    phase: Phase,
    value: f64,
    download: bool,
}

impl Bar {
    fn new(plan: &Plan, download: bool) -> Bar {
        let mp = &plan.map;
        let download = download || (mp.download && mp.cached.is_none());
        let weight = match (download, mp.bytes > 0) {
            (true, true) => [80.0, 4.0, 14.0, 2.0],
            (true, false) => [80.0, 14.0, 0.0, 6.0],
            (false, true) => [0.0, 8.0, 88.0, 4.0],
            (false, false) => [0.0, 70.0, 0.0, 30.0],
        };
        let mut start = [0.0; 4];
        let mut at = 0.0;
        for (s, w) in start.iter_mut().zip(weight) {
            *s = at;
            at += w;
        }
        Bar {
            start,
            weight,
            phase: Phase::Prep,
            value: 0.0,
            download,
        }
    }
}

/// `Write-Log`: a line in the log file; a log that cannot be written is no reason to stop.
fn log_line(options: &Options, text: &str) {
    if let Some(path) = &options.log_path {
        log_to(path, text);
    }
}

/// Lies in the folder of the backups.
pub const LOG_NAME: &str = "install-log.txt";

fn log_to(path: &Path, text: &str) {
    use std::io::Write;
    let line = format!("{}  {text}\r\n", clock::log_time());
    let _ = std::fs::OpenOptions::new()
        .append(true)
        .create(true)
        .open(path)
        .and_then(|mut f| f.write_all(line.as_bytes()));
}

fn log_error(options: &Options, what: &str, message: &str) {
    log_line(options, &format!("ERROR in {what}: {message}"));
}

/// One `install` while it runs.
struct Run<'a> {
    ctx: &'a Context,
    manifest: &'a Value,
    plan: &'a Plan,
    env: &'a Env,
    options: &'a Options<'a>,
    events: &'a mut dyn FnMut(Event),
    bar: Bar,
    /// The text of the step that runs.
    step: String,
    sol_zip: Option<PathBuf>,
}

impl Run<'_> {
    fn log(&self, text: &str) {
        log_line(self.options, text);
    }

    fn log_error(&self, what: &str, message: &str) {
        log_error(self.options, what, message);
    }

    fn status(&mut self, text: &str) {
        self.step = text.into();
        (self.events)(Event::Status(text));
    }

    /// `Set-InstallProgress`: a new step. `percent` is the current phase's own, below 0 for text only.
    fn progress(&mut self, text: &str, percent: f64) {
        self.step = text.into();
        self.advance(percent);
    }

    /// The step that runs has come this far. Its text stays the same.
    fn advance(&mut self, percent: f64) {
        self.advance_with(percent, None);
    }

    fn advance_with(&mut self, percent: f64, left: Option<u32>) {
        let bar = &mut self.bar;
        if percent >= 0.0 {
            let ph = bar.phase as usize;
            let v = bar.start[ph] + bar.weight[ph] * percent.min(100.0) / 100.0;
            if v > bar.value {
                bar.value = v.min(100.0);
            }
        }
        let percent = bar.value;
        (self.events)(Event::Progress {
            text: &self.step,
            percent,
            left,
        });
    }

    /// `Enable-DownloadPhase`: a download starts although a saved one was expected.
    fn enable_download_phase(&mut self) {
        if self.bar.download || self.bar.value > 0.0 {
            return;
        }
        self.bar = Bar::new(self.plan, true);
        self.bar.phase = Phase::Download;
    }

    /// Everything between the backup and the check (the script's first `try`).
    /// `made`: the bytes of the mods that are built for this install.
    fn write_files(
        &mut self,
        record: &mut Record,
        built: &mut [Option<PathBuf>],
        mut made: Vec<Option<Result<Vec<u8>, String>>>,
    ) -> Result<(), String> {
        let (ctx, plan) = (self.ctx, self.plan);
        fsops::step("begin", &ctx.addons_dir)?;
        // addons: remove, move the player's mods off the pack's numbers, then copy the pack's mods
        if !ctx.addons_dir.exists() {
            fsops::make_dir(&ctx.addons_dir)?;
        }
        for p in &plan.addons.remove {
            if p.is_file() {
                fsops::remove(p)?;
            }
        }
        for mv in &plan.addons.moves {
            if mv.to.exists() {
                return Err(format!("{} already exists.", mv.to.display()));
            }
            fsops::move_item(&mv.from, &mv.to)?;
            record.moves.push(mv.clone());
        }
        for (i, m) in plan.mods.iter().enumerate() {
            let source = if let Some(data) = made.get_mut(i).and_then(Option::take) {
                let dir = pj(&self.env.temp_dir, cut::BUILT);
                fsops::make_dir(&dir)?;
                let out = pj(&dir, &m.file);
                let data = data?;
                fsops::step("write", &out)?;
                std::fs::write(&out, data).map_err(|e| fsops::explain(&out, e))?;
                if let Some(slot) = built.get_mut(i) {
                    *slot = Some(out.clone());
                }
                cut::copying(&self.env.backup_root, &out, &pj(&ctx.addons_dir, &m.file))?;
                out
            } else {
                variants::mod_source(m, &self.env.pack_dir)
            };
            let target = pj(&ctx.addons_dir, &m.file);
            fsops::clear_read_only(&target)?;
            record.created.push(target.clone());
            fsops::copy(&source, &target)?;
        }
        self.progress("Writing your settings...", 70.0);

        // configs
        let write = |path: &Path, text: &str| fsops::write(path, &ctx.encode(path, text));
        write(&ctx.gameinfo_path, &plan.gameinfo)?;
        for t in &plan.video_targets {
            write(t, &plan.video)?;
        }
        write(&ctx.autoexec_path, &plan.autoexec)?;

        // keybinds and settings carried over to the Steam folder
        for c in &plan.carry {
            // the same bytes: there is nothing to carry, and a copy would only bring the other file's marks with it
            if backup::same_file(&c.source, &c.target)? {
                continue;
            }
            if let Some(dir) = c.target.parent() {
                fsops::make_dir(dir)?;
            }
            // the file keeps its own write protection, whether the copy goes or not: the copy would give it the one of
            // the file in the game's folder
            let locked = c.target.is_file().then(|| fsops::read_only(&c.target));
            fsops::clear_read_only(&c.target)?;
            let copied = fsops::copy(&c.source, &c.target);
            let marked = locked.map_or(Ok(()), |locked| {
                fsops::set_read_only(&c.target, locked).map_err(|e| fsops::explain(&c.target, e))
            });
            copied.and(marked)?;
        }
        self.advance(100.0);

        // Project Sol's maps (downloaded before)
        self.bar.phase = Phase::Maps;
        sol::install_maps(self, record)?;
        self.advance(100.0);
        Ok(())
    }

    /// Reads everything back. The checks done so far stay when one of them cannot be done.
    fn verify(&mut self, built: &[Option<PathBuf>], checks: &mut Vec<Check>) -> Result<(), String> {
        let (ctx, plan) = (self.ctx, self.plan);
        fsops::step("verify", &ctx.citadel)?;
        let mut check = |name: String, ok: bool, detail: &Path| {
            checks.push(Check {
                name,
                ok,
                detail: detail.to_path_buf(),
            })
        };
        let leaf = |p: &Path| {
            p.file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default()
        };
        for (i, m) in plan.mods.iter().enumerate() {
            let source = built
                .get(i)
                .cloned()
                .flatten()
                .unwrap_or_else(|| variants::mod_source(m, &self.env.pack_dir));
            let target = pj(&ctx.addons_dir, &m.file);
            let ok = target.is_file() && fsops::length(&target)? == fsops::length(&source)?;
            check(format!("addons\\{}", m.file), ok, &target);
        }
        let wanted: CiSet = plan.mods.iter().map(|m| (m.file.clone(), ())).collect();
        for p in &plan.addons.remove {
            let name = leaf(p);
            if wanted.contains(&name) {
                continue;
            }
            let gone = !p.exists()
                || plan
                    .addons
                    .moves
                    .iter()
                    .any(|mv| ps::eq_ci(&ps::show(&mv.to), &ps::show(p)));
            check(format!("removed: {name}"), gone, p);
        }
        for mv in &plan.addons.moves {
            check(
                format!("moved: {} -> {}", leaf(&mv.from), leaf(&mv.to)),
                mv.to.is_file(),
                &mv.to,
            );
        }
        let same_text = |path: &Path, want: &str| ps::read_text(path).is_some_and(|t| t == want);
        check(
            "gameinfo.gi".into(),
            same_text(&ctx.gameinfo_path, &plan.gameinfo),
            &ctx.gameinfo_path,
        );
        for t in &plan.video_targets {
            check("video.txt".into(), same_text(t, &plan.video), t);
        }
        check(
            "autoexec.cfg".into(),
            same_text(&ctx.autoexec_path, &plan.autoexec),
            &ctx.autoexec_path,
        );
        for c in &plan.carry {
            check(
                format!("settings: {}", c.name),
                backup::same_file(&c.source, &c.target)?,
                &c.target,
            );
        }
        if plan.map.changes {
            let record = maps::read_map_record(&ctx.citadel);
            let entries = record.as_ref().and_then(|r| ps::prop(r, "maps"));
            for step in &plan.map.maps {
                let row = &step.row;
                let target = &row.target;
                match step.action {
                    MapAction::Zip | MapAction::Rebuild | MapAction::Keep => {
                        let mut ok = false;
                        if let Some(e) = entries.and_then(|m| ps::prop(m, &row.id))
                            && target.is_file()
                        {
                            ok = Some(fsops::length(target)? as i64) == ps::long_of(ps::prop(e, "bytes"))
                                && ps::eq_ci(&ps::str_of(ps::prop(e, "patch")), &step.want);
                        }
                        check(format!("Project Sol {}", row.name), ok, target);
                    }
                    MapAction::Remove => check(
                        format!("Project Sol {} taken out", row.name),
                        !target.exists(),
                        target,
                    ),
                    MapAction::Leave => {}
                }
            }
        }
        Ok(())
    }

    /// `Write-InstallRecord` (L2815): the picks, so the next update starts on them.
    fn write_install_record(&self) -> Result<(), String> {
        let plan = self.plan;
        let graphics: serde_json::Map<String, Value> = plan
            .graphics
            .iter()
            .map(|(k, v)| (k.to_string(), Value::from(v.clone())))
            .collect();
        let mut record = json!({
            "note": "Written by the Deadlock Pack installer: what was picked at the last install.",
            "graphics": graphics, "hideoutFixOff": !plan.hideout_fix,
        });
        // only a width that was picked: a default install writes the same record as before
        if !plan.outline_width.is_empty() && !ps::eq_ci(&plan.outline_width, "1.5x") {
            record["outlineWidth"] = Value::from(plan.outline_width.clone());
        }
        // once a first install has started clean, every later one says so: removing the pack brings the old file back
        if self.ctx.clean_start || ps::truthy(crate::quality::record(Some(self.ctx), "cleanStart")) {
            record["cleanStart"] = Value::from(true);
        }
        let path = pj(&self.ctx.citadel, "deadlockpack_install.json");
        let text = to_json(&record) + "\r\n";
        fsops::write(&path, &self.ctx.encode(&path, &text))
    }

    /// What the maps were that this install replaced or took out. They still wait as .dlp_old.
    fn map_notes(&self, record: &Record) -> Vec<mapback::MapNote> {
        let before: Option<Value> = ps::read_text(&pj(&record.dir, "game\\citadel\\deadlockpack_maps.json"))
            .and_then(|t| serde_json::from_str(&t).ok());
        let changed = |a| matches!(a, MapAction::Zip | MapAction::Rebuild | MapAction::Remove);
        let steps = self.plan.map.maps.iter().filter(|m| changed(m.action));
        steps
            .map(|m| {
                let target = &m.row.target;
                let old = record.map_old.iter().find(|(t, _)| t == target);
                mapback::MapNote {
                    path: target.clone(),
                    was: old.map(|(_, old)| {
                        mapback::keep(&record.dir, &m.row, old, before.as_ref()).unwrap_or_else(|e| {
                            self.log_error("Keeping what the map had", &e);
                            mapback::MapWas::lost()
                        })
                    }),
                    long: old.and_then(|(_, old)| fsops::length(old).ok()),
                    now: fsops::length(target).ok(),
                }
            })
            .collect()
    }

    /// Writes down what this install changed, so that it can be undone. `mixed`: it failed and some files are still
    /// changed. False: every file is what it was.
    fn note_undo(&self, record: &Record, maps: Vec<mapback::MapNote>, mixed: bool) -> Result<bool, String> {
        let ctx = self.ctx;
        let root = &self.env.backup_root;
        let mut note = journal::Journal {
            pack: ps::str_of(ps::prop(self.manifest, "version")),
            // (what a failed one left is not how it was before the pack)
            first: ctx.first_install && !journal::left_mixed(root, record.prev.clone()),
            mixed,
            build: journal::build_now(root, &record.prev, &ctx.citadel),
            game: ps::show(&ctx.game_path),
            maps,
            made: record.made.clone(),
            off: Some(switched_off::by(ctx, self.plan)),
            ..journal::Journal::bare("install", record.prev.clone())
        };
        note.note(&record.dir, &record.touched(), |path| back::kind_of(ctx, path))?;
        if mixed && note.files.is_empty() {
            return Ok(false);
        }
        note.write(&record.dir, journal::UNDO).map(|()| true)
    }

    /// After a failed install that could not put everything back: can undoing it do that? Only when it had not come
    /// to the maps, and every file it may have changed can be read. HOW TO RESTORE.txt stays the way for the rest.
    fn note_mixed(&self, record: &Record) -> Result<bool, String> {
        if !(record.map_old.is_empty() && record.map_new.is_empty() && record.map_temps.is_empty()) {
            return Err("The maps have changed.".into());
        }
        self.note_undo(record, Vec::new(), true).inspect_err(|_| {
            // half a note would be taken for a whole one
            let _ = std::fs::remove_file(record.dir.join(journal::UNDO));
        })
    }

    /// Only what is on the disk may be noted as done: the power can go right after it.
    fn settle(&self, record: &Record) {
        for e in cut::settle_all(record) {
            self.log_error("Making sure that every file is on the disk", &e);
        }
    }

    /// `built`: what was made for this PC goes first. Once the list is gone, nobody knows of it any more.
    fn end_cut_list(&self, built: &[Option<PathBuf>]) {
        remove_built(built);
        if let Err(e) = cut::end(&self.env.backup_root) {
            self.log_error("Closing the list of this install", &e);
        }
    }

    /// `Install-Pack`. An error means nothing was changed.
    fn install_pack(&mut self) -> Result<Finished, String> {
        if (self.options.game_running)() {
            return Err("Deadlock is running. Close the game and try again.".into());
        }
        for line in &self.plan.log {
            self.log(line);
        }
        self.bar.phase = Phase::Prep;
        self.progress("Backing up your files...", 0.0);
        // the map mod is put together meanwhile: that reads the pack and writes nothing
        let (plan, env) = (self.plan, self.env);
        let build = || {
            let build = |m| variants::is_built(m).then(|| variants::build_map_mod(m, &env.pack_dir));
            plan.mods.iter().map(build).collect::<Vec<_>>()
        };
        let (made, record) = std::thread::scope(|s| {
            let made = std::thread::Builder::new().spawn_scoped(s, build);
            let record = backup::new_backup(self);
            let made = match made.map(|t| t.join()) {
                Ok(Ok(made)) => made,
                Ok(Err(crash)) => std::panic::resume_unwind(crash),
                // (Windows gives no more threads)
                Err(_) => build(),
            };
            (made, record)
        });
        let mut record = record?;
        // (as in the script: a map of another mod that is backed up later is not in this number)
        let backup_count = record.count;
        self.progress("Installing the mods...", 30.0);

        let mut built: Vec<Option<PathBuf>> = vec![None; self.plan.mods.len()];
        let mut error = self.write_files(&mut record, &mut built, made).err();
        let mut failed = error.is_some();

        // verify: read everything back
        self.bar.phase = Phase::Finish;
        let mut checks = Vec::new();
        self.progress("Checking the installed files...", 0.0);
        if !failed && let Err(e) = self.verify(&built, &mut checks) {
            // a file that cannot be read back counts as a failed install, so the restore below still runs
            failed = true;
            error = Some(e);
        }
        failed |= checks.iter().any(|c| !c.ok);
        // Anything went wrong: put everything back from the backup.
        let mut restore_problems = Vec::new();
        let mut restored = false;
        let mut undo = false;
        if failed {
            self.progress("Putting your files back...", 50.0);
            restore_problems = backup::restore(&record);
            restored = restore_problems.is_empty();
            self.settle(&record);
            // should neither work, the list stays and the next start tries to put everything back once more
            let mut noted = false;
            if !restored {
                match self.note_mixed(&record) {
                    Ok(changed) => (undo, restored, noted) = (changed, !changed, true),
                    Err(e) => self.log_error("Noting how to undo this failed install", &e),
                }
            }
            if restored {
                backup::close_failed(self, &record);
            }
            if restored || noted {
                self.end_cut_list(&built);
            }
        } else {
            self.progress("Cleaning up...", 70.0);
            let maps = self.map_notes(&record);
            if let Err(e) = self.write_install_record() {
                self.log_error("Remembering the picks for the next install", &e);
            }
            self.settle(&record);
            // the install is good without its note too: the next start must not take it for one that was cut off
            if let Err(e) = self.note_undo(&record, maps, false) {
                self.log_error("Noting how to undo this install", &e);
                self.end_cut_list(&built);
            }
            // (only now: until the note is written, a cut off install goes back, and needs the old maps. With the note
            // there, a list that stays has the next start delete the ones that can't be deleted now)
            if sol::complete_maps(self, &record) {
                self.end_cut_list(&built);
            }
        }
        // (not before the files are on the disk: what the power leaves of a copy is known by it)
        remove_built(&built);
        self.advance(100.0);
        Ok(Finished {
            failed,
            restored,
            undo,
            error,
            backup_dir: record.dir,
            backup_count,
            checks,
            restore_problems,
            title: String::new(),
            sub: String::new(),
            ok: !failed,
            rows: Vec::new(),
            notes: Vec::new(),
            backup_text: String::new(),
            status: String::new(),
        })
    }

    /// What `Start-Install` does with the result: the log and the result window's texts.
    fn report(&mut self, mut r: Finished) -> Finished {
        let word = |b: bool| if b { "True" } else { "False" };
        let dir = ps::show(&r.backup_dir);
        let error = r
            .error
            .as_ref()
            .filter(|e| !e.is_empty())
            .map(|e| format!(". Error: {e}"))
            .unwrap_or_default();
        self.log(&format!(
            "Install finished. Failed: {}. Restored: {}. Backup: {dir}{error}",
            word(r.failed),
            word(r.restored)
        ));
        for p in &r.restore_problems {
            self.log(&format!("  restore problem: {p}"));
        }
        for c in r.checks.iter().filter(|c| !c.ok) {
            self.log(&format!("  check failed: {} {}", c.name, c.detail.display()));
        }
        if r.failed && r.restored {
            r.title = "Install failed, nothing changed".into();
            r.sub =
                "The install did not complete, so everything was put back exactly as it was before.".into();
            r.status = "Install failed. Your files were restored.".into();
        } else if r.failed {
            r.title = "Install failed, restore incomplete".into();
            r.sub = "Some of your files could not be put back. Close the game, open the backup folder and follow HOW TO RESTORE.txt.".into();
            r.status = "Install failed and the restore was incomplete. See the message.".into();
        } else {
            let text = |k: &str| ps::str_of(ps::prop(self.manifest, k));
            r.title = "Installed".into();
            r.sub = format!(
                "{} {} is in place. Start Deadlock as usual.",
                text("title"),
                text("version")
            );
            r.rows = self.plan.summary.clone();
            r.status = format!("Installed. Backup: {dir}");
        }
        if let Some(e) = r.error.as_ref().filter(|e| !e.is_empty()) {
            r.notes.push(Note {
                text: format!("Error: {e}"),
                bad: true,
            });
        }
        for c in r.checks.iter().filter(|c| !c.ok) {
            r.notes.push(Note {
                text: format!("Check failed: {}  {}", c.name, c.detail.display()),
                bad: true,
            });
        }
        if r.failed && !r.restored {
            r.notes.extend(r.restore_problems.iter().map(|p| Note {
                text: format!("Not restored: {p}"),
                bad: true,
            }));
        }
        if r.failed
            && let Some(log) = &self.options.log_path
        {
            r.notes.push(Note {
                text: format!("Details: {}", log.display()),
                bad: false,
            });
        }
        let files = if r.backup_count == 1 {
            "1 file".to_string()
        } else {
            format!("{} files", r.backup_count)
        };
        r.backup_text = format!("{dir}   ({files})");
        r
    }

    fn start(&mut self) -> Outcome {
        let stopped = |reason, title: &str, body: String, status: Option<&str>| {
            Outcome::Stopped(Stopped {
                reason,
                title: title.into(),
                body,
                status: status.map(String::from),
            })
        };
        let plan = self.plan;
        if plan.map.download {
            self.bar.phase = Phase::Download;
            let sol = plan.map.sol.clone().unwrap_or(Value::Null);
            if plan.map.cached.is_some() {
                self.status("Checking Project Sol...");
            } else {
                self.status("Downloading Project Sol...");
            }
            let mut fetch = || -> Result<PathBuf, String> {
                let short = sol::space_problem(self);
                if !short.is_empty() {
                    return Err(short);
                }
                sol::download(self, &sol)
            };
            match fetch() {
                Ok(zip) => {
                    self.log(&format!("Project Sol zip: {}", zip.display()));
                    self.sol_zip = Some(zip);
                    self.advance(100.0);
                }
                Err(e) => {
                    self.log_error("Downloading Project Sol", &e);
                    return stopped(
                        StopReason::Download,
                        "Project Sol was not downloaded",
                        format!(
                            "{e}\r\n\r\nTo install without it, pick Brighter or Game default under Lighting."
                        ),
                        Some("Not installed: Project Sol was not downloaded."),
                    );
                }
            }
        }
        self.bar.phase = Phase::Prep;
        self.status("Backing up your files...");
        match self.install_pack() {
            Ok(result) => Outcome::Finished(Box::new(self.report(result))),
            Err(e) => {
                self.log_error("Install", &e);
                stopped(
                    StopReason::Install,
                    "Nothing was installed",
                    e,
                    Some("Not installed."),
                )
            }
        }
    }
}

fn remove_built(built: &[Option<PathBuf>]) {
    for path in built.iter().flatten().filter(|p| p.is_file()) {
        let _ = fsops::remove(path);
    }
}

/// The Install button. `plan` must come from `ctx`, `manifest` and `env`, and be fresh.
///
/// Backups go to a dated folder in `env.backup_root`; a rebuilt map mod is written below `env.temp_dir`; a Project
/// Sol download is kept in the first of `env.sol_cache_dirs` that can be written. `env.game_running` is not looked
/// at: `options.game_running` is asked again, before and after the download.
pub fn install(
    ctx: &Context,
    manifest: &Value,
    plan: &Plan,
    env: &Env,
    options: &Options,
    events: &mut dyn FnMut(Event),
) -> Outcome {
    if !plan.errors.is_empty() {
        return Outcome::Refused(plan.errors.clone());
    }
    if (options.game_running)() {
        return Outcome::Stopped(Stopped {
            reason: StopReason::GameRunning,
            title: "Deadlock is running".into(),
            body: "Close the game, then click Install again.".into(),
            status: None,
        });
    }
    let bar = Bar::new(plan, false);
    Run {
        ctx,
        manifest,
        plan,
        env,
        options,
        events,
        bar,
        step: String::new(),
        sol_zip: None,
    }
    .start()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_window_can_install_on_a_worker_thread() {
        fn shared<T: Send + Sync>() {}
        shared::<Context>();
        shared::<Plan>();
        shared::<Env>();
        shared::<Outcome>();
    }

    #[test]
    fn only_the_game_itself_counts_as_the_game() {
        for name in [
            "deadlock.exe",
            "Deadlock.exe",
            "DEADLOCK.EXE",
            "project8.exe",
            "Project8.exe",
        ] {
            assert!(is_game(name), "{name}");
        }
        for name in [
            "DeadlockPack.exe",
            "deadlockpack.exe",
            "DeadlockPack-1.3.0.exe",
            "deadlock",
            "deadlock.exe.bak",
            "my deadlock.exe",
            "project8_launcher.exe",
            "steam.exe",
            "",
        ] {
            assert!(!is_game(name), "{name}");
        }
    }

    #[test]
    fn a_result_row_splits_at_the_first_colon_and_space() {
        assert_eq!(split_row("Voice: 50%"), ("Voice", "50%"));
        assert_eq!(split_row("C:\\games: yes"), ("C:\\games", "yes"));
        assert_eq!(split_row(": x"), ("", ": x"));
    }

    #[test]
    fn numbers_read_as_the_script_writes_them() {
        assert_eq!(sol::grouped(0.0, 0), "0");
        assert_eq!(sol::grouped(1234.4, 0), "1,234");
        assert_eq!(sol::grouped(1_234_567.25, 1), "1,234,567.3");
    }
}

#[cfg(test)]
mod back_tests;
#[cfg(test)]
mod safety_tests;
