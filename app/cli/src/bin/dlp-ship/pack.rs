//! pack/ as the repository holds it: configs as they are, mod files gzipped, and for a big mod file also its
//! list of contents on its own (the start of the VPK), so the app can tell what is in the game before the
//! whole file has arrived.
use dlpack_core::model::ModEntry;
use dlpack_core::{context, gameinfo, ps, quality, vpk};
use flate2::{Compression, GzBuilder, read::GzDecoder};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

/// A mod file larger than this gets a list of contents of its own.
pub const BIG: usize = 256 * 1024;
/// The whole pack, unpacked.
const LIMIT: u64 = 500 * 1024 * 1024;
const KINDS: [&str; 5] = ["vpk", "cfg", "gi", "txt", "json"];

/// One file of the pack as the app will have it, with the forms it is downloaded in.
pub struct File {
    pub bytes: Vec<u8>,
    /// The stored download of a mod file.
    pub gz: Option<Vec<u8>>,
    /// A big mod file's list of contents, and the download of that.
    pub tree: Option<(Vec<u8>, Vec<u8>)>,
}

/// By the path below pack/, with forward slashes.
pub type Pack = BTreeMap<String, File>;

pub fn gzip(bytes: &[u8]) -> Vec<u8> {
    let mut w = GzBuilder::new().mtime(0).write(Vec::new(), Compression::best());
    // writing into a Vec cannot fail
    let _ = w.write_all(bytes);
    w.finish().unwrap_or_default()
}

pub fn gunzip(name: &str, bytes: &[u8]) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    GzDecoder::new(bytes)
        .take(LIMIT + 1)
        .read_to_end(&mut out)
        .map_err(|e| format!("pack/{name} is damaged: {e}"))?;
    if out.len() as u64 > LIMIT {
        return Err(format!("pack/{name} is too large."));
    }
    Ok(out)
}

/// The VPK header and file list: all `dlpack_core::vpk::read` needs.
pub fn tree_of(name: &str, vpk: &[u8]) -> Result<Vec<u8>, String> {
    let word = |at: usize| {
        vpk.get(at..at + 4)
            .map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    };
    let not = || format!("{name} is not a VPK file.");
    if word(0) != Some(0x55AA_1234) {
        return Err(not());
    }
    let head = if word(4) == Some(2) { 28 } else { 12 };
    let end = head + word(8).ok_or_else(not)? as usize;
    vpk.get(..end)
        .map(<[u8]>::to_vec)
        .ok_or_else(|| format!("{name} is cut off."))
}

/// The app's own rule (`safe_path` in shell/src/fetch.rs): it refuses a whole list over one other name.
fn safe(path: &str) -> bool {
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
    let kind = path.rsplit_once('.').map(|(_, k)| k.to_ascii_lowercase());
    path.len() <= 200 && path.split('/').all(part) && kind.is_some_and(|k| KINDS.contains(&k.as_str()))
}

/// The pack that the stored files (paths below pack/) stand for. Refuses a layout the app would not take.
pub fn read(stored: Vec<(String, Vec<u8>)>) -> Result<Pack, String> {
    let mut stored: BTreeMap<String, Vec<u8>> = stored.into_iter().collect();
    let names: Vec<String> = stored.keys().cloned().collect();
    let mut pack = Pack::new();
    for name in &names {
        if name.ends_with(".vpk.tree.gz") {
            continue;
        }
        let (path, bytes, gz) = if let Some(path) = name.strip_suffix(".gz") {
            if !path.ends_with(".vpk") {
                return Err(format!("pack/{name}: only mod files (.vpk) are stored gzipped."));
            }
            let gz = stored.remove(name).unwrap_or_default();
            (path.to_string(), gunzip(name, &gz)?, Some(gz))
        } else if name.ends_with(".vpk") {
            return Err(format!(
                "pack/{name} is not compressed. Give the file to dlp-ship (or run dlp-ship --compress)."
            ));
        } else {
            (name.clone(), stored.remove(name).unwrap_or_default(), None)
        };
        if !safe(&path) {
            return Err(format!(
                "pack/{name} does not belong in the pack: names are letters, digits, dot, dash and underscore, \
                 ending in .vpk, .cfg, .gi, .txt or .json."
            ));
        }
        // Windows would make one file of two names that differ only in case
        if pack.keys().any(|k| k.eq_ignore_ascii_case(&path)) {
            return Err(format!(
                "pack/{name} is there twice, in different upper and lower case."
            ));
        }
        pack.insert(
            path,
            File {
                bytes,
                gz,
                tree: None,
            },
        );
    }
    for (name, gz) in stored {
        let Some(file) = name
            .strip_suffix(".tree.gz")
            .and_then(|path| pack.get_mut(path))
            .filter(|f| f.bytes.len() > BIG)
        else {
            return Err(format!("pack/{name} belongs to no big mod file."));
        };
        let tree = gunzip(&name, &gz)?;
        if tree != tree_of(&name, &file.bytes)? {
            return Err(format!("pack/{name} does not match its mod file."));
        }
        file.tree = Some((tree, gz));
    }
    if let Some((path, _)) = pack
        .iter()
        .find(|(_, f)| f.gz.is_some() && f.bytes.len() > BIG && f.tree.is_none())
    {
        return Err(format!("pack/{path}.tree.gz is missing."));
    }
    if pack.values().map(|f| f.bytes.len() as u64).sum::<u64>() > LIMIT {
        return Err("The pack is too large.".into());
    }
    Ok(pack)
}

/// The files in the working folder, by the path below it.
pub fn walk(dir: &Path) -> Result<Vec<(String, Vec<u8>)>, String> {
    fn go(dir: &Path, below: &str, out: &mut Vec<(String, Vec<u8>)>) -> Result<(), String> {
        let fail = |e: std::io::Error| format!("{}: {e}", dir.display());
        for entry in std::fs::read_dir(dir).map_err(fail)? {
            let entry = entry.map_err(fail)?;
            let name = format!("{below}{}", entry.file_name().to_string_lossy());
            if entry.file_type().map_err(fail)?.is_dir() {
                go(&entry.path(), &format!("{name}/"), out)?;
            } else {
                let bytes = std::fs::read(entry.path()).map_err(fail)?;
                out.push((name, bytes));
            }
        }
        Ok(())
    }
    let mut out = Vec::new();
    go(dir, "", &mut out)?;
    out.sort();
    Ok(out)
}

/// A path below pack/ as a path on this PC.
pub fn place(dir: &Path, path: &str) -> PathBuf {
    path.split('/').fold(dir.to_path_buf(), |d, part| d.join(part))
}

fn write(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let fail = |e: std::io::Error| format!("{}: {e}", path.display());
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(fail)?;
    }
    std::fs::write(path, bytes).map_err(fail)
}

/// Puts a mod file into the working folder the way the repository stores it.
pub fn store(dir: &Path, path: &str, bytes: &[u8]) -> Result<(), String> {
    write(&place(dir, &format!("{path}.gz")), &gzip(bytes))?;
    let tree = place(dir, &format!("{path}.tree.gz"));
    if bytes.len() > BIG {
        write(&tree, &gzip(&tree_of(path, bytes)?))?;
    } else {
        let _ = std::fs::remove_file(tree);
    }
    Ok(())
}

