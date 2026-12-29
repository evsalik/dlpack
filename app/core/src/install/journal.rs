//! The backup folders: what each one is for (`undo.json`), which of them can be undone, and clearing out old ones.
//!
//! `undo.json` lies in the backup of an install or a removal that worked, and of a failed install that could not put
//! everything back. It says, file by file, which copy is the file from before and what the file was right after. Once
//! undone it is renamed to `undone.json`. `prev` names the folder made before this one: a folder without a note (an
//! older app, an install that was cut off) ends the chain, since nobody can say any more what was in the game then.
use super::{digest, fsops, mapback::MapNote};
use crate::ps::{self, eq_ci, pj};
use crate::valve;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

pub const UNDO: &str = "undo.json";
pub const UNDONE: &str = "undone.json";
pub const HOW_TO: &str = "HOW TO RESTORE.txt";
/// The app's own notes in a backup folder.
pub const APP: &str = "app.json";
/// Everything a backup folder may hold. One with anything else in it is never deleted.
const KNOWN: [&str; 7] = ["game", "userdata", "maps", HOW_TO, UNDO, UNDONE, APP];
const NEWEST: usize = 5;

/// How a file is treated when it is no longer what the install left.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// In the addons folder.
    Addon,
    Gameinfo,
    /// video.txt and autoexec.cfg.
    Settings,
    /// Keybinds and what else the game keeps per player.
    Keys,
    /// The pack's own notes in the game folder.
    Note,
}

const KINDS: [(Kind, &str); 5] = [
    (Kind::Addon, "addon"),
    (Kind::Gameinfo, "gameinfo"),
    (Kind::Settings, "settings"),
    (Kind::Keys, "keys"),
    (Kind::Note, "note"),
];

#[derive(Clone, Debug, PartialEq)]
pub struct FileNote {
    pub path: PathBuf,
    pub kind: Kind,
    /// The copy, below the backup folder, and its SHA-256. `None`: the file was not there.
    pub was: Option<(String, String)>,
    /// The SHA-256 right after. `None`: the file was gone.
    pub now: Option<String>,
}

