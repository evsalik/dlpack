//! The mods, from GitHub. mods.json on main lists every file of the pack with its size and SHA256, and the files come
//! from the commit it names, so one list is never mixed with another.
//!
//! A set is a folder per list, under sets\. A file gets its name only after it was checked, so a set that was cut off
//! is finished by the next try; it is used only once `done` is written. While it is being filled, view\ holds a
//! stand-in the window can read this PC with: the configs and small files as they are, and of each big file only the
//! head that lists what is inside.
use crate::pack::Pack;
use crate::update::{self, NoList, Store};
use dlpack_core::download::Downloader;
use dlpack_core::model::ModEntry;
use dlpack_core::ps::{self, prop, str_of};
use dlpack_core::side::by_side;
use flate2::read::GzDecoder;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet, VecDeque};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, mpsc};
use std::time::Duration;

pub const INDEX_NAME: &str = "mods.json";
const INDEX_LIMIT: u64 = 256 * 1024;
/// A pack is well under this when unpacked.
const TOTAL_LIMIT: u64 = 500 * 1024 * 1024;
/// The only kinds of file a pack holds.
const KINDS: [&str; 5] = ["vpk", "cfg", "gi", "txt", "json"];
/// Downloads at once.
const JOBS: usize = 4;
pub(crate) const TRIES: u32 = 3;

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct Blob {
    pub size: u64,
    pub sha256: String,
}

/// The head of a big VPK: its header and file list, stored gzipped beside it.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct Tree {
    pub size: u64,
    pub sha256: String,
    pub gz: Blob,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct FileEntry {
    /// Under pack\, with forward slashes.
    pub path: String,
    /// The unpacked file.
    pub size: u64,
    pub sha256: String,
    /// The download, when the file is stored gzipped.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gz: Option<Blob>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tree: Option<Tree>,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Index {
    pub schema: u64,
    /// Goes up with every change. A list that is not higher than the saved one is ignored.
    pub serial: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min_app: Option<String>,
    /// The commit the files are in.
    pub commit: String,
    /// The pack's version, as the window shows it.
    pub pack: String,
    pub files: Vec<FileEntry>,
}

pub(crate) fn is_hex(text: &str, len: usize) -> bool {
    text.len() == len && text.bytes().all(|b| b.is_ascii_hexdigit())
}

/// A path that stays inside pack\ on Windows too, and needs no escaping in an address.
fn safe_path(path: &str) -> bool {
    let reserved = |part: &str| {
        let stem = part.split('.').next().unwrap_or_default().to_ascii_lowercase();
        matches!(stem.as_str(), "con" | "prn" | "aux" | "nul")
            || (stem.len() == 4
                && (stem.starts_with("com") || stem.starts_with("lpt"))
                && stem.ends_with(|c: char| c.is_ascii_digit()))
    };
    let part = |p: &str| {
        !p.is_empty()
            && p != "."
            && p != ".."
            && !p.ends_with('.')
            && p.bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
            && !reserved(p)
    };
    let kind = path.rsplit_once('.').map(|x| x.1.to_ascii_lowercase());
    path.len() <= 200 && path.split('/').all(part) && kind.is_some_and(|k| KINDS.contains(&k.as_str()))
}

impl Index {
    /// Reads and checks a list. Nothing in one that fails here is used.
    pub fn parse(bytes: &[u8]) -> Result<Index, NoList> {
        let text = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes);
        let damaged = || NoList::Failed("The list of mods on GitHub is damaged.".into());
        let value: Value = serde_json::from_slice(text).map_err(|_| damaged())?;
        if value.get("schema").and_then(Value::as_u64) != Some(1) {
            return Err(NoList::Failed("The list of mods needs a newer app.".into()));
        }
        let index: Index = serde_json::from_value(value).map_err(|_| damaged())?;
        let mut seen = HashSet::new();
        let mut total = 0u64;
        for f in &index.files {
            total = total.saturating_add(f.size);
            let blob = |b: &Blob| b.size <= TOTAL_LIMIT && is_hex(&b.sha256, 64);
            let good = safe_path(&f.path)
                && seen.insert(f.path.to_ascii_lowercase())
                && f.size <= TOTAL_LIMIT
                && is_hex(&f.sha256, 64)
                && f.gz.as_ref().is_none_or(blob)
                && f.tree
                    .as_ref()
                    .is_none_or(|t| t.size < f.size && is_hex(&t.sha256, 64) && blob(&t.gz));
            if !good {
                return Err(damaged());
            }
        }
        let version = !index.pack.is_empty()
            && index.pack.len() <= 40
            && index.pack.bytes().all(|b| b.is_ascii_graphic());
        if index.serial == 0
            || !is_hex(&index.commit, 40)
            || total > TOTAL_LIMIT
            || !index.files.iter().any(|f| f.path == "manifest.json")
            || !version
        {
            return Err(damaged());
        }
        Ok(index)
    }

    fn name(&self) -> String {
        format!("{}-{}", self.serial, &self.commit[..8])
    }

    fn url(&self, path: &str) -> String {
        format!("{}{}/pack/{path}", update::REPO_RAW, self.commit)
    }
}

