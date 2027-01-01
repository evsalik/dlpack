//! The setting pictures: the folder previews/ and its list previews.json, which the app reads beside mods.json.
//! A picture says which files of the pack it shows (`with`). When one of them changes, someone has to look at the
//! game again: the pictures stay with the new file's hash, or the whole row goes until there are new ones.
use crate::edit;
use crate::git::Git;
use crate::index::{self, Index};
use crate::pack;
use crate::picture;
use crate::publish::Change;
use crate::rows::{self, Names, Rows, Starts, setting_of};
use crate::ship::{self, Hub, What};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

pub const NAME: &str = "previews.json";
pub const DIR: &str = "previews";
/// The app refuses the whole list over one picture more, or one byte more.
const MOST: usize = 200;
const LARGEST: u64 = 400_000;
const TOGETHER: u64 = 20_000_000;

/// The files of the pack a picture shows, by path, with their SHA256 unpacked.
type With = BTreeMap<String, String>;

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct Shot {
    /// "light/brighter.webp"
    pub path: String,
    pub size: u64,
    pub sha256: String,
    /// The game build it was taken on.
    pub build: u32,
    pub with: With,
}

impl Shot {
    /// The row and the choice.
    fn id(&self) -> (&str, &str) {
        let (row, file) = self.path.split_once('/').unwrap_or_default();
        (row, file.strip_suffix(".webp").unwrap_or_default())
    }

    fn row(&self) -> &str {
        self.id().0
    }
}

#[derive(Serialize, Deserialize, Debug, PartialEq)]
pub struct List {
    pub schema: u64,
    pub serial: u64,
    pub commit: String,
    pub files: Vec<Shot>,
    /// The names of the places of the settings that are shown in more than one.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub places: Names,
    /// All the names of a setting with over three places; `places` has its first three, for apps up to 2.7.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub more: Names,
    /// Where the lines of the pictures start, in percent, by folder. Not named: in the middle.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub line: Starts,
}

impl List {
    /// Every setting's names, all of them.
    pub fn names(&self) -> Names {
        let mut names = self.places.clone();
        names.extend(self.more.clone());
        names
    }
}

/// The answer to "Does it look different now?"
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Looks {
    Same,
    Different,
}

/// What a new set of pictures changes.
pub struct Set {
    pub build: u32,
    pub pictures: Vec<Picture>,
    /// The names of the places among these pictures.
    pub places: Names,
    /// The starts of the lines of these pictures.
    pub line: Starts,
    pub off: Off,
}

pub struct Picture {
    pub row: String,
    pub choice: String,
    pub webp: Vec<u8>,
}

impl Picture {
    fn path(&self) -> String {
        format!("{}/{}.webp", self.row, self.choice)
    }
}

/// The rows that come off the list.
#[derive(Default)]
pub struct Off {
    pub all: bool,
    pub rows: Vec<String>,
}

impl Set {
    /// What it changes: "light, low", "snow off", "light; snow off".
    pub fn name(&self) -> String {
        let mut rows: Vec<&str> = self.pictures.iter().map(|p| setting_of(&p.row)).collect();
        rows.dedup();
        let mut off: Vec<&str> = self.off.rows.iter().map(String::as_str).collect();
        off.sort_unstable();
        off.dedup();
        let off = match (self.off.all, rows.is_empty()) {
            (true, true) => "all off".to_string(),
            (true, false) => "all others off".to_string(),
            _ if off.is_empty() => String::new(),
            _ => format!("{} off", off.join(", ")),
        };
        let parts = [rows.join(", "), off];
        let said: Vec<&str> = parts
            .iter()
            .map(String::as_str)
            .filter(|p| !p.is_empty())
            .collect();
        said.join("; ")
    }

    /// Whether the setting of this folder loses what it had: all its places at once.
    fn takes_off(&self, row: &str) -> bool {
        let row = setting_of(row);
        self.off.all
            || self.off.rows.iter().any(|r| r == row)
            || self.pictures.iter().any(|p| setting_of(&p.row) == row)
    }
}

fn hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect()
}

/// The settings of these pictures, each once, in their order.
fn rows_of<'a>(files: impl IntoIterator<Item = &'a Shot>) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for f in files {
        let row = setting_of(f.row());
        if !out.iter().any(|r| r == row) {
            out.push(row.to_string());
        }
    }
    out
}

