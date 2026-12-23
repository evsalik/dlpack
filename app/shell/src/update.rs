//! New versions of the app and of the mods, from GitHub. The two have versions of their own.
//!
//! New mods are downloaded into a set of their own (see fetch.rs); they get into the game only when the player
//! presses Install. A new app is downloaded and checked; it replaces the program on a restart, and goes back if
//! the new one does not show its window. Nothing here needs a token or a signature: a file is used only when it
//! comes from the project's releases (the app) or its repository (the mods) and has the size and SHA256 the list
//! names.
//!
//! The app's list is release.json. 7.0.0-beta.3, from before the app had numbers of its own, reads app.json and
//! hands over to this app: see [`Store::drawn_answer`].
use crate::{fetch, pack};
use dlpack_core::download::Downloader;
use semver::Version;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::ffi::OsString;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// The repository's files: by branch or by commit.
pub const REPO_RAW: &str = "https://raw.githubusercontent.com/evsalik/dlpack/";
pub const RAW_BASE: &str = "https://raw.githubusercontent.com/evsalik/dlpack/main/";
pub const RELEASE_BASE: &str = "https://github.com/evsalik/dlpack/releases/download/";
/// GitHub's API for the main branch's files: current at once, where a raw file may be minutes old. 60 an hour
/// without an account, so only a press of the check button uses it.
pub const API_BASE: &str = "https://api.github.com/repos/evsalik/dlpack/contents/";

/// The list of app versions. (app.json is what 7.0.0-beta.3 reads; this app never does.)
pub const APP_LIST: &str = "release.json";

/// The changelog of this build, so a new version can show what is new in it without asking anyone.
pub const APP_CHANGELOG: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../CHANGELOG.txt"));

const LIST_LIMIT: u64 = 64 * 1024;
const APP_LIMIT: u64 = 200 * 1024 * 1024;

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
    /// With "current": the player asked, but only a copy that may be some minutes old could be read.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stale: Option<bool>,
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

/// What the app remembers about updates, in memory.json.
#[derive(Serialize, Deserialize, Debug, Clone, Default)]
#[serde(default)]
pub struct Memory {
    /// The folder under sets\ of the set in use.
    pub set: Option<String>,
    /// A downloaded app version that is not in place yet.
    pub app: Option<Staged>,
    /// App versions that did not start: never tried again by itself.
    pub bad: Vec<String>,
    /// The app version whose changelog the player has seen (or the first one run).
    pub seen: String,
    /// Something to report at the next check: a new version that did not start.
    pub report: Option<String>,
}

/// What this app reads of 7.0.0-beta.3's updates.json. It never writes that file, so going back to beta.3 finds it
/// as it left it.
#[derive(Deserialize, Default)]
#[serde(default)]
struct Beta3 {
    app: Option<Staged>,
    seen: String,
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

    fn file(&self) -> PathBuf {
        self.dir.join("memory.json")
    }

    fn beta3(&self) -> Beta3 {
        std::fs::read(self.dir.join("updates.json"))
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default()
    }

    pub fn memory(&self) -> Memory {
        match std::fs::read(self.file()) {
            Ok(bytes) => serde_json::from_slice(&bytes).unwrap_or_default(),
            // the first run after beta.3: only what it showed counts, not its downloads
            Err(_) => Memory {
                seen: self.beta3().seen,
                ..Memory::default()
            },
        }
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
        let new = self.dir.join("memory.json.new");
        std::fs::write(&new, text).map_err(|e| e.to_string())?;
        std::fs::rename(&new, self.file()).map_err(|e| e.to_string())
    }

    /// What to write to the --drawn file. 7.0.0-beta.3 waits for the number its list gave (a 7.x), not for this
    /// app's own. Its file is named drawn-<id>; this app's updater names its own up-<id>.
    pub fn drawn_answer(&self, file: &Path, current: &str) -> String {
        let from_beta3 = file
            .file_name()
            .is_some_and(|n| n.to_string_lossy().starts_with("drawn-"));
        match self.beta3().app {
            Some(a) if from_beta3 && a.version.starts_with("7.") => a.version,
            _ => current.to_string(),
        }
    }

