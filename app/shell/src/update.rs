//! New versions of the app and of the pack, from GitHub. The two have versions of their own.
//!
//! A new pack is downloaded, checked and unpacked next to the old one; it gets into the game only when the player
//! presses Install. A new app is downloaded and checked; it replaces the program on a restart, and goes back if
//! the new one does not show its window. Nothing here needs a token or a signature: a file is used only when it
//! comes from the project's releases and has the size and SHA256 the version file names.
use crate::pack::{self, Pack};
use dlpack_core::download::Downloader;
use semver::Version;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::ffi::OsString;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

pub const RAW_BASE: &str = "https://raw.githubusercontent.com/evsalik/dlpack/main/";
pub const RELEASE_BASE: &str = "https://github.com/evsalik/dlpack/releases/download/";

/// The changelog of this build, so a new version can show what is new in it without asking anyone.
pub const APP_CHANGELOG: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../CHANGELOG.txt"));

const LIST_LIMIT: u64 = 64 * 1024;
const APP_LIMIT: u64 = 200 * 1024 * 1024;
const PACK_LIMIT: u64 = 500 * 1024 * 1024;

/// What the page is told (APP.update). `state` is one of the design's: checking, current, downloading, restart,
/// pack, offline, failed, closed.
#[derive(Serialize, Debug, Clone, PartialEq, Default)]
pub struct Update {
    pub state: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub what: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub share: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub why: Option<String>,
}

impl Update {
    fn state(state: &'static str) -> Update {
        Update {
            state,
            ..Update::default()
        }
    }
    fn failed(why: impl Into<String>) -> Update {
        Update {
            why: Some(why.into()),
            ..Update::state("failed")
        }
    }
    fn of(state: &'static str, what: &'static str, version: &str) -> Update {
        Update {
            what: Some(what),
            version: Some(version.to_string()),
            ..Update::state(state)
        }
    }
}

/// A file that was downloaded and checked, with what it was checked against.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Default)]
pub struct Staged {
    pub version: String,
    /// Under the store's folder.
    pub path: String,
    pub size: u64,
    pub sha256: String,
}

/// What the app remembers about updates, in updates.json.
#[derive(Serialize, Deserialize, Debug, Clone, Default)]
#[serde(default)]
pub struct Memory {
    /// The newest downloaded pack that loaded.
    pub pack: Option<Staged>,
    /// A downloaded app version that is not in place yet.
    pub app: Option<Staged>,
    /// App versions that did not start: never tried again by itself.
    pub bad: Vec<String>,
    /// The app version whose changelog the player has seen (or the first one run).
    pub seen: String,
    /// Something to report at the next check: a new version that did not start.
    pub report: Option<String>,
}

/// The app's own folder for downloads: %LOCALAPPDATA%\DeadlockPack, or the practice folder.
#[derive(Clone, Debug)]
pub struct Store {
    pub dir: PathBuf,
}

impl Store {
    pub fn new(dir: PathBuf) -> Store {
        Store { dir }
    }

    /// Where packs are unpacked.
    pub fn packs(&self) -> PathBuf {
        self.dir.join("pack")
    }

    fn file(&self) -> PathBuf {
        self.dir.join("updates.json")
    }

    pub fn memory(&self) -> Memory {
        std::fs::read(self.file())
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default()
    }

    /// Changes what is remembered. Written to a new file and moved over the old one.
    pub fn change(&self, edit: impl FnOnce(&mut Memory)) -> Result<(), String> {
        // two threads (a check, and the page saying it showed the changelog) must not overwrite each other
        static TURN: std::sync::Mutex<()> = std::sync::Mutex::new(());
        let _turn = TURN.lock().unwrap_or_else(|p| p.into_inner());
        let mut memory = self.memory();
        edit(&mut memory);
        let text = serde_json::to_vec_pretty(&memory).map_err(|e| e.to_string())?;
        std::fs::create_dir_all(&self.dir).map_err(|e| e.to_string())?;
        let new = self.dir.join("updates.json.new");
        std::fs::write(&new, text).map_err(|e| e.to_string())?;
        std::fs::rename(&new, self.file()).map_err(|e| e.to_string())
    }

    /// A staged file that is still what was checked.
    fn verified(&self, staged: &Staged) -> Option<PathBuf> {
        let path = self.dir.join(&staged.path);
        let (size, sha) = hash_file(&path).ok()?;
        (size == staged.size && sha.eq_ignore_ascii_case(&staged.sha256)).then_some(path)
    }