/// "[a-z0-9-]+/[a-z0-9.-]+.webp" and no "..": the app takes no other path.
fn is_path(path: &str) -> bool {
    let of = |part: &str, more: &[u8]| {
        !part.is_empty()
            && part
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || more.contains(&b))
    };
    !path.contains("..")
        && path
            .strip_suffix(".webp")
            .and_then(|p| p.split_once('/'))
            .is_some_and(|(row, choice)| of(row, b"-") && of(choice, b".-"))
}

/// Everything over which the app would refuse the whole list.
fn refused(list: &List) -> Vec<String> {
    let hash = |h: &str, len: usize| {
        h.len() == len
            && h.bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    };
    let mut out = Vec::new();
    let mut no = |why: String| out.push(format!("{NAME}: {why}"));
    if list.schema != 1 {
        no("the schema is not 1.".into());
    }
    if list.serial == 0 {
        no("the serial must be above 0.".into());
    }
    if !hash(&list.commit, 40) {
        no("the commit is not the full name of one.".into());
    }
    if list.files.len() > MOST {
        no(format!(
            "{} pictures, and the app takes {MOST} at most.",
            list.files.len()
        ));
    }
    let mut seen = BTreeSet::new();
    for f in &list.files {
        if !is_path(&f.path) {
            no(format!("{} is no name for a picture.", f.path));
        }
        if !seen.insert(&f.path) {
            no(format!("{} is there twice.", f.path));
        }
        if f.size == 0 || f.size > LARGEST {
            no(format!(
                "{} is {} KB, and the app takes {} KB at most.",
                f.path,
                f.size.div_ceil(1000),
                LARGEST / 1000
            ));
        }
        if !hash(&f.sha256, 64) || !f.with.values().all(|h| hash(h, 64)) {
            no(format!("{} has something that is no SHA256.", f.path));
        }
    }
    let total: u64 = list.files.iter().map(|f| f.size).sum();
    if total > TOGETHER {
        no(format!(
            "{:.1} MB of pictures, and the app takes {} MB at most.",
            total as f64 / 1e6,
            TOGETHER / 1_000_000
        ));
    }
    out
}

fn parse(text: &[u8]) -> Result<List, String> {
    serde_json::from_slice(text).map_err(|e| format!("{NAME} is damaged: {e}"))
}

/// The list as a commit has it. None: no pictures were ever published.
pub fn at(git: &Git, commit: &str) -> Result<Option<List>, String> {
    match git.tree(commit, NAME) {
        Some(_) => parse(&git.bytes(&["show", &format!("{commit}:{NAME}")])?).map(Some),
        None => Ok(None),
    }
}

/// The list of every commit that changed it, on merged branches too.
fn history(git: &Git) -> Result<Vec<List>, String> {
    let commits = git.run(&["log", "--full-history", "--format=%H", "--", NAME])?;
    Ok(commits
        .lines()
        .filter_map(|c| git.bytes(&["show", &format!("{c}:{NAME}")]).ok())
        .filter_map(|b| parse(&b).ok())
        .collect())
}

/// The pack that pictures are held against: its manifest, and the SHA256 of its files by path.
struct Pack<'a> {
    manifest: &'a Value,
    sha: &'a dyn Fn(&str) -> Option<String>,
}

impl Pack<'_> {
    /// What a picture of this choice shows. None: the pack no longer has the choice or its file.
    fn with(&self, rows: &Rows, row: &str, choice: &str) -> Option<With> {
        rows.own_files(row, choice)?
            .into_iter()
            .map(|path| (self.sha)(&path).map(|sha| (path, sha)))
            .collect()
    }

    /// The rows that cannot stay, as something they show is no longer in the pack, and those where a file is
    /// another one than when the pictures were taken.
    fn affected(&self, files: &[Shot]) -> (Vec<String>, Vec<String>) {
        let rows = Rows::new(self.manifest);
        let now = |f: &Shot| self.with(&rows, f.id().0, f.id().1);
        let gone = rows_of(files.iter().filter(|f| now(f).is_none()));
        let other = rows_of(files.iter().filter(|f| now(f).is_some_and(|w| w != f.with)));
        let other = other.into_iter().filter(|r| !gone.contains(r)).collect();
        (gone, other)
    }
}

fn sha_in(index: &Index) -> impl Fn(&str) -> Option<String> {
    |path| {
        index
            .files
            .iter()
            .find(|f| f.path == path)
            .map(|f| f.sha256.clone())
    }
}

