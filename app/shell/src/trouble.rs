//! What went wrong, in the player's words: what happened and what to do about it, in a sentence or two, without
//! paths. The library and the downloads name their reasons as the log has them; those stay as they are, and are kept
//! here beside the sentence they became, for "Copy details" (see details.rs).
//!
//! The library's reasons are matched by their exact words, which are the old script's and don't change, and by
//! Windows' error numbers, because Windows words them in the player's language. tests/trouble.rs gets each reason
//! from the function that makes it, so that a change there is noticed.
use crate::Mods;
use crate::fetch::{self, Fetch};
use crate::setup::Session;
use crate::update::{Store, Update};
use dlpack_core::ps;
use dlpack_words::{t, tf};
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};

/// The folders a reason can be about.
#[derive(Clone, Debug, Default)]
pub struct Places {
    pub backup: Option<PathBuf>,
    pub game: Option<PathBuf>,
    pub steam: Option<PathBuf>,
    pub temp: Option<PathBuf>,
    pub pack: Option<PathBuf>,
    /// Where downloads go. A reason that names no file is about the first of them.
    pub saved: Vec<PathBuf>,
}

impl Places {
    pub fn of(session: &Session) -> Places {
        let env = &session.env;
        Places {
            backup: Some(env.backup_root.clone()),
            game: session.game.clone(),
            steam: env.steam_path.clone(),
            temp: Some(env.temp_dir.clone()),
            pack: Some(session.pack.dir.clone()),
            saved: env.sol_cache_dirs.clone(),
        }
    }

    pub fn downloads(store: Option<&Store>) -> Places {
        Places {
            saved: store.map(|s| s.dir.clone()).into_iter().collect(),
            ..Places::default()
        }
    }

    fn place(&self, path: Option<&str>) -> Place {
        let Some(path) = path else {
            return if self.saved.is_empty() {
                Place::Elsewhere
            } else {
                Place::Saved
            };
        };
        let within = |dir: &Option<PathBuf>| dir.as_deref().is_some_and(|d| under(path, d));
        // the game can be inside Steam's folder, and in a practice folder all of them are inside one
        if within(&self.backup) {
            Place::Backup
        } else if within(&self.game) {
            Place::Game
        } else if within(&self.steam) {
            Place::Steam
        } else if within(&self.pack) {
            Place::Pack
        } else if self.saved.iter().any(|d| under(path, d)) {
            Place::Saved
        } else if within(&self.temp) {
            Place::Temp
        } else {
            Place::Elsewhere
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Place {
    Backup,
    Game,
    Steam,
    Temp,
    Pack,
    Saved,
    Elsewhere,
}

/// `path` is `dir` or inside it, as Windows compares: either slash, and letter case doesn't count.
fn under(path: &str, dir: &Path) -> bool {
    let plain = |p: &str| {
        let p = p.replace('\\', "/").to_lowercase();
        p.trim_start_matches("//?/").trim_end_matches('/').to_string()
    };
    let (path, dir) = (plain(path), plain(&dir.to_string_lossy()));
    !dir.is_empty()
        && path
            .strip_prefix(&dir)
            .is_some_and(|r| r.is_empty() || r.starts_with('/'))
}

/// What the system said about a file, a folder or a drive.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Fault {
    Denied,
    /// The drive can only be read.
    Protected,
    InUse,
    Full,
    Missing,
    InTheWay,
    /// Stopped by an antivirus program.
    Blocked,
    /// The drive could not read or write.
    Broken,
    /// The drive or the network folder is not there any more.
    Gone,
}

/// Windows' error numbers, or Linux' for the tests and the windowless build.
pub fn fault_of(code: i32, windows: bool) -> Option<Fault> {
    Some(if windows {
        match code {
            5 | 65 => Fault::Denied,
            19 => Fault::Protected,
            32 | 33 | 1224 => Fault::InUse,
            39 | 112 | 1295 => Fault::Full,
            2 | 3 => Fault::Missing,
            80 | 183 | 267 => Fault::InTheWay,
            225 | 226 | 1260 | 4551 => Fault::Blocked,
            23 | 483 | 1117 | 1392 => Fault::Broken,
            15 | 21 | 53 | 55 | 64 | 67 | 433 | 1167 => Fault::Gone,
            _ => return None,
        }
    } else {
        match code {
            1 | 13 => Fault::Denied,
            30 => Fault::Protected,
            16 | 26 => Fault::InUse,
            28 | 122 => Fault::Full,
            2 => Fault::Missing,
            17 | 20 | 21 => Fault::InTheWay,
            5 => Fault::Broken,
            _ => return None,
        }
    })
}

fn between<'a>(text: &'a str, start: &str, end: &str) -> Option<&'a str> {
    let (_, rest) = text.split_once(start)?;
    rest.split_once(end).map(|(inside, _)| inside)
}