pub fn read_index(net: &dyn Downloader) -> Result<Index, NoList> {
    Index::parse(&update::get_list(net, INDEX_NAME, INDEX_LIMIT)?)
}

fn sets(store: &Store) -> PathBuf {
    store.dir.join("sets")
}

fn serial_of(name: &str) -> u64 {
    name.split('-').next().and_then(|n| n.parse().ok()).unwrap_or(0)
}

fn index_in(set: &Path) -> Option<Index> {
    Index::parse(&std::fs::read(set.join("index.json")).ok()?).ok()
}

pub(crate) fn has_size(path: &Path, size: u64) -> bool {
    path.metadata().is_ok_and(|m| m.is_file() && m.len() == size)
}

/// The list of a set that was completed and still has its files (names and sizes; hashes are checked before an
/// install).
fn complete(set: &Path) -> Option<Index> {
    if !set.join("done").is_file() {
        return None;
    }
    let index = index_in(set)?;
    let pack = set.join("pack");
    index
        .files
        .iter()
        .all(|f| has_size(&pack.join(&f.path), f.size))
        .then_some(index)
}

/// The set in use: its list and its folder. The pack folder is `pack` inside it.
pub fn current(store: &Store) -> Option<(Index, PathBuf)> {
    let dir = sets(store).join(store.memory().set?);
    complete(&dir).map(|i| (i, dir))
}

/// What the list on GitHub means for this PC.
pub enum Wanted {
    /// Nothing newer than the saved set, or an old list the CDN still serves.
    Nothing,
    NeedsApp(String),
    Get(Index),
}

pub fn wanted(store: &Store, net: &dyn Downloader, app: &str) -> Result<Wanted, NoList> {
    wanted_from(store, app, read_index(net)?)
}

/// [`wanted`] for a check for updates: see [`update::Look`].
pub fn wanted_latest(
    store: &Store,
    net: &dyn Downloader,
    app: &str,
    look: &mut update::Look<'_>,
) -> Result<Wanted, NoList> {
    wanted_from(store, app, look.read(net, INDEX_NAME, INDEX_LIMIT, Index::parse)?)
}

fn wanted_from(store: &Store, app: &str, index: Index) -> Result<Wanted, NoList> {
    let have = current(store).map(|(i, _)| i.serial);
    let stale = match have {
        Some(serial) => index.serial <= serial,
        // the saved set is damaged: the same list repairs it, an older one does not
        None => store.memory().set.is_some_and(|s| index.serial < serial_of(&s)),
    };
    if stale {
        return Ok(Wanted::Nothing);
    }
    if let Some(min) = &index.min_app
        && update::newer_app(min, app)
    {
        return Ok(Wanted::NeedsApp(format!(
            "New mods need app {min} or newer. The mods on this PC stay."
        )));
    }
    Ok(Wanted::Get(index))
}

/// Why a set was not completed.
#[derive(Debug, Clone)]
pub struct Failure {
    /// No server answered.
    pub offline: bool,
    /// It could not be saved on this PC.
    pub disk: bool,
    pub why: String,
}

impl Failure {
    fn new(why: impl Into<String>) -> Failure {
        Failure {
            offline: false,
            disk: false,
            why: why.into(),
        }
    }
    fn disk(e: std::io::Error) -> Failure {
        Failure {
            disk: true,
            ..Failure::new(format!("It could not be saved: {e}."))
        }
    }
}

