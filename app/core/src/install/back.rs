//! Going back: undoing the last install, taking everything of the pack out of the game, and which backups can go.
//! Both ways work from the backups, without Steam, and change all files as one step (see `swap`).
use super::journal::{self, Cleaned, FileNote, FirstCopy, Journal, Kind};
use super::mapback::{self, MapNote, Places};
use super::swap::{self, Broken, Change, Want};
use super::switched_off;
pub use super::switched_off::{OFF_BACK, OFF_LOST, OFF_MOVED};
use super::{Event, Options, backup, cut, digest, fsops, log_error, log_line};
use crate::addons::SlotKind;
use crate::context::Context;
use crate::env::Env;
use crate::ps::{self, eq_ci, pj};
use crate::valve::{self, steam};
use crate::{autoexec, maps, video};
use serde_json::Value;
use std::path::{Path, PathBuf};

/// The last install or removal, and what undoing it does.
#[derive(Clone, Debug, PartialEq)]
pub struct UndoWay {
    /// "install" or "removal".
    pub what: String,
    /// The name of its backup folder: when it was.
    pub when: String,
    /// The pack that was installed or taken out.
    pub pack: String,
    /// The pack was not in the game before.
    pub first: bool,
    /// Files with other contents since: they go back too, and what they hold now is copied first.
    pub changed: Vec<String>,
    /// What is not undone, in sentences.
    pub stays: Vec<String>,
    /// Why it can't be undone, "" when it can.
    pub blocked: String,
    pub backup: PathBuf,
}

/// What taking the pack out does.
#[derive(Clone, Debug, PartialEq)]
pub struct RemoveWay {
    pub mods: usize,
    /// The player's own mods.
    pub own: usize,
    /// Own mods that an install switched off and that come back if the own mods are kept.
    pub back: usize,
    /// Bytes of Project Sol's maps, which are not copied.
    pub sol: u64,
    /// The saved download can bring them back.
    pub sol_back: bool,
    /// Bytes of the files that are copied first.
    pub size: u64,
    /// The pack's first install took the player's autoexec.cfg out, and it comes back whole.
    pub autoexec_back: bool,
}

#[derive(Clone, Debug)]
pub struct Ways {
    pub undo: Option<UndoWay>,
    pub remove: Option<RemoveWay>,
    pub backups: journal::Backups,
}

/// How an undo or a removal ended.
#[derive(Clone, Debug, Default)]
pub struct Went {
    pub ok: bool,
    /// It did not work, and everything is as it was before.
    pub untouched: bool,
    pub running: bool,
    pub why: String,
    /// What the player should know after one that worked.
    pub notes: Vec<String>,
    /// Nothing shows that the gameinfo.gi a removal put in is the one of the installed game version: Steam should
    /// check the files.
    pub check: bool,
    /// The backup folder of the install or removal that was undone, or of this removal.
    pub backup: PathBuf,
}

fn leaf(path: &Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

fn places<'a>(ctx: &'a Context, manifest: &'a Value, env: &'a Env) -> Places<'a> {
    Places {
        citadel: &ctx.citadel,
        manifest,
        cache_dirs: &env.sol_cache_dirs,
    }
}

/// What kind of file an install changes there.
pub(super) fn kind_of(ctx: &Context, path: &Path) -> Kind {
    if path.starts_with(&ctx.addons_dir) {
        Kind::Addon
    } else if path == ctx.gameinfo_path {
        Kind::Gameinfo
    } else if path == ctx.autoexec_path
        || path == ctx.video_path
        || ctx.userdata_videos.iter().any(|v| v == path)
    {
        Kind::Settings
    } else if path.starts_with(&ctx.citadel) {
        Kind::Note
    } else {
        Kind::Keys
    }
}

/// A file's place below a backup folder.
fn place_of(ctx: &Context, path: &Path) -> String {
    match path.strip_prefix(&ctx.citadel) {
        Ok(rest) => format!("game\\citadel\\{}", ps::show(rest)),
        Err(_) => format!("userdata\\{}\\{}", backup::account(path), leaf(path)),
    }
}

struct Undo {
    way: UndoWay,
    dir: PathBuf,
    changes: Vec<Change<'static>>,
    /// The files that change, as they were looked at.
    seen: Vec<(PathBuf, Option<String>)>,
    /// Copied first: they have changed since.
    save: Vec<PathBuf>,
    made: Vec<PathBuf>,
    /// Bytes of the maps that are written.
    map_bytes: u64,
}