/// The name of this PC, "" when it has none. Two PCs can share one Documents folder (OneDrive), with the game in the
/// same place on both.
pub fn this_pc() -> String {
    std::env::var("COMPUTERNAME").unwrap_or_default()
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Journal {
    /// The PC it was written on.
    pub pc: String,
    /// The game's version (`valve::steam::build`), "" when it is not known to be the one that gameinfo.gi was of.
    pub build: String,
    /// "install", "removal", or for a folder that only holds copies: "undo", "failed", and "unfinished" until all
    /// copies are made.
    pub what: String,
    pub pack: String,
    /// The pack was not in the game before.
    pub first: bool,
    /// The install failed and left some files changed.
    pub mixed: bool,
    pub game: String,
    pub prev: String,
    pub files: Vec<FileNote>,
    pub maps: Vec<MapNote>,
    /// Folders that were not there before.
    pub made: Vec<PathBuf>,
    /// The files of the player's own mods that this install switched off because they start so: a removal brings them
    /// back. `None`: an app that did not note it.
    pub off: Option<Vec<PathBuf>>,
}

fn text(v: &Value, key: &str) -> String {
    ps::str_of(ps::prop(v, key))
}

impl Journal {
    pub fn bare(what: &str, prev: String) -> Journal {
        Journal {
            pc: this_pc(),
            what: what.into(),
            prev,
            ..Default::default()
        }
    }

    fn to_json(&self) -> Value {
        let files: Vec<Value> = self
            .files
            .iter()
            .map(|f| {
                let kind = KINDS.iter().find(|(k, _)| *k == f.kind).map(|(_, n)| *n);
                let was = f
                    .was
                    .as_ref()
                    .map(|(copy, sha)| json!({ "copy": copy, "sha": sha }));
                json!({ "path": ps::show(&f.path), "kind": kind, "was": was, "now": f.now })
            })
            .collect();
        let mut out = json!({
            "format": 1, "pc": this_pc(), "build": self.build, "what": self.what, "pack": self.pack, "first": self.first,
            "mixed": self.mixed, "game": self.game, "prev": self.prev, "files": files,
            "maps": self.maps.iter().map(MapNote::to_json).collect::<Vec<_>>(),
            "made": self.made.iter().map(|p| ps::show(p)).collect::<Vec<_>>(),
        });
        if let Some(off) = &self.off {
            out["off"] = off.iter().map(|p| ps::show(p)).collect::<Vec<_>>().into();
        }
        out
    }

    /// `None` for a note of a later app, or one that can't be read.
    fn from_json(v: &Value) -> Option<Journal> {
        if ps::long_of(ps::prop(v, "format")) != Some(1) {
            return None;
        }
        let mut files = Vec::new();
        for f in ps::list(ps::prop(v, "files")) {
            let was = ps::prop(f, "was").filter(|w| w.is_object());
            files.push(FileNote {
                path: PathBuf::from(text(f, "path")),
                kind: KINDS.iter().find(|(_, n)| *n == text(f, "kind"))?.0,
                was: was.map(|w| (text(w, "copy"), text(w, "sha"))),
                now: Some(text(f, "now")).filter(|s| !s.is_empty()),
            });
        }
        let paths = |key| {
            let all = ps::list(ps::prop(v, key)).into_iter();
            all.map(|p| PathBuf::from(ps::str_of(Some(p)))).collect()
        };
        let mut maps = Vec::new();
        for m in ps::list(ps::prop(v, "maps")) {
            maps.push(MapNote::from_json(m)?);
        }
        Some(Journal {
            pc: text(v, "pc"),
            build: text(v, "build"),
            what: text(v, "what"),
            pack: text(v, "pack"),
            first: ps::truthy(ps::prop(v, "first")),
            mixed: ps::truthy(ps::prop(v, "mixed")),
            game: text(v, "game"),
            prev: text(v, "prev"),
            files,
            maps,
            made: paths("made"),
            off: ps::prop(v, "off").map(|_| paths("off")),
        })
    }

    pub fn write(&self, dir: &Path, name: &str) -> Result<(), String> {
        let text = serde_json::to_string_pretty(&self.to_json()).unwrap_or_default();
        fsops::write(&dir.join(name), text.as_bytes())?;
        fsops::settle(&dir.join(name))
    }

    pub fn read(dir: &Path, name: &str) -> Option<Journal> {
        let value: Value = serde_json::from_str(&ps::read_text(&dir.join(name))?).ok()?;
        Journal::from_json(&value)
    }

    /// The note in a backup folder, whatever has become of it since.
    fn of(dir: &Path) -> Option<Journal> {
        Journal::read(dir, UNDO).or_else(|| Journal::read(dir, UNDONE))
    }

    /// Notes files, each with its copy in `dir`, or none when it was not there. A file that is the same as before
    /// needs no note.
    pub fn note(
        &mut self,
        dir: &Path,
        files: &[(PathBuf, Option<PathBuf>)],
        kind: impl Fn(&Path) -> Kind,
    ) -> Result<(), String> {
        let looks: Vec<Option<&Path>> = files
            .iter()
            .flat_map(|(path, copy)| [copy.as_deref(), Some(path)])
            .collect();
        let mut shas = super::by_side(&looks, |p| p.map_or(Ok(None), sha)).into_iter();
        for (path, copy) in files {
            let (was, now) = (shas.next().unwrap_or(Ok(None))?, shas.next().unwrap_or(Ok(None))?);
            let was = copy
                .as_ref()
                .map(|copy| (inside(dir, copy), was.unwrap_or_default()));
            if was.as_ref().map(|(_, sha)| sha) != now.as_ref() {
                self.files.push(FileNote {
                    path: path.clone(),
                    kind: kind(path),
                    was,
                    now,
                });
            }
        }
        Ok(())
    }
}

/// The path below the backup folder, as the notes and HOW TO RESTORE.txt have it.
pub fn inside(dir: &Path, copy: &Path) -> String {
    copy.strip_prefix(dir).map_or_else(|_| ps::show(copy), ps::show)
}

/// `None`: no such file.
pub fn sha(path: &Path) -> Result<Option<String>, String> {
    if !path.is_file() {
        return Ok(None);
    }
    digest::sha256(path).map(|h| Some(digest::hex(&h)))
}

/// `sha` of several files.
pub fn shas<P: AsRef<Path> + Sync>(paths: &[P]) -> Vec<Result<Option<String>, String>> {
    super::by_side(paths, |p| sha(p.as_ref()))
}

/// "2026-12-24_03-12-05", and for a second one in that second "2026-12-24_03-12-05_2".
fn stamp_of(name: &str) -> Option<(&str, u32)> {
    let (stamp, n) = match name.get(19..)? {
        "" => (name, 1),
        rest => (&name[..19], rest.strip_prefix('_')?.parse().ok()?),
    };
    let shape = stamp.bytes().enumerate().all(|(i, b)| match i {
        4 | 7 | 13 | 16 => b == b'-',
        10 => b == b'_',
        _ => b.is_ascii_digit(),
    });
    shape.then_some((stamp, n))
}

pub fn is_link(path: &Path) -> bool {
    path.symlink_metadata().is_ok_and(|m| m.file_type().is_symlink())
}

/// The names of the backup folders, oldest first, without those that another PC made.
pub fn folders(root: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(root)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()) && !is_link(&e.path()))
        .filter_map(|e| e.file_name().into_string().ok())
        .filter(|n| stamp_of(n).is_some())
        .filter(|n| Journal::of(&root.join(n)).is_none_or(|j| eq_ci(&j.pc, &this_pc())))
        // (the app ended right after it had made one)
        .filter(|n| std::fs::read_dir(root.join(n)).is_ok_and(|mut d| d.next().is_some()))
        .collect();
    names.sort_by(|a, b| stamp_of(a).cmp(&stamp_of(b)));
    names
}

