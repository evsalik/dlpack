//! The pictures of the settings, from GitHub: what a choice looks like in the game. previews.json on main lists them
//! with their size and SHA256, and they come from the commit it names. It is a list of its own, because every app up
//! to 1.3 calls mods.json damaged once it names a picture.
//!
//! They lie in previews\ under their SHA256, so two choices that look the same share one file. A pass fetches what is
//! missing in the background; the list is saved last, so a saved list means that everything in it was here. Nothing
//! about it is ever said to the player: without its pictures a row is as it always was, and the next start tries
//! again.
//!
//! Only files and lists are handled here: no picture stays in memory, and nothing here knows how the window draws.
use crate::fetch::{self, download_once, has_size, is_hex, matches};
use crate::update::{self, NoList, Store, Update};
use dlpack_core::download::Downloader;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard, TryLockError};
use std::time::Duration;

pub const LIST_NAME: &str = "previews.json";
const LIST_LIMIT: u64 = 256 * 1024;
/// What a list may name: this many pictures, of this many bytes each and in all (1 KB is 1000 bytes here).
pub const MOST_FILES: usize = 200;
pub const MOST_BYTES: u64 = 400_000;
pub const MOST_IN_ALL: u64 = 20_000_000;

/// One picture as the list names it.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct Entry {
    /// "<row>/<choice>.webp", as in "light/brighter.webp" or "fov/1.78.webp".
    pub path: String,
    pub size: u64,
    /// In small letters.
    pub sha256: String,
}

impl Entry {
    /// None: not a path the list may hold.
    fn parts(path: &str) -> Option<(&str, &str)> {
        let small = |b: u8| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-';
        let (row, file) = path.split_once('/')?;
        let choice = file.strip_suffix(".webp")?;
        let good = !row.is_empty()
            && !choice.is_empty()
            && !path.contains("..")
            && row.bytes().all(small)
            && choice.bytes().all(|b| small(b) || b == b'.');
        good.then_some((row, choice))
    }

    pub fn row(&self) -> &str {
        Entry::parts(&self.path).unwrap_or_default().0
    }

    pub fn choice(&self) -> &str {
        Entry::parts(&self.path).unwrap_or_default().1
    }
}

/// previews.json. What else it says (the build and the mods a picture was taken with) is for the publishing tool.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct List {
    pub schema: u64,
    /// Goes up with every change, apart from the one of mods.json. A list that is not higher than the saved one is
    /// ignored.
    pub serial: u64,
    /// The commit the pictures are in.
    pub commit: String,
    /// None at all takes every picture off.
    pub files: Vec<Entry>,
    /// The names of the places of a row that is shown in more than one: two or three. The first place's pictures
    /// are in the row's own folder, the others' in "<row>--2" and up.
    #[serde(
        default,
        deserialize_with = "place_names",
        skip_serializing_if = "BTreeMap::is_empty"
    )]
    pub places: Places,
    /// All the names of a row that has over three places, up to six. `places` holds its first three, which is what
    /// an app up to 2.7 shows: it reads past this key.
    #[serde(
        default,
        deserialize_with = "more_names",
        skip_serializing_if = "BTreeMap::is_empty"
    )]
    pub more: Places,
    /// Where the line of a row's picture starts, in percent from the left, by folder. A folder that is not named
    /// starts in the middle.
    #[serde(
        default,
        deserialize_with = "line_starts",
        skip_serializing_if = "BTreeMap::is_empty"
    )]
    pub line: Lines,
}

/// The starts of the line, by folder.
pub type Lines = BTreeMap<String, u8>;

/// No line starts nearer to an edge than this.
const NEAREST: std::ops::RangeInclusive<u64> = 10..=90;

/// A start that can't be used doesn't refuse the list: that folder's line starts in the middle. So does every one
/// when the whole key is not what it should be.
fn line_starts<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Lines, D::Error> {
    let value = Value::deserialize(d)?;
    let folders = value.as_object().into_iter().flatten();
    Ok(folders
        .filter_map(|(folder, at)| {
            let at = at.as_u64().filter(|at| NEAREST.contains(at))?;
            Some((folder.clone(), at as u8))
        })
        .collect())
}