    /// The downloaded pack, when it is newer than `than` and still loads. Else None: the pack inside the app is
    /// the one to use.
    pub fn newer_pack(&self, than: &str) -> Option<PathBuf> {
        let staged = self.memory().pack?;
        if !newer(&staged.version, than) {
            return None;
        }
        let dir = self.dir.join(&staged.path);
        Pack::load(&dir)
            .ok()
            .filter(|p| p.version == staged.version)
            .map(|_| dir)
    }

    /// The downloaded app that is newer than `current` and ready to take its place.
    pub fn staged_app(&self, current: &str) -> Option<(String, PathBuf)> {
        let memory = self.memory();
        let staged = memory.app?;
        if !newer(&staged.version, current) || memory.bad.contains(&staged.version) {
            return None;
        }
        let path = self.verified(&staged)?;
        Some((staged.version, path))
    }

    /// The app version the player updated from, when this is the first start of a newer one. Records the version
    /// on the very first run.
    pub fn updated_from(&self, current: &str) -> String {
        let seen = self.memory().seen;
        if seen.is_empty() {
            let _ = self.change(|m| m.seen = current.to_string());
            return String::new();
        }
        if newer(current, &seen) {
            seen
        } else {
            String::new()
        }
    }

    pub fn seen(&self, current: &str) {
        let _ = self.change(|m| m.seen = current.to_string());
    }

    /// A new version that did not start: remembered, and reported at the next check.
    pub fn did_not_start(&self, version: &str, current: &str, why: &str) -> String {
        let text = format!("{version} did not start, so {current} is back. {why}");
        let version = version.to_string();
        let report = text.clone();
        let _ = self.change(|m| {
            if !m.bad.contains(&version) {
                m.bad.push(version);
            }
            m.app = None;
            m.report = Some(report);
        });
        text
    }
}

/// Whether `a` is a later version than `b`. Anything that is not a version number is never later.
pub fn newer(a: &str, b: &str) -> bool {
    match (Version::parse(a), Version::parse(b)) {
        (Ok(a), Ok(b)) => a.cmp_precedence(&b).is_gt(),
        _ => false,
    }
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn hash_file(path: &Path) -> std::io::Result<(u64, String)> {
    let mut file = std::fs::File::open(path)?;
    let mut sha = Sha256::new();
    let mut size = 0u64;
    let mut buffer = vec![0u8; 1 << 16];
    loop {
        let n = file.read(&mut buffer)?;
        if n == 0 {
            break;
        }
        size += n as u64;
        sha.update(&buffer[..n]);
    }
    Ok((size, hex(&sha.finalize())))
}

/// One release as a version file names it.
#[derive(Deserialize, Debug, Clone)]
pub struct Entry {
    pub version: String,
    pub url: String,
    pub size: u64,
    pub sha256: String,
    #[serde(default, rename = "minApp")]
    pub min_app: Option<String>,
}

/// Why a version file gave nothing.
#[derive(Debug, PartialEq)]
pub enum NoList {
    /// 404: the repository is private, or there is no such file yet.
    Missing,
    Offline,
    Failed(String),
}

/// The newer of "stable" and "beta" in app.json or pack.json. Ok(None): the file lists nothing.
pub fn read_list(net: &dyn Downloader, name: &str) -> Result<Option<Entry>, NoList> {
    let response = net.get(&format!("{RAW_BASE}{name}"), 0).map_err(|e| {
        // the downloader's message names the status, or has none when no server answered
        if e.contains("(404)") {
            NoList::Missing
        } else if e.contains("returned an error") {
            NoList::Failed(format!("GitHub did not give the list of versions. {e}"))
        } else {
            NoList::Offline
        }
    })?;
    let mut bytes = Vec::new();
    response
        .body
        .take(LIST_LIMIT)
        .read_to_end(&mut bytes)
        .map_err(|_| NoList::Offline)?;
    let text = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&bytes);
    let damaged = || NoList::Failed("The list of versions on GitHub is damaged.".into());
    let list: Value = serde_json::from_slice(text).map_err(|_| damaged())?;
    if list.get("schema").and_then(Value::as_u64) != Some(1) {
        return Err(NoList::Failed(
            "The list of versions needs a newer app. What is on this PC stays.".into(),
        ));
    }
    let mut best: Option<Entry> = None;
    for key in ["stable", "beta"] {
        let Some(value) = list.get(key).filter(|v| !v.is_null()) else {
            continue;
        };
        let entry: Entry = serde_json::from_value(value.clone()).map_err(|_| damaged())?;
        if Version::parse(&entry.version).is_err() {
            return Err(damaged());
        }
        if best.as_ref().is_none_or(|b| newer(&entry.version, &b.version)) {
            best = Some(entry);
        }
    }
    Ok(best)
}