/// A .vpk someone copied into pack/ by hand is stored like the others.
pub fn compress(dir: &Path) -> Result<Vec<String>, String> {
    let mut done = Vec::new();
    for (path, bytes) in walk(dir)? {
        if path.ends_with(".vpk") {
            store(dir, &path, &bytes)?;
            std::fs::remove_file(place(dir, &path)).map_err(|e| e.to_string())?;
            done.push(path);
        }
    }
    Ok(done)
}

/// The keys under which a mod's entry names further files of its own.
pub const VARIANTS: [&str; 4] = ["flashVariants", "widthVariants", "variants", "choiceVariants"];

/// The variant a choice id stands for in `key`'s list.
pub fn variant_key(key: &str, id: &str) -> String {
    match key {
        "widthVariants" if !id.ends_with('x') => format!("{id}x"),
        _ => id.to_string(),
    }
}

pub fn text<'a>(v: &'a Value, key: &str) -> &'a str {
    v.get(key).and_then(Value::as_str).unwrap_or_default()
}

/// The list under `key`, empty without one.
pub fn list<'a>(v: &'a Value, key: &str) -> Vec<&'a Value> {
    ps::list(v.get(key))
}

/// The pack's own version number, as the app shows it.
pub fn version(manifest: &Value) -> String {
    text(manifest, "version")
        .split(' ')
        .next()
        .unwrap_or_default()
        .to_string()
}

fn pak_name(f: &str) -> bool {
    f.len() == 13
        && f.starts_with("pak")
        && f.ends_with("_dir.vpk")
        && f.as_bytes()[3..5].iter().all(u8::is_ascii_digit)
}

/// The window's own choices for one mod: every option must have a file, and the recommended one must exist.
fn check_choice(m: &Value, problems: &mut Vec<String>) {
    let Some(choice) = m.get("choice") else { return };
    let name = text(m, "name");
    let base = text(choice, "base");
    let off = choice.get("off").and_then(Value::as_bool).unwrap_or(false);
    let mut seen = BTreeSet::new();
    for option in ps::list(choice.get("options")) {
        let id = text(option, "id");
        let has_file = VARIANTS
            .iter()
            .any(|k| m.get(k).is_some_and(|v| v.get(variant_key(k, id)).is_some()));
        if id.is_empty() || text(option, "label").is_empty() || !seen.insert(id.to_string()) {
            problems.push(format!("{name}: a choice has no id or label, or is there twice."));
        } else if !(id == base || (id == "off" && off) || has_file) {
            problems.push(format!("{name}: the choice \"{id}\" has no file."));
        }
    }
    let rec = text(choice, "rec");
    if base.is_empty() || !seen.contains(base) || !seen.contains(rec) {
        problems.push(format!(
            "{name}: its choices need a base and a recommended one among them."
        ));
    }
}

/// "4:3": the app reads nothing else, and would show such a mod as recommended everywhere.
fn is_shape(v: &Value) -> bool {
    let number = |s: &str| s.len() < 4 && s.parse::<u32>().is_ok_and(|n| n > 0);
    v.as_str()
        .and_then(|s| s.split_once(':'))
        .is_some_and(|(w, h)| number(w) && number(h))
}

/// What a mod says about being recommended.
fn check_recommended(m: &Value, problems: &mut Vec<String>) {
    let name = text(m, "name");
    if m.get("recommended").is_some_and(|v| !v.is_boolean()) {
        problems.push(format!("{name}: \"recommended\" is true or false."));
    }
    if m.get("recommendedAt").is_some_and(|v| {
        v.as_array()
            .is_none_or(|l| l.is_empty() || !l.iter().all(is_shape))
    }) {
        problems.push(format!(
            "{name}: \"recommendedAt\" is a list of shapes such as \"4:3\"."
        ));
    }
}

/// The rows that are no mod: each has "recommended", which is false or a range of two rising numbers.
fn check_rows(manifest: &Value, problems: &mut Vec<String>) {
    let Some(rows) = manifest.get("rows") else { return };
    let Some(rows) = rows.as_object() else {
        problems.push("manifest.json: \"rows\" is a list of rows by their id.".into());
        return;
    };
    for (id, row) in rows {
        // the draw distance's row can name more distances instead of recommending anything
        if id == "farz"
            && row.get("recommended").is_none()
            && (row.get("named").is_some() || row.get("end").is_some())
        {
            check_named(row, problems);
            continue;
        }
        let ok = match row.get("recommended") {
            Some(Value::Bool(on)) => !on,
            Some(Value::Array(range)) => {
                matches!(&range[..], [a, b] if a.as_f64().zip(b.as_f64()).is_some_and(|(a, b)| a < b))
            }
            _ => false,
        };
        if !ok {
            problems.push(format!(
                "rows, {id}: \"recommended\" is false or two rising numbers."
            ));
        }
    }
}

/// The distances `rows.farz.named` adds beside 6000, and `rows.farz.end`: the game's own is only the slider's end.
fn check_named(row: &Value, problems: &mut Vec<String>) {
    if row.get("end").is_some_and(|v| !v.is_boolean()) {
        problems.push("rows, farz: \"end\" is true or false.".into());
    }
    let Some(named) = row.get("named") else { return };
    let good = |n: &Value| !text(n, "id").is_empty() && !text(n, "tip").is_empty();
    if !named.as_array().is_some_and(|l| l.iter().all(good)) {
        problems.push("rows, farz: each of \"named\" needs an \"id\" and a \"tip\".".into());
    }
    for n in named.as_array().into_iter().flatten() {
        if n.get("fps").is_some_and(|v| !is_fps(v)) {
            problems.push("rows, farz: an FPS figure is a number in quotes, above -100.".into());
        }
        check_margin(n, "rows, farz", problems);
    }
}

/// A figure below its margin is not one: it doesn't go into the pack.
fn check_margin(p: &Value, called: &str, problems: &mut Vec<String>) {
    let fps = p
        .get("fps")
        .and_then(Value::as_str)
        .and_then(|s| s.parse::<f64>().ok());
    if let Some((fps, margin)) = fps.zip(p.get("margin").and_then(Value::as_f64))
        && fps.abs() < margin
    {
        problems.push(format!(
            "{called}: the figure {fps} is below its margin {margin}."
        ));
    }
}

/// How much of every further gain counts.
fn check_overlap(manifest: &Value, problems: &mut Vec<String>) {
    if manifest
        .get("overlap")
        .is_some_and(|v| v.as_f64().is_none_or(|v| !(0.0..=1.0).contains(&v)))
    {
        problems.push("manifest.json: \"overlap\" is a number from 0 to 1.".into());
    }
}

/// A percentage the app can multiply with.
fn is_share(v: f64) -> bool {
    v.is_finite() && v > -100.0
}

/// "-6": a number in quotes and nothing else.
fn is_fps(v: &Value) -> bool {
    v.as_str().and_then(|s| s.parse().ok()).is_some_and(is_share)
}