/// The number in "... (os error 5)", and what stands before it.
fn os_code(raw: &str) -> Option<(&str, i32)> {
    let (before, rest) = raw.rsplit_once("(os error ")?;
    Some((before, rest.split_once(')')?.0.parse().ok()?))
}

/// The path in "C:\a\b.txt: Windows' words", or the name in "b.vpk: Windows' words".
fn path_before(text: &str) -> Option<&str> {
    let b = text.as_bytes();
    let drive = (0..b.len().saturating_sub(2))
        .find(|&i| {
            b[i].is_ascii_alphabetic()
                && b[i + 1] == b':'
                && matches!(b[i + 2], b'\\' | b'/')
                && (i == 0 || !b[i - 1].is_ascii_alphanumeric())
        })
        .or_else(|| text.find(r"\\"));
    let start = drive
        .or_else(|| (0..b.len()).find(|&i| b[i] == b'/' && (i == 0 || matches!(b[i - 1], b' ' | b'\''))));
    if let Some(at) = start {
        let path = &text[at..];
        return path.find(": ").map(|end| &path[..end]);
    }
    let name = text.split_once(": ")?.0;
    (name.contains('.') && !name.contains(' ')).then_some(name)
}

/// The fault in a reason and the file it is about, if the reason is one of the system's.
fn file_fault(raw: &str) -> Option<(Fault, Option<&str>)> {
    const HELD: &str = "because it is being used by another process.";
    if let Some(path) = between(raw, "Access to the path '", "' is denied.") {
        return Some((Fault::Denied, Some(path)));
    }
    if let Some(path) = between(raw, "The process cannot access the file '", &format!("' {HELD}")) {
        return Some((Fault::InUse, Some(path)));
    }
    if raw.contains(&format!("The process cannot access the file {HELD}")) {
        return Some((Fault::InUse, None));
    }
    if let Some(path) = between(raw, "Cannot find path '", "' because it does not exist.") {
        return Some((Fault::Missing, Some(path)));
    }
    let (before, code) = os_code(raw)?;
    Some((fault_of(code, cfg!(windows))?, path_before(before)))
}

/// The file's or folder's own name, without what the app adds to a file it is still writing.
fn leaf(path: &str) -> &str {
    let name = path.trim_end_matches(['\\', '/']);
    let name = name.rsplit(['\\', '/']).next().unwrap_or(name);
    [".part", ".dlp_new", ".dlp_old"]
        .iter()
        .find_map(|end| name.strip_suffix(end))
        .unwrap_or(name)
}