/// Downloads `entry` to `target`, reporting the share done. The file is there only if it has the right size and
/// SHA256.
pub fn download(
    net: &dyn Downloader,
    entry: &Entry,
    limit: u64,
    target: &Path,
    on: &mut dyn FnMut(f64),
) -> Result<(), String> {
    if !entry.url.starts_with(RELEASE_BASE) || entry.url.contains("..") {
        return Err("Its address is not one of the project's releases.".into());
    }
    if entry.size == 0 || entry.size > limit {
        return Err("Its size is not one the app accepts.".into());
    }
    let disk = |e: std::io::Error| format!("It could not be saved: {e}.");
    if let Some(dir) = target.parent() {
        std::fs::create_dir_all(dir).map_err(disk)?;
    }
    let part = target.with_extension("part");
    let response = net
        .get(&entry.url, 0)
        .map_err(|e| format!("The download did not start. {e}"))?;
    let mut body = response.body;
    let mut file = std::fs::File::create(&part).map_err(disk)?;
    let mut sha = Sha256::new();
    let mut size = 0u64;
    let mut buffer = vec![0u8; 1 << 16];
    let mut told = 0u64;
    on(0.0);
    let result = loop {
        let n = match body.read(&mut buffer) {
            Ok(n) => n,
            Err(_) => break Err("The download was cut off.".to_string()),
        };
        if n == 0 {
            break Ok(());
        }
        size += n as u64;
        if size > entry.size {
            break Err("The download was damaged, so it was thrown away.".to_string());
        }
        sha.update(&buffer[..n]);
        if let Err(e) = file.write_all(&buffer[..n]) {
            break Err(disk(e));
        }
        let percent = size * 100 / entry.size;
        if percent != told {
            told = percent;
            on(size as f64 / entry.size as f64);
        }
    };
    let result = result.and_then(|()| {
        if size != entry.size || !hex(&sha.finalize()).eq_ignore_ascii_case(&entry.sha256) {
            return Err("The download was damaged, so it was thrown away.".to_string());
        }
        file.sync_all().map_err(disk)
    });
    drop(file);
    match result.and_then(|()| std::fs::rename(&part, target).map_err(disk)) {
        Ok(()) => Ok(()),
        Err(e) => {
            let _ = std::fs::remove_file(&part);
            Err(e)
        }
    }
}

/// What this run of the app has, for a check to compare with.
pub struct Have<'a> {
    pub app: &'a str,
    pub pack: &'a str,
    /// False for a build that must not replace itself (the practice builds).
    pub app_updates: bool,
}

/// Looks for a new app and a new pack and downloads what is newer. Every step is reported through `on`, the last
/// call is the result. App and pack both new: the app first, the pack after the restart.
pub fn check(store: &Store, net: &dyn Downloader, have: &Have, on: &mut dyn FnMut(Update)) {
    on(Update::state("checking"));
    let report = store.memory().report;
    if report.is_some() {
        let _ = store.change(|m| m.report = None);
    }
    let mut problem = report.map(Update::failed);
    let mut missing = 0;

    if have.app_updates {
        match check_app(store, net, have.app, on) {
            Ok(Some(version)) => return on(Update::of("restart", "app", &version)),
            Ok(None) => {}
            Err(NoList::Missing) => missing += 1,
            Err(NoList::Offline) => return on(problem.unwrap_or_else(|| Update::state("offline"))),
            Err(NoList::Failed(why)) => problem = problem.or(Some(Update::failed(why))),
        }
    } else {
        missing += 1;
    }

    let last = match check_pack(store, net, have, on) {
        Ok(Some(version)) => Update::of("pack", "pack", &version),
        Ok(None) => problem.unwrap_or_else(|| Update::state("current")),
        // no list of packs: closed when there is no list of app versions either, else there is nothing newer
        Err(NoList::Missing) => {
            problem.unwrap_or_else(|| Update::state(if missing > 0 { "closed" } else { "current" }))
        }
        Err(NoList::Offline) => problem.unwrap_or_else(|| Update::state("offline")),
        Err(NoList::Failed(why)) => problem.unwrap_or_else(|| Update::failed(why)),
    };
    on(last);
}