fn was_sha(f: &FileNote) -> Option<&String> {
    f.was.as_ref().map(|(_, sha)| sha)
}

/// Said when the game starts while files are being made.
const RUNNING: &str = "Deadlock is running.";
const KEYS_STAY: &str = "Keybinds you have changed since then stay.";

/// What undoing this install would do. `None`: there is nothing left to undo.
fn undo_of(ctx: &Context, manifest: &Value, env: &Env, dir: PathBuf, note: Journal) -> Option<Undo> {
    let mut way = UndoWay {
        what: note.what,
        when: leaf(&dir),
        pack: note.pack,
        first: note.first,
        changed: Vec::new(),
        stays: Vec::new(),
        blocked: String::new(),
        backup: dir.clone(),
    };
    let (mut changes, mut save, mut seen) = (Vec::new(), Vec::new(), Vec::new());
    // the maps and the two notes about them only make sense together
    let notes = [
        maps::map_record_path(&ctx.citadel),
        ctx.citadel.join("project_sol_install.json"),
    ];
    let about_maps = |f: &FileNote| notes.iter().any(|p| eq_ci(&ps::show(p), &ps::show(&f.path)));
    let notes_are = |want: fn(&FileNote) -> Option<&String>| {
        note.files
            .iter()
            .filter(|f| about_maps(f))
            .all(|f| journal::sha(&f.path).is_ok_and(|now| now.as_ref() == want(f)))
    };
    let back = if notes_are(was_sha) && note.maps.iter().all(|m| m.length() == m.long) {
        // (an undo that was cut off at its very end)
        Ok((Vec::new(), 0))
    } else if notes_are(|f| f.now.as_ref()) {
        places(ctx, manifest, env).back(&dir, &note.maps)
    } else {
        Err("They have changed since then.".into())
    };
    let mut map_bytes = 0;
    let maps_back = match back {
        Ok((list, bytes)) => {
            map_bytes = bytes;
            changes.extend(list);
            true
        }
        Err(why) => {
            way.stays.push(if note.maps.iter().any(|m| m.path.is_file()) {
                format!("Project Sol's maps stay as they are. {why}")
            } else {
                format!("Project Sol's maps don't come back. {why}")
            });
            false
        }
    };
    let steam = env.steam_path.as_deref().map(|s| pj(s, "userdata"));
    let ours = |p: &Path| {
        !p.components().any(|c| c == std::path::Component::ParentDir)
            && (swap::below(p, &ctx.citadel) || steam.as_ref().is_some_and(|s| swap::below(p, s)))
    };
    if !note
        .files
        .iter()
        .map(|f| &f.path)
        .chain(note.maps.iter().map(|m| &m.path))
        .all(|p| ours(p))
    {
        way.blocked = "The note about it in the backup is damaged.".into();
    }
    let paths: Vec<&PathBuf> = note.files.iter().map(|f| &f.path).collect();
    for (f, now) in note.files.iter().zip(journal::shas(&paths)) {
        if !maps_back && about_maps(f) {
            continue;
        }
        let name = leaf(&f.path);
        let now = match now {
            Ok(now) => now,
            Err(e) => {
                way.blocked = e;
                continue;
            }
        };
        if now.as_ref() == was_sha(f) {
            continue;
        }
        if now.is_some() && now != f.now {
            match f.kind {
                Kind::Addon => {
                    way.blocked =
                        format!("{name} was changed by something else since then, so this can't be undone.");
                    continue;
                }
                Kind::Gameinfo if ps::read_text(&f.path).is_some_and(|t| valve::is_stock(&t)) => {
                    way.stays
                        .push("A game update has put Valve's own gameinfo.gi back. It stays.".into());
                    continue;
                }
                Kind::Keys => {
                    if !way.stays.iter().any(|s| s == KEYS_STAY) {
                        way.stays.push(KEYS_STAY.into());
                    }
                    continue;
                }
                Kind::Gameinfo | Kind::Settings => {
                    if !way.changed.contains(&name) {
                        way.changed.push(name);
                    }
                    save.push(f.path.clone());
                }
                Kind::Note => {}
            }
        }
        let want = match &f.was {
            None => Want::Gone,
            Some((copy, sha)) => {
                let from = pj(&dir, copy);
                if !from.is_file() {
                    way.blocked = format!("The backup from then is incomplete: {} is missing.", leaf(&from));
                }
                Want::Copy(from, sha.clone())
            }
        };
        changes.push(Change {
            path: f.path.clone(),
            want,
        });
        seen.push((f.path.clone(), now));
    }
    if changes.is_empty() && way.blocked.is_empty() {
        if maps_back {
            return None;
        }
        // only the maps are left to undo, and they can't be
        way.blocked = way.stays.remove(0);
    }
    Some(Undo {
        way,
        dir,
        changes,
        seen,
        save,
        made: note.made,
        map_bytes,
    })
}