/// "C:" of a Windows path.
fn drive(path: &str) -> Option<String> {
    let path = path.trim_start_matches(r"\\?\");
    let b = path.as_bytes();
    (b.len() > 1 && b[0].is_ascii_alphabetic() && b[1] == b':').then(|| path[..2].to_uppercase())
}

const BACKUP: &str = "The app could not write to its backup folder. Windows' ransomware protection or OneDrive may be blocking it. Allow the app there, then try again.";
const UNKNOWN: &str = "The app does not know this problem. Try again. If it comes back, copy the details and send them to a friend who can help.";

fn file_text(fault: Fault, path: Option<&str>, at: &Places) -> String {
    let place = at.place(path);
    let name = path.map(leaf).filter(|n| !n.is_empty());
    let known = name.unwrap_or_else(|| t("one of the files"));
    let dir = match place {
        Place::Backup => &at.backup,
        Place::Game => &at.game,
        Place::Steam => &at.steam,
        Place::Temp => &at.temp,
        Place::Pack => &at.pack,
        Place::Saved | Place::Elsewhere => &at.saved.first().cloned(),
    };
    let letter = path
        .and_then(drive)
        .or_else(|| dir.as_deref().and_then(|d| drive(&ps::show(d))));
    let unnamed = || match place {
        Place::Backup => t("The drive with the backup folder"),
        Place::Game => t("The drive Deadlock is on"),
        Place::Steam => t("The drive Steam is on"),
        _ => t("The drive"),
    };
    let disk = letter.map_or_else(|| unnamed().to_string(), |d| tf!("Drive {d}", d = d));
    // what is the matter with the drive is so for every folder on it
    match (fault, place) {
        (Fault::Full, _) => {
            return tf!(
                "{disk} is full. Make some room on it, then try again.",
                disk = disk
            );
        }
        (Fault::Gone, _) => {
            return tf!("{disk} is gone. Connect it again, then try again.", disk = disk);
        }
        (Fault::Protected, _) => {
            return tf!(
                "{disk} is write-protected. Take the protection off, then try again.",
                disk = disk
            );
        }
        (Fault::Broken, _) => {
            return tf!(
                "{disk} had trouble with {known}. Restart the PC, then try again. If it comes back, the drive may be failing.",
                disk = disk,
                known = known
            );
        }
        (Fault::Blocked, _) => {
            return tf!(
                "Windows or an antivirus program blocked {known}. Allow the app there, then try again.",
                known = known
            );
        }
        (Fault::InUse, Place::Game | Place::Steam | Place::Elsewhere) => {
            let what = name.unwrap_or_else(|| t("one of the game's files"));
            return tf!(
                "Another program is using {what}. Most likely Deadlock or Steam is still closing. Wait a moment, then try again.",
                what = what
            );
        }
        (Fault::InUse, Place::Backup) => {
            return tf!(
                "Another program is using {known} in the backup folder. It may be OneDrive. Wait a moment, then try again.",
                known = known
            );
        }
        (Fault::InUse, _) => {
            return tf!(
                "Another program is using {known}. It may be an antivirus program. Wait a moment, then try again.",
                known = known
            );
        }
        // Windows' ransomware protection says "not found" for what it doesn't let an app write
        (_, Place::Backup) => return t(BACKUP).into(),
        _ => {}
    }
    let folder = match place {
        Place::Game => t(" in the game folder"),
        Place::Steam => t(" in the Steam folder"),
        _ => "",
    };
    match (fault, place) {
        (Fault::Missing, Place::Pack) => pack_misses(known),
        (_, Place::Pack) => tf!(
            "Windows did not let the app read {known}, one of its own files. An antivirus program may be blocking it. Allow the app there, then try again.",
            known = known
        ),
        (_, Place::Saved) => t(
            "Windows did not let the app save its downloads. An antivirus program may be blocking it. Allow the app there, then try again.",
        )
        .into(),
        (_, Place::Temp) => t(
            "Windows did not let the app write to the folder for temporary files. Restart the PC, then try again.",
        )
        .into(),
        (Fault::Missing, _) => tf!(
            "{known} was there a moment ago and is gone now. Steam may be updating Deadlock. Wait until it is done, then try again.",
            known = known
        ),
        (Fault::InTheWay, _) => tf!(
            "Something else named {known} is in the way{folder}. Move it out of there, then try again.",
            known = known,
            folder = folder
        ),
        _ => tf!(
            "Windows did not let the app open {known}{folder}. Close Deadlock and Steam, then try again. If that does not help, restart the PC.",
            known = known,
            folder = folder
        ),
    }
}

fn pack_misses(name: &str) -> String {
    tf!(
        "The pack on this PC is missing {name}. Close the app and open it again. If that does not help, wait for a newer pack.",
        name = name
    )
}

/// The status in "The remote server returned an error: (404) Not Found."
fn server_code(raw: &str) -> Option<&str> {
    between(raw, "The remote server returned an error: (", ")")
}

/// Project Sol's own reasons: see install/sol.rs and maps.rs in the library.
fn sol_text(raw: &str, at: &Places) -> Option<String> {
    let game_drive = at.game.as_deref().and_then(|d| drive(&ps::show(d)));
    let needs = |on: String| {
        let need = between(raw, "it needs ", " GB")?;
        let free = between(raw, " GB, ", " GB are free");
        let free = free
            .map(|f| tf!(", and {f} GB are free", f = f))
            .unwrap_or_default();
        Some(tf!(
            "Project Sol needs {need} GB on {on}{free}. Make some room, or pick another lighting.",
            need = need,
            on = on,
            free = free
        ))
    };
    if raw.starts_with("Not enough free space on the drive Deadlock is on for Project Sol:") {
        return needs(game_drive.map_or_else(
            || t("the drive Deadlock is on").into(),
            |d| tf!("drive {d}", d = d),
        ));
    }
    if let Some(dir) = between(
        raw,
        "Not enough free space for the Project Sol download in ",
        ": it needs ",
    ) {
        return needs(drive(dir).map_or_else(
            || t("the drive for its download").into(),
            |d| tf!("drive {d}", d = d),
        ));
    }
    if let Some(rest) = raw.strip_prefix("Project Sol could not be downloaded (") {
        let inner = rest.split("). Nothing was installed.").next().unwrap_or(rest);
        if let Some(code) = server_code(inner) {
            return Some(tf!(
                "GitHub did not hand out Project Sol (error {code}). Try again later, or pick another lighting.",
                code = code
            ));
        }
        if inner.contains("error sending request") {
            return Some(
                t("GitHub could not be reached for the Project Sol download. Check your connection and try again, or pick another lighting.")
                    .into(),
            );
        }
        return Some(match file_fault(inner) {
            Some((fault, Some(path))) => file_text(fault, Some(path), at),
            _ => t("The Project Sol download broke off. Try again and it carries on where it stopped, or pick another lighting.")
                .into(),
        });
    }
    if raw.starts_with("No folder could be written for the Project Sol download") {
        return Some(
            t("Windows did not let the app save the Project Sol download. An antivirus program may be blocking it. Allow the app there, or pick another lighting.")
                .into(),
        );
    }
    if raw.starts_with("The file downloaded from GitHub is not Project Sol ") {
        return Some(
            t("Project Sol on GitHub is not what this pack was made for. Pick another lighting until there is a newer pack.")
                .into(),
        );
    }
    if raw.contains(" map already installed is not Sol's own file any more") {
        return Some(
            t("Something else has changed the Project Sol map in your game. Pick another lighting and install, then pick Project Sol again.")
                .into(),
        );
    }
    if raw.starts_with("The Project Sol download is damaged")
        || raw.starts_with("The Project Sol download has no ")
        || raw.contains(" map in the download is damaged")
        || raw.starts_with("The Project Sol download is missing.")
    {
        return Some(
            t("The Project Sol download was damaged, so it was thrown away. Try again and the app downloads it anew.")
                .into(),
        );
    }
    if let Some(list) = between(
        raw,
        " was made for Valve's ",
        " as it was before the last game update",
    ) {
        return Some(tf!(
            "Deadlock has updated {list} since Project Sol was made. Pick another lighting until Sol is updated too.",
            list = list
        ));
    }
    let map = between(raw, "Valve's own ", " map file is missing.")?;
    Some(tf!(
        "The game's own {map} map is missing. Have Steam verify Deadlock's files, then try again.",
        map = map
    ))
}

/// The downloads' reasons: see fetch.rs and update.rs.
fn net_text(raw: &str) -> Option<String> {
    let what = if raw.starts_with("A file was not given.") {
        t("one of the files")
    } else if raw.starts_with("GitHub did not give the list") {
        t("the list of versions")
    } else {
        t("the download")
    };
    if let Some(code) = server_code(raw) {
        return Some(tf!(
            "GitHub did not hand out {what} (error {code}). Try again in a few minutes.",
            what = what,
            code = code
        ));
    }
    if raw.starts_with("The download did not start.") {
        return Some(t("GitHub could not be reached. Check your connection, then try again.").into());
    }
    raw.ends_with(" download was cut off.")
        .then(|| t("The download was cut off. Check your connection, then try again.").into())
}

/// What the library says about the pack and the player's own mods: see plan.rs, addons.rs, context.rs.
fn pack_text(raw: &str) -> Option<String> {
    if raw.contains("manifest.json") {
        return Some(
            t("The app can't read the pack on this PC. Close the app and open it again. If that does not help, look for a newer app.")
                .into(),
        );
    }
    if let Some((path, _)) = raw.split_once(" is missing from the bundle.") {
        let path = path.strip_prefix("The colour file ").unwrap_or(path);
        return Some(pack_misses(leaf(path)));
    }
    if raw.starts_with("The pack has no ") || raw.starts_with("This pack has no ") {
        return Some(
            t("This pack has no file for one of your picks. Pick something else, or use everything recommended.")
                .into(),
        );
    }
    if raw.starts_with("There is no free number in the addons folder ") {
        return Some(
            t("There is no room left for all of your own mods. Switch one off under Your mods, then try again.")
                .into(),
        );
    }
    if let Some(path) = between(raw, "The backup of ", " is incomplete. Nothing was installed.") {
        return Some(tf!(
            "The copy of {name} in the backup is not complete. Check that the drive has room, then try again.",
            name = leaf(path)
        ));
    }
    if raw.starts_with("r_aspectratio: ") {
        return Some(t("The field of view must be a number, for example 2.4.").into());
    }
    if let Some(path) = raw.strip_suffix(" already exists.")
        && path.contains(['\\', '/'])
    {
        return Some(tf!(
            "Something else named {name} is in the way in the game folder. Try again, and the app looks at the folder anew.",
            name = leaf(path)
        ));
    }
    // a downloaded file that is gone before the set was complete
    (raw.ends_with(" is missing.") && raw.contains('/')).then(|| {
        t("One of the downloaded files is gone again. An antivirus program may have taken it. Allow the app there, then try again.")
            .into()
    })
}

/// What undoing, taking out and cleaning up say: see install/back.rs, swap.rs, mapback.rs and journal.rs.
fn back_text(raw: &str, at: &Places) -> Option<String> {
    // the reason behind these is one of the library's too
    for head in [
        "Project Sol's maps stay as they are. ",
        "Project Sol's maps don't come back. ",
    ] {
        if let Some(why) = raw.strip_prefix(head) {
            return Some(format!("{}{}", t(head), translate(why, at)));
        }
    }
    // these name a mod's file, and are the player's words already
    if raw.ends_with(" was changed by something else since then, so this can't be undone.")
        || raw.starts_with("The backup from then is incomplete: ")
    {
        return Some(in_words(raw));
    }
    if raw == "There is not enough free space for the backup." {
        return Some(file_text(
            Fault::Full,
            at.backup.as_deref().map(ps::show).as_deref(),
            at,
        ));
    }
    if raw == "A map of another mod stays in addons\\maps." {
        return Some(t("A map of another mod stays in the game folder.").into());
    }
    if let Some(path) = between(raw, "The copy of ", " is not the same as the file.") {
        return Some(tf!(
            "The copy of {name} in the backup did not come out right. Check that the drive has room, then try again.",
            name = leaf(path)
        ));
    }
    if raw.starts_with("No new folder could be made in ") {
        return Some(
            t("The app could not make a new folder for its backup. Wait a moment, then try again.").into(),
        );
    }
    if raw.ends_with(" can't be reached.") {
        return Some(
            t("An undo or a removal was cut off, and the game folder is out of reach now. Connect its drive, then try again.")
                .into(),
        );
    }
    // (the note about a video.txt that stays ends like this too, and is said as it is)
    if raw.ends_with(" can't be read.") && !raw.starts_with("A video.txt ") {
        return Some(
            t("The app can't read its note about an undo or a removal that was cut off. Restart the PC, then try again. If it comes back, copy the details for a friend who can help.")
                .into(),
        );
    }
    if raw.ends_with(" is a link.") {
        return Some(
            t("One of the old backups has a link to another folder in it. The app leaves such a backup alone.")
                .into(),
        );
    }
    // Sol's maps are made again from the saved download and from the notes
    if raw.starts_with("The map record holds ")
        || raw.contains(": it has no ")
        || (raw.starts_with("Project Sol's ") && raw.ends_with(" is damaged."))
        || raw.ends_with(".tail is damaged.")
        || raw.contains(".zip: ")
    {
        return Some(
            t("What the app has saved of Project Sol's maps is damaged. A new install with another lighting still works.")
                .into(),
        );
    }
    let path = raw
        .strip_suffix(" is damaged.")
        .filter(|p| p.contains(['\\', '/']))?;
    Some(tf!(
        "The copy of {name} in the backup is damaged, so this can't be undone. A new install still works.",
        name = leaf(path)
    ))
}

/// A sentence that was written for the player already: whole, and with nothing technical in it.
fn plain(raw: &str) -> bool {
    raw.len() <= 200
        && raw.ends_with('.')
        && raw.starts_with(char::is_uppercase)
        && !raw.contains(['\\', '/', '(', '{', '"', '_', '\n'])
        && !raw.contains(" VPK")
}

/// The reasons of the library and the downloads that are the player's words already, in the window's language. In
/// English this gives `raw` back. Those without a value in them are keys of the tables as they stand.
pub fn in_words(raw: &str) -> String {
    let between = |head: &'static str, tail: &str| raw.strip_prefix(head)?.strip_suffix(tail);
    if let Some(min) = between("New mods need app ", " or newer. The mods on this PC stay.") {
        return tf!(
            "New mods need app {min} or newer. The mods on this PC stay.",
            min = min
        );
    }
    if let Some(why) = between("It could not be saved: ", ".") {
        return tf!("It could not be saved: {why}.", why = why);
    }
    if let Some(why) = raw.strip_prefix("A file was not given. ") {
        return tf!("A file was not given. {why}", why = why);
    }
    if let Some(why) = raw.strip_prefix("The new mods could not be read. ") {
        return tf!("The new mods could not be read. {why}", why = in_words(why));
    }
    if let Some(why) = raw.strip_prefix("GitHub did not give the list of versions. ") {
        return tf!("GitHub did not give the list of versions. {why}", why = why);
    }
    if let Some(why) = raw.strip_prefix("The app crashed: ") {
        let why = if why == "no reason given" { t(why) } else { why };
        return tf!("The app crashed: {why}", why = why);
    }
    if let Some(name) =
        raw.strip_suffix(" was changed by something else since then, so this can't be undone.")
    {
        return tf!(
            "{name} was changed by something else since then, so this can't be undone.",
            name = name
        );
    }
    if let Some(name) = between("The backup from then is incomplete: ", " is missing.") {
        return tf!(
            "The backup from then is incomplete: {name} is missing.",
            name = name
        );
    }
    if let Some(name) = between("The head of ", " is missing.") {
        return tf!("The head of {name} is missing.", name = name);
    }
    if let Some(name) = raw.strip_suffix(" is missing.").filter(|n| !n.contains(' ')) {
        return tf!("{name} is missing.", name = name);
    }
    t(raw).to_string()
}

/// The sentence for a reason. Without paths, whatever the reason is.
fn translate(raw: &str, at: &Places) -> String {
    let raw = raw.trim();
    sol_text(raw, at)
        .or_else(|| net_text(raw))
        .or_else(|| file_fault(raw).map(|(fault, path)| file_text(fault, path, at)))
        .or_else(|| pack_text(raw))
        .or_else(|| back_text(raw, at))
        .unwrap_or_else(|| {
            if plain(raw) {
                in_words(raw)
            } else {
                t(UNKNOWN).to_string()
            }
        })
}

/// The newest sentences with the reasons they stand for.
static SAID: Mutex<VecDeque<(String, String)>> = Mutex::new(VecDeque::new());

fn said() -> MutexGuard<'static, VecDeque<(String, String)>> {
    SAID.lock().unwrap_or_else(|p| p.into_inner())
}