/// A new backup folder, and the name of the one before it. Until its copies are made (`copied`) it says so.
pub fn new_folder(root: &Path) -> Result<(PathBuf, String), String> {
    let prev = folders(root).pop().unwrap_or_default();
    let stamp = super::clock::stamp();
    let dir = std::iter::once(stamp.clone())
        .chain((2..100).map(|n| format!("{stamp}_{n}")))
        .map(|name| pj(root, &name))
        .find(|dir| !dir.exists())
        .ok_or_else(|| format!("No new folder could be made in {}.", root.display()))?;
    fsops::make_dir(&dir)?;
    Journal::bare("unfinished", prev.clone()).write(&dir, UNDONE)?;
    Ok((dir, prev))
}

/// All copies are made: from here on the game changes.
pub fn copied(dir: &Path) -> Result<(), String> {
    fsops::remove(&dir.join(UNDONE))
}

/// The installs and removals that can be undone, one after the other, newest first.
pub fn chain(root: &Path, game: &Path) -> Vec<(PathBuf, Journal)> {
    let mut out = Vec::new();
    let mut next: Option<String> = None;
    for name in folders(root).into_iter().rev() {
        if next.as_ref().is_some_and(|n| *n != name) {
            break;
        }
        let dir = root.join(&name);
        if let Some(done) = Journal::read(&dir, UNDONE) {
            next = Some(done.prev);
            continue;
        }
        let Some(journal) = Journal::read(&dir, UNDO).filter(|j| eq_ci(&j.game, &ps::show(game))) else {
            break;
        };
        next = Some(journal.prev.clone());
        out.push((dir, journal));
    }
    out
}

/// Did the last install before a new backup leave files of the pack behind? `prev` is the folder before that backup.
pub fn left_mixed(root: &Path, mut prev: String) -> bool {
    while let Some(done) = Journal::read(&root.join(&prev), UNDONE).filter(|d| d.prev < prev) {
        prev = done.prev;
    }
    Journal::read(&root.join(&prev), UNDO).is_some_and(|j| j.mixed)
}