/// The last install or removal with something left to undo.
fn next_undo(ctx: &Context, manifest: &Value, env: &Env) -> Option<Undo> {
    journal::chain(&env.backup_root, &ctx.game_path)
        .into_iter()
        .find_map(|(dir, note)| undo_of(ctx, manifest, env, dir, note))
}

/// Those after `dir` have nothing left to undo: undone but not noted, or cut off and put back. Once the one in `dir`
/// is undone the files differ from their notes again, and they would be offered as if they had just been made.
fn close_after(ctx: &Context, env: &Env, dir: &Path) -> Result<(), String> {
    let chain = journal::chain(&env.backup_root, &ctx.game_path);
    chain
        .iter()
        .take_while(|(d, _)| d != dir)
        .try_for_each(|(d, _)| journal::close(d))
}

/// What a removal says about graphics settings that don't come back.
const UNREAD: &str = "A video.txt stays as it is: the copy of yours in the backup can't be read.";
const MISSED: &str =
    "Not all of your graphics settings from before the pack are back in the game. The backup has them.";
const NO_BACKUP: &str = "The game picks its graphics settings anew at the next start: there was no backup of yours from before the pack.";
const NONE_BEFORE: &str =
    "The game picks its graphics settings anew at the next start: it had none before the pack.";
const ACCOUNT_BACK: &str = "Your graphics settings from before the pack are back. A Steam account that had none of its own then has none again.";
const ACCOUNT: &str =
    "A Steam account that had no graphics settings of its own before the pack has none again.";

struct Removal {
    way: RemoveWay,
    files: Vec<Change<'static>>,
    maps: Vec<maps::MapRow>,
    notes: Vec<String>,
    /// The gameinfo.gi is the one of the installed game version.
    current: bool,
}