/// Keeps `raw` for the details and gives the sentence back.
pub fn keep(text: String, raw: impl Into<String>) -> String {
    let raw = raw.into();
    // a sentence that is its own reason must not hide the one it was made from
    if text != raw {
        let mut said = said();
        said.push_front((text.clone(), raw));
        said.truncate(20);
    }
    text
}

/// The reason behind what the window says, if the window's words have one.
pub fn reason(window: &str) -> Option<String> {
    let said = said();
    let found = said.iter().find(|(text, _)| window.contains(text.as_str()));
    found.map(|(_, raw)| raw.clone())
}

/// What the player is told for `raw`.
pub fn say(raw: &str, at: &Places) -> String {
    keep(translate(raw, at), raw)
}

/// A plan with errors: the first one is what the player is told, the details have them all.
pub fn refused(errors: &[String], at: &Places) -> String {
    let first = errors.first().map(String::as_str).unwrap_or_default();
    keep(translate(first, at), errors.join("\n"))
}

/// An install that stopped with some files changed. The files from before are in `folder`. Without one the install can
/// be undone, and the page puts the link for that behind this.
pub fn mixed(raw: &str, folder: Option<&Path>) -> String {
    let Some(folder) = folder.map(ps::show) else {
        let text =
            t("Some of your game's files are changed now. Close Deadlock and Steam, then undo this install.");
        return keep(text.into(), raw);
    };
    let text = tf!(
        "Some of your game's files are changed now. Close Deadlock and Steam, open the backup folder {folder} and follow HOW TO RESTORE.txt.",
        folder = leaf(&folder)
    );
    keep(text, raw)
}