/// How far a set is.
pub enum Progress {
    Getting {
        share: f64,
        /// The bytes there are to download.
        size: u64,
        /// Mods of which a file is still missing.
        pending: Vec<String>,
        view: bool,
    },
    /// view\pack can be read now.
    View(PathBuf),
}

pub(crate) fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn hash_file(path: &Path) -> Option<(u64, String)> {
    let mut file = std::fs::File::open(path).ok()?;
    let mut sha = Sha256::new();
    let mut size = 0u64;
    let mut buffer = vec![0u8; 1 << 16];
    loop {
        let n = file.read(&mut buffer).ok()?;
        if n == 0 {
            return Some((size, hex(&sha.finalize())));
        }
        size += n as u64;
        sha.update(&buffer[..n]);
    }
}

pub(crate) fn matches(path: &Path, size: u64, sha256: &str) -> bool {
    has_size(path, size) && hash_file(path).is_some_and(|(_, s)| s.eq_ignore_ascii_case(sha256))
}

/// The temporary name a file has until it is checked.
fn part(target: &Path) -> PathBuf {
    let mut name = target.file_name().unwrap_or_default().to_os_string();
    name.push(format!(".{}.part", std::process::id()));
    target.with_file_name(name)
}

/// Gives `target` these bytes, all or nothing.
pub(crate) fn put(target: &Path, bytes: &[u8]) -> Result<(), Failure> {
    if let Some(dir) = target.parent() {
        std::fs::create_dir_all(dir).map_err(Failure::disk)?;
    }
    let new = part(target);
    std::fs::write(&new, bytes)
        .and_then(|()| std::fs::rename(&new, target))
        .map_err(Failure::disk)
}

/// Copies a file that is already on this PC, if it is still what the list names.
fn reuse(from: &Path, target: &Path, size: u64, sha256: &str) -> bool {
    let Some(dir) = target.parent() else { return false };
    let new = part(target);
    let done = std::fs::create_dir_all(dir).is_ok()
        && std::fs::copy(from, &new).is_ok()
        && matches(&new, size, sha256)
        && std::fs::rename(&new, target).is_ok();
    if !done {
        let _ = std::fs::remove_file(&new);
    }
    done
}

fn walk(dir: &Path, out: &mut Vec<PathBuf>, depth: u32) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        match entry.file_type() {
            Ok(t) if t.is_dir() && depth < 8 => walk(&entry.path(), out, depth + 1),
            Ok(t) if t.is_file() => out.push(entry.path()),
            _ => {}
        }
    }
}

/// Files already on this PC by the SHA256 they should have: those of other sets, and what 7.0.0-beta.3 unpacked to
/// pack\.
fn on_disk(store: &Store, not: &Path, wanted: &HashMap<String, u64>) -> HashMap<String, PathBuf> {
    let mut found = HashMap::new();
    for entry in std::fs::read_dir(sets(store)).into_iter().flatten().flatten() {
        let set = entry.path();
        if set == not {
            continue;
        }
        for f in index_in(&set).map(|i| i.files).unwrap_or_default() {
            let path = set.join("pack").join(&f.path);
            if wanted.contains_key(&f.sha256) && has_size(&path, f.size) {
                found.insert(f.sha256, path);
            }
        }
    }
    if found.len() < wanted.len() {
        let mut old = Vec::new();
        walk(&store.dir.join("pack"), &mut old, 0);
        let sizes: HashSet<u64> = wanted.values().copied().collect();
        for path in old {
            if !path.metadata().is_ok_and(|m| sizes.contains(&m.len())) {
                continue;
            }
            if let Some((_, sha)) = hash_file(&path) {
                found.entry(sha).or_insert(path);
            }
        }
    }
    found
}

/// Every file a mod is made of, as paths under pack\.
fn mod_files(m: &ModEntry) -> Vec<String> {
    let mut out = vec![format!("addons/{}", m.file)];
    for key in ["flashVariants", "widthVariants", "variants", "choiceVariants"] {
        if let Some(map) = prop(&m.raw, key).and_then(Value::as_object) {
            out.extend(map.values().map(|v| str_of(Some(v))));
        }
    }
    out.push(str_of(prop(&m.raw, "groundSnow")));
    out.retain(|p| !p.is_empty());
    out.into_iter().map(|p| p.replace('\\', "/")).collect()
}