/// Everything of the pack in the game, and what each file becomes. `None`: nothing of it is there.
fn removal(ctx: &Context, manifest: &Value, env: &Env, keep_own: bool) -> Option<Removal> {
    let of = |kind| ctx.scan.slots.iter().filter(move |s| s.kind == kind);
    let sol = ctx
        .maps
        .installed
        .as_ref()
        .and_then(|v| ctx.maps.states.iter().find(|(id, _)| id == v))
        .map(|(_, s)| s);
    let state = sol.or(ctx.maps.state.as_ref());
    let rows = || state.into_iter().flat_map(|s| &s.maps);
    let record = ctx.citadel.join("deadlockpack_install.json");
    let map_record = maps::map_record_path(&ctx.citadel);
    let block = ctx.user_autoexec.as_deref().is_some_and(autoexec::has_block);
    let maps: Vec<maps::MapRow> = rows().filter(|r| r.class.is_sol()).cloned().collect();
    // (the pack's mods alone are no mark of it, see `Context::first_install`, unless a failed install left them)
    let half = || {
        let last = journal::chain(&env.backup_root, &ctx.game_path);
        last.first().is_some_and(|(_, note)| note.mixed)
    };
    if !(record.is_file() || map_record.is_file() || block || !maps.is_empty() || half()) {
        return None;
    }
    let mut files = Vec::new();
    let mut notes = Vec::new();
    let numbers: Vec<i32> = crate::model::ModEntry::all(manifest)
        .iter()
        .map(|m| crate::addons::slot_number(&m.file))
        .collect();
    for s in &ctx.scan.slots {
        let goes = match s.kind {
            SlotKind::Pack => true,
            SlotKind::Parts => !keep_own || numbers.contains(&s.slot),
            SlotKind::Foreign => !keep_own,
        };
        for f in s.files.iter().filter(|_| goes) {
            files.push(Change {
                path: f.path.clone(),
                want: Want::Gone,
            });
        }
    }

    // the own mods that an install switched off come back, over a file of the pack's where one has their name
    let off = if keep_own {
        switched_off::find(ctx, manifest, env)
    } else {
        Default::default()
    };
    for c in off.files {
        files.retain(|f| f.path != c.path);
        files.push(c);
    }
    if off.mods > 0 {
        notes.push(OFF_BACK.into());
    }
    if off.moved {
        notes.push(OFF_MOVED.into());
    }
    if off.lost {
        notes.push(OFF_LOST.into());
    }

    // gameinfo.gi: Valve's own, with the lines for the player's own mods if any stay
    let have = std::fs::read(&ctx.gameinfo_path).unwrap_or_default();
    let (mut text, current) = valves_own(ctx, env, &have);
    if keep_own && (of(SlotKind::Foreign).next().is_some() || off.mods > 0) {
        match valve::with_addons(&ps::decode(&text)) {
            Some(with) => text = with.into_bytes(),
            None => notes
                .push("Your own mods stay in the addons folder, but the game does not load them now.".into()),
        }
    }
    if text != have {
        files.push(Change {
            path: ctx.gameinfo_path.clone(),
            want: Want::Bytes(text),
        });
    }

    // the player's own settings from before the pack
    let before = journal::before_pack(&env.backup_root, &ctx.game_path);
    let copy = |path: &Path| before.as_ref().map(|d| pj(d, &place_of(ctx, path)));
    // a first install that started clean left none of their lines in the file, so the old one comes back whole
    let clean = ps::truthy(crate::quality::record(Some(ctx), "cleanStart"));
    let mut autoexec_back = false;
    if let Some(now) = ctx.user_autoexec.as_deref().filter(|_| block) {
        let theirs = copy(&ctx.autoexec_path).filter(|c| c.is_file());
        let text = theirs.as_deref().and_then(ps::read_text);
        let own = match text.as_deref().filter(|_| clean) {
            Some(before) => {
                autoexec_back = true;
                autoexec::before_and_since(before, &autoexec::without_pack(now, None))
            }
            None => autoexec::without_pack(now, text.as_deref()),
        };
        let want = if let Some(theirs) = theirs.filter(|_| text.as_ref() == Some(&own)) {
            // to the byte, whatever its encoding, and an empty one too
            Want::Bytes(std::fs::read(theirs).unwrap_or_else(|_| own.into_bytes()))
        } else if own.is_empty() {
            Want::Gone
        } else {
            Want::Bytes(ctx.encode(&ctx.autoexec_path, &own))
        };
        files.push(Change {
            path: ctx.autoexec_path.clone(),
            want,
        });
    }
    // for the words about them: whose video.txt goes for good, and whose is there from before the pack
    let (mut gone, mut account_gone, mut back, mut later, mut unread) = (false, false, false, false, false);
    let mut missed = before.as_ref().is_some_and(|d| {
        // an account that is not on this PC now, or Steam is not found
        let is_here = |p: &Path| ctx.userdata_videos.iter().any(|v| pj(d, &place_of(ctx, v)) == p);
        ps::dir_items(&d.join("userdata"))
            .unwrap_or_default()
            .iter()
            .map(|a| a.path.join("video.txt"))
            .any(|copy| copy.is_file() && !is_here(&copy))
    });
    for path in std::iter::once(&ctx.video_path).chain(&ctx.userdata_videos) {
        let theirs = before
            .as_ref()
            .map(|d| journal::first_copy(&env.backup_root, d, path, &place_of(ctx, path)));
        if !path.is_file() {
            // deleted since the install: not put back, but the copy is there
            missed |= matches!(theirs, Some(FirstCopy::At(_)));
            continue;
        }
        // a Steam account that is new since the last install: the pack has never written there
        if theirs == Some(FirstCopy::Never) {
            later = true;
            continue;
        }
        let want = match theirs {
            Some(FirstCopy::At(c)) => {
                // (a file that OneDrive keeps online only, with no connection)
                let Ok(bytes) = std::fs::read(&c) else {
                    unread = true;
                    continue;
                };
                back = true;
                Want::Bytes(this_card(ctx, manifest, path, bytes))
            }
            _ => {
                gone = true;
                account_gone |= *path != ctx.video_path;
                Want::Gone
            }
        };
        if !matches!(&want, Want::Bytes(b) if std::fs::read(path).is_ok_and(|now| now == *b)) {
            files.push(Change {
                path: path.clone(),
                want,
            });
        }
    }
    let mut say = |said: &str| notes.push(said.into());
    if unread {
        say(UNREAD);
    }
    if missed {
        say(MISSED);
    }
    if before.is_none() && gone {
        say(NO_BACKUP);
    } else if account_gone && back && !unread && !missed {
        say(ACCOUNT_BACK);
    } else if account_gone && (back || later || unread || missed) {
        say(ACCOUNT);
    } else if gone && !(back || later || unread || missed) {
        say(NONE_BEFORE);
    }

    let own_record = state
        .and_then(|s| s.sol_own_record.clone())
        .filter(|_| !maps.is_empty());
    for path in [Some(record), Some(map_record), own_record]
        .into_iter()
        .flatten()
        .filter(|p| p.is_file())
    {
        files.push(Change {
            path,
            want: Want::Gone,
        });
    }
    if rows().any(|r| r.class == maps::MapClass::Foreign) {
        notes.push("A map of another mod stays in addons\\maps.".into());
    }
    let way = RemoveWay {
        mods: of(SlotKind::Pack).count(),
        own: of(SlotKind::Foreign).count(),
        back: off.mods,
        sol: maps.iter().map(|r| r.bytes).sum(),
        sol_back: false,
        size: files.iter().filter_map(|c| fsops::length(&c.path).ok()).sum(),
        autoexec_back,
    };
    Some(Removal {
        way,
        files,
        maps,
        notes,
        current,
    })
}