/// This install is not to be undone any more.
pub fn close(dir: &Path) -> Result<(), String> {
    let (from, to) = (dir.join(UNDO), dir.join(UNDONE));
    fsops::step("close", &from)?;
    std::fs::rename(&from, &to).map_err(|e| fsops::explain(&from, e))
}

pub fn is_backup(name: &str) -> bool {
    stamp_of(name).is_some()
}

fn is_own(dir: &Path) -> bool {
    let Ok(items) = std::fs::read_dir(dir) else {
        return false;
    };
    let names: Vec<String> = items
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    let has = |n: &str| names.iter().any(|x| x == n);
    (has(HOW_TO) || has(UNDO) || has(UNDONE)) && names.iter().all(|n| KNOWN.contains(&n.as_str()))
}

const GAMEINFO: &str = "game\\citadel\\gameinfo.gi";
const AUTOEXEC: &str = "game\\citadel\\cfg\\autoexec.cfg";

/// Its copy of gameinfo.gi, when that is Valve's own file.
fn valves(dir: &Path) -> Option<Vec<u8>> {
    let bytes = std::fs::read(pj(dir, GAMEINFO)).ok()?;
    let text = ps::decode(&bytes);
    let own = text.to_lowercase().contains("gameinfo") && valve::is_stock(&text);
    own.then(|| valve::without_addons_bytes(bytes))
}

/// Valve's gameinfo.gi from every backup that holds one, newest first, with the game's version it was of. The newest
/// is the likeliest: Steam brings a newer one only over the pack's, and the next install then backs that up.
pub fn valve_gameinfos(root: &Path) -> Vec<(Vec<u8>, String)> {
    let build = |dir: &Path| Journal::of(dir).map(|j| j.build).unwrap_or_default();
    let dirs = folders(root).into_iter().rev().map(|n| root.join(n));
    dirs.filter_map(|d| Some((valves(&d)?, build(&d)))).collect()
}

/// The version for a new note, when the gameinfo.gi that it backs up is of that version for all the app knows: not
/// when the backup before this one, `prev`, is of a removal that had to put in one that may be older.
pub fn build_now(root: &Path, prev: &str, citadel: &Path) -> String {
    match Journal::of(&root.join(prev)) {
        Some(j) if j.what == "removal" && j.build.is_empty() => String::new(),
        _ => valve::steam::build(citadel),
    }
}

/// The player's own file from before the pack first wrote to it.
#[derive(Debug, PartialEq)]
pub enum FirstCopy {
    At(PathBuf),
    /// It was not there.
    None,
    /// No install has written to it.
    Never,
}

/// The first backup from `from` on that knows of the file at `path`, whose copy is at `place`. HOW TO RESTORE.txt
/// names every file an install writes to, also those that were not there.
pub fn first_copy(root: &Path, from: &Path, path: &Path, place: &str) -> FirstCopy {
    for dir in folders(root)
        .into_iter()
        .map(|n| root.join(n))
        .skip_while(|d| d != from)
    {
        let copy = pj(&dir, place);
        if copy.is_file() {
            return FirstCopy::At(copy);
        }
        let named = ps::read_text(&dir.join(HOW_TO)).is_some_and(|t| {
            t.to_lowercase()
                .contains(&path.display().to_string().to_lowercase())
        });
        if named {
            return FirstCopy::None;
        }
    }
    FirstCopy::Never
}

/// The newest backup from before the pack was in the game: the player's own video.txt and autoexec.cfg are in it.
/// An app before 1.3.0 wrote no note: then a gameinfo.gi of Valve's tells it, or for a player who had mods already
/// (theirs loads the addons folder) the oldest backup without the pack's lines in autoexec.cfg.
pub fn before_pack(root: &Path, game: &Path) -> Option<PathBuf> {
    marked_before(root, game).or_else(|| {
        folders(root).iter().map(|n| root.join(n)).find(|dir| {
            let block = ps::read_text(&pj(dir, AUTOEXEC)).is_some_and(|t| crate::autoexec::has_block(&t));
            Journal::of(dir).is_none() && !block && pj(dir, GAMEINFO).is_file()
        })
    })
}