fn pending(pack: &Path, index: &Index, missing: &HashSet<&str>) -> Vec<String> {
    if missing.contains("manifest.json") {
        return Vec::new();
    }
    let Some(manifest) =
        ps::read_text(&pack.join("manifest.json")).and_then(|t| serde_json::from_str::<Value>(&t).ok())
    else {
        return Vec::new();
    };
    let listed: HashSet<&str> = index.files.iter().map(|f| f.path.as_str()).collect();
    ModEntry::all(&manifest)
        .iter()
        .filter(|m| {
            mod_files(m)
                .iter()
                .any(|p| missing.contains(p.as_str()) && listed.contains(p.as_str()))
        })
        .map(|m| m.name.clone())
        .collect()
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    File,
    Tree,
}

#[derive(Clone, Copy)]
struct Job {
    at: usize,
    kind: Kind,
    /// Needed before the view can be read.
    early: bool,
}

enum Message {
    Bytes(i64),
    Done(Job),
    Failed(Failure),
}

/// Reads through, counting and hashing what passes.
struct Seen<R> {
    inner: R,
    sha: Sha256,
    size: u64,
    limit: u64,
    broken: bool,
}

impl<R: Read> Read for Seen<R> {
    fn read(&mut self, buffer: &mut [u8]) -> std::io::Result<usize> {
        let n = self.inner.read(buffer).inspect_err(|_| self.broken = true)?;
        self.size += n as u64;
        if self.size > self.limit {
            return Err(std::io::Error::other("longer than listed"));
        }
        self.sha.update(&buffer[..n]);
        Ok(n)
    }
}

/// One download, checked (the stored form and the unpacked one) before it gets its name. `count` is told the bytes
/// as they come.
#[allow(clippy::too_many_arguments)]
pub(crate) fn download_once(
    net: &dyn Downloader,
    url: &str,
    gz: Option<&Blob>,
    size: u64,
    sha256: &str,
    target: &Path,
    stop: &AtomicBool,
    count: &mut dyn FnMut(u64),
) -> Result<(), (Failure, bool)> {
    let damaged = || {
        (
            Failure::new("A download was damaged, so it was thrown away."),
            true,
        )
    };
    let cut = || (Failure::new("A download was cut off."), true);
    let response = net.get(url, 0).map_err(|e| {
        if e.contains("returned an error") {
            let again = !e.contains("(404)");
            (Failure::new(format!("A file was not given. {e}")), again)
        } else {
            let offline = Failure {
                offline: true,
                ..Failure::new("No connection to GitHub.")
            };
            (offline, true)
        }
    })?;
    let mut raw = Seen {
        inner: response.body,
        sha: Sha256::new(),
        size: 0,
        limit: gz.map_or(size, |g| g.size),
        broken: false,
    };
    if let Some(dir) = target.parent() {
        std::fs::create_dir_all(dir).map_err(|e| (Failure::disk(e), false))?;
    }
    let new = part(target);
    let mut file = std::fs::File::create(&new).map_err(|e| (Failure::disk(e), false))?;
    let result = (|| {
        let mut sha = Sha256::new();
        let mut got = 0u64;
        let mut told = 0u64;
        let mut buffer = vec![0u8; 1 << 16];
        {
            let mut source: Box<dyn Read + '_> = match gz {
                Some(_) => Box::new(GzDecoder::new(&mut raw)),
                None => Box::new(&mut raw),
            };
            loop {
                if stop.load(Ordering::Relaxed) {
                    return Err((Failure::new("Stopped."), false));
                }
                let read = source.read(&mut buffer);
                let n = match read {
                    Ok(n) => n,
                    Err(_) => {
                        drop(source);
                        return Err(if raw.broken { cut() } else { damaged() });
                    }
                };
                if n == 0 {
                    break;
                }
                got += n as u64;
                if got > size {
                    return Err(damaged());
                }
                sha.update(&buffer[..n]);
                file.write_all(&buffer[..n])
                    .map_err(|e| (Failure::disk(e), false))?;
                // bytes of the download, not of the unpacked file
                let now = match gz {
                    Some(g) => (g.size as u128 * got as u128 / size.max(1) as u128) as u64,
                    None => got,
                };
                count(now - told);
                told = now;
            }
        }
        // whatever follows the gzip data counts too
        std::io::copy(&mut raw, &mut std::io::sink()).map_err(|_| cut())?;
        if got != size || !hex(&sha.finalize()).eq_ignore_ascii_case(sha256) {
            return Err(damaged());
        }
        if let Some(g) = gz
            && (raw.size != g.size || !hex(&raw.sha.clone().finalize()).eq_ignore_ascii_case(&g.sha256))
        {
            return Err(damaged());
        }
        file.sync_all().map_err(|e| (Failure::disk(e), false))
    })();
    drop(file);
    let result = result.and_then(|()| std::fs::rename(&new, target).map_err(|e| (Failure::disk(e), false)));
    if result.is_err() {
        let _ = std::fs::remove_file(&new);
    }
    result
}