/// A video.txt from before the pack, for the graphics card that is in the PC now: another one's lines crash the game.
fn this_card(ctx: &Context, manifest: &Value, path: &Path, before: Vec<u8>) -> Vec<u8> {
    let (old, now) = (ps::decode(&before), ps::read_text(path).unwrap_or_default());
    let (was, is) = (video::read(Some(&old)), video::read(Some(&now)));
    let mut set = video::Values::default();
    let mut drop = Vec::new();
    for key in ps::list(ps::prop(manifest, "videoHardwareKeys"))
        .into_iter()
        .map(|k| ps::str_of(Some(k)))
    {
        match (was.get(&key), is.get(&key)) {
            (a, b) if a == b => {}
            (None, Some(_)) => {}
            (_, Some(v)) => set.set(key, v),
            (_, None) => drop.push(key),
        }
    }
    if set.is_empty() && drop.is_empty() {
        return before;
    }
    ctx.encode(path, &video::merge(&old, &set, &drop))
}

/// Valve's gameinfo.gi for the game version that is installed, and whether that is certain. `have` is the file in the
/// game: when it is Valve's, Steam has put it there.
fn valves_own(ctx: &Context, env: &Env, have: &[u8]) -> (Vec<u8>, bool) {
    let now = steam::build(&ctx.citadel);
    let mut all: Vec<(Vec<u8>, bool)> = Vec::new();
    if ctx.gameinfo_is_stock && !have.is_empty() {
        all.push((valve::without_addons_bytes(have.to_vec()), true));
    }
    let backups = journal::valve_gameinfos(&env.backup_root).into_iter();
    all.extend(backups.map(|(file, of)| (file, !now.is_empty() && of == now)));
    let built_in = valve::GAMEINFO_BUILDS.contains(&now.as_str());
    all.push((valve::GAMEINFO.to_vec(), built_in));
    let lists = steam::Lists::read(&ctx.game_path, env.steam_path.as_deref());
    let says: Vec<Option<bool>> = all.iter().map(|(file, _)| lists.has(file)).collect();
    let at = |ok: &dyn Fn(usize) -> bool| (0..all.len()).find(|i| ok(*i));
    let listed = at(&|i| says[i] == Some(true));
    let sure = listed.or_else(|| at(&|i| says[i].is_none() && all[i].1));
    (all.swap_remove(sure.unwrap_or(0)).0, sure.is_some())
}

/// What can be done now. Compares files, which takes a moment.
pub fn ways(ctx: Option<&Context>, manifest: &Value, env: &Env) -> Ways {
    let undo = ctx.and_then(|c| next_undo(c, manifest, env)).map(|u| u.way);
    let remove = ctx.and_then(|c| {
        let mut out = removal(c, manifest, env, true)?;
        out.way.sol_back = places(c, manifest, env).saved(&out.maps);
        Some(out.way)
    });
    let backups = journal::backups(&env.backup_root, ctx.map(|c| c.game_path.as_path()));
    Ways {
        undo,
        remove,
        backups,
    }
}