/// An install that ended in a crash of the app.
pub fn broke_off(raw: &str) -> String {
    let text = t(
        "Some of your game's files may be changed. Close Deadlock, open the newest folder in the backup and follow HOW TO RESTORE.txt.",
    );
    keep(text.into(), raw)
}

/// An undo or a removal that stopped with some files changed. The app finishes it before it does anything else.
pub fn halfway(raw: &str) -> String {
    let text = t(
        "Some of your game's files are changed now. Close Deadlock and Steam, then try again. The app puts your files back first.",
    );
    keep(text.into(), raw)
}

/// An undo or a removal that ended in a crash of the app. `whole`: what it left was put right at once.
pub fn back_broke_off(raw: &str, whole: bool) -> String {
    let text = if whole {
        t("The app had a problem of its own and stopped. None of your files is half changed. Try again.")
    } else {
        t(
            "Some of your game's files may be changed. Close Deadlock and Steam, then start the app again. It puts your files back first.",
        )
    };
    keep(text.into(), raw)
}

/// A clean-up of the backups that ended in a crash of the app.
pub fn clean_broke_off(raw: &str) -> String {
    let text = t(
        "The app had a problem of its own while it deleted old backups. Your game was not changed. Try again.",
    );
    keep(text.into(), raw)
}

/// Steam could not be asked to check the game's files.
pub fn no_steam_check(raw: &str) -> String {
    let text = t(
        "Windows did not let the app ask Steam. In your Steam library, open the properties of Deadlock and have its files verified there.",
    );
    keep(text.into(), raw)
}