/// The manifest and mods.json as a commit has them.
fn pack_at(git: &Git, commit: &str) -> Result<(Value, Index), String> {
    let text = git.bytes(&["show", &format!("{commit}:pack/manifest.json")])?;
    let manifest = serde_json::from_slice(text.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&text))
        .map_err(|e| format!("manifest.json: {e}"))?;
    let index = index::parse(&git.bytes(&["show", &format!("{commit}:{}", index::NAME)])?)?;
    Ok((manifest, index))
}

/// Whether no other list, on this branch or a merged one, has as high a number.
fn newest(git: &Git, list: &List) -> Result<bool, String> {
    Ok(history(git)?
        .iter()
        .all(|old| old == list || old.serial < list.serial))
}

/// Whether the commit the list names is in this history and holds previews/ as it is now.
fn pinned(git: &Git, list: &List) -> bool {
    git.in_history(&list.commit) && git.tree(&list.commit, DIR) == git.tree("HEAD", DIR)
}

/// previews/ and its list are only ever written from here.
pub fn no_hand_edits(git: &Git) -> Result<(), String> {
    let args = ["status", "--porcelain", "--untracked-files=all", "--", DIR, NAME];
    let dirty = git.run(&args)?;
    if dirty.is_empty() {
        return Ok(());
    }
    Err(format!(
        "{DIR}/ or {NAME} was changed by hand:\n{dirty}\nUndo that. New pictures go in as .png files from a folder \
         of their own: dlp-ship previews <folder> --build <number>. Nothing was published."
    ))
}

/// Puts previews/ and its list back as they were in `commit`.
pub fn restore(git: &Git, commit: &str) -> Result<(), String> {
    for path in [DIR, NAME] {
        git.run(&["rm", "-rqf", "--ignore-unmatch", "--", path])?;
        git.run(&["clean", "-fdq", "--", path])?;
        if git.tree(commit, path).is_some() {
            git.run(&["checkout", "-q", commit, "--", path])?;
        }
    }
    Ok(())
}

// ---- new pictures ----

/// The pictures in the folder: <row>/<choice>.png. All that is wrong with it, not only the first thing.
fn find(dir: &Path, rows: &Rows) -> Result<Vec<(String, String, PathBuf)>, String> {
    let fail = |e: std::io::Error| format!("{}: {e}", dir.display());
    // the whole way there counts, however the folder was given
    let real = dir.canonicalize().map_err(fail)?;
    let mut found = Vec::new();
    let mut problems = Vec::new();
    let mut folders = vec![(real.clone(), Vec::<String>::new())];
    while let Some((folder, inside)) = folders.pop() {
        for entry in std::fs::read_dir(&folder).map_err(fail)? {
            let path = entry.map_err(fail)?.path();
            let name = path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned();
            let small = name.to_lowercase();
            if name.starts_with('.') || ["thumbs.db", "desktop.ini"].contains(&small.as_str()) {
                continue;
            }
            let mut at = inside.clone();
            at.push(name.clone());
            let shown = at.join("/");
            if path.is_dir() {
                folders.push((path, at));
                continue;
            }
            let kind = small.rsplit_once('.').map_or("", |(_, kind)| kind);
            match (kind, &at[..]) {
                ("txt" | "md" | "json", _) => {}
                ("png", [row, _]) => {
                    let choice = &name[..name.len() - ".png".len()];
                    match rows.known(row, Some(choice)) {
                        Ok(()) => found.push((row.clone(), choice.to_string(), path)),
                        Err(e) => problems.push(format!("{shown}: {e}")),
                    }
                }
                ("png", _) => problems.push(format!(
                    "{shown}: a picture is one folder deep, <row>/<choice>.png, such as light/game.png."
                )),
                _ => problems.push(format!(
                    "{shown}: only .png files are taken. Take the picture as a PNG, or move this file away."
                )),
            }
        }
    }
    // the ones made up for building the app must never reach a player
    let stand_in = |p: &Path| {
        let made_up = |c: std::path::Component| {
            let part = c
                .as_os_str()
                .to_string_lossy()
                .to_lowercase()
                .replace(['_', ' '], "-");
            part.contains("stand-in")
        };
        p.components().any(made_up)
    };
    let given = std::path::absolute(dir).map_err(fail)?;
    let ends = found.iter().filter_map(|f| f.2.canonicalize().ok());
    for path in [real, given].into_iter().chain(ends) {
        if stand_in(&path) {
            return Err(format!(
                "{} is a stand-in by its name, not a picture of the game. Those are never published.",
                path.display()
            ));
        }
    }
    found.sort_by_key(|(row, choice, _)| (rows.place(row, choice), choice.clone()));
    for pair in found.windows(2) {
        if (&pair[0].0, &pair[0].1) == (&pair[1].0, &pair[1].1) {
            problems.push(format!("{}/{} is there twice.", pair[0].0, pair[0].1));
        }
    }
    for row in found.iter().map(|f| &f.0).collect::<BTreeSet<_>>() {
        let choices: Vec<&str> = found
            .iter()
            .filter(|f| f.0 == *row)
            .map(|f| f.1.as_str())
            .collect();
        // a misspelt picture is the reason already
        if !problems.iter().any(|p| p.starts_with(&format!("{row}/")))
            && let Err(e) = rows.complete(row, &choices)
        {
            problems.push(e);
        }
    }
    if !problems.is_empty() {
        problems.sort();
        return Err(problems.join("\n"));
    }
    if found.is_empty() {
        return Err(format!(
            "There is no picture in {}. It holds <row>/<choice>.png, such as light/game.png.",
            dir.display()
        ));
    }
    Ok(found)
}