/// The names of the places, by row.
pub type Places = BTreeMap<String, Vec<String>>;

/// No name is longer, in letters.
const LONGEST_NAME: usize = 20;

/// Names that can't be shown don't refuse the list: their row has one place. So does every row when the whole key
/// is not what it should be.
fn place_names<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Places, D::Error> {
    names_of(d, 2..=3)
}

/// The same rule for the rows of over three: one that can't be shown keeps the three it has in `places`.
fn more_names<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Places, D::Error> {
    names_of(d, 4..=6)
}

fn names_of<'de, D: serde::Deserializer<'de>>(
    d: D,
    count: std::ops::RangeInclusive<usize>,
) -> Result<Places, D::Error> {
    let value = Value::deserialize(d)?;
    let rows = value.as_object().into_iter().flatten();
    Ok(rows
        .filter_map(|(row, names)| Some((row.clone(), good_names(names, &count)?)))
        .collect())
}

fn good_names(names: &Value, count: &std::ops::RangeInclusive<usize>) -> Option<Vec<String>> {
    let names = names.as_array().filter(|n| count.contains(&n.len()))?;
    let mut out: Vec<String> = Vec::new();
    for name in names {
        let name = name.as_str()?;
        let good = !name.trim().is_empty()
            && name.chars().count() <= LONGEST_NAME
            && !name.chars().any(char::is_control)
            && !out.iter().any(|n| n == name);
        if !good {
            return None;
        }
        out.push(name.to_string());
    }
    Some(out)
}

impl List {
    /// Reads and checks a list. Nothing in one that fails here is used. A row or a choice this app does not know is
    /// no mistake: a later pack may bring it.
    pub fn parse(bytes: &[u8]) -> Result<List, NoList> {
        let damaged = || NoList::Failed("The list of pictures on GitHub is damaged.".into());
        // a longer one never arrives whole
        if bytes.len() as u64 > LIST_LIMIT {
            return Err(damaged());
        }
        let text = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes);
        let value: Value = serde_json::from_slice(text).map_err(|_| damaged())?;
        if value.get("schema").and_then(Value::as_u64) != Some(1) {
            return Err(NoList::Failed("The list of pictures needs a newer app.".into()));
        }
        let mut list: List = serde_json::from_value(value).map_err(|_| damaged())?;
        let mut seen = HashSet::new();
        let mut total = 0u64;
        for f in &mut list.files {
            total = total.saturating_add(f.size);
            let good = Entry::parts(&f.path).is_some()
                && seen.insert(f.path.clone())
                && (1..=MOST_BYTES).contains(&f.size)
                && is_hex(&f.sha256, 64);
            if !good {
                return Err(damaged());
            }
            // it is a file name here, and compared as text
            f.sha256.make_ascii_lowercase();
        }
        if list.serial == 0
            || !is_hex(&list.commit, 40)
            || list.files.len() > MOST_FILES
            || total > MOST_IN_ALL
        {
            return Err(damaged());
        }
        Ok(list)
    }

    /// Whether this list takes the place of `old`: its number is higher. The same number does when `old` lacks
    /// something this one has: an app up to 2.2 saves a list without the names of places, one up to 2.3 without
    /// the starts of the line, and one up to 2.7 without the places past the third.
    fn replaces(&self, old: &List) -> bool {
        let lacks = old.places.is_empty() && !self.places.is_empty()
            || old.more.is_empty() && !self.more.is_empty()
            || old.line.is_empty() && !self.line.is_empty();
        self.serial > old.serial || self.serial == old.serial && lacks
    }

    fn row(&self, row: &str) -> Vec<&Entry> {
        self.files.iter().filter(|f| f.row() == row).collect()
    }

    fn url(&self, f: &Entry) -> String {
        format!("{}{}/previews/{}", update::REPO_RAW, self.commit, f.path)
    }
}

/// The rows that have pictures, and for which choices. A row is in it only when every picture the list names for it
/// is on this PC. Rows and choices may be unknown to the app.
///
/// Whether a row gets its eye is not decided here but in the model: it needs the picture of the plain game's value
/// (a switch: of "off") and of one more choice; for the field of view "3" alone is enough.
#[derive(Serialize, Debug, Clone, PartialEq, Eq, Default)]
pub struct Pictures(pub BTreeMap<String, BTreeSet<String>>);