struct Work<'a> {
    net: &'a (dyn Downloader + Sync),
    index: &'a Index,
    set: &'a Path,
    queue: Mutex<VecDeque<Job>>,
    stop: AtomicBool,
    /// Held back before each big file, for trying out the window.
    delay: Duration,
}

impl Work<'_> {
    fn run(&self, tell: mpsc::Sender<Message>) {
        loop {
            if self.stop.load(Ordering::Relaxed) {
                return;
            }
            let next = self.queue.lock().unwrap_or_else(|p| p.into_inner()).pop_front();
            let Some(job) = next else { return };
            if !job.early {
                std::thread::sleep(self.delay);
            }
            match self.get(job, &tell) {
                Ok(()) => {
                    let _ = tell.send(Message::Done(job));
                }
                Err(e) => {
                    // the others stop; the first reason is the one that counts
                    if !self.stop.swap(true, Ordering::SeqCst) {
                        let _ = tell.send(Message::Failed(e));
                    }
                    return;
                }
            }
        }
    }

    fn get(&self, job: Job, tell: &mpsc::Sender<Message>) -> Result<(), Failure> {
        let f = &self.index.files[job.at];
        let (url, gz, size, sha, target) = match (job.kind, &f.tree) {
            (Kind::Tree, Some(t)) => (
                format!("{}.tree.gz", self.index.url(&f.path)),
                Some(&t.gz),
                t.size,
                &t.sha256,
                self.set.join("trees").join(&f.path),
            ),
            _ => (
                match f.gz {
                    Some(_) => format!("{}.gz", self.index.url(&f.path)),
                    None => self.index.url(&f.path),
                },
                f.gz.as_ref(),
                f.size,
                &f.sha256,
                self.set.join("pack").join(&f.path),
            ),
        };
        let mut tries = 0;
        loop {
            tries += 1;
            let mut counted = 0u64;
            let result = download_once(self.net, &url, gz, size, sha, &target, &self.stop, &mut |n| {
                counted += n;
                let _ = tell.send(Message::Bytes(n as i64));
            });
            let Err((failure, again)) = result else {
                return Ok(());
            };
            let _ = tell.send(Message::Bytes(-(counted as i64)));
            if !again || tries >= TRIES || self.stop.load(Ordering::Relaxed) {
                return Err(failure);
            }
            self.net.pause(Duration::from_secs(u64::from(tries)));
        }
    }
}

/// Builds view\ from what is there.
fn make_view(set: &Path, index: &Index) -> Result<PathBuf, Failure> {
    let view = set.join("view");
    let _ = std::fs::remove_dir_all(&view);
    let pack = view.join("pack");
    for f in &index.files {
        let full = set.join("pack").join(&f.path);
        let target = pack.join(&f.path);
        if let Some(dir) = target.parent() {
            std::fs::create_dir_all(dir).map_err(Failure::disk)?;
        }
        match &f.tree {
            None => {
                if std::fs::hard_link(&full, &target).is_err() {
                    std::fs::copy(&full, &target).map_err(Failure::disk)?;
                }
            }
            Some(tree) => {
                // the head as downloaded, or cut from the file when that is already here
                let mut head = Vec::new();
                let from = [set.join("trees").join(&f.path), full]
                    .into_iter()
                    .find(|p| p.is_file())
                    .ok_or_else(|| Failure::new(format!("The head of {} is missing.", f.path)))?;
                std::fs::File::open(from)
                    .and_then(|file| file.take(tree.size).read_to_end(&mut head))
                    .map_err(Failure::disk)?;
                if !hex(&Sha256::digest(&head)).eq_ignore_ascii_case(&tree.sha256) {
                    return Err(Failure::new("A download was damaged, so it was thrown away."));
                }
                put(&target, &head)?;
            }
        }
    }
    // the same serial as the set it stands in for
    let text = serde_json::to_vec(index).map_err(|e| Failure::new(e.to_string()))?;
    put(&view.join("index.json"), &text)?;
    Ok(pack)
}