fn marked_before(root: &Path, game: &Path) -> Option<PathBuf> {
    folders(root).iter().rev().map(|n| root.join(n)).find(|dir| {
        let note = Journal::of(dir);
        let marked = ps::read_text(&pj(dir, AUTOEXEC)).is_some_and(|t| crate::autoexec::has_block(&t));
        match note {
            Some(j) if j.what == "install" => j.first && eq_ci(&j.game, &ps::show(game)),
            Some(j) if j.what != "failed" => false,
            _ => !marked && valves(dir).is_some(),
        }
    })
}

/// The bytes in a folder. An error for a link: what is behind it is not the app's.
fn bytes_in(dir: &Path) -> Result<u64, String> {
    let mut sum = 0;
    for e in std::fs::read_dir(dir)
        .map_err(|e| fsops::explain(dir, e))?
        .flatten()
    {
        let path = e.path();
        if is_link(&path) {
            return Err(format!("{} is a link.", path.display()));
        }
        sum += if path.is_dir() {
            bytes_in(&path)?
        } else {
            fsops::length(&path)?
        };
    }
    Ok(sum)
}

/// Backups that can go: their names, oldest first, and how much room they take.
#[derive(Clone, Debug, PartialEq)]
pub struct Old {
    pub names: Vec<String>,
    pub bytes: u64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Backups {
    pub count: usize,
    pub bytes: u64,
    pub old: Option<Old>,
}

/// Those from `from` on that are the first with a video.txt of a Steam account: it can be the account's own.
fn first_videos(root: &Path, all: &[String], from: &Path) -> Vec<String> {
    let mut seen: Vec<String> = Vec::new();
    let mut out = Vec::new();
    for name in all.iter().skip_while(|n| !from.ends_with(n)) {
        let accounts = std::fs::read_dir(root.join(name).join("userdata"))
            .into_iter()
            .flatten()
            .flatten();
        let with: Vec<String> = accounts
            .filter(|a| a.path().join("video.txt").is_file())
            .map(|a| a.file_name().to_string_lossy().into_owned())
            .filter(|a| !seen.contains(a))
            .collect();
        if !with.is_empty() {
            out.push(name.clone());
            seen.extend(with);
        }
    }
    out
}

/// The backups there are. Only folders that are named and filled as this app does it count, whatever else lies there.
/// The first one, the newest five, the last one from before the pack, the first with each Steam account's video.txt,
/// the last one with Valve's gameinfo.gi and the one that the next undo needs stay. Without a game nobody can say
/// which those are.
pub fn backups(root: &Path, game: Option<&Path>) -> Backups {
    let all = folders(root);
    let own: Vec<(String, u64)> = all
        .iter()
        .filter(|n| is_own(&root.join(n)))
        .filter_map(|n| bytes_in(&root.join(n)).ok().map(|b| (n.clone(), b)))
        .collect();
    let names = || own.iter().rev().map(|(n, _)| n.clone());
    let mut keep: Vec<String> = names().take(NEWEST).collect();
    keep.extend(own.first().map(|(n, _)| n.clone()));
    keep.extend(names().find(|n| valves(&root.join(n)).is_some()));
    if let Some(from) = game.and_then(|g| before_pack(root, g)) {
        keep.extend(from.file_name().map(|n| n.to_string_lossy().into_owned()));
        keep.extend(first_videos(root, &all, &from));
    }
    // the next undo, and every folder after it: they are how it is found
    let undo = game.map(|g| chain(root, g).into_iter().next());
    let until = undo.map_or(0, |u| {
        u.and_then(|(dir, _)| all.iter().position(|n| dir.ends_with(n)))
            .unwrap_or(all.len())
    });
    let old: Vec<&(String, u64)> = own
        .iter()
        .filter(|(n, _)| all[..until].contains(n))
        .filter(|(n, _)| !keep.contains(n))
        .collect();
    Backups {
        count: own.len(),
        bytes: own.iter().map(|(_, b)| b).sum(),
        old: (!old.is_empty()).then(|| Old {
            bytes: old.iter().map(|(_, b)| b).sum(),
            names: old.into_iter().map(|(n, _)| n.clone()).collect(),
        }),
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Cleaned {
    pub removed: usize,
    pub freed: u64,
    /// How many are still there.
    pub left: usize,
    pub why: String,
}

/// Deletes the folder's files first and the note that tells it is a backup last, so that a folder that could not be
/// deleted whole can be tried again.
pub fn delete_folder(dir: &Path) -> Result<(), String> {
    let mut items: Vec<PathBuf> = std::fs::read_dir(dir)
        .map_err(|e| fsops::explain(dir, e))?
        .flatten()
        .map(|e| e.path())
        .collect();
    items.sort_by_key(|p| {
        [HOW_TO, UNDONE, UNDO]
            .iter()
            .position(|n| p.ends_with(n))
            .map_or(0, |i| 3 - i)
    });
    for p in items {
        if is_link(&p) {
            return Err(format!("{} is a link.", p.display()));
        }
        if p.is_dir() {
            delete_folder(&p)?
        } else {
            fsops::remove(&p)?
        }
    }
    fsops::step("rmdir", dir)?;
    std::fs::remove_dir(dir).map_err(|e| fsops::explain(dir, e))
}

/// Deletes the backups that were shown, `names`, and of those only the ones that may still go.
pub fn clean(root: &Path, game: Option<&Path>, names: &[String]) -> Cleaned {
    let mut out = Cleaned::default();
    let may = backups(root, game).old.map(|o| o.names).unwrap_or_default();
    for name in names.iter().filter(|n| may.contains(n)) {
        let dir = root.join(name);
        let size = bytes_in(&dir).unwrap_or(0);
        match delete_folder(&dir) {
            Ok(()) => out.removed += 1,
            Err(e) => out.why = e,
        }
        out.freed += size.saturating_sub(if dir.exists() {
            bytes_in(&dir).unwrap_or(size)
        } else {
            0
        });
    }
    out.left = names.iter().filter(|n| root.join(n).exists()).count();
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_note_has_each_file_with_its_own_hashes_and_none_that_is_the_same() {
        let dir = std::env::temp_dir().join(format!("dlp-note-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        // the first letter: what the file is now, the second: what its copy is, "-": not there
        let files: Vec<(PathBuf, Option<PathBuf>)> = ["ab", "aa", "a-", "-b", "--", "ba"]
            .iter()
            .enumerate()
            .map(|(i, text)| {
                let (now, was) = (dir.join(format!("{i}")), dir.join(format!("{i} was")));
                for (path, text) in [(&now, &text[..1]), (&was, &text[1..])] {
                    if text != "-" {
                        std::fs::write(path, text).unwrap();
                    }
                }
                let copy = was.is_file().then_some(was);
                (now, copy)
            })
            .collect();
        let mut note = Journal::default();
        note.note(&dir, &files, |_| Kind::Addon).unwrap();
        let sha = |text: &str| digest::hex(&digest::sha256_of(text.as_bytes()));
        let was = |i: usize, text: &str| Some((format!("{i} was"), sha(text)));
        let want = [
            (0, was(0, "b"), Some(sha("a"))),
            (2, None, Some(sha("a"))),
            (3, was(3, "b"), None),
            (5, was(5, "a"), Some(sha("b"))),
        ]
        .map(|(i, was, now)| FileNote {
            path: dir.join(format!("{i}")),
            kind: Kind::Addon,
            was,
            now,
        });
        assert_eq!(note.files, want);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