impl Pictures {
    pub fn has(&self, row: &str, choice: &str) -> bool {
        self.0.get(row).is_some_and(|choices| choices.contains(choice))
    }
}

/// How a pass ended: for tests and the log, never for the player.
#[derive(Debug, Clone, PartialEq)]
pub enum Outcome {
    /// Everything the newest list names is here, and that list is saved.
    Complete,
    /// Some pictures did not come. The first reason.
    NotComplete(String),
    /// GitHub gave no list that can be used. What the saved one names was repaired.
    NoList(String),
    Offline,
    /// Something could not be saved on this PC.
    Disk(String),
    /// `stop` was set, or the folder was removed.
    Stopped,
    /// Another pass is running. This one did nothing.
    Busy,
}

/// Whether a pass may follow the check for updates that ended with `last`. Not when a new app is waiting (it gets the
/// pictures after the restart), not without a connection, and not before the check has ended.
pub fn may_follow(last: &Update) -> bool {
    matches!(last.state, "current" | "pack" | "failed" | "closed")
}

/// Which file each choice of a row that can be shown has. Two of these differ also when only the pictures changed.
/// With them the names of their places and where their lines start.
#[derive(Default, Clone, PartialEq)]
struct Shown {
    files: BTreeMap<String, Vec<Entry>>,
    places: Places,
    line: Lines,
}

fn pictures(shown: &Shown) -> Pictures {
    let choices = |files: &Vec<Entry>| files.iter().map(|f| f.choice().to_string()).collect();
    Pictures(
        shown
            .files
            .iter()
            .map(|(row, f)| (row.clone(), choices(f)))
            .collect(),
    )
}

/// What is known of the disk.
#[derive(Default)]
struct Held {
    saved: Option<List>,
    /// A newer list whose pictures are not all here yet.
    coming: Option<List>,
    /// The size of the file there is for a SHA256.
    sizes: HashMap<String, u64>,
}

impl Held {
    fn newest(&self) -> Option<&List> {
        self.coming.as_ref().or(self.saved.as_ref())
    }

    fn here(&self, f: &Entry) -> bool {
        self.sizes.get(&f.sha256) == Some(&f.size)
    }

    /// The pictures of a row, all from one list: from the newest, or from the saved one until the newest one's are
    /// all here. A row the newest list does not name has none.
    fn row(&self, row: &str) -> Option<Vec<&Entry>> {
        Some(self.source(row)?.1)
    }

    /// The same, with the list they are from.
    fn source(&self, row: &str) -> Option<(&List, Vec<&Entry>)> {
        if self.newest()?.row(row).is_empty() {
            return None;
        }
        [&self.coming, &self.saved]
            .into_iter()
            .flatten()
            .map(|list| (list, list.row(row)))
            .find(|(_, files)| !files.is_empty() && files.iter().all(|f| self.here(f)))
    }

    /// A further place of a row counts only from the list its first one is from, as the names are that list's.
    fn shown(&self) -> Shown {
        let rows: BTreeSet<&str> = self
            .newest()
            .into_iter()
            .flat_map(|l| l.files.iter().map(Entry::row))
            .collect();
        let mut shown = Shown::default();
        for row in rows {
            let Some((list, files)) = self.source(row) else {
                continue;
            };
            let first = row.split_once("--").map(|(first, _)| self.source(first));
            if first.is_some_and(|first| !first.is_some_and(|(of, _)| std::ptr::eq(of, list))) {
                continue;
            }
            // the longer list only where it begins with the three: else its names could stand over other pictures
            let three = list.places.get(row);
            let more = list
                .more
                .get(row)
                .filter(|more| three.is_some_and(|three| three.len() == 3 && more.starts_with(three)));
            if let Some(names) = more.or(three) {
                shown.places.insert(row.to_string(), names.clone());
            }
            if let Some(at) = list.line.get(row) {
                shown.line.insert(row.to_string(), *at);
            }
            shown
                .files
                .insert(row.to_string(), files.into_iter().cloned().collect());
        }
        shown
    }