/// One set is filled at a time.
static FILLING: Mutex<()> = Mutex::new(());

/// Makes the set of `index` complete and gives its folder. Files that are already there, or elsewhere on this PC,
/// are not downloaded again. The set is not taken into use: see `use_set`.
pub fn download(
    store: &Store,
    net: &(dyn Downloader + Sync),
    index: &Index,
    delay: Duration,
    on: &mut dyn FnMut(Progress),
) -> Result<PathBuf, Failure> {
    let _turn = FILLING.lock().unwrap_or_else(|p| p.into_inner());
    let set = sets(store).join(index.name());
    if complete(&set).is_some_and(|i| i == *index) && verify_files(&set, index).is_empty() {
        return Ok(set);
    }
    let pack = set.join("pack");
    std::fs::create_dir_all(&pack).map_err(Failure::disk)?;
    let _ = std::fs::remove_file(set.join("done"));
    let text = serde_json::to_vec_pretty(index).map_err(|e| Failure::new(e.to_string()))?;
    put(&set.join("index.json"), &text)?;
    let mut left = Vec::new();
    walk(&set, &mut left, 0);
    for path in left {
        if path.extension().is_some_and(|e| e == "part") {
            let _ = std::fs::remove_file(path);
        }
    }

    // what is here already, or elsewhere on this PC
    let mut need: Vec<usize> = (0..index.files.len())
        .filter(|&i| {
            let f = &index.files[i];
            !matches(&pack.join(&f.path), f.size, &f.sha256)
        })
        .collect();
    if !need.is_empty() {
        let wanted = need
            .iter()
            .map(|&i| (index.files[i].sha256.to_ascii_lowercase(), index.files[i].size))
            .collect();
        let have = on_disk(store, &set, &wanted);
        need.retain(|&i| {
            let f = &index.files[i];
            !have
                .get(&f.sha256.to_ascii_lowercase())
                .is_some_and(|from| reuse(from, &pack.join(&f.path), f.size, &f.sha256))
        });
    }

    // configs, then the small files and the heads of the big ones, then the big ones, smallest first
    let mut jobs: Vec<(u8, u64, Job)> = Vec::new();
    for &at in &need {
        let f = &index.files[at];
        let vpk = f.path.to_ascii_lowercase().ends_with(".vpk");
        let early = f.tree.is_none();
        let group = match (vpk, early) {
            (false, true) => 0,
            (true, true) => 1,
            (_, false) => 3,
        };
        jobs.push((
            group,
            f.size,
            Job {
                at,
                kind: Kind::File,
                early,
            },
        ));
        if let Some(t) = &f.tree {
            let head = set.join("trees").join(&f.path);
            if !matches(&head, t.size, &t.sha256) {
                jobs.push((
                    2,
                    t.size,
                    Job {
                        at,
                        kind: Kind::Tree,
                        early: true,
                    },
                ));
            }
        }
    }
    jobs.sort_by_key(|j| (j.0, j.1));
    let weight = |job: &Job| {
        let f = &index.files[job.at];
        match (job.kind, &f.tree) {
            (Kind::Tree, Some(t)) => t.gz.size,
            _ => f.gz.as_ref().map_or(f.size, |g| g.size),
        }
    };
    let size: u64 = jobs.iter().map(|j| weight(&j.2)).sum();
    let total = size.max(1);

    let mut missing: HashSet<&str> = need.iter().map(|&i| index.files[i].path.as_str()).collect();
    let mut early = jobs.iter().filter(|j| j.2.early).count();
    let mut waiting = pending(&pack, index, &missing);
    let mut view = false;
    let mut got = 0i64;
    let mut told = u64::MAX;

    let work = Work {
        net,
        index,
        set: &set,
        queue: Mutex::new(jobs.iter().map(|j| j.2).collect()),
        stop: AtomicBool::new(false),
        delay,
    };
    std::thread::scope(|scope| -> Result<(), Failure> {
        let (tell, hear) = mpsc::channel();
        for _ in 0..JOBS.min(jobs.len()) {
            let (tell, work) = (tell.clone(), &work);
            scope.spawn(move || work.run(tell));
        }
        drop(tell);
        let mut failed = None;
        loop {
            if !view && early == 0 && failed.is_none() {
                match make_view(&set, index) {
                    Ok(dir) => {
                        view = true;
                        on(Progress::View(dir));
                        told = u64::MAX;
                    }
                    Err(e) => {
                        work.stop.store(true, Ordering::SeqCst);
                        failed = Some(e);
                    }
                }
            }
            let share = (got.max(0) as f64 / total as f64).min(1.0);
            let percent = (share * 100.0) as u64;
            if percent != told && failed.is_none() {
                told = percent;
                on(Progress::Getting {
                    share,
                    size,
                    pending: waiting.clone(),
                    view,
                });
            }
            match hear.recv() {
                Ok(Message::Bytes(n)) => got += n,
                Ok(Message::Done(job)) => {
                    early -= usize::from(job.early);
                    if job.kind == Kind::File {
                        missing.remove(index.files[job.at].path.as_str());
                        let now = pending(&pack, index, &missing);
                        if now != waiting {
                            waiting = now;
                            told = u64::MAX;
                        }
                    }
                }
                Ok(Message::Failed(e)) => failed = Some(e),
                Err(_) => break,
            }
        }
        failed.map_or(Ok(()), Err)
    })?;

    if let Some(f) = index
        .files
        .iter()
        .find(|f| !has_size(&pack.join(&f.path), f.size))
    {
        return Err(Failure::new(format!("{} is missing.", f.path)));
    }
    // a pack the app cannot read would leave it with nothing to show
    Pack::load(&pack).map_err(|e| Failure::new(format!("The new mods could not be read. {e}")))?;
    put(&set.join("done"), b"")?;
    Ok(set)
}