/// The names of the places, from places.json in the folder: {"light": ["Street", "Dark corner"]}.
fn names(dir: &Path) -> Result<Names, String> {
    let file = dir.join("places.json");
    if !file.exists() {
        return Ok(Names::new());
    }
    let text = std::fs::read(&file).map_err(|e| format!("places.json: {e}"))?;
    serde_json::from_slice(text.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&text)).map_err(|e| {
        format!("places.json does not read as {{\"light\": [\"Street\", \"Dark corner\"]}}: {e}")
    })
}

/// The starts of the lines, from line.json in the folder: {"mod-hud--2": 72}.
fn starts(dir: &Path) -> Result<Starts, String> {
    let file = dir.join("line.json");
    if !file.exists() {
        return Ok(Starts::new());
    }
    let text = std::fs::read(&file).map_err(|e| format!("line.json: {e}"))?;
    serde_json::from_slice(text.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&text))
        .map_err(|e| format!("line.json does not read as {{\"mod-hud--2\": 72}}: {e}"))
}

/// The choices in each folder of pictures.
fn folders<'a>(files: impl IntoIterator<Item = (&'a str, &'a str)>) -> BTreeMap<String, BTreeSet<String>> {
    let mut out: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for (row, choice) in files {
        out.entry(row.to_string()).or_default().insert(choice.to_string());
    }
    out
}

/// Reads the folder and makes the pictures.
fn make(dir: &Path, rows: &Rows) -> Result<(Vec<Picture>, Names, Starts), String> {
    let found = find(dir, rows)?;
    let names = names(dir)?;
    let there = folders(found.iter().map(|f| (f.0.as_str(), f.1.as_str())));
    let line = starts(dir)?;
    let mut wrong = rows::places_wrong(&there, &names);
    wrong.extend(rows::starts_wrong(&there, &line));
    if !wrong.is_empty() {
        return Err(wrong.join("\n"));
    }
    println!("Making {} pictures...", found.len());
    let mut out = Vec::new();
    for (row, choice, path) in found {
        let png = std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        let webp = picture::webp(&png, rows::size_of(&row, &choice))
            .map_err(|e| format!("{row}/{choice}.png {e}"))?;
        out.push(Picture { row, choice, webp });
    }
    Ok((out, names, line))
}

/// The list's pictures after this set: the rows it brings take the place of those there, the others stay.
fn after(git: &Git, set: &Set, commit: &str) -> Result<Vec<Shot>, String> {
    let (manifest, index) = pack_at(git, commit)?;
    let (rows, sha) = (Rows::new(&manifest), sha_in(&index));
    let pack = Pack {
        manifest: &manifest,
        sha: &sha,
    };
    let before = at(git, commit)?.map_or_else(Vec::new, |l| l.files);
    let mut files: Vec<Shot> = before.into_iter().filter(|f| !set.takes_off(f.row())).collect();
    for p in &set.pictures {
        rows.known(&p.row, Some(&p.choice))?;
        files.push(Shot {
            path: p.path(),
            size: p.webp.len() as u64,
            sha256: hex(&p.webp),
            build: set.build,
            with: pack
                .with(&rows, &p.row, &p.choice)
                .ok_or_else(|| format!("The pack on main has no file for {}/{}.", p.row, p.choice))?,
        });
    }
    files.sort_by_key(|f| rows.place(f.id().0, f.id().1));
    Ok(files)
}