    /// Looks again which files are here. By name and size: a picture is hashed when it is opened, not at every start.
    fn look(&mut self, dir: &Path) {
        self.sizes = [&self.coming, &self.saved]
            .into_iter()
            .flatten()
            .flat_map(|l| &l.files)
            .filter_map(|f| Some((f.sha256.clone(), size_of(&file(dir, f))?)))
            .collect();
    }
}

#[derive(Default)]
struct State {
    /// None until something is asked for: a start of the app that shows no picture reads nothing.
    held: Option<Held>,
    /// How often the folder was removed. A pass that began before the last time must not write any more.
    removals: u64,
}

fn file(dir: &Path, f: &Entry) -> PathBuf {
    dir.join(format!("{}.webp", f.sha256))
}

fn size_of(path: &Path) -> Option<u64> {
    path.metadata().ok().filter(|m| m.is_file()).map(|m| m.len())
}

/// The bytes of a picture, if they are what the list names.
fn whole(path: &Path, f: &Entry) -> Option<Vec<u8>> {
    if !has_size(path, f.size) {
        return None;
    }
    let mut bytes = Vec::with_capacity(f.size as usize + 1);
    let opened = std::fs::File::open(path).ok()?;
    opened.take(f.size + 1).read_to_end(&mut bytes).ok()?;
    (fetch::hex(&Sha256::digest(&bytes)) == f.sha256).then_some(bytes)
}

/// Deletes what a pass left half done, and with `keep` also the pictures that list does not name. Files the app did
/// not put there stay, and folders are not looked into.
fn tidy(dir: &Path, keep: Option<&List>) {
    let named: Option<HashSet<&str>> = keep.map(|l| l.files.iter().map(|f| f.sha256.as_str()).collect());
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        if !entry.file_type().is_ok_and(|t| t.is_file()) {
            continue;
        }
        let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
        let half = name.ends_with(".part") || name.ends_with(".new");
        let dropped = match (&named, name.strip_suffix(".webp")) {
            (Some(named), Some(sha)) => is_hex(sha, 64) && !named.contains(sha),
            _ => false,
        };
        if half || dropped {
            let _ = std::fs::remove_file(entry.path());
        }
    }
}

/// The pictures on this PC. One of these for the whole app: the window's thread asks it while a pass runs on another.
/// Making it reads nothing. No lock is held while something is downloaded or a picture is read, so nobody waits for
/// more than a look at the folder.
pub struct Previews {
    dir: PathBuf,
    state: Mutex<State>,
    /// Held by the pass that runs.
    turn: Mutex<()>,
}