/// Why it did not work, and whether everything is as before.
struct Failed {
    why: String,
    untouched: bool,
}

impl From<String> for Failed {
    fn from(why: String) -> Failed {
        Failed { why, untouched: true }
    }
}

impl From<Broken> for Failed {
    fn from(b: Broken) -> Failed {
        Failed {
            untouched: b.problems.is_empty(),
            why: [vec![b.why], b.problems].concat().join(" "),
        }
    }
}

/// Copies files into a backup folder and checks every copy by its hash.
fn copy_first(ctx: &Context, dir: &Path, files: &[&Path]) -> Result<Vec<(PathBuf, String)>, String> {
    let mut copies = Vec::new();
    for path in files {
        copies.push(backup::copy_unsettled(path, dir, &place_of(ctx, path))?);
    }
    fsops::settle_all(&copies)?;
    let both: Vec<&Path> = copies
        .iter()
        .zip(files)
        .flat_map(|(copy, path)| [copy, *path])
        .collect();
    let mut shas = journal::shas(&both).into_iter();
    let mut out = Vec::new();
    for (path, copy) in files.iter().zip(&copies) {
        let sha = shas.next().unwrap_or(Ok(None))?.unwrap_or_default();
        if shas.next().unwrap_or(Ok(None))?.as_ref() != Some(&sha) {
            return Err(format!(
                "The copy of {} is not the same as the file.",
                path.display()
            ));
        }
        out.push((copy.clone(), sha));
    }
    Ok(out)
}

/// The steps of the bar. Its text is one line without a number in it.
struct Bar<'a> {
    events: &'a mut dyn FnMut(Event),
    text: &'static str,
    /// Bytes of the maps that are written, and how many are done with.
    total: u64,
    done: u64,
    last: (PathBuf, u64),
}

impl Bar<'_> {
    fn new(events: &mut dyn FnMut(Event)) -> Bar<'_> {
        Bar {
            events,
            text: "",
            total: 0,
            done: 0,
            last: Default::default(),
        }
    }
    fn at(&mut self, text: &'static str, percent: f64) {
        self.text = text;
        (self.events)(Event::Progress {
            text,
            percent,
            left: None,
        });
    }
    /// `n` bytes of the map at `path` are written.
    fn wrote(&mut self, path: &Path, n: u64) {
        if self.last.0 != path {
            self.done += self.last.1;
            self.last.0 = path.to_path_buf();
        }
        self.last.1 = n;
        let part = (self.done + n) as f64 / self.total.max(1) as f64;
        self.at(self.text, 15.0 + 75.0 * part.min(1.0));
    }
}

/// Removes the folders that are empty now, the innermost first.
fn drop_empty(dirs: &[PathBuf]) {
    let mut dirs: Vec<&PathBuf> = dirs.iter().collect();
    dirs.sort_by_key(|d| std::cmp::Reverse(d.components().count()));
    // (Windows deletes a junction whatever is behind it: a player's addons folder can be one)
    for d in dirs.into_iter().filter(|d| !journal::is_link(d)) {
        // (fails for one that is not empty)
        let _ = std::fs::remove_dir(d);
    }
}

fn answer(what: &str, options: &Options, result: Result<Went, Failed>) -> Went {
    match result {
        Ok(went) => {
            log_line(
                options,
                &format!("{what} finished. Backup: {}", went.backup.display()),
            );
            for n in &went.notes {
                log_line(options, &format!("  {n}"));
            }
            went
        }
        Err(e) if e.untouched && e.why == RUNNING => running(),
        Err(e) => {
            log_error(options, what, &e.why);
            Went {
                untouched: e.untouched,
                why: e.why,
                ..Default::default()
            }
        }
    }
}

fn running() -> Went {
    Went {
        running: true,
        untouched: true,
        why: RUNNING.into(),
        ..Default::default()
    }
}

/// Asked right before the first file moves, which can be minutes after the start: the game is still closed, and the
/// files are still those that were looked at.
fn as_seen(options: &Options, seen: &[(PathBuf, Option<String>)]) -> Result<(), String> {
    if (options.game_running)() {
        return Err(RUNNING.into());
    }
    let paths: Vec<&PathBuf> = seen.iter().map(|(path, _)| path).collect();
    for ((path, sha), now) in seen.iter().zip(journal::shas(&paths)) {
        if now? != *sha {
            return Err(format!(
                "The file {} has changed just now. Try again.",
                leaf(path)
            ));
        }
    }
    Ok(())
}