/// The names after this set: those of the settings it brings or takes off go, its own come.
fn names_after(git: &Git, set: &Set, commit: &str) -> Result<Names, String> {
    let mut names = at(git, commit)?.map_or_else(Names::new, |l| l.names());
    names.retain(|setting, _| !set.takes_off(setting));
    names.extend(set.places.clone());
    Ok(names)
}

/// The starts of the lines after this set, by the same rule as the names.
fn starts_after(git: &Git, set: &Set, commit: &str) -> Result<Starts, String> {
    let mut starts = at(git, commit)?.map_or_else(Starts::new, |l| l.line);
    starts.retain(|folder, _| !set.takes_off(folder));
    starts.extend(set.line.clone());
    Ok(starts)
}

/// Says what goes out, before anything does.
fn show(git: &Git, set: &Set, commit: &str) -> Result<(), String> {
    let before = at(git, commit)?.map_or_else(Vec::new, |l| l.files);
    let files = after(git, set, commit)?;
    let (old, new) = (rows_of(&before), rows_of(&files));
    let kb = |bytes: u64| bytes.div_ceil(1000);
    if !set.pictures.is_empty() {
        println!("\nPictures of build {}:", set.build);
    }
    let places = names_after(git, set, commit)?;
    let starts = starts_after(git, set, commit)?;
    for row in new
        .iter()
        .filter(|r| set.pictures.iter().any(|p| setting_of(&p.row) == r.as_str()))
    {
        let of = |f: &&Shot| setting_of(f.row()) == row;
        let each: Vec<String> = files
            .iter()
            .filter(of)
            .map(|f| {
                // "--2/game" for a picture of the second place
                let further = f.row().strip_prefix(row.as_str()).unwrap_or_default();
                let further = Some(further).filter(|p| !p.is_empty());
                let choice = further.map_or(f.id().1.to_string(), |p| format!("{p}/{}", f.id().1));
                format!("{choice} {} KB", kb(f.size))
            })
            .collect();
        let was = before.iter().filter(of).count();
        let place = match was {
            0 => "new".to_string(),
            n => format!("in place of the {n} there"),
        };
        println!("  {row:<12} {} ({place})", each.join(", "));
        if let Some(names) = places.get(row) {
            println!("  {:<12} places: {}", "", names.join(", "));
        }
        for (folder, at) in starts.iter().filter(|s| setting_of(s.0) == row.as_str()) {
            println!("  {:<12} {folder}: line starts at {at}", "");
        }
    }
    let off: Vec<String> = old.iter().filter(|r| !new.contains(r)).cloned().collect();
    if !off.is_empty() {
        println!("Off the list: {}", off.join(", "));
    }
    let stay: Vec<String> = old.iter().filter(|r| !set.takes_off(r)).cloned().collect();
    if !stay.is_empty() {
        println!("As they are: {}", stay.join(", "));
    }
    println!(
        "The whole list: {} pictures, {} KB.\n",
        files.len(),
        kb(files.iter().map(|f| f.size).sum())
    );
    Ok(())
}

/// A mark of exactly this set, and of the pack files it says it shows: once main has others, someone has to look.
pub fn mark(git: &Git, set: &Set) -> Result<Vec<u8>, String> {
    let files = after(git, set, "origin/main")?;
    let own: Vec<&Shot> = files
        .iter()
        .filter(|f| set.pictures.iter().any(|p| p.path() == f.path))
        .collect();
    serde_json::to_vec(&(own, &set.places, &set.line, set.off.all, &set.off.rows)).map_err(|e| e.to_string())
}