/// The new app version that is now waiting on this PC, if any.
fn check_app(
    store: &Store,
    net: &dyn Downloader,
    current: &str,
    on: &mut dyn FnMut(Update),
) -> Result<Option<String>, NoList> {
    let waiting = store.staged_app(current).map(|(v, _)| v);
    let listed = match read_list(net, "app.json") {
        // without a connection, what was downloaded before can still be put in place
        Err(e) => return waiting.map(|v| Ok(Some(v))).unwrap_or(Err(e)),
        Ok(listed) => listed,
    };
    let Some(entry) = listed.filter(|e| {
        newer(&e.version, current)
            && !store.memory().bad.contains(&e.version)
            && waiting.as_ref().is_none_or(|w| newer(&e.version, w))
    }) else {
        return Ok(waiting);
    };
    // the version was parsed as SemVer, so it is safe in a file name
    let path = format!("app/DeadlockPack-{}.exe", entry.version);
    let version = entry.version.clone();
    download(net, &entry, APP_LIMIT, &store.dir.join(&path), &mut |share| {
        on(Update {
            share: Some(share),
            ..Update::of("downloading", "app", &version)
        })
    })
    .map_err(|e| NoList::Failed(format!("App {version} was not downloaded. {e} Nothing changed.")))?;
    let staged = Staged {
        version: entry.version.clone(),
        path,
        size: entry.size,
        sha256: entry.sha256.clone(),
    };
    store.change(|m| m.app = Some(staged)).map_err(NoList::Failed)?;
    Ok(Some(entry.version))
}

/// The new pack version that is now on this PC, if any.
fn check_pack(
    store: &Store,
    net: &dyn Downloader,
    have: &Have,
    on: &mut dyn FnMut(Update),
) -> Result<Option<String>, NoList> {
    // one that was downloaded earlier and is not in use yet
    let ready = store.newer_pack(have.pack);
    let ready_version = ready.and_then(|_| store.memory().pack).map(|p| p.version);
    let listed = match read_list(net, "pack.json") {
        Err(e) => return ready_version.map(|v| Ok(Some(v))).unwrap_or(Err(e)),
        Ok(listed) => listed,
    };
    let have_version = ready_version.clone().unwrap_or_else(|| have.pack.to_string());
    let Some(entry) = listed.filter(|e| newer(&e.version, &have_version)) else {
        return Ok(ready_version);
    };
    let version = entry.version.clone();
    let failed = |why: String| NoList::Failed(format!("Pack {version} was not downloaded. {why}"));
    if let Some(min) = &entry.min_app
        && newer(min, have.app)
    {
        return Err(NoList::Failed(format!(
            "Pack {version} needs app {min} or newer. The pack on this PC stays."
        )));
    }
    let zip = store.dir.join("downloads").join(format!("pack-{version}.zip"));
    download(net, &entry, PACK_LIMIT, &zip, &mut |share| {
        on(Update {
            share: Some(share),
            ..Update::of("downloading", "pack", &version)
        })
    })
    .map_err(failed)?;
    let unpacked = std::fs::read(&zip)
        .map_err(|e| e.to_string())
        .and_then(|bytes| pack::unpack_zip(&bytes, &store.packs()));
    let _ = std::fs::remove_file(&zip);
    let dir = unpacked.map_err(failed)?;
    let loaded = Pack::load(&dir).map_err(failed)?;
    let folder = dir.parent().and_then(Path::file_name);
    if loaded.version != version || folder.is_none_or(|f| f.to_string_lossy() != version) {
        return Err(failed("It is not the version the list names.".into()));
    }
    let path = dir
        .strip_prefix(&store.dir)
        .map_err(|_| failed("It was unpacked outside the app's folder.".into()))?
        .to_string_lossy()
        .into_owned();
    let staged = Staged {
        version: version.clone(),
        path,
        size: entry.size,
        sha256: entry.sha256.clone(),
    };
    store.change(|m| m.pack = Some(staged)).map_err(failed)?;
    Ok(Some(version))
}