impl Previews {
    pub fn new(store: &Store) -> Previews {
        Previews {
            dir: store.dir.join("previews"),
            state: Mutex::default(),
            turn: Mutex::default(),
        }
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|p| p.into_inner())
    }

    /// The saved list and which of its files are here. A damaged list is none: the next pass gets a new one and uses
    /// the files again.
    fn load(&self) -> Held {
        let mut bytes = Vec::new();
        let saved = std::fs::File::open(self.dir.join(LIST_NAME))
            .and_then(|f| f.take(LIST_LIMIT + 1).read_to_end(&mut bytes))
            .ok()
            .and_then(|_| List::parse(&bytes).ok());
        let mut held = Held {
            saved,
            ..Held::default()
        };
        held.look(&self.dir);
        held
    }

    fn held<T>(&self, work: impl FnOnce(&mut Held) -> T) -> T {
        work(self.state().held.get_or_insert_with(|| self.load()))
    }

    /// The rows that can show their pictures now.
    pub fn pictures(&self) -> Pictures {
        pictures(&self.held(|h| h.shown()))
    }

    /// The names of the places of the rows that can show their pictures. Which of a row's places are here is in
    /// [`Previews::pictures`], under their folders.
    pub fn places(&self) -> Places {
        self.held(|h| h.shown().places)
    }

    /// Where the lines of the rows that can show their pictures start, by folder.
    pub fn lines(&self) -> Lines {
        self.held(|h| h.shown().line)
    }

    /// The WebP of a choice, checked against its SHA256. None: there is none, or it was damaged. A damaged one is
    /// deleted, its rows are out of `pictures` from now on, and the next pass fetches it again.
    pub fn read(&self, row: &str, choice: &str) -> Option<Vec<u8>> {
        let find = |h: &Held| h.row(row)?.into_iter().find(|f| f.choice() == choice).cloned();
        // again only when a pass changed something in between
        for _ in 0..3 {
            let f = self.held(|h| find(h))?;
            let path = file(&self.dir, &f);
            if let Some(bytes) = whole(&path, &f) {
                return Some(bytes);
            }
            self.held(|h| {
                if find(h).as_ref() == Some(&f) && !matches(&path, f.size, &f.sha256) {
                    let _ = std::fs::remove_file(&path);
                    h.sizes.remove(&f.sha256);
                }
            });
        }
        None
    }

    /// One pass: reads the list, fetches what is missing one after another, saves the list and tidies. For a thread
    /// of its own. Calling it again costs one small request when nothing is new.
    ///
    /// `stop` ends it within one buffer, without half a file; the next pass goes on from there. `on` is told whenever
    /// the rows that can be shown change: all of them, and those whose pictures came or are other ones now. No lock
    /// is held meanwhile, so it may ask back.
    pub fn run(
        &self,
        net: &dyn Downloader,
        stop: &AtomicBool,
        on: &mut dyn FnMut(&Pictures, &[String]),
    ) -> Outcome {
        let _turn = match self.turn.try_lock() {
            Ok(turn) => turn,
            Err(TryLockError::Poisoned(p)) => p.into_inner(),
            Err(TryLockError::WouldBlock) => return Outcome::Busy,
        };
        if stop.load(Ordering::SeqCst) {
            return Outcome::Stopped;
        }
        let (removals, told) = {
            let mut state = self.state();
            let before = state.held.take().unwrap_or_default();
            let told = before.shown();
            // the disk is what counts, but a newer list stays known
            let mut held = self.load();
            let saved = held.saved.as_ref();
            held.coming = before.coming.filter(|l| saved.is_none_or(|s| l.replaces(s)));
            held.look(&self.dir);
            state.held = Some(held);
            (state.removals, told)
        };
        let mut pass = Pass {
            all: self,
            net,
            stop,
            removals,
            told,
            on,
        };
        let end = pass.go().unwrap_or_else(|end| end);
        // the folder was removed meanwhile: what this pass wrote since goes too
        let state = self.state();
        if state.removals != removals {
            let _ = std::fs::remove_dir_all(&self.dir);
            return Outcome::Stopped;
        }
        end
    }

    /// For "Remove everything": takes the folder away. It does not wait for a pass that runs: that one stops by
    /// itself and takes away what it still wrote. False: something could not be deleted.
    pub fn remove(&self) -> bool {
        // held all the while, so that no pass begins in a folder that is going away
        let mut state = self.state();
        state.removals += 1;
        state.held = Some(Held::default());
        let _ = std::fs::remove_dir_all(&self.dir);
        !self.dir.is_dir()
    }
}

/// Why a picture is not here.
enum Trouble {
    /// The others can still come.
    This(String),
    /// Nothing more will come now.
    All(Outcome),
}

struct Pass<'a> {
    all: &'a Previews,
    net: &'a dyn Downloader,
    stop: &'a AtomicBool,
    /// As it was at the beginning.
    removals: u64,
    /// What the caller knows.
    told: Shown,
    on: &'a mut dyn FnMut(&Pictures, &[String]),
}