/// Commits what previews/ is now, then the list that names that commit. Gives the list.
fn commit(git: &Git, title: &str, files: Vec<Shot>, places: Names, line: Starts) -> Result<List, String> {
    git.run(&["add", "-A", "--", DIR]).or_else(|e| {
        // git knows no such folder: it is gone, and was never there
        if git.repo.join(DIR).exists() || git.tree("HEAD", DIR).is_some() {
            Err(e)
        } else {
            Ok(String::new())
        }
    })?;
    if !git.yes(&["diff", "--cached", "--quiet", "HEAD", "--", DIR]) {
        // these files alone: the folder can hold other edits
        git.run(&["commit", "-q", "-m", title, "--", DIR])?;
    }
    let last = history(git)?.iter().map(|l| l.serial).max();
    let (places, more) = rows::split(places);
    let list = List {
        schema: 1,
        serial: last.unwrap_or(0) + 1,
        commit: git.pin(DIR)?,
        files,
        places,
        more,
        line,
    };
    let mut problems = refused(&list);
    problems.extend(unlike(git, &list)?);
    if !problems.is_empty() {
        return Err(problems.join("\n"));
    }
    let mut text = serde_json::to_string_pretty(&list).map_err(|e| e.to_string())?;
    text.push('\n');
    std::fs::write(git.repo.join(NAME), text).map_err(|e| format!("{NAME}: {e}"))?;
    git.run(&["add", "--", NAME])?;
    git.run(&[
        "commit",
        "-q",
        "-m",
        &format!("previews {}", list.serial),
        "--",
        NAME,
    ])?;
    Ok(list)
}

/// Deletes every file in previews/ that is not one of these, and the folders that are empty then.
fn leave_only(git: &Git, files: &[Shot]) -> Result<(), String> {
    let dir = git.repo.join(DIR);
    if !dir.exists() {
        return Ok(());
    }
    for (path, _) in pack::walk(&dir)? {
        if !files.iter().any(|f| f.path == path) {
            let file = pack::place(&dir, &path);
            std::fs::remove_file(&file).map_err(|e| format!("{DIR}/{path}: {e}"))?;
            // only an empty one goes
            let up = |folder: &Path| std::fs::remove_dir(folder).is_ok();
            let _ = file.parent().is_some_and(up) && up(&dir);
        }
    }
    Ok(())
}

/// Makes the change in a working folder and commits it. Gives the pull request's title and its text.
pub fn commit_set(git: &Git, set: &Set) -> Result<(String, String), String> {
    let before = at(git, "HEAD")?;
    let files = after(git, set, "HEAD")?;
    let places = names_after(git, set, "HEAD")?;
    let line = starts_after(git, set, "HEAD")?;
    let same = match &before {
        Some(list) => {
            list.files == files
                && list.names() == places
                && list.line == line
                && pinned(git, list)
                && unlike(git, list)?.is_empty()
        }
        None => files.is_empty(),
    };
    if same {
        return Err("The list has exactly these pictures already: there is nothing to change.".into());
    }
    let orig = git.run(&["rev-parse", "HEAD"])?;
    let title = format!("{DIR}: {}", set.name());
    let mut body = format!("Pictures in the list now: {}.", files.len());
    if !set.pictures.is_empty() {
        body = format!("Taken on game build {}. {body}", set.build);
    }
    let done = (|| {
        leave_only(git, &files)?;
        for p in &set.pictures {
            let file = pack::place(&git.repo.join(DIR), &p.path());
            std::fs::create_dir_all(file.parent().unwrap_or(&file))
                .and_then(|()| std::fs::write(&file, &p.webp))
                .map_err(|e| format!("{DIR}/{}: {e}", p.path()))?;
        }
        commit(git, &title, files, places, line)
    })();
    match done {
        Ok(_) => Ok((title, body)),
        Err(e) => {
            git.run(&["reset", "-q", "--mixed", &orig])?;
            restore(git, &orig)?;
            Err(e)
        }
    }
}

/// `dlp-ship previews`: the pictures of a folder, taken on `build`, and the rows to take off.
pub fn publish(
    git: &Git,
    folder: Option<(&Path, u32)>,
    off: Off,
    push: bool,
    hub: &dyn Hub,
) -> Result<List, String> {
    let nothing = |e: String| format!("{e}\nNothing was published.");
    no_hand_edits(git)?;
    let base = if push { "origin/main" } else { "HEAD" };
    if push {
        // said now, not after all the work
        hub.ready().map_err(nothing)?;
        git.run(&["fetch", "-q", "origin", "main"]).map_err(nothing)?;
    }
    let (manifest, _) = pack_at(git, base)?;
    let rows = Rows::new(&manifest);
    let listed = at(git, base)?.map_or_else(Vec::new, |l| rows_of(&l.files));
    if let Some(row) = off.rows.iter().find(|r| setting_of(r) != r.as_str()) {
        return Err(nothing(format!(
            "{row} is one place of {}: take the setting off, with all its places.",
            setting_of(row)
        )));
    }
    for row in off.rows.iter().filter(|r| !listed.contains(r)) {
        rows.known(row, None).map_err(nothing)?;
    }
    let (build, (pictures, places, line)) = match folder {
        Some((dir, build)) => (build, make(dir, &rows).map_err(nothing)?),
        None => (0, Default::default()),
    };
    let set = Set {
        build,
        pictures,
        places,
        line,
        off,
    };
    show(git, &set, base).map_err(nothing)?;
    if push {
        ship::ship(git, &What::Pictures(&set), hub)?;
    } else {
        commit_set(git, &set).map_err(nothing)?;
    }
    at(git, base)?.ok_or_else(|| format!("{NAME} is not there."))
}