/// The lines the old program adds for the new one: where to say its window is up, and where to open.
pub const DRAWN_FLAG: &str = "--drawn";
pub const AT_FLAG: &str = "--at";

/// The command line for the new program: the old one's, without what was meant for one start only.
pub fn restart_args(old: &[OsString], drawn: &Path, at: Option<(i32, i32)>) -> Vec<OsString> {
    let mut out = Vec::new();
    let mut args = old.iter();
    while let Some(a) = args.next() {
        if a == DRAWN_FLAG || a == AT_FLAG || a == "--bench" || a == "--open" {
            args.next();
        } else {
            out.push(a.clone());
        }
    }
    out.push(DRAWN_FLAG.into());
    out.push(drawn.into());
    if let Some((x, y)) = at {
        out.push(AT_FLAG.into());
        out.push(format!("{x},{y}").into());
    }
    out
}

/// Why an update is not in place.
#[derive(Debug, PartialEq)]
pub enum SwapError {
    /// The program's folder could not be changed. The version may be tried again.
    Place(String),
    /// The new version did not start: it is not tried again.
    Start(String),
}

/// Says the window is up, for the old program that waits: its version, written in one move.
pub fn drawn(file: &Path, version: &str) {
    let new = file.with_extension("new");
    if std::fs::write(&new, version).is_ok() {
        let _ = std::fs::rename(&new, file);
    }
}

/// Puts `new` where `current` is, starts it and waits until it writes its `version` to `drawn`. If it does not
/// within `wait`, ends first or is another version, the old program goes back to its place. Windows allows
/// renaming a program that is running.
pub fn swap_and_start(
    current: &Path,
    new: &Path,
    args: &[OsString],
    drawn: &Path,
    version: &str,
    wait: Duration,
) -> Result<(), SwapError> {
    let beside = |ext: &str| {
        let mut name = current.file_stem().unwrap_or_default().to_os_string();
        name.push(format!(".{}.{ext}", std::process::id()));
        current.with_file_name(name)
    };
    let (old, incoming) = (beside("old"), beside("new"));
    let place = |e: std::io::Error| format!("The new version could not be put in the app's folder: {e}.");
    std::fs::copy(new, &incoming).map_err(|e| SwapError::Place(place(e)))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&incoming, std::fs::Permissions::from_mode(0o755));
    }
    if let Err(e) = retry(|| std::fs::rename(current, &old)) {
        let _ = std::fs::remove_file(&incoming);
        return Err(SwapError::Place(place(e)));
    }
    let back = |why: String| {
        // the new program may still hold its file for a moment after it ended
        let _ = retry(|| match std::fs::remove_file(current) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
            _ => Ok(()),
        });
        let _ = std::fs::remove_file(&incoming);
        match retry(|| std::fs::rename(&old, current)) {
            Ok(()) => why,
            Err(e) => format!("{why} The old program is at {}: {e}.", old.display()),
        }
    };
    if let Err(e) = std::fs::rename(&incoming, current) {
        return Err(SwapError::Place(back(place(e))));
    }
    let _ = std::fs::remove_file(drawn);
    let mut child = match std::process::Command::new(current).args(args).spawn() {
        Ok(child) => child,
        Err(e) => {
            return Err(SwapError::Start(back(format!(
                "Windows would not start it: {e}."
            ))));
        }
    };
    let started = Instant::now();
    let why = loop {
        if let Ok(said) = std::fs::read_to_string(drawn) {
            let _ = std::fs::remove_file(drawn);
            if said.trim() == version {
                return Ok(());
            }
            break format!("It calls itself {}.", said.trim());
        }
        let ended = !matches!(child.try_wait(), Ok(None));
        if ended || started.elapsed() > wait {
            // it may have written the file just before it ended or the time ran out
            if drawn.exists() {
                continue;
            }
            break if ended {
                "It closed before its window was up.".into()
            } else {
                "Its window did not come up.".into()
            };
        }
        std::thread::sleep(Duration::from_millis(50));
    };
    let _ = child.kill();
    let _ = child.wait();
    Err(SwapError::Start(back(why)))
}

fn retry(mut work: impl FnMut() -> std::io::Result<()>) -> std::io::Result<()> {
    let started = Instant::now();
    loop {
        match work() {
            Err(_) if started.elapsed() < Duration::from_secs(3) => {
                std::thread::sleep(Duration::from_millis(100));
            }
            result => return result,
        }
    }
}