/// Puts the game back to how it was before the last install (or removal) that was not undone yet. `ctx` must be
/// fresh.
pub fn undo(
    ctx: &Context,
    manifest: &Value,
    env: &Env,
    options: &Options,
    events: &mut dyn FnMut(Event),
) -> Went {
    if (options.game_running)() {
        return running();
    }
    let mut bar = Bar::new(events);
    let mut run = || -> Result<Went, Failed> {
        bar.at("Looking at your files", 0.0);
        let Some(u) = next_undo(ctx, manifest, env) else {
            return Err(String::from("There is nothing to undo.").into());
        };
        if !u.way.blocked.is_empty() {
            return Err(u.way.blocked.into());
        }
        let root = &env.backup_root;
        close_after(ctx, env, &u.dir)?;
        let mut saved = None;
        if !u.save.is_empty() {
            bar.at("Saving your files", 5.0);
            let (dir, prev) = journal::new_folder(root)?;
            let files: Vec<&Path> = u.save.iter().map(PathBuf::as_path).collect();
            let save = || {
                let copies = copy_first(ctx, &dir, &files)?;
                let put: Vec<_> = copies
                    .into_iter()
                    .map(|(c, _)| c)
                    .zip(u.save.iter().cloned())
                    .collect();
                backup::write_how_to(&dir, "going back", &put, &[], &[])?;
                Journal::bare("undo", prev.clone()).write(&dir, journal::UNDONE)
            };
            if let Err(e) = save() {
                let _ = journal::delete_folder(&dir);
                return Err(e.into());
            }
            saved = Some(dir);
        }
        bar.at("Putting your files back", 15.0);
        bar.total = u.map_bytes;
        let still = || as_seen(options, &u.seen);
        if let Err(e) = swap::apply(
            root,
            &u.changes,
            &mut |path, n| bar.wrote(path, n),
            &still,
            Some((&leaf(&u.dir), true)),
        ) {
            let failed = Failed::from(e);
            if let Some(dir) = saved.filter(|_| failed.untouched) {
                let _ = journal::delete_folder(&dir);
            }
            return Err(failed);
        }
        drop_empty(&u.made);
        if let Err(e) = journal::close(&u.dir) {
            log_error(options, "Noting that the install is undone", &e);
        }
        bar.at("Undone", 100.0);
        Ok(Went {
            ok: true,
            notes: u.way.stays,
            backup: u.dir,
            ..Default::default()
        })
    };
    let result = run();
    answer("Undo", options, result)
}