// ---- a changed pack ----

/// What an edit to the pack does to the pictures: the rows somebody has to look at again. For the question, before
/// the change is made.
pub fn in_question(git: &Git, change: &Change) -> Result<Vec<String>, String> {
    let Some(list) = at(git, "HEAD")? else {
        return Ok(Vec::new());
    };
    let dir = git.repo.join("pack");
    let mut manifest = edit::read_manifest(&dir)?;
    let mut given = None;
    if let Change::Mod { which, file, variant } = change {
        let (_, path) = edit::target(&mut manifest, which, variant.as_ref())?;
        let bytes = std::fs::read(file).map_err(|e| format!("{}: {e}", file.display()))?;
        given = Some((path, hex(&bytes)));
    }
    let sha = |path: &str| {
        if let Some((_, sha)) = given.as_ref().filter(|g| g.0 == path) {
            return Some(sha.clone());
        }
        // a new .vpk copied into pack/ by hand lies there unpacked until it is published
        let bytes = std::fs::read(pack::place(&dir, path)).or_else(|_| {
            let gz = std::fs::read(pack::place(&dir, &format!("{path}.gz")))?;
            pack::gunzip(path, &gz).map_err(std::io::Error::other)
        });
        bytes.ok().map(|b| hex(&b))
    };
    let pack = Pack {
        manifest: &manifest,
        sha: &sha,
    };
    Ok(pack.affected(&list.files).1)
}

/// After the pack and mods.json were committed: brings the list in line with them. Gives what was done, for the
/// pull request's text; empty when no picture is affected.
pub fn follow(git: &Git, manifest: &Value, index: &Index, looks: Option<Looks>) -> Result<String, String> {
    let Some(list) = at(git, "HEAD")? else {
        return Ok(String::new());
    };
    let sha = sha_in(index);
    let pack = Pack { manifest, sha: &sha };
    let (mut off, other) = pack.affected(&list.files);
    // also after the commits were squashed, or a change was taken back
    if off.is_empty() && other.is_empty() && pinned(git, &list) && newest(git, &list)? {
        return Ok(String::new());
    }
    let mut said = Vec::new();
    if !off.is_empty() {
        said.push(format!(
            "Setting pictures off the list, as the pack no longer has what they show: {}",
            off.join(", ")
        ));
    }
    match looks {
        _ if other.is_empty() => {}
        None => {
            return Err(format!(
                "This changes what the setting pictures of these rows show: {}. Does it look different in the game \
                 now? Say so and run it again: --looks same (the pictures stay) or --looks different (they go until \
                 there are new ones).",
                other.join(", ")
            ));
        }
        Some(Looks::Same) => said.push(format!(
            "Looks the same, the setting pictures stay: {}",
            other.join(", ")
        )),
        Some(Looks::Different) => {
            said.push(format!(
                "Looks different, the setting pictures are off the list until there are new ones: {}",
                other.join(", ")
            ));
            off.extend(other);
        }
    }
    let rows = Rows::new(manifest);
    let mut files = Vec::new();
    for mut f in list.files {
        if !off.iter().any(|r| r == setting_of(f.row())) {
            f.with = pack.with(&rows, f.id().0, f.id().1).unwrap_or_default();
            files.push(f);
        }
    }
    if !off.is_empty() {
        leave_only(git, &files)?;
    }
    let mut places = list.places;
    places.extend(list.more);
    places.retain(|setting, _| !off.contains(setting));
    let mut line = list.line;
    line.retain(|folder, _| !off.iter().any(|r| r == setting_of(folder)));
    commit(
        git,
        &format!("{DIR}: {} off", off.join(", ")),
        files,
        places,
        line,
    )?;
    let said = said.join("\n");
    println!("{said}");
    Ok(said)
}