/// Removes the old programs that earlier updates left beside this one, and half downloads.
pub fn tidy(store: &Store, current_exe: &Path) {
    let stem = current_exe
        .file_stem()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned();
    if let Some(dir) = current_exe.parent()
        && let Ok(entries) = std::fs::read_dir(dir)
    {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            let ours = name
                .strip_prefix(&format!("{stem}."))
                .and_then(|r| r.strip_suffix(".old").or_else(|| r.strip_suffix(".new")))
                .is_some_and(|id| !id.is_empty() && id.bytes().all(|b| b.is_ascii_digit()));
            if ours {
                let _ = std::fs::remove_file(entry.path());
            }
        }
    }
    let _ = std::fs::remove_dir_all(store.dir.join("downloads"));
}

/// Removes unpacked packs that are neither `in_use` nor the downloaded one. Call only while no install runs.
pub fn tidy_packs(store: &Store, in_use: &Path) {
    let top = |dir: &Path| {
        let rest = dir.strip_prefix(store.packs()).ok()?;
        rest.components().next().map(|c| c.as_os_str().to_os_string())
    };
    let downloaded = store.memory().pack.map(|p| store.dir.join(p.path));
    // a pack from somewhere else is in use: nothing here can be judged
    let Some(used) = top(in_use) else { return };
    let keep = [Some(used), downloaded.as_deref().and_then(top)];
    let Ok(entries) = std::fs::read_dir(store.packs()) else {
        return;
    };
    for entry in entries.flatten() {
        if !keep.contains(&Some(entry.file_name())) {
            let _ = std::fs::remove_dir_all(entry.path());
        }
    }
}

/// Puts a downloaded app in place of `current_exe` and starts it. Ok: the new one is up, and this one should end.
pub fn start_new(
    store: &Store,
    current_exe: &Path,
    current: &str,
    at: Option<(i32, i32)>,
) -> Result<(), SwapError> {
    let Some((version, new)) = store.staged_app(current) else {
        return Err(SwapError::Place("There is no downloaded version.".into()));
    };
    let file = store.dir.join(format!("drawn-{}", std::process::id()));
    let old_args: Vec<OsString> = std::env::args_os().skip(1).collect();
    let args = restart_args(&old_args, &file, at);
    match swap_and_start(current_exe, &new, &args, &file, &version, START_WAIT) {
        Ok(()) => {
            let _ = store.change(|m| m.app = None);
            let _ = std::fs::remove_file(&new);
            Ok(())
        }
        Err(SwapError::Start(why)) => Err(SwapError::Start(store.did_not_start(&version, current, &why))),
        Err(SwapError::Place(why)) => Err(SwapError::Place(why)),
    }
}

/// How long a new version has to show its window.
pub const START_WAIT: Duration = Duration::from_secs(20);

/// The changelog as the page takes it: (version, points), newest first.
pub fn app_news() -> Vec<(String, Vec<String>)> {
    news(pack::parse_changelog(APP_CHANGELOG))
}

/// Keeps the version number of each heading ("7.0.0-beta.3 (22 Dec)" -> "7.0.0-beta.3").
pub fn news(log: Vec<(String, Vec<String>)>) -> Vec<(String, Vec<String>)> {
    log.into_iter()
        .map(|(head, points)| {
            let version = head.split(' ').next().unwrap_or_default().to_string();
            (version, points)
        })
        .collect()
}

/// For trying the update out against a server on this PC. Not in the program that is shipped.
#[cfg(any(not(window), feature = "test-server"))]
pub struct Redirect<D> {
    pub inner: D,
    /// "http://127.0.0.1:PORT/": version files under raw/, release files under releases/.
    pub server: String,
}

#[cfg(any(not(window), feature = "test-server"))]
impl<D: Downloader> Downloader for Redirect<D> {
    fn get(&self, url: &str, from: u64) -> Result<dlpack_core::download::Response<'_>, String> {
        let url = if let Some(rest) = url.strip_prefix(RAW_BASE) {
            format!("{}raw/{rest}", self.server)
        } else if let Some(rest) = url.strip_prefix(RELEASE_BASE) {
            format!("{}releases/{rest}", self.server)
        } else {
            return Err("not an address of the project".into());
        };
        self.inner.get(&url, from)
    }
}