/// Takes everything of the pack out of the game and leaves it as Valve ships it, with the player's own settings from
/// before the pack. `keep_own`: their own mods stay and keep loading. `ctx` must be fresh.
pub fn remove(
    ctx: &Context,
    manifest: &Value,
    env: &Env,
    keep_own: bool,
    options: &Options,
    events: &mut dyn FnMut(Event),
) -> Went {
    if (options.game_running)() {
        return running();
    }
    let mut bar = Bar::new(events);
    let mut run = || -> Result<Went, Failed> {
        bar.at("Looking at your files", 0.0);
        if let Some(why) = ctx
            .unreadable
            .first()
            .or(ctx.scan_error.as_ref())
            .or(ctx.maps.error.as_ref())
        {
            return Err(why.clone().into());
        }
        let Some(mut r) = removal(ctx, manifest, env, keep_own) else {
            return Err(String::from("Nothing of the pack is in the game.").into());
        };
        let root = &env.backup_root;
        fsops::make_dir(root)?;
        let free = maps::free_bytes(root);
        if free >= 0 && (free as u64) < r.way.size + (64 << 20) {
            return Err(String::from("There is not enough free space for the backup.").into());
        }
        bar.at("Saving your files", 5.0);
        let (dir, prev) = journal::new_folder(root)?;
        let mut seen = Vec::new();
        let mut save = || -> Result<(), String> {
            let mut note = Journal {
                game: ps::show(&ctx.game_path),
                build: if r.current {
                    steam::build(&ctx.citadel)
                } else {
                    String::new()
                },
                ..Journal::bare("removal", prev.clone())
            };
            let there: Vec<&Path> = r
                .files
                .iter()
                .map(|c| c.path.as_path())
                .filter(|p| p.is_file())
                .collect();
            let mut copies = copy_first(ctx, &dir, &there)?.into_iter();
            let mut put = Vec::new();
            let mut new = Vec::new();
            for c in &r.files {
                let was = if there.contains(&c.path.as_path()) {
                    copies.next()
                } else {
                    new.push(c.path.clone());
                    None
                };
                seen.push((c.path.clone(), was.as_ref().map(|(_, sha)| sha.clone())));
                if let Some((copy, _)) = &was {
                    put.push((copy.clone(), c.path.clone()));
                }
                note.files.push(FileNote {
                    path: c.path.clone(),
                    kind: kind_of(ctx, &c.path),
                    was: was.map(|(copy, sha)| (journal::inside(&dir, &copy), sha)),
                    now: match &c.want {
                        Want::Bytes(b) => Some(digest::hex(&digest::sha256_of(b))),
                        Want::Copy(_, sha) => Some(sha.clone()),
                        _ => None,
                    },
                });
            }
            let record = maps::read_map_record(&ctx.citadel);
            for row in &r.maps {
                let was = Some(mapback::keep(&dir, row, &row.target, record.as_ref())?);
                note.maps.push(MapNote {
                    path: row.target.clone(),
                    was,
                    long: Some(row.bytes),
                    now: None,
                });
                r.files.push(Change {
                    path: row.target.clone(),
                    want: Want::Gone,
                });
            }
            backup::write_how_to(&dir, "taking the pack out", &put, &new, &[])?;
            // before anything changes: should this be cut off, nothing has changed yet and there is nothing to undo
            note.write(&dir, journal::UNDO)?;
            journal::copied(&dir)
        };
        if let Err(e) = save() {
            let _ = journal::delete_folder(&dir);
            return Err(e.into());
        }
        bar.at("Taking the pack out", 60.0);
        let still = || as_seen(options, &seen);
        if let Err(e) = swap::apply(root, &r.files, &mut |_, _| {}, &still, Some((&leaf(&dir), false))) {
            let failed = Failed::from(e);
            if failed.untouched {
                let _ = journal::delete_folder(&dir);
            }
            return Err(failed);
        }
        drop_empty(&[ctx.addons_dir.join("maps"), ctx.addons_dir.clone()]);
        bar.at("Removed", 100.0);
        Ok(Went {
            ok: true,
            notes: r.notes,
            check: !r.current,
            backup: dir,
            ..Default::default()
        })
    };
    let result = run();
    answer("Remove everything", options, result)
}

/// Deletes old backups: of `names`, those that `ways` still counts as old.
pub fn clean(ctx: Option<&Context>, env: &Env, names: &[String]) -> Cleaned {
    journal::clean(&env.backup_root, ctx.map(|c| c.game_path.as_path()), names)
}

/// Was an install, an undo or a removal cut off?
pub fn unfinished(env: &Env) -> bool {
    unfinished_in(&env.backup_root)
}

/// The same by the folder of the backups, before anything else of this PC is read.
pub fn unfinished_in(backups: &Path) -> bool {
    swap::unfinished(backups) || cut::unfinished(backups)
}

fn half_written(env: &Env) -> impl Iterator<Item = PathBuf> {
    [
        swap::half_written(&env.backup_root),
        cut::half_written(&env.backup_root),
    ]
    .into_iter()
    .filter(|list| list.is_file())
}

/// Power can go between a list being written and getting its name. `recover` is only called when the list is there, so
/// such a file would stay: nothing reads it.
pub fn untidy(env: &Env) -> bool {
    half_written(env).next().is_some()
}

/// Clears that away. Call it like `recover`: never while an install, an undo or a removal runs.
pub fn tidy(env: &Env) {
    for list in half_written(env) {
        // (the next change writes over one that is held)
        let _ = fsops::remove(&list);
    }
}

/// Finishes an undo or a removal that was cut off. Call it before the game is read, and never while one runs. True
/// when there was one. `game`: the game folder, once it is known.
pub fn recover(env: &Env, game: Option<&Path>) -> Result<bool, String> {
    swap::recover(&env.backup_root, game)
}

/// Puts back what an install that was cut off had changed. Call it like `recover`. True when that is done. The install
/// log beside the backups says what it did, what it left alone and why.
pub fn recover_install(env: &Env, game: Option<&Path>) -> Result<bool, String> {
    cut::recover(&env.backup_root, game, &env.temp_dir)
}