    /// A staged file that is still what was checked.
    fn verified(&self, staged: &Staged) -> Option<PathBuf> {
        let path = self.dir.join(&staged.path);
        let (size, sha) = hash_file(&path).ok()?;
        (size == staged.size && sha.eq_ignore_ascii_case(&staged.sha256)).then_some(path)
    }

    /// The downloaded app that is newer than `current` and ready to take its place.
    pub fn staged_app(&self, current: &str) -> Option<(String, PathBuf)> {
        let memory = self.memory();
        let staged = memory.app?;
        if !newer_app(&staged.version, current) || memory.bad.contains(&staged.version) {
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
        if newer_app(current, &seen) {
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

/// [`newer`] for versions of the app, which has numbers of its own since 1.0.0: the 7.0.0-beta.N of its first
/// releases are older than any of them.
pub fn newer_app(a: &str, b: &str) -> bool {
    let before = |v: &str| v.starts_with("7.0.0-beta.");
    match (before(a), before(b)) {
        (true, false) => false,
        (false, true) => Version::parse(a).is_ok() && Version::parse(b).is_ok(),
        _ => newer(a, b),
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
}

/// Why a version file gave nothing.
#[derive(Debug, PartialEq)]
pub enum NoList {
    /// 404: the repository is private, or there is no such file yet.
    Missing,
    Offline,
    Failed(String),
}

/// A list on the main branch, read whole.
pub fn get_list(net: &dyn Downloader, name: &str, limit: u64) -> Result<Vec<u8>, NoList> {
    get_text(net, &format!("{RAW_BASE}{name}"), limit)
}

/// A list and what it says. When the player asked, GitHub's API is read first; if that gives nothing usable (no
/// answer, the hourly limit), the raw file is read and `stale` is set: it may be some minutes old.
pub fn read_latest<T>(
    net: &dyn Downloader,
    name: &str,
    limit: u64,
    asked: bool,
    stale: &mut bool,
    parse: impl Fn(&[u8]) -> Result<T, NoList>,
) -> Result<T, NoList> {
    if asked && let Ok(found) = get_text(net, &format!("{API_BASE}{name}"), limit).and_then(|b| parse(&b)) {
        return Ok(found);
    }
    let found = parse(&get_list(net, name, limit)?)?;
    *stale |= asked;
    Ok(found)
}

fn get_text(net: &dyn Downloader, url: &str, limit: u64) -> Result<Vec<u8>, NoList> {
    let response = net.get(url, 0).map_err(|e| {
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
        .take(limit)
        .read_to_end(&mut bytes)
        .map_err(|_| NoList::Offline)?;
    Ok(bytes)
}

/// The newer of "stable" and "beta" in a list of app versions. Ok(None): it lists nothing.
pub fn parse_list(bytes: &[u8]) -> Result<Option<Entry>, NoList> {
    let text = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes);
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
        if best
            .as_ref()
            .is_none_or(|b| newer_app(&entry.version, &b.version))
        {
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
    /// The serial of the set the window shows. None: the mods are not looked for (they are being fetched).
    pub mods: Option<u64>,
    /// False for a build that must not replace itself (the practice builds).
    pub app_updates: bool,
}

/// Looks for a new app and new mods and downloads what is newer. Every step is reported through `on`, the last
/// call is the result. App and mods both new: the app first, the mods after the restart.
pub fn check(store: &Store, net: &(dyn Downloader + Sync), have: &Have, on: &mut dyn FnMut(Update)) {
    check_with(store, net, have, false, on);
}

/// [`check`], with `asked` when the player pressed the button: then the newest lists are asked for, not the copies
/// GitHub keeps for some minutes. The check on start leaves it false.
pub fn check_with(
    store: &Store,
    net: &(dyn Downloader + Sync),
    have: &Have,
    asked: bool,
    on: &mut dyn FnMut(Update),
) {
    on(Update::state("checking"));
    let report = store.memory().report;
    if report.is_some() {
        let _ = store.change(|m| m.report = None);
    }
    let mut problem = report.map(Update::failed);
    let mut missing = 0;
    // a list that was asked for and could only be read from the raw files
    let mut stale = false;

    if have.app_updates {
        match check_app(store, net, have.app, asked, &mut stale, on) {
            Ok(Some(version)) => return on(Update::of("restart", "app", &version)),
            Ok(None) => {}
            Err(NoList::Missing) => missing += 1,
            Err(NoList::Offline) => return on(problem.unwrap_or_else(|| Update::state("offline"))),
            Err(NoList::Failed(why)) => problem = problem.or(Some(Update::failed(why))),
        }
    } else {
        missing += 1;
    }

    let found = match have.mods {
        Some(serial) => check_mods(store, net, have.app, serial, asked, &mut stale, on),
        None => Ok(None),
    };
    let current = || Update {
        stale: stale.then_some(true),
        ..Update::state("current")
    };
    let last = match found {
        Ok(Some(version)) => Update::of("pack", "pack", &version),
        Ok(None) => problem.unwrap_or_else(current),
        // no list of mods: closed when there is no list of app versions either, else there is nothing newer
        Err(NoList::Missing) => problem.unwrap_or_else(|| {
            if missing > 0 {
                Update::state("closed")
            } else {
                current()
            }
        }),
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
    asked: bool,
    stale: &mut bool,
    on: &mut dyn FnMut(Update),
) -> Result<Option<String>, NoList> {
    let waiting = store.staged_app(current).map(|(v, _)| v);
    let listed = match read_latest(net, APP_LIST, LIST_LIMIT, asked, stale, parse_list) {
        // without a connection, what was downloaded before can still be put in place
        Err(e) => return waiting.map(|v| Ok(Some(v))).unwrap_or(Err(e)),
        Ok(listed) => listed,
    };
    let Some(entry) = listed.filter(|e| {
        newer_app(&e.version, current)
            && !store.memory().bad.contains(&e.version)
            && waiting.as_ref().is_none_or(|w| newer_app(&e.version, w))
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

/// The version of a set that is now on this PC and newer than the one shown, if any.
fn check_mods(
    store: &Store,
    net: &(dyn Downloader + Sync),
    app: &str,
    shown: u64,
    asked: bool,
    stale: &mut bool,
    on: &mut dyn FnMut(Update),
) -> Result<Option<String>, NoList> {
    // one that was downloaded earlier and is not shown yet
    let ready = fetch::current(store)
        .filter(|(i, _)| i.serial > shown)
        .map(|(i, _)| i.pack);
    let index = match fetch::wanted_latest(store, net, app, asked, stale) {
        Err(e) => return ready.map(|v| Ok(Some(v))).unwrap_or(Err(e)),
        Ok(fetch::Wanted::NeedsApp(why)) => return Err(NoList::Failed(why)),
        Ok(fetch::Wanted::Get(index)) if index.serial > shown => index,
        Ok(_) => return Ok(ready),
    };
    let version = index.pack.clone();
    let set = fetch::download(store, net, &index, Duration::ZERO, &mut |p| {
        if let fetch::Progress::Getting { share, .. } = p {
            on(Update {
                share: Some(share),
                ..Update::of("downloading", "pack", &version)
            })
        }
    })
    .map_err(|f| {
        NoList::Failed(format!(
            "The new mods were not downloaded. {} Nothing changed.",
            f.why
        ))
    })?;
    fetch::use_set(store, &set).map_err(NoList::Failed)?;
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
    // not drawn-<id>, as 7.0.0-beta.3 names it: see [`Store::drawn_answer`]
    let file = store.dir.join(format!("up-{}", std::process::id()));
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
    /// "http://127.0.0.1:PORT/": version files under raw/ (the API's under api/), the files of a commit under
    /// commit/<commit>/, release files under releases/.
    pub server: String,
}

#[cfg(any(not(window), feature = "test-server"))]
impl<D: Downloader> Downloader for Redirect<D> {
    fn get(&self, url: &str, from: u64) -> Result<dlpack_core::download::Response<'_>, String> {
        let url = if let Some(rest) = url.strip_prefix(RAW_BASE) {
            format!("{}raw/{rest}", self.server)
        } else if let Some(rest) = url.strip_prefix(API_BASE) {
            format!("{}api/{rest}", self.server)
        } else if let Some(rest) = url.strip_prefix(REPO_RAW) {
            format!("{}commit/{rest}", self.server)
        } else if let Some(rest) = url.strip_prefix(RELEASE_BASE) {
            format!("{}releases/{rest}", self.server)
        } else {
            return Err("not an address of the project".into());
        };
        self.inner.get(&url, from)
    }

    fn pause(&self, _: Duration) {
        std::thread::sleep(Duration::from_millis(50));
    }
}