/// Takes a completed set into use: from now on the app starts with it.
pub fn use_set(store: &Store, set: &Path) -> Result<(), String> {
    let name = set
        .file_name()
        .ok_or("The set has no name.")?
        .to_string_lossy()
        .into_owned();
    store.change(|m| m.set = Some(name))
}

/// What the page is told while the mods are first fetched.
#[derive(Serialize, Debug, Clone, PartialEq)]
#[serde(tag = "state", rename_all = "camelCase")]
pub enum Fetch {
    Getting {
        share: f64,
        size: u64,
        pending: Vec<String>,
        view: bool,
    },
    /// The window can be read from the view now.
    View,
    /// The set is complete and in use.
    Ready,
    Offline,
    Failed {
        why: String,
    },
    NeedsApp {
        why: String,
    },
}

/// Gets the newest set and takes it into use: for a PC that has none, or whose set is damaged. With a set that works,
/// every way this can go wrong ends in Ready: that set stays. `on` gets the view's or the set's pack folder with
/// View and Ready.
pub fn run(
    store: &Store,
    net: &(dyn Downloader + Sync),
    app: &str,
    delay: Duration,
    on: &mut dyn FnMut(Fetch, Option<PathBuf>),
) {
    let kept = |otherwise: Fetch, on: &mut dyn FnMut(Fetch, Option<PathBuf>)| match current(store) {
        Some((_, set)) => on(Fetch::Ready, Some(set.join("pack"))),
        None => on(otherwise, None),
    };
    let failed = |why: &str| Fetch::Failed { why: why.into() };
    let index = match wanted(store, net, app) {
        Ok(Wanted::Get(index)) => index,
        Ok(Wanted::Nothing) => {
            return kept(
                failed("GitHub gave an old list of mods. Try again in a few minutes."),
                on,
            );
        }
        Ok(Wanted::NeedsApp(why)) => return kept(Fetch::NeedsApp { why }, on),
        Err(NoList::Offline) => return kept(Fetch::Offline, on),
        Err(NoList::Missing) => return kept(failed("The mods are not published on GitHub yet."), on),
        Err(NoList::Failed(why)) => return kept(Fetch::Failed { why }, on),
    };
    let done = download(store, net, &index, delay, &mut |p| match p {
        Progress::Getting {
            share,
            size,
            pending,
            view,
        } => on(
            Fetch::Getting {
                share,
                size,
                pending,
                view,
            },
            None,
        ),
        Progress::View(dir) => on(Fetch::View, Some(dir)),
    });
    match done.and_then(|set| use_set(store, &set).map(|()| set).map_err(Failure::new)) {
        Ok(set) => on(Fetch::Ready, Some(set.join("pack"))),
        Err(f) if f.offline => kept(Fetch::Offline, on),
        Err(f) => kept(Fetch::Failed { why: f.why }, on),
    }
}