/// The check after an install found `file` not as it was written.
pub fn not_as_written(file: &Path, raw: &str) -> String {
    let file = ps::show(file);
    let text = tf!(
        "{name} was not right after the install, so everything was put back. An antivirus program may be in the way. Try again.",
        name = leaf(&file)
    );
    keep(text, raw)
}

/// Why the first download ended.
pub fn fetch(event: Fetch, at: &Places) -> Fetch {
    match event {
        Fetch::Failed { why } => Fetch::Failed { why: say(&why, at) },
        // there are no mods on this PC that could stay. The page has the app look for a newer one at once
        Fetch::NeedsApp { why } => Fetch::NeedsApp {
            why: in_words(&why).replace(
                t("The mods on this PC stay."),
                t("The app is looking for a new version of itself."),
            ),
        },
        other => other,
    }
}

/// Why an update is not there.
pub fn update(event: Update, at: &Places) -> Update {
    Update {
        why: event.why.map(|why| update_text(&why, at)),
        ..event
    }
}

pub fn update_text(raw: &str, at: &Places) -> String {
    keep(update_words(raw, at), raw)
}

fn update_words(raw: &str, at: &Places) -> String {
    // the program's old file could not get its name back
    if let Some((_, rest)) = raw.split_once(" The old program is at ")
        && let Some(old) = path_before(rest).map(leaf)
        && let Some((stem, _)) = old.strip_suffix(".old").and_then(|o| o.rsplit_once('.'))
    {
        return tf!(
            "The update stopped halfway. Close the app, and in its folder rename {old} to {stem}.exe before you start it again.",
            old = old,
            stem = stem
        );
    }
    if let Some((head, why)) = raw.split_once(" did not start, so ")
        && let Some((back, why)) = why.split_once(" is back. ")
    {
        let why = if why.starts_with("Windows would not start it") {
            t("Windows or an antivirus program may have blocked it.").to_string()
        } else if why.starts_with("It calls itself ") {
            t("It was not the version it should be.").to_string()
        } else {
            in_words(why)
        };
        return tf!(
            "{head} did not start, so {back} is back. {why}",
            head = head,
            back = back,
            why = why
        );
    }
    if let Some(why) = raw.strip_prefix("The new version could not be put in the app's folder: ") {
        return match file_fault(why) {
            Some((Fault::Full, _)) => {
                t("The drive the app is on is full. Make some room on it, then try again.")
                    .into()
            }
            Some((Fault::InUse, _)) => {
                t("Another program is using the app's file. It may be an antivirus program. Wait a moment, then try again.")
                    .into()
            }
            _ => t("Windows did not let the app replace itself where it is. Move it to another folder, start it there and try again.")
                .into(),
        };
    }
    if let Some((head, why)) = raw.split_once(" not downloaded. ")
        && let Some(why) = why.strip_suffix(" Nothing changed.")
    {
        let why = translate(why, at);
        // one sentence for each of the two: see update.rs
        if head == "The new mods were" {
            return tf!(
                "The new mods were not downloaded. {why} Nothing changed.",
                why = why
            );
        }
        if let Some(version) = head.strip_prefix("App ").and_then(|h| h.strip_suffix(" was")) {
            return tf!(
                "App {version} was not downloaded. {why} Nothing changed.",
                version = version,
                why = why
            );
        }
        return format!("{head} not downloaded. {why} Nothing changed.");
    }
    translate(raw, at)
}

/// The pack on this PC cannot be read. One that is damaged is thrown away, so that the next start gets a new one.
pub fn unread(mods: &Mods, raw: &str) -> String {
    let damaged = mods
        .in_use()
        .is_some_and(|dir| fetch::check_for_install(&dir) == Err(fetch::NotReady::Damaged));
    if damaged {
        let text = "The app's copy of the pack was damaged, so it was thrown away. Close the app and open it again, then it gets a new one.";
        return keep(t(text).into(), raw);
    }
    say(raw, &Places::downloads(mods.store.as_ref()))
}