/// What the app counts with, besides the mods' own figures: the positions' `fps`, `estimate` and `measured`.
fn check_figures(manifest: &Value, problems: &mut Vec<String>) {
    let wrong =
        |what: &str| format!("{what}: an FPS figure is a number in quotes, such as \"-6\", and above -100.");
    let controls = manifest
        .get("quality")
        .map(|q| list(q, "controls"))
        .unwrap_or_default();
    for c in controls {
        if list(c, "positions")
            .iter()
            .any(|p| p.get("fps").is_some_and(|v| !is_fps(v)))
        {
            problems.push(wrong(text(c, "id")));
        }
    }
    let measured = manifest.get("measured");
    let rows = measured.and_then(|m| m.get("rows"));
    for (id, row) in rows.and_then(Value::as_object).into_iter().flatten() {
        let known = quality::MEASURED_ROWS.iter().find(|r| r.0 == id);
        let Some(row) = row.as_object().filter(|r| r.values().all(is_fps)) else {
            problems.push(wrong(&format!("measured, {id}")));
            continue;
        };
        if !known.is_some_and(|k| row.keys().all(|choice| k.1.contains(&choice.as_str()))) {
            problems.push(format!(
                "measured, {id}: the app has no figure for such a row or choice."
            ));
        }
    }
    if rows.is_some_and(|r| !r.is_object()) {
        problems.push("manifest.json: \"measured\", \"rows\" is a list of rows by their id.".into());
    }
    // the window has two lines for it at most
    let fits = |m: &Value| {
        let about = !m["about"].is_null();
        m.is_object() && (!about || (1..=100).contains(&text(m, "about").chars().count()))
    };
    if measured.is_some_and(|m| !fits(m)) {
        problems.push(
            "manifest.json: \"about\" in \"measured\" is one line of up to 100 letters: who measured, and on what."
                .into(),
        );
    }
    if let Some(e) = manifest.get("estimate") {
        let good = |o: &serde_json::Map<String, Value>| o.values().all(|v| v.as_f64().is_some_and(is_share));
        if !e.as_object().is_some_and(good) {
            problems.push("manifest.json: \"estimate\" has only numbers, all above -100.".into());
        }
    }
}

/// The lines of gameinfo.gi a control writes or looks at, in small letters.
fn lines_of(control: &Value) -> BTreeSet<String> {
    let writes = list(control, "positions")
        .into_iter()
        .filter_map(|p| p.get("gameinfo")?.as_object())
        .flat_map(|o| o.keys().map(String::as_str));
    writes
        .chain(list(control, "match").into_iter().filter_map(Value::as_str))
        .map(str::to_lowercase)
        .collect()
}

/// A control with a `tab` is a row of choices there, and its explanations are always on the screen. `was`: what packs
/// before this control wrote for its lines.
fn check_steps(c: &Value, called: &str, personal: &BTreeSet<String>, problems: &mut Vec<String>) {
    if let Some(was) = c.get("was") {
        let lines = lines_of(c);
        let good = |o: &serde_json::Map<String, Value>| {
            !o.is_empty()
                && o.iter()
                    .all(|(k, v)| v.is_string() && lines.contains(&k.to_lowercase()))
        };
        if !was.as_object().is_some_and(good) {
            problems.push(format!(
                "{called}: \"was\" has the earlier values of lines this control writes, in quotes."
            ));
        }
    }
    if let Some(part) = c.get("part") {
        check_detail(c, part, called, personal, problems);
    }
    let Some(tab) = c.get("tab") else { return };
    if tab != "network" {
        problems.push(format!(
            "{called}: \"tab\" is \"network\", the only tab for such a row."
        ));
    }
    if c.get("switch").is_some() {
        problems.push(format!("{called}: a switch has no \"tab\"."));
        return;
    }
    let bare = |v: &Value, words: &[&str]| words.iter().any(|w| text(v, w).is_empty());
    if bare(c, &["id", "name", "tip"])
        || list(c, "positions")
            .iter()
            .any(|p| bare(p, &["id", "label", "tip"]))
    {
        problems.push(format!(
            "{called}: a row on a tab needs an id, a name and a tip, and each position an id, a label and a tip."
        ));
    }
    if list(c, "positions").len() < 2 {
        problems.push(format!("{called}: a row on a tab needs at least two positions."));
    }
    for line in lines_of(c).intersection(personal) {
        problems.push(format!(
            "{called}: {line} is also in gameinfoPersonal, so it stays as the player has it whatever is picked."
        ));
    }
}

/// A control with "part": "detail" is a row of values in Detail of Graphics.
fn check_detail(
    c: &Value,
    part: &Value,
    called: &str,
    personal: &BTreeSet<String>,
    problems: &mut Vec<String>,
) {
    if part != "detail" {
        problems.push(format!(
            "{called}: \"part\" is \"detail\", the only part for such a row."
        ));
    }
    if c.get("switch").is_some() || c.get("tab").is_some() {
        problems.push(format!(
            "{called}: a row with \"part\" has no \"switch\" and no \"tab\"."
        ));
    }
    let positions = list(c, "positions");
    let bare = |v: &Value, words: &[&str]| words.iter().any(|w| text(v, w).is_empty());
    if bare(c, &["id", "name", "tip"]) || positions.iter().any(|p| bare(p, &["id", "label", "tip"])) {
        problems.push(format!(
            "{called}: a row in Detail needs an id, a name and a tip, and each position an id, a label and a tip."
        ));
    }
    if positions.len() < 2 {
        problems.push(format!("{called}: a row in Detail needs at least two positions."));
    }
    // most FPS first, the game's own last: only that one can be the slider's end alone
    let ends = |p: &&Value| p.get("end").and_then(Value::as_bool) == Some(true);
    if positions.iter().rev().skip(1).any(ends) {
        problems.push(format!("{called}: only the last position can have \"end\"."));
    }
    if positions
        .last()
        .is_some_and(|p| ends(p) && text(p, "id") == text(c, "default"))
    {
        problems.push(format!("{called}: the default position cannot have \"end\"."));
    }
    for p in &positions {
        check_margin(p, called, problems);
    }
    for line in lines_of(c).intersection(personal) {
        problems.push(format!(
            "{called}: {line} is also in gameinfoPersonal, so it stays as the player has it whatever is picked."
        ));
    }
}

/// The Graphics controls the window shows as an on/off switch: it finds nothing to show or to go back to in any
/// other shape.
fn check_switches(manifest: &Value, problems: &mut Vec<String>) {
    let controls = manifest
        .get("quality")
        .map(|q| list(q, "controls"))
        .unwrap_or_default();
    let personal = list(manifest, "gameinfoPersonal");
    let personal: BTreeSet<String> = personal
        .iter()
        .filter_map(|v| v.as_str())
        .map(str::to_lowercase)
        .collect();
    let mut ids = BTreeSet::new();
    for c in controls {
        let (id, name) = (text(c, "id"), text(c, "name"));
        // the app keeps a player's picks by id, whatever the case
        if !id.is_empty() && !ids.insert(id.to_lowercase()) {
            problems.push(format!("quality.controls, {id}: the id is there twice."));
        }
        let called = [name, id, "quality.controls"]
            .into_iter()
            .find(|s| !s.is_empty())
            .unwrap_or_default();
        check_steps(c, called, &personal, problems);
        match c.get("switch") {
            None | Some(Value::Bool(false)) => continue,
            Some(Value::Bool(true)) => {}
            Some(_) => {
                problems.push(format!("{called}: \"switch\" is true or false."));
                continue;
            }
        }
        if id.is_empty() || name.is_empty() || text(c, "tip").is_empty() {
            problems.push(format!("{called}: a switch needs an id, a name and a tip."));
        }
        let positions = list(c, "positions");
        let mut at: Vec<&str> = positions.iter().map(|p| text(p, "id")).collect();
        at.sort_unstable();
        if !at.contains(&"off") || !at.contains(&"on") {
            problems.push(format!(
                "{called}: a switch has the two positions \"off\" and \"on\"."
            ));
        }
        // more than the two are a row of choices in the window, which shows their names
        let named = positions
            .iter()
            .all(|p| !text(p, "label").is_empty() && !text(p, "tip").is_empty());
        if positions.len() > 2 && !named {
            problems.push(format!(
                "{called}: with more than \"off\" and \"on\", every position needs a label and a tip."
            ));
        }
        if text(c, "default") != "off" {
            problems.push(format!("{called}: a switch has \"off\" as its default."));
        }
        for line in lines_of(c).intersection(&personal) {
            problems.push(format!(
                "{called}: {line} is also in gameinfoPersonal, so it stays as the player has it and the switch \
                 could never be turned off again."
            ));
        }
    }
}