// ---- the checks ----

/// Where previews/ as committed is not what the list says, or a picture is not one that may ship.
fn unlike(git: &Git, list: &List) -> Result<Vec<String>, String> {
    let mut there: BTreeMap<String, Vec<u8>> = git.files("HEAD", DIR)?.into_iter().collect();
    let mut out = Vec::new();
    for f in &list.files {
        let Some(bytes) = there.remove(&f.path) else {
            out.push(format!("{DIR}/{} is in {NAME}, but not there.", f.path));
            continue;
        };
        if bytes.len() as u64 != f.size || hex(&bytes) != f.sha256 {
            out.push(format!("{DIR}/{} is not the picture {NAME} lists.", f.path));
        }
        let (row, choice) = f.id();
        let want = rows::size_of(row, choice);
        match picture::plain(&bytes) {
            Err(e) => out.push(format!("{DIR}/{} {e}", f.path)),
            Ok(size) if size != want => out.push(format!(
                "{DIR}/{} is {}x{}, and it must be {}x{}.",
                f.path, size.0, size.1, want.0, want.1
            )),
            Ok(_) => {}
        }
    }
    out.extend(there.keys().map(|p| format!("{DIR}/{p} is not in {NAME}.")));
    Ok(out)
}

/// That the list, previews/ and the pack as committed belong together. Gives the list, and all that is wrong.
pub fn check(git: &Git, manifest: &Value, index: &Index) -> Result<(Option<List>, Vec<String>), String> {
    let list = match at(git, "HEAD") {
        Ok(Some(list)) => list,
        Ok(None) if git.tree("HEAD", DIR).is_none() => return Ok((None, Vec::new())),
        Ok(None) => return Ok((None, vec![format!("{DIR}/ is there without its list {NAME}.")])),
        Err(e) => return Ok((None, vec![e])),
    };
    let mut problems = refused(&list);
    problems.extend(unlike(git, &list)?);
    if !git.in_history(&list.commit) {
        problems.push(format!(
            "{NAME} names commit {}, which is not in this history.",
            list.commit
        ));
    } else if !pinned(git, &list) {
        problems.push(format!("{DIR}/ changed after {NAME} was written."));
    }
    if !newest(git, &list)? {
        problems.push(format!(
            "{NAME}: the serial must be higher than every earlier one."
        ));
    }
    if !problems.is_empty() {
        problems.push(
            "Run dlp-ship --reindex for a new list. If it refuses, publish these rows again (dlp-ship previews)."
                .into(),
        );
    }
    let rows = Rows::new(manifest);
    let there = folders(list.files.iter().map(Shot::id));
    for (row, choices) in &there {
        let choices: Vec<&str> = choices.iter().map(String::as_str).collect();
        let known = choices.iter().try_for_each(|c| rows.known(row, Some(c)));
        problems.extend(known.and_then(|()| rows.complete(row, &choices)).err());
    }
    problems.extend(rows::places_wrong(&there, &list.names()));
    if rows::split(list.names()) != (list.places.clone(), list.more.clone()) {
        problems.push(format!(
            "{NAME}: \"more\" and the first three names in \"places\" do not agree."
        ));
    }
    problems.extend(rows::starts_wrong(&there, &list.line));
    let sha = sha_in(index);
    let pack = Pack { manifest, sha: &sha };
    let (mut other, more) = pack.affected(&list.files);
    other.extend(more);
    if !other.is_empty() {
        problems.push(format!(
            "The pack has other files now than the ones these pictures were taken with: {}. Look at them in the \
             game, then run dlp-ship --reindex --looks same (the pictures stay) or --looks different (they go).",
            other.join(", ")
        ));
    }
    Ok((Some(list), problems))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One path the app does not take, and it shows none of the pictures.
    #[test]
    fn only_a_path_the_app_takes_is_listed() {
        for good in ["fov/1.78.webp", "mod-hud/on.webp", "light/sol-night.webp"] {
            assert!(is_path(good), "{good}");
        }
        for bad in [
            "fov/3.png",
            "fov.webp",
            "Fov/3.webp",
            "fov/Wide.webp",
            "fov/3 x.webp",
            "fov/a/3.webp",
            "fov/..3.webp",
            "../3.webp",
            "fov/.webp",
            "/3.webp",
        ] {
            assert!(!is_path(bad), "{bad}");
        }
    }
}
