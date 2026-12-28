//! The names GameBanana gives mods, by the CRC32 of their files. modnames.json on main names one text file with its
//! size and SHA256, and that file has a line for each page: "m737150", the title, the CRC32s of its vpk files, with
//! tabs between. The list is made outside the app.
//!
//! They lie in modnames\ as modnames.json and names.txt. The list is saved last, so a saved list means that the text
//! is whole. A name is looked up on this PC: nothing about the player's mods is ever sent, and nothing about the list
//! is ever said to the player. Without it a mod is shown as it was, and the next start tries again.
use crate::fetch::{self, download_once, has_size, is_hex};
use crate::update::{self, NoList, Store};
use dlpack_core::download::Downloader;
use dlpack_core::own;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::io::{BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard, TryLockError};
use std::time::Duration;

const LIST_NAME: &str = "modnames.json";
const TEXT_NAME: &str = "names.txt";
const LIST_LIMIT: u64 = 4096;
const TEXT_LIMIT: u64 = 4_000_000;

#[derive(Serialize, Deserialize, Debug, Clone)]
struct Text {
    path: String,
    size: u64,
    sha256: String,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
struct List {
    schema: u64,
    /// Goes up with every change. A list that is not higher than the saved one is ignored.
    serial: u64,
    file: Text,
}

/// "modnames/<16 hex>.txt", in small letters.
fn good_path(path: &str) -> bool {
    let name = path
        .strip_prefix("modnames/")
        .and_then(|p| p.strip_suffix(".txt"));
    name.is_some_and(|n| is_hex(n, 16) && n == n.to_ascii_lowercase())
}

impl List {
    fn parse(bytes: &[u8]) -> Result<List, NoList> {
        let damaged = || NoList::Failed("The list of names on GitHub is damaged.".into());
        // a longer one never arrives whole
        if bytes.len() as u64 > LIST_LIMIT {
            return Err(damaged());
        }
        let text = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes);
        let value: Value = serde_json::from_slice(text).map_err(|_| damaged())?;
        if value.get("schema").and_then(Value::as_u64) != Some(1) {
            return Err(NoList::Failed("The list of names needs a newer app.".into()));
        }
        let list: List = serde_json::from_value(value).map_err(|_| damaged())?;
        let file = &list.file;
        let good = list.serial > 0
            && good_path(&file.path)
            && (1..=TEXT_LIMIT).contains(&file.size)
            && is_hex(&file.sha256, 64);
        good.then_some(list).ok_or_else(damaged)
    }
}

/// How a pass ended: for tests and the log, never for the player.
#[derive(Debug, Clone, PartialEq)]
pub enum Outcome {
    /// Another list is saved now: names are to be looked up again.
    New,
    /// The saved one is the newest.
    Current,
    /// GitHub gave no list that can be used.
    NoList(String),
    /// The text the list names did not come.
    NotComplete(String),
    Offline,
    /// Something could not be saved on this PC.
    Disk(String),
    /// `stop` was set, or the folder was removed.
    Stopped,
    /// Another pass is running. This one did nothing.
    Busy,
}

/// The saved list, if its text is here.
fn saved(dir: &Path) -> Option<List> {
    let mut bytes = Vec::new();
    let file = std::fs::File::open(dir.join(LIST_NAME)).ok()?;
    file.take(LIST_LIMIT + 1).read_to_end(&mut bytes).ok()?;
    let list = List::parse(&bytes).ok()?;
    has_size(&dir.join(TEXT_NAME), list.file.size).then_some(list)
}

/// The title and the checksums of a line that fits.
fn line(line: &str) -> Option<(&str, impl Iterator<Item = &str>)> {
    let mut parts = line.split('\t');
    let (page, title, sums) = (parts.next()?, parts.next()?, parts.next()?);
    let number = page.strip_prefix(['m', 's'])?;
    let sum = |s: &str| is_hex(s, 8) && !s.bytes().any(|b| b.is_ascii_uppercase());
    let fits = parts.next().is_none()
        && !number.is_empty()
        && number.bytes().all(|b| b.is_ascii_digit())
        && sums.split(',').all(sum);
    fits.then(|| (title, sums.split(',')))
}

/// The list on this PC. One of these for the whole app.
pub struct ModNames {
    dir: PathBuf,
    /// How often the folder was removed. A pass that began before the last time must not write any more.
    removals: Mutex<u64>,
    /// Held by the pass that runs.
    turn: Mutex<()>,
}