impl Pass<'_> {
    /// `Err` ends the pass early.
    fn go(&mut self) -> Result<Outcome, Outcome> {
        let dir = &self.all.dir;
        tidy(dir, None);
        self.tell()?;
        let list = update::get_list(self.net, LIST_NAME, LIST_LIMIT).and_then(|b| List::parse(&b));
        self.go_on()?;
        let no_list = match list {
            Ok(list) => {
                self.held(|h| {
                    // the CDN may still give an old one
                    if h.newest().is_none_or(|n| list.replaces(n)) {
                        h.coming = Some(list);
                        h.look(dir);
                    }
                })?;
                self.tell()?;
                None
            }
            Err(NoList::Offline) => return Err(Outcome::Offline),
            Err(NoList::Missing) => Some("There is no list of pictures.".to_string()),
            Err(NoList::Failed(why)) => Some(why),
        };
        let Some(list) = self.held(|h| h.newest().cloned())? else {
            return Ok(Outcome::NoList(no_list.unwrap_or_default()));
        };

        let mut failed = None;
        for f in &list.files {
            self.go_on()?;
            if self.held(|h| h.here(f))? {
                continue;
            }
            match self.get(&list, f) {
                Ok(()) => {}
                Err(Trouble::This(why)) => {
                    failed.get_or_insert(format!("{}: {why}", f.path));
                    continue;
                }
                Err(Trouble::All(end)) => return Err(end),
            }
            self.held(|h| h.sizes.insert(f.sha256.clone(), f.size))?;
            self.tell()?;
        }

        self.go_on()?;
        // one may have been deleted since
        let missing = self.held(|h| {
            h.look(dir);
            list.files.iter().find(|f| !h.here(f)).map(|f| f.path.clone())
        })?;
        self.tell()?;
        if let Some(path) = missing {
            let why = failed.unwrap_or(format!("{path} is gone again."));
            return Ok(Outcome::NotComplete(why));
        }
        // last of all: a saved list means that its pictures are here
        if self.held(|h| h.coming.is_some())? {
            self.go_on()?;
            let text = serde_json::to_vec(&list).map_err(|e| Outcome::Disk(e.to_string()))?;
            if let Err(e) = fetch::put(&dir.join(LIST_NAME), &text) {
                tidy(dir, None);
                return Err(Outcome::Disk(e.why));
            }
            self.held(|h| h.saved = h.coming.take())?;
        }
        if let Some(why) = no_list {
            return Ok(Outcome::NoList(why));
        }
        tidy(dir, Some(&list));
        Ok(Outcome::Complete)
    }

    /// What is held, unless the folder was removed since the pass began.
    fn held<T>(&self, work: impl FnOnce(&mut Held) -> T) -> Result<T, Outcome> {
        let mut state = self.all.state();
        let removed = state.removals != self.removals;
        match &mut state.held {
            Some(held) if !removed => Ok(work(held)),
            _ => Err(Outcome::Stopped),
        }
    }

    fn go_on(&self) -> Result<(), Outcome> {
        if self.stop.load(Ordering::SeqCst) {
            return Err(Outcome::Stopped);
        }
        self.held(|_| ())
    }

    /// Tells the caller, if something is other than it knows.
    fn tell(&mut self) -> Result<(), Outcome> {
        let now = self.held(|h| h.shown())?;
        if now != self.told {
            let other = |(row, files): (&String, &Vec<Entry>)| {
                let same = self.told.files.get(row) == Some(files)
                    && self.told.places.get(row) == now.places.get(row)
                    && self.told.line.get(row) == now.line.get(row);
                (!same).then(|| row.clone())
            };
            let rows: Vec<String> = now.files.iter().filter_map(other).collect();
            self.told = now;
            (self.on)(&pictures(&self.told), &rows);
        }
        Ok(())
    }

    fn get(&self, list: &List, f: &Entry) -> Result<(), Trouble> {
        let target = file(&self.all.dir, f);
        // someone put a folder there. An empty one can go, else the picture has no place
        if target.is_dir() && std::fs::remove_dir(&target).is_err() {
            return Err(Trouble::This("There is a folder in its place.".into()));
        }
        let url = list.url(f);
        let mut tries = 0;
        loop {
            tries += 1;
            let count = &mut |_| {};
            let result = download_once(self.net, &url, None, f.size, &f.sha256, &target, self.stop, count);
            let Err((failure, again)) = result else {
                return Ok(());
            };
            self.go_on().map_err(Trouble::All)?;
            if failure.offline {
                return Err(Trouble::All(Outcome::Offline));
            }
            if failure.disk {
                return Err(Trouble::All(Outcome::Disk(failure.why)));
            }
            if !again || tries >= fetch::TRIES {
                return Err(Trouble::This(failure.why));
            }
            self.net.pause(Duration::from_secs(u64::from(tries)));
            self.go_on().map_err(Trouble::All)?;
        }
    }
}