fn verify_files<'a>(set: &Path, index: &'a Index) -> Vec<&'a FileEntry> {
    let pack = set.join("pack");
    let whole = by_side(&index.files, |f| matches(&pack.join(&f.path), f.size, &f.sha256));
    let files = index.files.iter().zip(whole);
    files.filter(|(_, whole)| !whole).map(|(f, _)| f).collect()
}

/// Why a pack folder must not be installed from.
#[derive(Debug, PartialEq)]
pub enum NotReady {
    /// It is a view, or its set is not complete.
    Downloading,
    /// A file changed on disk. It was thrown away, and the next fetch gets it again.
    Damaged,
}

/// Looked at before every install: every file of a set has the size and SHA256 its list names. A pack folder that
/// is not part of the store (--pack, a development folder) is not judged.
pub fn check_for_install(pack: &Path) -> Result<(), NotReady> {
    let name = |p: Option<&Path>| {
        p.and_then(Path::file_name)
            .map(|n| n.to_string_lossy().into_owned())
    };
    let Some(set) = pack.parent() else { return Ok(()) };
    if name(Some(set)).as_deref() == Some("view")
        && name(set.parent().and_then(Path::parent)).as_deref() == Some("sets")
    {
        return Err(NotReady::Downloading);
    }
    if name(set.parent()).as_deref() != Some("sets") || !set.join("index.json").is_file() {
        return Ok(());
    }
    if !set.join("done").is_file() {
        return Err(NotReady::Downloading);
    }
    let Some(index) = index_in(set) else {
        let _ = std::fs::remove_file(set.join("done"));
        return Err(NotReady::Damaged);
    };
    let bad = verify_files(set, &index);
    if bad.is_empty() {
        return Ok(());
    }
    let _ = std::fs::remove_file(set.join("done"));
    for f in bad {
        let _ = std::fs::remove_file(set.join("pack").join(&f.path));
    }
    Err(NotReady::Damaged)
}

/// Removes the sets that an intact newer one replaced, and what 7.0.0-beta.3 unpacked. Keeps the set `in_use` is in.
/// Call only while no install runs.
pub fn tidy(store: &Store, in_use: Option<&Path>) {
    let Ok(_turn) = FILLING.try_lock() else { return };
    let Some((index, kept)) = current(store) else {
        return;
    };
    let _ = std::fs::remove_dir_all(store.dir.join("pack"));
    for entry in std::fs::read_dir(sets(store)).into_iter().flatten().flatten() {
        let set = entry.path();
        // a newer one is a download that is still to be finished
        let newer = serial_of(&entry.file_name().to_string_lossy()) > index.serial;
        if set != kept && !newer && !in_use.is_some_and(|u| u.starts_with(&set)) {
            let _ = std::fs::remove_dir_all(&set);
        }
    }
    if !in_use.is_some_and(|u| u.starts_with(kept.join("view"))) {
        let _ = std::fs::remove_dir_all(kept.join("view"));
    }
    let _ = std::fs::remove_dir_all(kept.join("trees"));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_paths_that_stay_inside_the_pack_pass() {
        for good in [
            "manifest.json",
            "addons/pak01_dir.vpk",
            "maps/sol_vibrant.vpk",
            "a/b-c.d_e.cfg",
        ] {
            assert!(safe_path(good), "{good}");
        }
        for bad in [
            "",
            "/manifest.json",
            "../x.txt",
            "a/../x.txt",
            "a//x.txt",
            "a\\x.txt",
            "c:x.txt",
            "x.exe",
            "x",
            "a/x.txt.",
            "nul.txt",
            "a/com1.vpk",
            "a b.txt",
            "a/%2e%2e/x.txt",
        ] {
            assert!(!safe_path(bad), "{bad}");
        }
    }
}