impl ModNames {
    pub fn new(store: &Store) -> ModNames {
        ModNames {
            dir: store.dir.join("modnames"),
            removals: Mutex::default(),
            turn: Mutex::default(),
        }
    }

    fn removals(&self) -> MutexGuard<'_, u64> {
        self.removals.lock().unwrap_or_else(|p| p.into_inner())
    }

    /// The titles of those of `sums` (CRC32 in small hex) that the saved list knows.
    pub fn find(&self, sums: &BTreeSet<String>) -> BTreeMap<String, String> {
        let mut found = BTreeMap::new();
        if sums.is_empty() || saved(&self.dir).is_none() {
            return found;
        }
        let Ok(file) = std::fs::File::open(self.dir.join(TEXT_NAME)) else {
            return found;
        };
        // line by line: nothing of the list stays in memory
        for text in BufReader::new(file.take(TEXT_LIMIT)).split(b'\n') {
            let Ok(text) = text else { break };
            let text = String::from_utf8_lossy(&text);
            let Some((title, of)) = line(&text) else { continue };
            for sum in of {
                if sums.contains(sum) && !found.contains_key(sum) {
                    let title = own::name(title);
                    if !title.is_empty() {
                        found.insert(sum.to_string(), title);
                    }
                }
            }
        }
        found
    }

    /// One pass: reads the list, and if it is a newer one fetches its text and saves both. For a thread of its own.
    /// `stop` ends it within one buffer.
    pub fn run(&self, net: &dyn Downloader, stop: &AtomicBool) -> Outcome {
        let _turn = match self.turn.try_lock() {
            Ok(turn) => turn,
            Err(TryLockError::Poisoned(p)) => p.into_inner(),
            Err(TryLockError::WouldBlock) => return Outcome::Busy,
        };
        if stop.load(Ordering::SeqCst) {
            return Outcome::Stopped;
        }
        let removals = *self.removals();
        let end = self.go(net, stop);
        // the folder was removed meanwhile: what this pass wrote since goes too
        if *self.removals() != removals {
            let _ = std::fs::remove_dir_all(&self.dir);
            return Outcome::Stopped;
        }
        end
    }

    fn go(&self, net: &dyn Downloader, stop: &AtomicBool) -> Outcome {
        let list = update::get_list(net, LIST_NAME, LIST_LIMIT).and_then(|b| List::parse(&b));
        if stop.load(Ordering::SeqCst) {
            return Outcome::Stopped;
        }
        let list = match list {
            Ok(list) => list,
            Err(NoList::Offline) => return Outcome::Offline,
            Err(NoList::Missing) => return Outcome::NoList("There is no list of names.".into()),
            Err(NoList::Failed(why)) => return Outcome::NoList(why),
        };
        // the CDN may still give an old one
        if saved(&self.dir).is_some_and(|s| list.serial <= s.serial) {
            return Outcome::Current;
        }
        let url = format!("{}{}", update::RAW_BASE, list.file.path);
        let target = self.dir.join(TEXT_NAME);
        let mut tries = 0;
        loop {
            tries += 1;
            let file = &list.file;
            let count = &mut |_| {};
            let result = download_once(net, &url, None, file.size, &file.sha256, &target, stop, count);
            let Err((failure, again)) = result else { break };
            if stop.load(Ordering::SeqCst) {
                return Outcome::Stopped;
            }
            if failure.offline {
                return Outcome::Offline;
            }
            if failure.disk {
                return Outcome::Disk(failure.why);
            }
            if !again || tries >= fetch::TRIES {
                return Outcome::NotComplete(failure.why);
            }
            net.pause(Duration::from_secs(u64::from(tries)));
        }
        let Ok(text) = serde_json::to_vec(&list) else {
            return Outcome::Disk("The list of names could not be written.".into());
        };
        // last of all: a saved list means that its text is here
        match fetch::put(&self.dir.join(LIST_NAME), &text) {
            Ok(()) => Outcome::New,
            Err(e) => Outcome::Disk(e.why),
        }
    }

    /// For "Remove everything": takes the folder away. It does not wait for a pass that runs. False: something
    /// could not be deleted.
    pub fn remove(&self) -> bool {
        *self.removals() += 1;
        let _ = std::fs::remove_dir_all(&self.dir);
        !self.dir.is_dir()
    }
}