/// Everything the app and an install expect of the pack. All that is wrong, not only the first thing.
pub fn check(pack: &Pack) -> Result<Value, String> {
    // the engine reads a folder: unpack into one of our own
    static NEXT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("dlp-ship-check-{}-{n}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let result = check_in(&dir, pack);
    let _ = std::fs::remove_dir_all(&dir);
    result
}

fn check_in(dir: &Path, pack: &Pack) -> Result<Value, String> {
    for (path, file) in pack {
        write(&place(dir, path), &file.bytes)?;
    }
    let manifest = context::load_manifest(dir)?;
    let mut problems = Vec::new();
    for f in [
        "gameinfo.gi",
        "video.txt",
        "autoexec.cfg",
        "basecrc.txt",
        "CHANGELOG.txt",
    ] {
        if !pack.contains_key(f) {
            problems.push(format!("pack/{f} is missing."));
        }
    }
    if let Some(log) = pack.get("CHANGELOG.txt")
        && !String::from_utf8_lossy(&log.bytes)
            .trim_start_matches('\u{feff}')
            .starts_with(|c: char| c.is_ascii_digit())
    {
        problems.push("pack/CHANGELOG.txt must start with a version number.".into());
    }
    let v = version(&manifest);
    if v.is_empty() || v.len() > 40 || !v.bytes().all(|b| b.is_ascii_graphic()) {
        problems.push("manifest.json needs a version of at most 40 plain characters.".into());
    }

    let mut used = BTreeSet::new();
    let mut need = |path: String, by: &str, problems: &mut Vec<String>| {
        match pack.get(&path) {
            Some(_) => {
                if let Err(e) = vpk::read(&place(dir, &path), None) {
                    problems.push(e);
                }
            }
            None => problems.push(format!("{by}: pack/{path} is missing.")),
        }
        used.insert(path);
    };
    let mods = ModEntry::all(&manifest);
    if mods.is_empty() {
        problems.push("manifest.json lists no mods.".into());
    }
    let (mut names, mut files) = (BTreeSet::new(), BTreeSet::new());
    for m in &mods {
        let raw = &m.raw;
        if m.name.is_empty() || !names.insert(m.name.to_lowercase()) {
            problems.push(format!("{}: every mod needs a name of its own.", m.file));
        }
        if !pak_name(&m.file) || !files.insert(m.file.to_lowercase()) {
            problems.push(format!(
                "{}: the file must be a pakNN_dir.vpk of its own.",
                m.name
            ));
            continue;
        }
        need(format!("addons/{}", m.file), &m.name, &mut problems);
        for key in VARIANTS {
            for v in raw.get(key).and_then(Value::as_object).into_iter().flatten() {
                need(
                    v.1.as_str().unwrap_or_default().to_string(),
                    &m.name,
                    &mut problems,
                );
            }
        }
        if let Some(path) = raw.get("groundSnow").and_then(Value::as_str) {
            need(path.to_string(), &m.name, &mut problems);
        }
        if raw.get("version").and_then(Value::as_u64).is_none_or(|v| v == 0) {
            problems.push(format!("{}: the mod has no version number.", m.name));
        }
        check_choice(raw, &mut problems);
        check_recommended(raw, &mut problems);
    }
    check_rows(&manifest, &mut problems);
    check_switches(&manifest, &mut problems);
    check_overlap(&manifest, &mut problems);
    check_figures(&manifest, &mut problems);
    let gameinfo = pack.get("gameinfo.gi").map(|f| String::from_utf8_lossy(&f.bytes));
    let gameinfo = gameinfo.unwrap_or_default();
    check_config_gains(&manifest, &gameinfo, &mut problems);
    check_exact(&manifest, &gameinfo, &mut problems);
    check_risky(&manifest, &mut problems);
    if let Some(sol) = manifest.get("sol") {
        if let Some(path) = sol.get("lowDetail").and_then(Value::as_str) {
            need(path.to_string(), "Project Sol", &mut problems);
        }
        for c in ps::list(sol.get("colors")) {
            if let Some(path) = c.get("file").and_then(Value::as_str) {
                need(path.to_string(), "Project Sol", &mut problems);
            }
        }
    }
    for path in pack.keys().filter(|p| p.ends_with(".vpk") && !used.contains(*p)) {
        problems.push(format!("pack/{path} is not used by any mod."));
    }
    if problems.is_empty() {
        Ok(manifest)
    } else {
        Err(problems.join("\n"))
    }
}

/// The app's own rows that can carry a mark and are no control of the manifest.
const OWN_ROWS: [&str; 7] = ["farz", "snow", "hide", "flash", "thick", "low", "light"];
/// Rows whose larger values show more of the game: nothing high is ever marked there.
const MORE_IS_SEEN: [&str; 4] = ["farz", "far", "smooth", "fxfar"];

/// `risky`: the values the app marks with a warning word and asks about.
fn check_risky(manifest: &Value, problems: &mut Vec<String>) {
    let Some(entries) = manifest.get("risky") else {
        return;
    };
    let Some(entries) = entries.as_array() else {
        problems.push("manifest.json: \"risky\" is a list.".into());
        return;
    };
    for entry in entries {
        let id = text(entry, "id");
        let mut wrong = |what: &str| problems.push(format!("risky, {id}: {what}"));
        let control = quality::controls(manifest)
            .into_iter()
            .find(|c| text(c, "id") == id);
        let module = list(manifest, "mods").into_iter().find(|m| text(m, "name") == id);
        if control.is_none() && module.is_none() && !OWN_ROWS.contains(&id) {
            wrong("there is no row or mod of that id.");
            continue;
        }
        let below = entry.get("below").and_then(Value::as_f64);
        let above = entry.get("above").and_then(Value::as_f64);
        let is: Vec<&str> = list(entry, "is").iter().filter_map(|v| v.as_str()).collect();
        let kinds = [below.is_some(), above.is_some(), !is.is_empty()];
        if kinds.iter().filter(|k| **k).count() != 1 {
            wrong("one of \"below\", \"above\" (a number) or \"is\" (a list of choices).");
            continue;
        }
        let slider = list(manifest, "exact").into_iter().find(|e| text(e, "id") == id);
        if (below.is_some() || above.is_some()) && slider.is_none() {
            wrong("\"below\" and \"above\" need a slider in \"exact\".");
        }
        if above.is_some() && MORE_IS_SEEN.contains(&id) {
            wrong("a larger value shows more there, it is never marked.");
        }
        // the recommended value: the draw distance's 6000, a control's default, what a mod is recommended as
        let recommended = match (control, module) {
            _ if id == "farz" => Some("6000".to_string()),
            (Some(c), _) => Some(text(c, "default").to_string()),
            (None, Some(m)) => m
                .get("recommended")
                .and_then(Value::as_bool)
                .map(|on| if on { "on" } else { "off" }.to_string()),
            _ => None,
        };
        if let Some(r) = recommended {
            let number = slider
                .and_then(|s| s.get("at"))
                .and_then(|at| at.get(&r))
                .and_then(Value::as_f64);
            let marked = is.contains(&r.as_str())
                || number.is_some_and(|n| below.is_some_and(|x| n < x) || above.is_some_and(|x| n > x));
            if marked {
                wrong("the recommended value is marked.");
            }
        }
        let fits = |key: &str, most: usize| {
            let t = text(entry, key);
            !t.trim().is_empty() && t.chars().count() <= most
        };
        if !fits("word", 20) || !fits("tip", 120) {
            wrong("it needs a \"word\" (at most 20 letters) and a \"tip\" (at most 120).");
        }
    }
}

/// `exact`: the rows that can be set to a number. The app offers no value this list doesn't name, so what it names
/// has to be a stretch the window can draw and lines the install can write.
fn check_exact(manifest: &Value, gameinfo: &str, problems: &mut Vec<String>) {
    let Some(entries) = manifest.get("exact") else {
        return;
    };
    let Some(entries) = entries.as_array() else {
        problems.push("manifest.json: \"exact\" is a list.".into());
        return;
    };
    let lines = gameinfo::entries(gameinfo);
    for entry in entries {
        let id = text(entry, "id");
        let number = |key: &str| entry.get(key).and_then(Value::as_f64);
        let at = entry.get("at").and_then(Value::as_object);
        let (Some(from), Some(to), Some(step), Some(at)) = (
            number("from"),
            number("to"),
            number("step"),
            at.filter(|at| !at.is_empty() && at.values().all(Value::is_number)),
        ) else {
            problems.push(format!(
                "exact, {id}: it needs \"from\", \"to\" and \"step\" (numbers) and \"at\" (a number for each named choice)."
            ));
            continue;
        };
        if from >= to {
            problems.push(format!("exact, {id}: \"from\" is not below \"to\"."));
        } else {
            let steps = (to - from) / step;
            if step <= 0.0 || (steps - steps.round()).abs() > 1e-6 {
                problems.push(format!("exact, {id}: the stretch is not whole steps."));
            } else if steps.round() >= 100.0 {
                problems.push(format!("exact, {id}: the stretch has more than 100 places."));
            }
        }
        let control = quality::controls(manifest)
            .into_iter()
            .find(|c| text(c, "id") == id);
        let (choices, recommended): (Vec<&str>, &str) = match control {
            // the row the app has of its own
            _ if id == "farz" => {
                let named = manifest
                    .get("rows")
                    .and_then(|r| r.get("farz"))
                    .map(|f| list(f, "named"))
                    .unwrap_or_default();
                let mut ids = vec!["6000", "default"];
                ids.extend(named.iter().map(|n| text(n, "id")));
                (ids, "6000")
            }
            Some(c) => (
                list(c, "positions").iter().map(|p| text(p, "id")).collect(),
                text(c, "default"),
            ),
            None => {
                problems.push(format!("exact, {id}: there is no row of that id."));
                continue;
            }
        };
        let last = Some(text(entry, "last")).filter(|l| !l.is_empty());
        for choice in at.keys().map(String::as_str).chain(last) {
            if !choices.contains(&choice) {
                problems.push(format!("exact, {id}: the row has no choice \"{choice}\"."));
            }
        }
        if let Some(n) = at.get(recommended).and_then(Value::as_f64)
            && from < to
            && (n < from || n > to)
        {
            problems.push(format!(
                "exact, {id}: the recommended number {n} is outside the stretch."
            ));
        }
        if entry
            .get("inverse")
            .is_some_and(|v| v.as_f64().is_none_or(|k| k.is_nan() || k <= 0.0))
        {
            problems.push(format!("exact, {id}: \"inverse\" is a number above 0."));
        }
        if let Some(gains) = entry.get("gains") {
            let good = |(n, v): (&String, &Value)| {
                n.parse::<f64>().is_ok_and(|n| n >= from && n <= to) && v.as_f64().is_some_and(is_share)
            };
            if !gains.as_object().is_some_and(|o| o.iter().all(good)) {
                problems.push(format!(
                    "exact, {id}: \"gains\" has a figure for numbers inside the stretch."
                ));
            }
        }
        if let Some(first) = entry.get("codeFrom") {
            let steps = first.as_f64().map(|n| (n - from) / step);
            if !steps
                .is_some_and(|s| s >= 0.0 && (s - s.round()).abs() < 1e-6 && from + s * step <= to + 1e-6)
            {
                problems.push(format!(
                    "exact, {id}: \"codeFrom\" is a number on a step of the stretch."
                ));
            }
        }
        let line = text(entry, "line");
        // "adds": a line the pack's gameinfo.gi lacks, which the row writes itself
        let added = control.is_some_and(|c| list(c, "adds").iter().any(|a| a.as_str() == Some(line)));
        if gameinfo::select(&lines, line).is_empty() && !added {
            problems.push(format!("exact, {id}: pack/gameinfo.gi has no line \"{line}\"."));
        }
    }
}

/// `configGains`: what an update of the pack's own config gained. The app shows it to everybody whose game still has
/// the old lines, so an install has to take them out for sure.
fn check_config_gains(manifest: &Value, gameinfo: &str, problems: &mut Vec<String>) {
    let Some(gains) = manifest.get("configGains") else {
        return;
    };
    let mut kept: Vec<String> = list(manifest, "gameinfoPersonal")
        .into_iter()
        .filter_map(|v| Some(v.as_str()?.to_string()))
        .collect();
    kept.extend(["r_farz", "r_mapextents"].map(String::from));
    for c in quality::controls(manifest) {
        kept.extend(quality::names(&quality::positions(c), "gameinfo"));
    }
    let Some(gains) = gains.as_array() else {
        problems.push("manifest.json: \"configGains\" is a list.".into());
        return;
    };
    for gain in gains {
        let was = gain.get("was").and_then(Value::as_object);
        let lines = was.filter(|w| !w.is_empty() && w.values().all(Value::is_string));
        let Some(lines) =
            lines.filter(|_| !text(gain, "name").is_empty() && gain.get("fps").is_some_and(is_fps))
        else {
            problems.push("manifest.json: each of \"configGains\" needs a \"name\", \"fps\" (a number in quotes) and \"was\", the old lines of gameinfo.gi with their old values in quotes.".into());
            continue;
        };
        let names: Vec<String> = lines.keys().cloned().collect();
        let now = gameinfo::values(Some(gameinfo), &names);
        let name = text(gain, "name");
        if let Some(line) = names.iter().find(|n| kept.iter().any(|k| ps::eq_ci(k, n))) {
            problems.push(format!(
                "configGains, {name}: a player's own {line} can stay after an install, so nobody knows whether it gained anything."
            ));
        } else if lines.iter().all(|(n, v)| {
            now.get(n)
                .is_some_and(|x| ps::same_value(x, v.as_str().unwrap_or_default()))
        }) {
            problems.push(format!(
                "configGains, {name}: pack/gameinfo.gi still has the old values."
            ));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tree_is_the_start_of_the_file() {
        let mut vpk = 0x55AA_1234u32.to_le_bytes().to_vec();
        vpk.extend(1u32.to_le_bytes());
        vpk.extend(1u32.to_le_bytes());
        vpk.extend([0, 9, 9, 9]);
        assert_eq!(tree_of("a", &vpk).unwrap(), vpk[..13]);
        assert!(tree_of("a", &vpk[..12]).is_err());
        assert!(tree_of("a", b"nonsense, not a pak").is_err());
    }

    #[test]
    fn what_is_recommended_has_a_shape_the_app_reads() {
        use serde_json::json;
        let wrong = |v: Value| {
            let mut problems = Vec::new();
            check_recommended(&v, &mut problems);
            check_rows(&v, &mut problems);
            problems.len()
        };
        for good in [
            json!({}),
            json!({"recommended": false}),
            json!({"recommended": true, "recommendedAt": ["4:3", "16:10"]}),
            json!({"rows": {"res": {"recommended": false}, "fov": {"recommended": [1.9, 2.5]}}}),
        ] {
            assert_eq!(wrong(good.clone()), 0, "{good}");
        }
        for bad in [
            json!({"recommended": "no"}),
            json!({"recommendedAt": "4:3"}),
            json!({"recommendedAt": []}),
            json!({"recommendedAt": ["4x3"]}),
            json!({"recommendedAt": ["4:0"]}),
            // the app reads three digits a side at most
            json!({"recommendedAt": ["1920:1080"]}),
            json!({"rows": []}),
            json!({"rows": {"fov": {}}}),
            json!({"rows": {"fov": {"recommended": true}}}),
            json!({"rows": {"fov": {"recommended": [2.5, 1.9]}}}),
            json!({"rows": {"fov": {"recommended": [1.9]}}}),
        ] {
            assert_eq!(wrong(bad.clone()), 1, "{bad}");
        }
    }

    #[test]
    fn a_manifest_says_a_short_plain_version() {
        let refused = |version: &str| {
            let bytes = serde_json::json!({ "version": version }).to_string().into_bytes();
            let file = File {
                bytes,
                gz: None,
                tree: None,
            };
            let said = check(&Pack::from([("manifest.json".to_string(), file)])).unwrap_err();
            said.contains("needs a version of at most 40 plain characters")
        };
        assert!(!refused("6.12.1"));
        assert!(!refused(&"1".repeat(40)));
        assert!(refused(""));
        assert!(refused(&"1".repeat(41)));
    }

    #[test]
    fn an_exact_stretch_is_one_the_app_can_offer() {
        use serde_json::json;
        let gameinfo = "GameInfo\n{\n ConVars\n {\n r_farz \"6000\"\n far 1\n }\n}\n";
        let good = json!({"id": "farz", "line": "r_farz", "from": 6000, "to": 12000, "step": 100,
            "at": {"6000": 6000}, "last": "default"});
        let small = json!({"id": "far", "line": "far", "from": 0.8, "to": 2.4, "step": 0.1,
            "at": {"off": 0.8, "on": 1.6}, "add": {"line": "not_in_the_pack", "base": 5}});
        let wrong = |entries: Value| {
            let manifest = json!({"exact": entries, "quality": {"controls": [
                {"id": "far", "default": "off", "positions": [{"id": "off"}, {"id": "on"}]}]}});
            let mut problems = Vec::new();
            check_exact(&manifest, gameinfo, &mut problems);
            problems
        };
        assert_eq!(wrong(json!([good, small])), Vec::<String>::new());
        let with = |key: &str, value: Value| {
            let mut e = good.clone();
            e[key] = value;
            json!([e])
        };
        for (key, value, said) in [
            ("from", json!(12000), "is not below"),
            ("step", json!(700), "not whole steps"),
            ("step", json!(0), "not whole steps"),
            ("step", json!(50), "more than 100 places"),
            ("from", json!(7000), "recommended number 6000 is outside"),
            ("id", json!("nope"), "no row of that id"),
            ("at", json!({"6000": 6000, "7000": 7000}), "no choice \"7000\""),
            ("last", json!("far"), "no choice \"far\""),
            ("line", json!("r_nope"), "no line \"r_nope\""),
            ("at", json!({"6000": "6000"}), "it needs"),
        ] {
            let problems = wrong(with(key, value.clone()));
            assert!(
                problems.len() == 1 && problems[0].contains(said),
                "{key} {value}: {problems:?}"
            );
        }
        assert_eq!(wrong(json!({})).len(), 1);
        // the recommended number may be the stretch's own end
        let mut end = good.clone();
        (end["from"], end["to"]) = (json!(5000), json!(6000));
        assert_eq!(wrong(json!([end])), Vec::<String>::new());
    }

    #[test]
    fn a_gain_of_the_config_names_the_line_that_went_out() {
        use serde_json::json;
        let gi = "GameInfo\r\n{\r\n\tConVars\r\n\t{\r\n\t\tlimit \"0\"\r\n\t\tfar \"1\"\r\n\t}\r\n}\r\n";
        let wrong = |v: Value| {
            let mut problems = Vec::new();
            check_config_gains(&v, gi, &mut problems);
            problems.len()
        };
        let gains = |name: Value, fps: Value, was: Value| json!({"configGains": [{"name": name, "fps": fps, "was": was}]});
        let name = || json!("No limit");
        for good in [
            json!({}),
            json!({"configGains": []}),
            gains(name(), json!("18.7"), json!({"limit": "800"})),
            gains(name(), json!("18.7"), json!({"limit": "800", "gone": "1"})),
        ] {
            assert_eq!(wrong(good.clone()), 0, "{good}");
        }
        let kept = |more: Value| {
            let mut v = gains(name(), json!("18.7"), json!({"limit": "800"}));
            v.as_object_mut()
                .unwrap()
                .extend(more.as_object().unwrap().clone());
            v
        };
        for bad in [
            json!({"configGains": {}}),
            json!({"configGains": ["No limit"]}),
            gains(json!(""), json!("18.7"), json!({"limit": "800"})),
            gains(name(), json!(18.7), json!({"limit": "800"})),
            gains(name(), json!("18.7"), json!({})),
            gains(name(), json!("18.7"), json!({"limit": 800})),
            // still in the pack
            gains(name(), json!("18.7"), json!({"limit": "0"})),
            // lines a player's own value can stay in
            gains(name(), json!("18.7"), json!({"r_farz": "9000"})),
            kept(json!({"gameinfoPersonal": ["limit"]})),
            kept(
                json!({"quality": {"controls": [{"id": "x", "positions": [{"id": "on", "gameinfo": {"limit": "1"}}]}]}}),
            ),
        ] {
            assert_eq!(wrong(bad.clone()), 1, "{bad}");
        }
    }

    #[test]
    fn the_rows_of_values_have_a_shape_the_app_shows() {
        use serde_json::json;
        let row = |changes: Value| {
            let mut c = json!({"id": "far", "name": "Small things", "tip": "A row.", "part": "detail",
            "default": "off", "positions": [
                {"id": "half", "label": "0.5x", "tip": "Sooner.", "fps": "6", "margin": 0.5},
                {"id": "off", "label": "1.0x", "tip": "Not drawn."},
                {"id": "on", "label": "Game's own", "tip": "Farther.", "end": true},
            ]});
            for (k, v) in changes.as_object().unwrap() {
                c[k] = v.clone();
            }
            let mut problems = Vec::new();
            check_switches(&json!({"quality": {"controls": [c]}}), &mut problems);
            problems
        };
        assert_eq!(row(json!({})), Vec::<String>::new());
        let p = |id: &str, more: Value| {
            let mut p = json!({"id": id, "label": id, "tip": "A position."});
            for (k, v) in more.as_object().unwrap() {
                p[k] = v.clone();
            }
            p
        };
        for (changes, said) in [
            (json!({"part": "main"}), "\"part\" is"),
            (json!({"switch": true}), "no \"switch\""),
            (json!({"name": ""}), "needs an id"),
            (json!({"positions": [p("off", json!({}))]}), "at least two"),
            (
                json!({"positions": [p("off", json!({})), p("half", json!({"end": true})), p("on", json!({}))]}),
                "only the last",
            ),
            (
                json!({"positions": [p("half", json!({})), p("off", json!({"end": true}))]}),
                "default position",
            ),
            (
                json!({"positions": [p("half", json!({"fps": "0.3", "margin": 0.8})), p("off", json!({}))]}),
                "below its margin",
            ),
        ] {
            let problems = row(changes.clone());
            assert!(
                problems.iter().any(|x| x.contains(said)),
                "{changes}: {problems:?}"
            );
        }
        let wrong = |manifest: Value| {
            let mut problems = Vec::new();
            check_rows(&manifest, &mut problems);
            check_overlap(&manifest, &mut problems);
            problems.len()
        };
        let named = |n: Value| json!({"rows": {"farz": {"end": true, "named": [n]}}});
        assert_eq!(
            wrong(named(
                json!({"id": "3500", "tip": "Sky.", "fps": "5.8", "margin": 0.8})
            )),
            0
        );
        assert_eq!(wrong(named(json!({"id": "3500"}))), 1);
        assert_eq!(wrong(named(json!({"id": "3500", "tip": "Sky.", "fps": 5}))), 1);
        assert_eq!(wrong(json!({"overlap": 0.5})), 0);
        assert_eq!(wrong(json!({"overlap": 1.5})), 1);
        assert_eq!(wrong(json!({"overlap": "0.5"})), 1);
    }

    #[test]
    fn a_mark_has_a_shape_the_app_asks_about() {
        use serde_json::json;
        let wrong = |mark: Value| {
            let manifest = json!({
                "risky": [mark],
                "mods": [{"name": "Kill sounds", "recommended": false}],
                "quality": {"controls": [{"id": "far", "default": "off"}]},
                "exact": [
                    {"id": "farz", "at": {"6000": 6000}},
                    {"id": "far", "at": {"half": 0.5, "off": 1}},
                ],
            });
            let mut problems = Vec::new();
            check_risky(&manifest, &mut problems);
            problems.len()
        };
        let mark = |id: &str, key: &str, v: Value| {
            let mut m = json!({"id": id, "word": "Barely playable", "tip": "Streets go missing."});
            m[key] = v;
            m
        };
        assert_eq!(wrong(mark("farz", "below", json!(4500))), 0);
        assert_eq!(wrong(mark("far", "below", json!(0.8))), 0);
        assert_eq!(wrong(mark("far", "is", json!(["half"]))), 0);
        assert_eq!(wrong(mark("Kill sounds", "is", json!(["on"]))), 0);
        // no such row, no slider, both kinds, a high value, the recommended one
        assert_eq!(wrong(mark("nothing", "is", json!(["on"]))), 1);
        assert_eq!(wrong(mark("snow", "below", json!(1))), 1);
        let mut both = mark("farz", "below", json!(4500));
        both["is"] = json!(["default"]);
        assert_eq!(wrong(both), 1);
        assert_eq!(wrong(mark("farz", "above", json!(9000))), 1);
        assert_eq!(wrong(mark("farz", "below", json!(6500))), 1);
        assert_eq!(wrong(mark("far", "is", json!(["off"]))), 1);
        assert_eq!(wrong(mark("Kill sounds", "is", json!(["off"]))), 1);
        let mut long = mark("farz", "below", json!(4500));
        long["word"] = json!("Much too long a word for it");
        assert_eq!(wrong(long), 1);
    }

    #[test]
    fn an_exact_stretch_takes_the_new_keys() {
        use serde_json::json;
        let gameinfo = "GameInfo\n{\n ConVars\n {\n r_farz \"6000\"\n far 1\n }\n}\n";
        let entries = |change: Value| {
            let mut farz = json!({"id": "farz", "line": "r_farz", "from": 3500, "to": 12000, "step": 100,
                "at": {"3500": 3500, "6000": 6000}, "last": "default", "codeFrom": 6000});
            let mut smooth = json!({"id": "smooth", "line": "r_step", "inverse": 1, "from": 30, "to": 120,
                "step": 10, "at": {"30": 30}, "gains": {"45": 3.5}, "last": "full"});
            for (k, v) in change.as_object().unwrap() {
                let (row, key) = k.split_once('.').unwrap();
                if row == "farz" {
                    farz[key] = v.clone();
                } else {
                    smooth[key] = v.clone();
                }
            }
            let manifest = json!({"exact": [farz, smooth],
                "rows": {"farz": {"named": [{"id": "3500", "tip": "Sky."}]}},
                "quality": {"controls": [{"id": "smooth", "default": "full", "adds": ["r_step"],
                    "positions": [{"id": "30"}, {"id": "full"}]}]}});
            let mut problems = Vec::new();
            check_exact(&manifest, gameinfo, &mut problems);
            problems
        };
        assert_eq!(entries(json!({})), Vec::<String>::new());
        for (key, value, said) in [
            ("farz.codeFrom", json!(6050), "codeFrom"),
            ("farz.codeFrom", json!(3000), "codeFrom"),
            ("smooth.inverse", json!(0), "inverse"),
            ("smooth.gains", json!({"200": 1}), "gains"),
            ("smooth.gains", json!({"45": "1"}), "gains"),
        ] {
            let problems = entries(json!({key: value.clone()}));
            assert!(
                problems.len() == 1 && problems[0].contains(said),
                "{key} {value}: {problems:?}"
            );
        }
    }

    #[test]
    fn figures_are_numbers_the_app_can_count_with() {
        use serde_json::json;
        let wrong = |v: Value| {
            let mut problems = Vec::new();
            check_figures(&v, &mut problems);
            problems.len()
        };
        let position = |fps: Value| json!({"quality": {"controls": [{"id": "shader", "positions": [{"id": "low"}, {"id": "high", "fps": fps}]}]}});
        let measured = |rows: Value| json!({"measured": {"about": "Measured on one fast PC.", "rows": rows}});
        for good in [
            json!({}),
            position(json!("-4")),
            position(json!("0")),
            json!({"estimate": {"base": 12, "farz": 2.5, "ext": 0}}),
            json!({"measured": {"about": "Measured on one fast PC."}}),
            measured(json!({})),
            json!({"measured": {"rows": {"snow": {"off": "2"}}}}),
            measured(json!({"snow": {"off": "2", "falling": "-1.5"}})),
        ] {
            assert_eq!(wrong(good.clone()), 0, "{good}");
        }
        for bad in [
            position(json!(-4)),
            position(json!("-4%")),
            position(json!("")),
            position(json!("inf")),
            position(json!("-100")),
            json!({"estimate": {"base": "12"}}),
            json!({"estimate": {"farz": -100}}),
            json!({"estimate": 12}),
            json!({"measured": true}),
            json!({"measured": {"about": ""}}),
            json!({"measured": {"about": 5}}),
            json!({"measured": {"about": "Measured on one PC, and this goes on and on for much longer than the one or two lines the window has for it."}}),
            measured(json!([])),
            measured(json!({"snow": "2"})),
            measured(json!({"snow": {"off": 2}})),
            measured(json!({"snows": {"off": "2"}})),
            measured(json!({"light": {"brighter": "2"}})),
        ] {
            assert_eq!(wrong(bad.clone()), 1, "{bad}");
        }
    }

    #[test]
    fn a_switch_has_a_shape_the_app_shows() {
        use serde_json::json;
        let wrong = |v: &Value| {
            let mut problems = Vec::new();
            check_switches(v, &mut problems);
            problems
        };
        // a good switch with some keys changed; null takes a key away
        let with = |changes: Value| {
            let mut c = json!({
                "id": "glow", "name": "Glow", "default": "off", "switch": true, "tip": "Troopers glow.",
                "match": ["boss_glow"],
                "positions": [
                    {"id": "off", "gameinfo": {"boss_glow": "1", "glow": "0"}},
                    {"id": "on", "fps": "-6", "gameinfo": {"boss_glow": "0", "glow": "1"}},
                ],
            });
            let o = c.as_object_mut().unwrap();
            for (k, v) in changes.as_object().unwrap() {
                o.insert(k.clone(), v.clone());
            }
            o.retain(|_, v| !v.is_null());
            c
        };
        let pack = |controls: Value, personal: Value| json!({"quality": {"controls": controls}, "gameinfoPersonal": personal});
        let one = |changes: Value| pack(json!([with(changes)]), json!(["fps_max"]));
        // no switch: its positions, its default and its lines are its own business
        let plain = json!({"id": "filter", "default": "bi", "positions": [{"id": "bi", "gameinfo": {"fps_max": "0"}}]});
        // a row of choices on a tab
        let row = |changes: Value| {
            let mut c = with(json!({"switch": null, "tab": "network", "positions": [
                {"id": "off", "label": "Less", "tip": "Little.", "gameinfo": {"glow": "0"}},
                {"id": "on", "label": "More", "tip": "Much.", "gameinfo": {"glow": "1"}},
            ]}));
            c.as_object_mut()
                .unwrap()
                .extend(changes.as_object().unwrap().clone());
            pack(json!([c]), json!(["fps_max"]))
        };
        for good in [
            json!({}),
            json!({"quality": {}}),
            one(json!({})),
            pack(json!([plain, with(json!({}))]), json!(["fps_max"])),
            one(json!({"positions": [
                {"id": "off", "label": "Pack", "tip": "a.", "gameinfo": {"boss_glow": "1", "glow": "0"}},
                {"id": "max", "label": "Most", "tip": "b.", "gameinfo": {"boss_glow": "2", "glow": "0"}},
                {"id": "on", "label": "Game", "tip": "c.", "gameinfo": {"boss_glow": "0", "glow": "1"}},
            ]})),
            one(json!({"switch": false, "default": "high"})),
            one(json!({"switch": null, "default": "high"})),
            one(json!({"was": {"Glow": "0"}})),
            row(json!({})),
        ] {
            assert_eq!(wrong(&good), [""; 0], "{good}");
        }
        for (bad, says) in [
            (one(json!({"switch": "yes"})), "true or false"),
            (one(json!({"id": null})), "needs an id"),
            (one(json!({"name": ""})), "needs an id"),
            (one(json!({"tip": null})), "needs an id"),
            (one(json!({"positions": null})), "two positions"),
            (one(json!({"positions": [{"id": "on"}]})), "two positions"),
            (
                one(json!({"positions": [{"id": "off"}, {"id": "on"}, {"id": "max"}]})),
                "needs a label and a tip",
            ),
            (
                one(json!({"positions": [
                    {"id": "off", "label": "Pack"}, {"id": "max", "label": "Most"}, {"id": "on", "label": "Game"},
                ]})),
                "needs a label and a tip",
            ),
            (
                one(json!({"positions": [
                    {"id": "off", "tip": "a."}, {"id": "max", "tip": "b."}, {"id": "on", "tip": "c."},
                ]})),
                "needs a label and a tip",
            ),
            (one(json!({"default": "on"})), "its default"),
            (one(json!({"default": null})), "its default"),
            (
                pack(json!([with(json!({}))]), json!(["Boss_Glow"])),
                "gameinfoPersonal",
            ),
            (
                pack(json!([with(json!({"match": null}))]), json!(["glow"])),
                "gameinfoPersonal",
            ),
            (
                pack(json!([with(json!({"match": ["other"]}))]), json!(["other"])),
                "gameinfoPersonal",
            ),
            (
                pack(json!([{"id": "Glow"}, with(json!({}))]), json!([])),
                "there twice",
            ),
            (row(json!({"tab": "sound"})), "the only tab"),
            (row(json!({"tip": ""})), "needs an id, a name and a tip, and each"),
            (
                row(json!({"positions": [
                    {"id": "off", "label": "Less"}, {"id": "on", "label": "More", "tip": "Much."},
                ]})),
                "each position",
            ),
            (
                row(json!({"positions": [{"id": "off", "label": "Less", "tip": "Little."}]})),
                "at least two",
            ),
            (row(json!({"match": ["fps_max"]})), "gameinfoPersonal"),
            (one(json!({"tab": "network"})), "a switch has no"),
            (one(json!({"was": {"fog": "1"}})), "earlier values"),
            (one(json!({"was": {"glow": 1}})), "earlier values"),
            (one(json!({"was": {}})), "earlier values"),
        ] {
            let problems = wrong(&bad);
            assert!(
                problems.len() == 1 && problems[0].contains(says),
                "{bad}: {problems:?}"
            );
        }
    }

    #[test]
    fn gzip_is_the_same_every_time_and_comes_back() {
        let data = vec![7u8; 10_000];
        assert_eq!(gzip(&data), gzip(&data));
        assert_eq!(gunzip("x", &gzip(&data)).unwrap(), data);
    }

    #[test]
    fn only_pack_files_are_safe() {
        assert!(safe("addons/pak01_dir.vpk") && safe("manifest.json"));
        for bad in [
            "../x.vpk",
            "/x.vpk",
            "a\\b.vpk",
            "c:x.vpk",
            "a//b.vpk",
            "tool.exe",
            "readme",
            "opt/red dot.vpk",
            "nul.txt",
            "a/com1.vpk",
        ] {
            assert!(!safe(bad), "{bad}");
        }
    }
}
