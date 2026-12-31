//! Whatever stops an install, an update, an undo or a removal (the program ended, a full disk, a file another
//! program holds), no file of the player's is lost or changed: after the next start everything is done or as it was
//! before. On made-up PCs with made-up packs.
//!
//! The sweeps stop one run at every step in turn, in every way (see `How`). The random cases make a PC, picks and a
//! chain of runs from a number, with runs stopped at random steps; a case that fails is cut down to the smallest one
//! that still does and printed. DLP_RUNS=3000 for a longer run, DLP_FROM=123 DLP_RUNS=1 for one number again.

use super::back_tests::{Nowhere, put, vpk};
use super::fsops::{read_only, set_read_only};
use super::*;
use crate::context;
use crate::maps;
use crate::state::{ResPick, SolOffer, Window};
use crate::valve;
use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::time::{Duration, SystemTime};

// ---------------------------------------------------------------------------------------- the player's files

/// A file of the player's. `what` gives its bytes and prints shorter than they are.
#[derive(Clone, Debug)]
struct Mine {
    /// Below the game's or Steam's folder.
    path: String,
    what: What,
    locked: bool,
    /// Written before the other copy of it (keybinds are carried over to the Steam folder by their times).
    old: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum What {
    /// A mod of their own: a skin, with files named after the number.
    Mod(u32),
    /// A further part of a mod.
    Part(u32),
    /// Named as a mod and not one.
    Junk(u32),
    Empty,
    Text(u32),
    Gameinfo(u32),
    Autoexec(u32),
    Video(u32),
}

impl What {
    fn is_mod_file(self) -> bool {
        matches!(self, What::Mod(_) | What::Part(_) | What::Junk(_) | What::Empty)
    }

    fn bytes(self) -> Vec<u8> {
        match self {
            What::Mod(n) => vpk(&[(&format!("models/own{n}/a.vmdl_c"), format!("skin {n}").as_bytes())]),
            What::Part(n) => format!("part {n}").into_bytes(),
            What::Junk(n) => format!("not a mod {n}").into_bytes(),
            What::Empty => Vec::new(),
            What::Text(n) => format!("text {n}\n").into_bytes(),
            What::Gameinfo(n) => gameinfo_of(n),
            What::Autoexec(n) => autoexec_of(n),
            What::Video(n) => video_of(n),
        }
    }
}

/// The player's gameinfo.gi: Valve's, theirs with a line, one with another manager's addons lines, and one that keeps
/// settings in the game folder.
fn gameinfo_of(n: u32) -> Vec<u8> {
    let stock = ps::decode(valve::GAMEINFO);
    match n % 4 {
        0 => valve::GAMEINFO.to_vec(),
        1 => format!("{stock}\r\n// mine {n}\r\n").into_bytes(),
        2 => valve::with_addons(&stock).unwrap().into_bytes(),
        _ => {
            let kept: Vec<&str> = stock
                .lines()
                .filter(|l| !l.contains("UserSettingsPathID"))
                .collect();
            format!("{}\r\n// mine {n}\r\n", kept.join("\r\n")).into_bytes()
        }
    }
}

/// autoexec.cfg as players have them: no line end at the end, an old Notepad's Cyrillic, a byte order mark, UTF-16.
fn autoexec_of(n: u32) -> Vec<u8> {
    let marked = |bom: &[u8], text: &str| [bom, text.as_bytes()].concat();
    match n % 7 {
        0 => b"// mine\nfps_max 0\n\n\n\tmine 1".to_vec(),
        1 => b"// \xEF\xF0\xE8\xE2\xE5\xF2\r\nmine 2\r\n".to_vec(),
        2 => marked(&[0xEF, 0xBB, 0xBF], "mine 3\r\nfps_max 240\r\n"),
        3 => {
            let wide = "mine 4\r\n".encode_utf16().flat_map(u16::to_le_bytes);
            [vec![0xFF, 0xFE], wide.collect()].concat()
        }
        4 => Vec::new(),
        5 => b"bind \"mwheeldown\" \"+jump\"\r\nmine 6\r\n".to_vec(),
        _ => b"mine 7\r\n\r\n\r\n".to_vec(),
    }
}

const VIDEO: &str = "\"video.cfg\"\r\n{\r\n\t\"Version\"\t\t\"15\"\r\n\t\"VendorID\"\t\t\"4318\"\r\n\t\"DeviceID\"\t\t\"1\"\r\n\t\"setting.defaultres\"\t\t\"2560\"\r\n\t\"setting.defaultresheight\"\t\t\"1440\"\r\n\t\"setting.shadows\"\t\t\"9\"\r\n}\r\n";
const PACK_VIDEO: &str = "\"video.cfg\"\r\n{\r\n\t\"Version\"\t\t\"15\"\r\n\t\"VendorID\"\t\t\"0\"\r\n\t\"DeviceID\"\t\t\"0\"\r\n\t\"setting.defaultres\"\t\t\"1920\"\r\n\t\"setting.defaultresheight\"\t\t\"1080\"\r\n\t\"setting.shadows\"\t\t\"0\"\r\n}\r\n";

fn video_of(n: u32) -> Vec<u8> {
    let own = VIDEO.replace("2560", &format!("{}", 3000 + n));
    match n % 4 {
        0 | 1 => own.into_bytes(),
        2 => own.replace("\r\n", "\n").into_bytes(),
        _ => own.replace("\t\"Version\"\t\t\"15\"\r\n", "").into_bytes(),
    }
}

const CITADEL: &str = "game/game/citadel";
const PICKS: &str = "game/game/citadel/deadlockpack_install.json";
const ADDONS: &str = "game/game/citadel/addons/";

fn account(id: u32) -> String {
    format!("steam/userdata/{id}/1422450/local/cfg")
}

/// The numbers that either pack uses.
const PACK_SLOTS: [i32; 4] = [1, 2, 3, 4];

fn pack_slot(path: &str) -> bool {
    path.strip_prefix(ADDONS)
        .is_some_and(|name| PACK_SLOTS.contains(&crate::addons::slot_number(name)))
}

/// Files that a run of the app is allowed to change: the pack's own, and the settings it writes (their old content is
/// in the backup).
fn apps_business(path: &str) -> bool {
    let settings = [
        "gameinfo.gi",
        "cfg/video.txt",
        "cfg/autoexec.cfg",
        "deadlockpack_install.json",
        "deadlockpack_maps.json",
        "project_sol_install.json",
    ];
    let userdata = path.starts_with("steam/userdata/")
        && path.rsplit('/').next().is_some_and(|name| {
            name == "video.txt" || name.starts_with("user_") || name.starts_with("machine_convars")
        });
    pack_slot(path)
        || path.starts_with(&format!("{ADDONS}maps/"))
        || settings.iter().any(|s| path == format!("{CITADEL}/{s}"))
        || userdata
}

/// The player's own settings files: whatever writes them, their write protection stays as the player set it.
fn a_setting(path: &str) -> bool {
    apps_business(path) && !path.ends_with(".json") && !path.starts_with(ADDONS)
}

// ---------------------------------------------------------------------------------------- the runs

/// Where a run is stopped, and how.
#[derive(Clone, Copy, Debug)]
struct Stop {
    at: usize,
    how: How,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum How {
    /// This one step fails (a file another program holds).
    Fail,
    /// The disk is full from this step on: what needs no room still works.
    Full,
    /// The program ends right before this step.
    Kill,
    /// The program ends in the middle of what this step writes: only the first half is there.
    Torn,
    /// The same by a power cut: the second half is zeros.
    Zeros,
    /// Another program holds a file (`Machine::hold`) while the run goes. Only Windows has this.
    #[cfg_attr(not(windows), allow(dead_code))]
    Held,
}

const EVERY_WAY: [How; 5] = [How::Fail, How::Full, How::Kill, How::Torn, How::Zeros];

/// The steps that write a file's bytes.
fn writes(what: &str) -> bool {
    matches!(what, "write" | "copy" | "patch")
}

const ENDS: &str = "the program ends";

/// The thousands of planned ends are not printed: a failing test would drown in them.
fn quiet_planned_ends() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        let usual = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            let planned = info.payload().downcast_ref::<&str>() == Some(&ENDS)
                || info.payload().downcast_ref::<String>().is_some_and(|s| s == ENDS);
            if !planned {
                usual(info);
            }
        }));
    });
}

/// What the player picks in the window, as changes of what it shows.
#[derive(Clone, Copy, Debug, Default)]
struct Picks {
    /// Bit i: the pack's mod i the other way round.
    flip: u8,
    /// Bit i: the player's mod i the other way round (kept or not).
    flip_own: u8,
    res: u8,
    ar: u8,
    bind: bool,
    icons: u8,
    no_farz: bool,
    light: u8,
    snow: u8,
    hideout_off: bool,
    /// "Start clean", at a first install.
    clean: bool,
}

#[derive(Clone, Copy, Debug)]
enum Op {
    /// `update`: the newer pack.
    Install {
        update: bool,
        picks: Picks,
        stop: Option<Stop>,
    },
    Undo(Option<Stop>),
    Remove {
        keep_own: bool,
        stop: Option<Stop>,
    },
    /// The player does something between two runs.
    Edit(Edit),
}

#[derive(Clone, Copy, Debug)]
enum Edit {
    /// A new mod of their own on this number, where no file is.
    Mod(u8),
    Autoexec,
    Video,
    Keys,
    /// Valve updates the game.
    GameUpdate,
}

impl Op {
    fn stop(&self) -> Option<Stop> {
        match *self {
            Op::Install { stop, .. } | Op::Undo(stop) | Op::Remove { stop, .. } => stop,
            Op::Edit(_) => None,
        }
    }

    fn with_stop(mut self, new: Option<Stop>) -> Op {
        match &mut self {
            Op::Install { stop, .. } | Op::Undo(stop) | Op::Remove { stop, .. } => *stop = new,
            Op::Edit(_) => {}
        }
        self
    }
}

#[derive(Clone, Debug)]
struct Case {
    /// The pack has Project Sol's maps.
    sol: bool,
    /// pak02 can be built for this PC (snow).
    snow: bool,
    files: Vec<Mine>,
    ops: Vec<Op>,
}

/// How a run ended.
#[derive(Debug)]
enum Ran {
    /// `stays`: an undo that leaves something as it is (it says what).
    Done { stays: bool },
    /// It says that nothing was changed.
    Untouched(String),
    /// It says that not everything went back. `undo`: undoing it can.
    Mixed { undo: bool },
    /// The program ended.
    Ended,
}

// ---------------------------------------------------------------------------------------- the PC

/// One file and whether it is write-protected.
#[derive(Clone, PartialEq)]
struct File {
    bytes: Vec<u8>,
    locked: bool,
}

/// The files of the game and of Steam, named with /.
type Tree = BTreeMap<String, File>;

/// Everything of a made-up PC, to put it back as it was.
struct Kept {
    files: BTreeMap<PathBuf, (Vec<u8>, bool, SystemTime)>,
    dirs: BTreeSet<PathBuf>,
}

struct Machine {
    top: PathBuf,
    root: PathBuf,
    packs: [(Value, Env); 2],
    /// The newest pack the app has had: what undo and removal work with.
    current: Cell<usize>,
    /// For `How::Held`: the file, and what others may still do with it (Windows' share mode).
    hold: RefCell<Option<(PathBuf, u32)>>,
}

impl Drop for Machine {
    fn drop(&mut self) {
        hooks::clear();
        unlock(&self.top);
        let _ = std::fs::remove_dir_all(&self.top);
    }
}

fn walk(dir: &Path, files: &mut Vec<PathBuf>, dirs: &mut Vec<PathBuf>) {
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let path = e.path();
        if path.is_dir() {
            dirs.push(path.clone());
            walk(&path, files, dirs);
        } else {
            files.push(path);
        }
    }
}

fn files_below(dir: &Path) -> Vec<PathBuf> {
    let (mut files, mut dirs) = (Vec::new(), Vec::new());
    walk(dir, &mut files, &mut dirs);
    files
}

fn unlock(dir: &Path) {
    for f in files_below(dir) {
        if read_only(&f) {
            let _ = set_read_only(&f, false);
        }
    }
}

fn lock(path: &Path) {
    set_read_only(path, true).unwrap();
}

fn sol_map() -> Vec<u8> {
    vpk(&[
        ("a/look.vpost_c", b"sols own look"),
        ("a/walls.vmdl_c", &[7; 3000]),
    ])
}

impl Machine {
    fn new(case: &Case) -> Machine {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let top = std::env::temp_dir().join(format!("dlp-safe-{}-{n}", std::process::id()));
        unlock(&top);
        let _ = std::fs::remove_dir_all(&top);
        let root = top.join("common");
        let citadel = root.join(CITADEL);
        put(&citadel.join("maps/dl_midtown.vpk"), b"valve's midtown");
        put(
            &citadel.join("steam.inf"),
            "ClientVersion=6950\r\nServerVersion=6950\r\n",
        );
        let packs = [1, 2].map(|v| Machine::pack(&root, case, v));
        for f in &case.files {
            let path = root.join(&f.path);
            put(&path, f.what.bytes());
            let ago = Duration::from_secs(if f.old { 3600 } else { 60 });
            let time = SystemTime::now() - ago;
            std::fs::File::options()
                .write(true)
                .open(&path)
                .and_then(|h| h.set_modified(time))
                .unwrap();
            if f.locked {
                lock(&path);
            }
        }
        for dir in ["steam/userdata", ADDONS.trim_end_matches('/')] {
            std::fs::create_dir_all(root.join(dir)).unwrap();
        }
        Machine {
            top,
            root,
            packs,
            current: Cell::new(0),
            hold: Default::default(),
        }
    }

    /// Pack version 1, or the update 2: one mod's content changes, a mod comes on a new number, and the settings.
    fn pack(root: &Path, case: &Case, v: u32) -> (Value, Env) {
        let dir = root.join(format!("pack{v}"));
        let one = format!("hud {v}");
        put(
            &dir.join("addons/pak01_dir.vpk"),
            vpk(&[
                ("panorama/one.vxml_c", one.as_bytes()),
                ("panorama/uno.vxml_c", b"1"),
            ]),
        );
        // (the map mod: some of it is falling snow, most of it is not, so that a variant built of it is still it)
        put(
            &dir.join("addons/pak02_dir.vpk"),
            vpk(&[
                ("particles/two.vpcf_c", b"2"),
                ("particles/b.vpcf_c", b"b"),
                ("particles/c.vpcf_c", b"c"),
                ("particles/d.vpcf_c", b"d"),
            ]),
        );
        put(
            &dir.join("addons/pak03_dir.vpk"),
            vpk(&[("materials/three.vmat_c", b"3")]),
        );
        let mut mods = vec![
            json!({"file": "pak01_dir.vpk", "name": "One", "default": true}),
            json!({"file": "pak02_dir.vpk", "name": "Two", "default": true}),
            json!({"file": "pak03_dir.vpk", "name": "Three", "default": false}),
        ];
        if v == 2 {
            put(
                &dir.join("addons/pak04_dir.vpk"),
                vpk(&[("sounds/four.vsnd_c", b"4")]),
            );
            mods.push(json!({"file": "pak04_dir.vpk", "name": "Four", "default": true}));
        }
        if case.snow {
            put(
                &dir.join("snow/g.vpk"),
                vpk(&[("materials/ground.vmat_c", b"plain snow")]),
            );
            mods[1]["snowFiles"] = json!(["particles/two.vpcf_c"]);
            mods[1]["groundSnow"] = json!("snow/g.vpk");
        }
        let gameinfo = valve::with_addons(&ps::decode(valve::GAMEINFO)).unwrap();
        put(
            &dir.join("gameinfo.gi"),
            gameinfo.replace("// added by", &format!("// {v} for")),
        );
        put(
            &dir.join("video.txt"),
            PACK_VIDEO.replace("\"0\"\r\n}", &format!("\"{v}\"\r\n}}")),
        );
        put(&dir.join("autoexec.cfg"), format!("fps_max 0\r\npack {v}\r\n"));
        let mut manifest = json!({
            "title": "Deadlock Pack", "version": format!("7.{v}.0"), "mods": mods,
            "videoAlwaysKept": ["Version", "VendorID", "DeviceID"], "videoHardwareKeys": ["VendorID", "DeviceID"],
            "resolutionPresets": [{"width": "1920", "height": "1080"}],
            "bind": {"line": "bind \"mwheeldown\" \"+jump\""},
        });
        if case.sol {
            put(
                &dir.join("maps/red.vpk"),
                vpk(&[("a/look.vpost_c", b"red, and a good deal longer")]),
            );
            put(&dir.join("maps/low.vpk"), vpk(&[("a/walls.vmdl_c", b"low")]));
            let zip = root.join("cache/sol.zip");
            let md5 = digest::hex(&<md5::Md5 as sha2::Digest>::digest(sol_map()));
            if !zip.is_file() {
                std::fs::create_dir_all(root.join("cache")).unwrap();
                let mut out = zip::ZipWriter::new(std::fs::File::create(&zip).unwrap());
                let plain = zip::write::SimpleFileOptions::default();
                for (name, bytes) in [
                    ("Sol/files/m.vpk", sol_map()),
                    (
                        "Sol/files/info.json",
                        json!({"build_name": "1.2", "md5": md5}).to_string().into_bytes(),
                    ),
                ] {
                    use std::io::Write;
                    out.start_file(name, plain).unwrap();
                    out.write_all(&bytes).unwrap();
                }
                out.finish().unwrap();
            }
            let signature = maps::map_signature(&root.join(CITADEL).join("maps/dl_midtown.vpk")).unwrap();
            manifest["sol"] = json!({
                "version": "1.2", "build": "1.2", "zipName": "sol.zip", "zipBytes": zip.metadata().unwrap().len(),
                "lowDetail": "maps/low.vpk",
                "maps": [{"id": "dl_midtown", "name": "Midtown", "zipPath": "Sol/files/m.vpk", "buildInfo": "Sol/files/info.json",
                    "md5": md5, "bytes": sol_map().len(), "signature": signature}],
                "colors": [{"id": "today", "name": "Own"}, {"id": "red", "name": "Red", "file": "maps/red.vpk"}],
            });
        }
        let env = Env {
            pack_dir: dir,
            backup_root: root.join("backup"),
            steam_path: Some(root.join("steam")),
            sol_cache_dirs: vec![root.join("cache")],
            temp_dir: root.join("temp"),
            ..Default::default()
        };
        (manifest, env)
    }

    fn game(&self) -> PathBuf {
        self.root.join("game")
    }

    fn env(&self) -> &Env {
        &self.packs[self.current.get()].1
    }

    fn manifest(&self) -> &Value {
        &self.packs[self.current.get()].0
    }

    fn ctx(&self) -> Context {
        context::read(&self.game(), self.manifest(), self.env())
    }

    fn name(&self, path: &Path) -> String {
        ps::show(path.strip_prefix(&self.root).unwrap()).replace('\\', "/")
    }

    fn tree(&self) -> Tree {
        ["game", "steam"]
            .iter()
            .flat_map(|d| files_below(&self.root.join(d)))
            .map(|p| {
                let file = File {
                    bytes: std::fs::read(&p).unwrap(),
                    locked: read_only(&p),
                };
                (self.name(&p), file)
            })
            .collect()
    }

    /// The contents of every file of the PC, the backups too.
    fn contents(&self) -> BTreeSet<Vec<u8>> {
        files_below(&self.root)
            .iter()
            .filter_map(|p| std::fs::read(p).ok())
            .collect()
    }

    fn keep(&self) -> Kept {
        let (mut files, mut dirs) = (Vec::new(), Vec::new());
        walk(&self.root, &mut files, &mut dirs);
        let files = files.into_iter().map(|p| {
            let time = std::fs::metadata(&p).unwrap().modified().unwrap();
            (p.clone(), (std::fs::read(&p).unwrap(), read_only(&p), time))
        });
        Kept {
            files: files.collect(),
            dirs: dirs.into_iter().collect(),
        }
    }

    /// Back to what was kept. Only what differs is written: writing is what takes the time.
    fn rewind(&self, kept: &Kept) {
        let (mut files, mut dirs) = (Vec::new(), Vec::new());
        walk(&self.root, &mut files, &mut dirs);
        let drop = |path: &Path| {
            if read_only(path) {
                set_read_only(path, false).unwrap();
            }
            std::fs::remove_file(path).unwrap();
        };
        for path in files.iter().filter(|p| !kept.files.contains_key(*p)) {
            drop(path);
        }
        // (the deepest first)
        for dir in dirs.iter().rev().filter(|d| !kept.dirs.contains(*d)) {
            std::fs::remove_dir(dir).unwrap();
        }
        for dir in &kept.dirs {
            std::fs::create_dir_all(dir).unwrap();
        }
        for (path, (bytes, locked, time)) in &kept.files {
            let is = std::fs::metadata(path).ok();
            let same = is.is_some_and(|m| {
                m.len() == bytes.len() as u64
                    && m.modified().ok() == Some(*time)
                    && m.permissions().readonly() == *locked
            }) && std::fs::read(path).is_ok_and(|now| now == *bytes);
            if same {
                continue;
            }
            if path.is_file() {
                drop(path);
            }
            std::fs::write(path, bytes).unwrap();
            std::fs::File::options()
                .write(true)
                .open(path)
                .and_then(|h| h.set_modified(*time))
                .unwrap();
            if *locked {
                lock(path);
            }
        }
    }

    /// The picks on a fresh window, as the app puts them there.
    fn window(&self, ctx: &Context, picks: Picks) -> Window {
        let mut w = Window::new(ctx, self.manifest(), &self.env().pack_dir);
        for (i, m) in w.listed.clone().iter().enumerate() {
            if picks.flip & (1 << i) != 0 {
                if w.ticked.contains(&m.file) {
                    w.ticked = w
                        .ticked
                        .keys()
                        .filter(|f| *f != m.file)
                        .map(|f| (f, ()))
                        .collect();
                } else {
                    w.ticked.insert(&m.file, ());
                }
            }
        }
        let own: Vec<(String, bool)> = w.keep_foreign.iter().map(|(n, k)| (n.to_string(), *k)).collect();
        for (i, (name, keep)) in own.iter().enumerate() {
            if picks.flip_own & (1 << (i % 8)) != 0 {
                w.keep_foreign.insert(name, !keep);
            }
        }
        match picks.res % 3 {
            1 => w.res = ResPick::Preset(0),
            2 => {
                w.res = ResPick::Custom;
                (w.res_w, w.res_h) = ("1600".into(), "900".into());
            }
            _ => {}
        }
        match picks.ar % 3 {
            1 => w.ar_mode = "pack".into(),
            2 => (w.ar_mode, w.ar_custom) = ("custom".into(), "2.2".into()),
            _ => {}
        }
        w.bind_on = picks.bind;
        w.icons = ["game", "small", "large"][picks.icons as usize % 3].into();
        if picks.no_farz {
            (w.farz_mode, w.mapext_mode) = ("off".into(), "off".into());
        }
        w.lighting = match picks.light % 3 {
            1 => "brighter".into(),
            2 if w.sol == SolOffer::Enabled => "sol".into(),
            _ => "game".into(),
        };
        if picks.light / 3 % 2 == 1 {
            w.sol_color = Some("red".into());
        }
        if self.manifest()["mods"][1].get("groundSnow").is_some() {
            w.snow_mode = ["none", "ground", "all"][picks.snow as usize % 3].into();
        }
        w.hideout_fix = !picks.hideout_off;
        w
    }

    fn options<T>(&self, run: impl FnOnce(&Options) -> T) -> T {
        run(&Options {
            downloader: &Nowhere,
            game_running: &|| false,
            log_path: Some(self.root.join("log.txt")),
        })
    }

    /// One run of the app. Not the ways it can be stopped: those are armed around it.
    fn run(&self, op: Op) -> Ran {
        match op {
            Op::Install { update, picks, .. } => {
                if update {
                    self.current.set(1);
                }
                let mut ctx = self.ctx();
                if picks.clean && ctx.first_install {
                    ctx = ctx.clean();
                }
                let window = self.window(&ctx, picks);
                let Ok(state) = window.state(self.manifest()) else {
                    return Ran::Untouched("the window has no state".into());
                };
                let plan = crate::plan::build(&ctx, self.manifest(), &state, self.env());
                let outcome =
                    self.options(|o| install(&ctx, self.manifest(), &plan, self.env(), o, &mut |_| {}));
                match outcome {
                    Outcome::Finished(f) if !f.failed => Ran::Done { stays: false },
                    Outcome::Finished(f) if f.restored => Ran::Untouched(f.error.unwrap_or_default()),
                    Outcome::Finished(f) => Ran::Mixed { undo: f.undo },
                    Outcome::Stopped(s) => Ran::Untouched(s.body),
                    Outcome::Refused(errors) => Ran::Untouched(errors.join(" ")),
                }
            }
            Op::Undo(_) | Op::Remove { .. } => {
                let ctx = self.ctx();
                let went = self.options(|o| match op {
                    Op::Remove { keep_own, .. } => {
                        back::remove(&ctx, self.manifest(), self.env(), keep_own, o, &mut |_| {})
                    }
                    _ => back::undo(&ctx, self.manifest(), self.env(), o, &mut |_| {}),
                });
                let stays = matches!(op, Op::Undo(_)) && !went.notes.is_empty();
                match (went.ok, went.untouched) {
                    (true, _) => Ran::Done { stays },
                    (false, true) => Ran::Untouched(went.why),
                    (false, false) => Ran::Mixed { undo: false },
                }
            }
            Op::Edit(_) => unreachable!("an edit is no run"),
        }
    }

    /// Runs `op`, stopped as it says. What it says at the end, and the names of the steps it took.
    fn stopped_run(&self, op: Op) -> (Ran, Vec<&'static str>) {
        quiet_planned_ends();
        let stop = op.stop();
        let steps = Rc::new(RefCell::new(Vec::new()));
        let wrote: Rc<RefCell<Option<PathBuf>>> = Default::default();
        let (seen, torn) = (steps.clone(), wrote.clone());
        hooks::set(move |what, path| {
            let mut steps = seen.borrow_mut();
            steps.push(step_name(what));
            let n = steps.len();
            let Some(Stop { at, how }) = stop else {
                return Ok(());
            };
            let err = || Err(format!("{what} {} failed", path.display()));
            match how {
                How::Fail if n == at => err(),
                // (renaming, deleting and write protection need no room, and a full disk can still be read)
                How::Full
                    if n >= at
                        && !matches!(
                            what,
                            "remove" | "move" | "rmdir" | "close" | "verify" | "lock" | "unlock"
                        ) =>
                {
                    err()
                }
                How::Kill if n == at => panic!("{ENDS}"),
                How::Torn | How::Zeros if n == at && writes(what) => {
                    *torn.borrow_mut() = Some(path.to_path_buf());
                    Ok(())
                }
                How::Torn | How::Zeros if n == at + 1 && torn.borrow().is_some() => panic!("{ENDS}"),
                _ => Ok(()),
            }
        });
        let held = stop.filter(|s| s.how == How::Held).map(|_| self.take_hold());
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| self.run(op)));
        drop(held);
        hooks::clear();
        let ran = match result {
            Ok(ran) => ran,
            Err(cause) => {
                let planned = cause.downcast_ref::<&str>() == Some(&ENDS)
                    || cause.downcast_ref::<String>().is_some_and(|s| s == ENDS);
                if !planned {
                    std::panic::resume_unwind(cause);
                }
                if let (Some(Stop { how, .. }), Some(path)) = (stop, wrote.borrow().as_ref()) {
                    damage(path, how);
                }
                Ran::Ended
            }
        };
        let steps = steps.borrow().clone();
        (ran, steps)
    }

    /// The handle that another program has on the file of `hold`.
    fn take_hold(&self) -> std::fs::File {
        let (path, share) = self.hold.borrow().clone().expect("a file to hold");
        let mut options = std::fs::File::options();
        options.read(true);
        #[cfg(windows)]
        std::os::windows::fs::OpenOptionsExt::share_mode(&mut options, share);
        #[cfg(not(windows))]
        let _ = share;
        options
            .open(&path)
            .unwrap_or_else(|e| panic!("{}: {e}", path.display()))
    }

    /// What the app does first at its next start. The answer: whether there was anything to do.
    fn start_again(&self) -> Result<bool, String> {
        let game = self.game();
        let swapped = back::recover(self.env(), Some(&game)).map_err(|e| format!("recover: {e}"))?;
        let cut =
            back::recover_install(self.env(), Some(&game)).map_err(|e| format!("recover_install: {e}"))?;
        Ok(swapped || cut)
    }
}

fn step_name(what: &str) -> &'static str {
    const NAMES: [&str; 19] = [
        "begin", "mkdir", "remove", "move", "write", "copy", "verify", "list", "listed", "staging", "settle",
        "close", "rmdir", "download", "patch", "start", "lock", "unlock", "other",
    ];
    NAMES.iter().find(|n| **n == what).copied().unwrap_or("other")
}

/// The file as a program that ended in the middle of writing it leaves it.
fn damage(path: &Path, how: How) {
    let Ok(mut bytes) = std::fs::read(path) else {
        return;
    };
    let locked = read_only(path);
    if locked {
        set_read_only(path, false).unwrap();
    }
    let half = bytes.len() / 2;
    match how {
        How::Torn => bytes.truncate(half),
        _ => bytes[half..].fill(0),
    }
    std::fs::write(path, bytes).unwrap();
    if locked {
        lock(path);
    }
}

// ---------------------------------------------------------------------------------------- what must hold

/// What is known of a PC while runs go over it.
#[derive(Clone)]
struct Book {
    /// What was there before each install or removal that can still be undone, and whether an undo must give exactly
    /// that back: not after the player changed something, or after a run that was stopped.
    layers: Vec<(Tree, bool)>,
    /// Contents that are the player's.
    mine: BTreeSet<Vec<u8>>,
    /// Those of them that are mods.
    mods: BTreeSet<Vec<u8>>,
    /// The PC before the first run, while nothing was edited or stopped since and every own mod was kept.
    pristine: Option<Tree>,
}

impl Book {
    fn new(m: &Machine, case: &Case) -> Book {
        let of = |mods: bool| {
            let files = case.files.iter().filter(|f| !mods || f.what.is_mod_file());
            files.map(|f| f.what.bytes()).collect()
        };
        Book {
            layers: Vec::new(),
            mine: of(false),
            mods: of(true),
            pristine: Some(m.tree()),
        }
    }

    fn player_did_something(&mut self) {
        self.layers.iter_mut().for_each(|l| l.1 = false);
        self.pristine = None;
    }
}

fn lines(tree: &Tree) -> Vec<String> {
    let show = |f: &File| {
        let start = String::from_utf8_lossy(&f.bytes[..f.bytes.len().min(30)]).replace(['\r', '\n'], " ");
        format!(
            "{} bytes{} {start:?}",
            f.bytes.len(),
            if f.locked { " locked" } else { "" }
        )
    };
    tree.iter().map(|(n, f)| format!("{n}: {}", show(f))).collect()
}

/// The names that are not the same in both, and what each has there.
fn differ(a: &Tree, b: &Tree) -> String {
    let names: BTreeSet<&String> = a.keys().chain(b.keys()).collect();
    let (a_lines, b_lines) = (lines(a), lines(b));
    let line = |all: &[String], name: &str| {
        all.iter()
            .find(|l| l.starts_with(&format!("{name}: ")))
            .map_or("not there".to_string(), |l| l[name.len() + 2..].to_string())
    };
    names
        .into_iter()
        .filter(|n| a.get(*n) != b.get(*n))
        .map(|n| format!("\n    {n}: {} -> {}", line(&a_lines, n), line(&b_lines, n)))
        .collect()
}

fn same(what: &str, got: &Tree, want: &Tree) -> Result<(), String> {
    let d = differ(want, got);
    d.is_empty().then_some(()).ok_or_else(|| format!("{what}:{d}"))
}

/// What an install or a removal that was done may have changed, and no more.
fn what_it_may_change(
    book: &Book,
    op: Op,
    before: &Tree,
    after: &Tree,
    backups: &BTreeSet<Vec<u8>>,
) -> Result<(), String> {
    let own = |path: &str, f: &File| path.starts_with(ADDONS) && book.mods.contains(&f.bytes);
    // a mod that the game can't load (its pakNN_dir.vpk is missing or no mod) is switched off: moved out, and backed up
    let broken = |path: &str| {
        let slot = |p: &str| p.strip_prefix(ADDONS).map(crate::addons::slot_number);
        !before.iter().any(|(q, f)| {
            slot(q) == slot(path) && q.to_lowercase().ends_with("_dir.vpk") && f.bytes.first() == Some(&0x34)
        })
    };
    let in_addons = |f: &File| {
        after
            .iter()
            .any(|(q, g)| q.starts_with(ADDONS) && g.bytes == f.bytes && g.locked == f.locked)
    };
    for (path, f) in before {
        let now = after.get(path);
        if own(path, f) {
            // a mod of theirs stays in the folder (under another number perhaps), unless they chose otherwise: then
            // it is in the backup
            let chosen_out = match op {
                Op::Install { .. } => pack_slot(path) || broken(path),
                Op::Remove { keep_own, .. } => !keep_own || pack_slot(path),
                _ => false,
            };
            if !in_addons(f) && !(backups.contains(&f.bytes) && (chosen_out || was_let_go(op))) {
                return Err(format!("the player's mod {path} is gone from addons"));
            }
        } else if apps_business(path) {
            if a_setting(path) && now.is_some_and(|n| n.locked != f.locked) {
                return Err(format!(
                    "{path} was {} and is {}",
                    if f.locked { "write-protected" } else { "writable" },
                    if f.locked {
                        "writable now"
                    } else {
                        "write-protected now"
                    }
                ));
            }
        } else if now != Some(f) {
            return Err(format!(
                "{path} is not the app's to change:{}",
                differ(before, after)
            ));
        }
    }
    for (path, f) in after {
        if !before.contains_key(path) && !apps_business(path) && !own(path, f) {
            return Err(format!("{path} is new and not the app's to make"));
        }
    }
    Ok(())
}

/// Did the player choose to let a mod of theirs go?
fn was_let_go(op: Op) -> bool {
    matches!(op, Op::Install { picks, .. } if picks.flip_own != 0)
}

/// Applies `op` to the PC and checks what must hold. `done`: what the run does when nothing stops it, when that is
/// known already.
fn apply(m: &Machine, book: &mut Book, op: Op, done: Option<&Tree>) -> Result<(), String> {
    if let Op::Edit(edit) = op {
        edit_files(m, book, edit);
        book.player_did_something();
        return Ok(());
    }
    let before = m.tree();
    let stopped = op.stop().is_some();
    let done = match done {
        Some(done) => Some(done.clone()),
        None if stopped => {
            let (kept, current) = (m.keep(), m.current.get());
            m.run(op.with_stop(None));
            let done = m.tree();
            m.rewind(&kept);
            m.current.set(current);
            Some(done)
        }
        None => None,
    };
    let (ran, _) = m.stopped_run(op);
    let before_restart = matches!(ran, Ran::Untouched(_)).then(|| m.tree());
    let had_work = m.start_again()?;
    let after = m.tree();
    let what = format!("{ran:?}");
    let left = after
        .keys()
        .find(|p| (p.ends_with(".dlp_new") || p.ends_with(".dlp_old")) && !before.contains_key(*p));
    if let Some(left) = left {
        return Err(format!("{what}: {left} is left over"));
    }
    if !stopped && had_work {
        return Err(format!(
            "{what}: a run that was not stopped left work for the next start"
        ));
    }
    let backups = m.contents();
    let is_done = |after: &Tree| done.as_ref().is_some_and(|d| after == d);
    let succeeded = match ran {
        Ran::Done { .. } => {
            if let Some(done) = &done {
                let (mut got, mut want) = (after.clone(), done.clone());
                // Its note of the picks is the app's own: where it can't be written the install is still good
                // (the next one starts on the defaults).
                if matches!(
                    op.stop(),
                    Some(Stop {
                        how: How::Fail | How::Full | How::Held,
                        ..
                    })
                ) {
                    got.remove(PICKS);
                    want.remove(PICKS);
                }
                same(&format!("{what} is not what an unstopped run does"), &got, &want)?;
            }
            true
        }
        Ran::Untouched(_) => {
            // (every PC made here is one the pack can go on)
            if !stopped && matches!(op, Op::Install { .. }) {
                return Err(format!(
                    "{what}: an install that nothing stopped did not go through"
                ));
            }
            same(&format!("{what} and says nothing changed"), &after, &before)?;
            // (also before the next start: nothing but files beside the player's own)
            let mut now = before_restart.expect("taken above");
            now.retain(|p, _| !p.ends_with(".dlp_new") && !p.ends_with(".dlp_old"));
            same(
                &format!("{what} and says nothing changed, before the next start"),
                &now,
                &before,
            )?;
            false
        }
        Ran::Mixed { undo } => {
            if !stopped {
                return Err(format!(
                    "{what}: nothing stopped it, and not everything is as before"
                ));
            }
            if after != before && !is_done(&after) {
                if !undo {
                    return Err(format!("{what}, no undo offered:{}", differ(&before, &after)));
                }
                let went = m.run(Op::Undo(None));
                if !matches!(went, Ran::Done { .. }) {
                    return Err(format!("{what}: the undo offered did {went:?}"));
                }
                same(&format!("{what}, then undone"), &m.tree(), &before)?;
                false
            } else {
                after != before
            }
        }
        Ran::Ended => {
            if after != before && !is_done(&after) {
                let d = done.as_ref().map(|d| differ(d, &after)).unwrap_or_default();
                return Err(format!(
                    "{what}: neither as before nor done.\n  from before:{}\n  from done:{d}",
                    differ(&before, &after)
                ));
            }
            after != before
        }
    };
    if succeeded && !matches!(op, Op::Undo(_)) {
        what_it_may_change(book, op, &before, &after, &backups)?;
    }
    // nothing of the player's is lost: what was in the game is still somewhere
    for (path, f) in &before {
        if book.mine.contains(&f.bytes) && !backups.contains(&f.bytes) {
            return Err(format!("{what}: what {path} held is gone for good"));
        }
    }
    match op {
        Op::Undo(_) => {
            if let Ran::Untouched(why) = &ran
                && !stopped
                && book.layers.last().is_some_and(|l| l.1)
            {
                return Err(format!("an undo that must work did nothing: {why}"));
            }
            if succeeded
                && let Some((was, exact)) = book.layers.pop()
                && exact
                && !stopped
                && !matches!(ran, Ran::Done { stays: true })
            {
                same("the undo does not give back what was there", &after, &was)?;
            }
        }
        _ => {
            if succeeded && after != before {
                book.layers.push((before.clone(), !stopped));
            }
        }
    }
    // a removal gives the player's own settings and mods back as they were before the pack, to the byte
    if let Op::Remove { keep_own: true, .. } = op
        && succeeded
        && !stopped
        && let Some(first) = &book.pristine
    {
        for (path, f) in first {
            let setting = a_setting(path) && !path.ends_with("gameinfo.gi") && !path.ends_with(".vcfg");
            if setting && after.get(path) != Some(f) {
                return Err(format!(
                    "removing the pack does not give back {path}:{}",
                    differ(first, &after)
                ));
            }
            if path.starts_with(ADDONS)
                && book.mods.contains(&f.bytes)
                && !pack_slot(path)
                && !after.iter().any(|(q, g)| q.starts_with(ADDONS) && g == f)
            {
                return Err(format!("removing the pack does not leave the mod {path}"));
            }
        }
    }
    let let_go = was_let_go(op) || matches!(op, Op::Remove { keep_own: false, .. });
    if stopped || let_go {
        book.player_did_something();
    }
    Ok(())
}

fn edit_files(m: &Machine, book: &mut Book, edit: Edit) {
    let tag = book.mine.len() as u32 + 100;
    let citadel = m.root.join(CITADEL);
    let mut write = |path: PathBuf, what: What| {
        let bytes = what.bytes();
        if read_only(&path) {
            set_read_only(&path, false).unwrap();
        }
        put(&path, &bytes);
        book.mine.insert(bytes.clone());
        if what.is_mod_file() {
            book.mods.insert(bytes);
        }
    };
    match edit {
        Edit::Mod(slot) => {
            let path = citadel.join(format!("addons/pak{slot:02}_dir.vpk"));
            if !path.exists() {
                write(path, What::Mod(tag));
            }
        }
        Edit::Autoexec => {
            let path = citadel.join("cfg/autoexec.cfg");
            let mut now = std::fs::read(&path).unwrap_or_default();
            now.extend_from_slice(format!("\r\nmine{tag} 1\r\n").as_bytes());
            if read_only(&path) {
                set_read_only(&path, false).unwrap();
            }
            put(&path, &now);
            book.mine.insert(now);
        }
        Edit::Video => write(citadel.join("cfg/video.txt"), What::Video(tag)),
        Edit::Keys => write(
            m.root.join(account(1001)).join("user_keys_0_slot0.vcfg"),
            What::Text(tag),
        ),
        Edit::GameUpdate => {
            put(
                &citadel.join("steam.inf"),
                format!("ClientVersion={tag}\r\nServerVersion={tag}\r\n"),
            );
            let new = [b"// newer\r\n".as_slice(), valve::GAMEINFO].concat();
            let path = citadel.join("gameinfo.gi");
            if read_only(&path) {
                set_read_only(&path, false).unwrap();
            }
            put(&path, new);
        }
    }
}

/// Runs a whole case. An error says what did not hold, and at which run.
fn check(case: &Case) -> Result<(), String> {
    let run = || {
        let m = Machine::new(case);
        let mut book = Book::new(&m, case);
        for (i, op) in case.ops.iter().enumerate() {
            apply(&m, &mut book, *op, None).map_err(|e| format!("run {i} ({op:?}): {e}"))?;
        }
        Ok(())
    };
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(run)).unwrap_or_else(|cause| {
        let text = cause.downcast_ref::<String>().map(String::as_str);
        let text = text.or_else(|| cause.downcast_ref::<&str>().copied());
        Err(format!("the app crashed: {}", text.unwrap_or("?")))
    })
}

// ---------------------------------------------------------------------------------------- made from a number

struct Rng(u64);

impl Rng {
    fn new(seed: u64) -> Rng {
        Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ 0xD1B5_4A32_D192_ED03)
    }
    fn next(&mut self, below: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) % below
    }
    fn chance(&mut self, percent: u64) -> bool {
        self.next(100) < percent
    }
}

fn mine(path: impl Into<String>, what: What) -> Mine {
    Mine {
        path: path.into(),
        what,
        locked: false,
        old: false,
    }
}

fn player(r: &mut Rng) -> Vec<Mine> {
    let mut files = Vec::new();
    let mut add = |r: &mut Rng, path: String, what: What, lock_in: u64| {
        files.push(Mine {
            locked: r.chance(lock_in),
            old: r.chance(50),
            ..mine(path, what)
        });
    };
    let gameinfo = r.next(4) as u32;
    add(r, format!("{CITADEL}/gameinfo.gi"), What::Gameinfo(gameinfo), 10);
    if r.chance(80) {
        let n = r.next(8) as u32;
        add(r, format!("{CITADEL}/cfg/video.txt"), What::Video(n), 30);
    }
    if r.chance(75) {
        let n = r.next(7) as u32;
        add(r, format!("{CITADEL}/cfg/autoexec.cfg"), What::Autoexec(n), 20);
    }
    for (name, n) in [("user_keys_0_slot0.vcfg", 1), ("machine_convars.vcfg", 2)] {
        if r.chance(35) {
            add(r, format!("{CITADEL}/cfg/{name}"), What::Text(n), 10);
        }
    }
    for i in 0..r.next(3) as u32 {
        let dir = account(1001 + i);
        if r.chance(80) {
            add(r, format!("{dir}/video.txt"), What::Video(20 + i), 30);
        } else {
            add(r, format!("{dir}/other.vcfg"), What::Text(30 + i), 0);
        }
        if r.chance(55) {
            add(r, format!("{dir}/user_keys_0_slot0.vcfg"), What::Text(40 + i), 25);
        }
    }
    let mut slots = vec![1, 2, 3, 4, 5, 7, 40, 41, 98, 99];
    for i in 0..r.next(5) as u32 {
        let slot = slots.remove(r.next(slots.len() as u64) as usize);
        // (Windows has one file for both ways of writing a name. Elsewhere they would be two, which no player has)
        let name = if r.chance(12) && cfg!(windows) {
            "PAK"
        } else {
            "pak"
        };
        let dir = format!("{ADDONS}{name}{slot:02}_dir.vpk");
        match r.next(20) {
            0 | 1 => add(r, dir, What::Junk(50 + i), 10),
            2 => add(r, dir, What::Empty, 10),
            3 => add(
                r,
                format!("{ADDONS}{name}{slot:02}_000.vpk"),
                What::Part(60 + i),
                10,
            ),
            k => {
                add(r, dir, What::Mod(10 + i), 15);
                if k > 14 {
                    add(
                        r,
                        format!("{ADDONS}{name}{slot:02}_000.vpk"),
                        What::Part(70 + i),
                        15,
                    );
                }
            }
        }
    }
    let others = [
        "addons/readme.txt",
        "addons/my mod.vpk",
        "addons/pak5_dir.vpk",
        "addons/скин.vpk",
        "addons/notes/inside.txt",
        "cfg/mine.cfg",
        "screenshots/one.jpg",
    ];
    for (n, path) in others.iter().enumerate() {
        if r.chance(15) {
            add(r, format!("{CITADEL}/{path}"), What::Text(80 + n as u32), 15);
        }
    }
    if r.chance(8) {
        add(r, format!("{ADDONS}maps/dl_midtown.vpk"), What::Text(90), 10);
    }
    files
}

fn picks(r: &mut Rng) -> Picks {
    if r.chance(30) {
        return Picks::default();
    }
    Picks {
        flip: if r.chance(50) { r.next(16) as u8 } else { 0 },
        flip_own: if r.chance(20) { r.next(16) as u8 } else { 0 },
        res: r.next(3) as u8,
        ar: r.next(3) as u8,
        bind: r.chance(30),
        icons: r.next(3) as u8,
        no_farz: r.chance(20),
        light: r.next(6) as u8,
        snow: r.next(3) as u8,
        hideout_off: r.chance(20),
        clean: r.chance(20),
    }
}

fn stop(r: &mut Rng) -> Option<Stop> {
    r.chance(35).then(|| {
        let steps = if r.chance(60) { 40 } else { 90 };
        Stop {
            at: 1 + r.next(steps) as usize,
            how: EVERY_WAY[r.next(5) as usize],
        }
    })
}

fn case_of(seed: u64) -> Case {
    let r = &mut Rng::new(seed);
    let (sol, snow) = (r.chance(20), r.chance(20));
    let files = player(r);
    let mut ops = Vec::new();
    let count = 2 + r.next(5);
    let mut updated = false;
    for i in 0..count {
        let kind = if i == 0 { r.next(40) } else { r.next(100) };
        ops.push(match kind {
            0..=39 => {
                updated |= i > 0 && r.chance(50);
                Op::Install {
                    update: updated,
                    picks: picks(r),
                    stop: stop(r),
                }
            }
            40..=62 => Op::Undo(stop(r)),
            63..=82 => Op::Remove {
                keep_own: r.chance(65),
                stop: stop(r),
            },
            83..=87 => Op::Edit(Edit::Mod([1, 4, 5, 40, 42][r.next(5) as usize])),
            88..=90 => Op::Edit(Edit::Autoexec),
            91..=93 => Op::Edit(Edit::Video),
            94..=95 => Op::Edit(Edit::Keys),
            _ => Op::Edit(Edit::GameUpdate),
        });
    }
    Case {
        sol,
        snow,
        files,
        ops,
    }
}

/// The cases that are one thing smaller than `case`.
fn smaller(case: &Case) -> Vec<Case> {
    let mut out = Vec::new();
    for i in (0..case.ops.len()).rev() {
        let mut c = case.clone();
        c.ops.remove(i);
        out.push(c);
    }
    for i in 0..case.files.len() {
        // (every game has its gameinfo.gi)
        if case.files[i].path == format!("{CITADEL}/gameinfo.gi") {
            continue;
        }
        let mut c = case.clone();
        c.files.remove(i);
        out.push(c);
    }
    for i in 0..case.ops.len() {
        if case.ops[i].stop().is_some() {
            let mut c = case.clone();
            c.ops[i] = c.ops[i].with_stop(None);
            out.push(c);
        }
        if let Op::Install { picks, .. } = case.ops[i] {
            let zero = Picks::default();
            let fewer = [
                Picks {
                    flip: zero.flip,
                    ..picks
                },
                Picks {
                    flip_own: zero.flip_own,
                    ..picks
                },
                Picks {
                    res: zero.res,
                    ar: zero.ar,
                    ..picks
                },
                Picks {
                    bind: zero.bind,
                    icons: zero.icons,
                    no_farz: zero.no_farz,
                    ..picks
                },
                Picks {
                    light: zero.light,
                    snow: zero.snow,
                    ..picks
                },
                Picks {
                    hideout_off: zero.hideout_off,
                    clean: zero.clean,
                    ..picks
                },
            ];
            for p in fewer {
                if format!("{p:?}") != format!("{picks:?}") {
                    let mut c = case.clone();
                    if let Op::Install { picks, .. } = &mut c.ops[i] {
                        *picks = p;
                    }
                    out.push(c);
                }
            }
        }
    }
    for (i, f) in case.files.iter().enumerate() {
        if f.locked {
            let mut c = case.clone();
            c.files[i].locked = false;
            out.push(c);
        }
    }
    for (sol, snow) in [(false, case.snow), (case.sol, false)] {
        if (sol, snow) != (case.sol, case.snow) {
            out.push(Case {
                sol,
                snow,
                ..case.clone()
            });
        }
    }
    out
}

/// The smallest case that still fails, and why.
fn cut_down(mut case: Case, mut why: String) -> (Case, String) {
    loop {
        let found = smaller(&case)
            .into_iter()
            .find_map(|c| check(&c).err().map(|e| (c, e)));
        match found {
            Some((c, e)) => (case, why) = (c, e),
            None => return (case, why),
        }
    }
}

fn number(name: &str) -> Option<u64> {
    std::env::var(name).ok().and_then(|v| v.parse().ok())
}

#[test]
fn no_random_pc_loses_or_changes_a_file_of_the_players() {
    let (runs, from) = (number("DLP_RUNS").unwrap_or(250), number("DLP_FROM").unwrap_or(0));
    // several at a time: every PC has its own folder, and the step hook is each thread's own
    let next = AtomicU64::new(from);
    let failed = std::sync::Mutex::new(Vec::new());
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get().min(8));
    std::thread::scope(|s| {
        for _ in 0..threads {
            s.spawn(|| {
                loop {
                    let seed = next.fetch_add(1, Ordering::Relaxed);
                    if seed >= from + runs || !failed.lock().unwrap().is_empty() {
                        break;
                    }
                    if let Err(why) = check(&case_of(seed)) {
                        failed.lock().unwrap().push((seed, why));
                    }
                }
            });
        }
    });
    let mut failed = failed.into_inner().unwrap();
    failed.sort_by_key(|(seed, _)| *seed);
    if let Some((seed, why)) = failed.into_iter().next() {
        let (case, why_small) = cut_down(case_of(seed), why.clone());
        panic!(
            "case {seed} fails (DLP_FROM={seed} DLP_RUNS=1): {why}\n\ncut down:\n{case:#?}\n\nwhich fails with: {why_small}"
        );
    }
}

// ---------------------------------------------------------------------------------------- found by the above

/// Installs the pack on a PC with these files and takes it out again.
fn in_and_out(files: Vec<Mine>) -> (Tree, Tree) {
    let case = Case {
        sol: false,
        snow: false,
        files,
        ops: Vec::new(),
    };
    let m = Machine::new(&case);
    let before = m.tree();
    let remove = Op::Remove {
        keep_own: true,
        stop: None,
    };
    for op in [FIRST, remove] {
        let ran = m.run(op);
        assert!(matches!(ran, Ran::Done { .. }), "{op:?}: {ran:?}");
    }
    (before, m.tree())
}

#[test]
fn removing_the_pack_gives_an_empty_autoexec_back() {
    let autoexec = format!("{CITADEL}/cfg/autoexec.cfg");
    let (before, after) = in_and_out(vec![mine(&autoexec, What::Autoexec(4))]);
    assert_eq!(before[&autoexec].bytes, b"");
    assert!(
        after.get(&autoexec) == before.get(&autoexec),
        "{}",
        differ(&before, &after)
    );
}

// ---------------------------------------------------------------------------------------- held files

/// Another program holds one of the files, for writing or altogether (an editor, a virus scanner, Steam): the run goes
/// through or changes nothing, what it could not touch stays as it was, and write protection stays.
#[cfg(windows)]
#[test]
fn a_file_that_another_program_holds() {
    let remove = Op::Remove {
        keep_own: false,
        stop: None,
    };
    let chains: [(bool, &[Op]); 5] = [
        (false, &[FIRST]),
        (false, &[FIRST, UPDATE]),
        (false, &[FIRST, UPDATE, Op::Undo(None)]),
        (false, &[FIRST, remove]),
        (true, &[with_sol(FIRST), with_sol(UPDATE)]),
    ];
    let mut failures = Vec::new();
    for (sol, ops) in chains {
        let case = Case {
            sol,
            snow: false,
            files: all_of_it(),
            ops: Vec::new(),
        };
        let m = Machine::new(&case);
        let mut book = Book::new(&m, &case);
        let (last, before) = ops.split_last().unwrap();
        for op in before {
            apply(&m, &mut book, *op, None).unwrap_or_else(|e| panic!("{op:?}: {e}"));
        }
        let (kept, current) = (m.keep(), m.current.get());
        let names: Vec<String> = m.tree().into_keys().collect();
        assert!(matches!(m.run(*last), Ran::Done { .. }), "{last:?}");
        let done = m.tree();
        for name in names {
            // (others may read it, or not even that)
            for share in [1, 0] {
                m.rewind(&kept);
                m.current.set(current);
                *m.hold.borrow_mut() = Some((m.root.join(&name), share));
                let op = last.with_stop(Some(Stop {
                    at: 0,
                    how: How::Held,
                }));
                if let Err(e) = apply(&m, &mut book.clone(), op, Some(&done)) {
                    failures.push(format!("{last:?} with {name} held (share {share}): {e}"));
                }
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n\n"));
}

// ---------------------------------------------------------------------------------------- every step

/// A PC with all that a player can have.
fn all_of_it() -> Vec<Mine> {
    let locked = |m: Mine| Mine { locked: true, ..m };
    let old = |m: Mine| Mine { old: true, ..m };
    vec![
        locked(mine(format!("{CITADEL}/gameinfo.gi"), What::Gameinfo(0))),
        locked(mine(format!("{CITADEL}/cfg/video.txt"), What::Video(1))),
        locked(mine(format!("{CITADEL}/cfg/autoexec.cfg"), What::Autoexec(1))),
        mine(format!("{CITADEL}/cfg/user_keys_0_slot0.vcfg"), What::Text(1)),
        mine(format!("{CITADEL}/cfg/machine_convars.vcfg"), What::Text(2)),
        mine(format!("{CITADEL}/cfg/mine.cfg"), What::Text(3)),
        locked(mine(format!("{}/video.txt", account(1001)), What::Video(2))),
        locked(old(mine(
            format!("{}/user_keys_0_slot0.vcfg", account(1001)),
            What::Text(4),
        ))),
        mine(format!("{}/other.vcfg", account(1002)), What::Text(5)),
        locked(mine(format!("{ADDONS}pak01_dir.vpk"), What::Mod(10))),
        mine(format!("{ADDONS}pak04_dir.vpk"), What::Mod(11)),
        mine(format!("{ADDONS}pak04_000.vpk"), What::Part(12)),
        locked(mine(format!("{ADDONS}pak41_dir.vpk"), What::Mod(13))),
        mine(format!("{ADDONS}pak02_dir.vpk"), What::Junk(14)),
        mine(format!("{ADDONS}readme.txt"), What::Text(6)),
        mine(format!("{ADDONS}my mod.vpk"), What::Text(7)),
        // (a map of another mod, where Sol's goes)
        locked(mine(format!("{ADDONS}maps/dl_midtown.vpk"), What::Text(8))),
    ]
}

/// Stops the last run of `ops` at every step in turn, in every way of `ways`, after the runs before it.
fn every_step(sol: bool, ops: &[Op], ways: &[How]) {
    every_step_of(all_of_it(), sol, ops, ways);
}

/// `every_step` on a PC with these files of the player's.
fn every_step_of(files: Vec<Mine>, sol: bool, ops: &[Op], ways: &[How]) {
    let case = Case {
        sol,
        snow: false,
        files,
        ops: Vec::new(),
    };
    let m = Machine::new(&case);
    let mut book = Book::new(&m, &case);
    let (last, before) = ops.split_last().unwrap();
    for op in before {
        apply(&m, &mut book, *op, None).unwrap_or_else(|e| panic!("{op:?}: {e}"));
    }
    let (kept, current) = (m.keep(), m.current.get());
    let (ran, steps) = m.stopped_run(*last);
    assert!(matches!(ran, Ran::Done { .. }), "{last:?}: {ran:?}");
    let done = m.tree();
    let mut failures = Vec::new();
    let mut tried = 0;
    for &how in ways {
        for at in 1..=steps.len() {
            if matches!(how, How::Torn | How::Zeros) && !writes(steps[at - 1]) {
                continue;
            }
            m.rewind(&kept);
            m.current.set(current);
            tried += 1;
            let op = last.with_stop(Some(Stop { at, how }));
            if let Err(e) = apply(&m, &mut book.clone(), op, Some(&done)) {
                failures.push(format!("{how:?} at step {at} ({}): {e}", steps[at - 1]));
                break;
            }
        }
    }
    assert!(
        failures.is_empty(),
        "of {tried} stops of {last:?}:\n{}",
        failures.join("\n\n")
    );
}

const FIRST: Op = Op::Install {
    update: false,
    picks: Picks {
        flip: 0,
        flip_own: 0,
        res: 1,
        ar: 1,
        bind: true,
        icons: 1,
        no_farz: false,
        light: 0,
        snow: 0,
        hideout_off: false,
        clean: false,
    },
    stop: None,
};

const UPDATE: Op = Op::Install {
    update: true,
    picks: Picks {
        flip: 2,
        flip_own: 0,
        res: 2,
        ar: 2,
        bind: false,
        icons: 2,
        no_farz: true,
        light: 1,
        snow: 0,
        hideout_off: true,
        clean: false,
    },
    stop: None,
};

fn with_sol(op: Op) -> Op {
    let Op::Install { update, picks, stop } = op else {
        return op;
    };
    Op::Install {
        update,
        picks: Picks { light: 2, ..picks },
        stop,
    }
}

#[test]
fn every_step_of_a_first_install() {
    every_step(false, &[FIRST], &EVERY_WAY);
}

#[test]
fn every_step_of_a_first_install_with_sols_maps() {
    every_step(true, &[with_sol(FIRST)], &EVERY_WAY);
}

#[test]
fn every_step_of_an_update() {
    every_step(false, &[FIRST, UPDATE], &EVERY_WAY);
}

#[test]
fn every_step_of_an_update_with_sols_maps() {
    every_step(true, &[with_sol(FIRST), with_sol(UPDATE)], &EVERY_WAY);
}

#[test]
fn every_step_of_an_undo() {
    every_step(false, &[FIRST, UPDATE, Op::Undo(None)], &EVERY_WAY);
}

#[test]
fn every_step_of_a_removal() {
    let remove = Op::Remove {
        keep_own: true,
        stop: None,
    };
    every_step(false, &[FIRST, UPDATE, remove], &EVERY_WAY);
}

#[test]
fn every_step_of_a_removal_of_all_with_sols_maps() {
    let remove = Op::Remove {
        keep_own: false,
        stop: None,
    };
    every_step(true, &[with_sol(FIRST), remove], &EVERY_WAY);
}

/// The write-protected files of a made-up PC, by their names.
fn protected(m: &Machine) -> Vec<String> {
    let locked = m.tree().into_iter().filter(|(_, f)| f.locked);
    locked.map(|(name, _)| name).collect()
}

/// The install is taken back and a file can't be written over (another program holds it): it stays write-protected.
#[test]
fn a_file_that_cannot_be_put_back_stays_write_protected() {
    let case = Case {
        sol: false,
        snow: false,
        files: all_of_it(),
        ops: Vec::new(),
    };
    let m = Machine::new(&case);
    let kept = m.keep();
    let mut refused = 0;
    for name in protected(&m) {
        m.rewind(&kept);
        let file = m.root.join(&name);
        let tried = Rc::new(Cell::new(false));
        let (target, seen, undoing) = (file.clone(), tried.clone(), Cell::new(false));
        hooks::set(move |what, path| match what {
            // (what was written can't be checked, so the install is taken back)
            "verify" => {
                undoing.set(true);
                Err("cannot be read".into())
            }
            "copy" if undoing.get() && path == target => {
                seen.set(true);
                Err("held".into())
            }
            _ => Ok(()),
        });
        let ran = m.run(FIRST);
        hooks::clear();
        if tried.get() {
            refused += 1;
            assert!(read_only(&file), "{name} after {ran:?}");
        }
    }
    assert!(refused >= 4, "only {refused} of the files were put back");
}

/// The same at the next start, after the app was ended: the way back is refused, and the file stays write-protected.
#[test]
fn a_way_back_refused_at_the_next_start_leaves_the_write_protection_on() {
    quiet_planned_ends();
    let case = Case {
        sol: false,
        snow: false,
        files: all_of_it(),
        ops: Vec::new(),
    };
    let m = Machine::new(&case);
    let kept = m.keep();
    let before = m.tree();
    let mut refused = 0;
    for name in protected(&m) {
        m.rewind(&kept);
        // ended once everything is written
        hooks::set(|what, _| {
            if what == "verify" {
                panic!("{ENDS}");
            }
            Ok(())
        });
        let ended = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| m.run(FIRST)));
        hooks::clear();
        assert!(ended.is_err());
        // (a mod of the player's that had to move has left its number to one of the pack's, which is writable)
        if !read_only(&m.root.join(&name)) {
            continue;
        }
        let tried = Rc::new(Cell::new(false));
        let (new, seen) = (format!("{name}.dlp_new"), tried.clone());
        hooks::set(move |what, path| {
            if what == "move" && path.to_string_lossy().replace('\\', "/").ends_with(&new) {
                seen.set(true);
                return Err("held".into());
            }
            Ok(())
        });
        let back = m.start_again();
        hooks::clear();
        if tried.get() {
            refused += 1;
            assert!(back.is_err(), "{name}");
            assert!(read_only(&m.root.join(&name)), "{name} after {back:?}");
            m.start_again().unwrap();
            same("after the start that can", &m.tree(), &before).unwrap();
        }
    }
    assert!(refused >= 4, "only {refused} of the files were put back");
}

/// Nothing to carry over, but the file in the game's folder is the newer one and write-protected: the player's copy in
/// Steam's folder does not become protected with it, wherever the install is ended.
#[test]
fn a_protected_file_in_the_game_folder_does_not_protect_the_steam_copy() {
    let mut files = all_of_it();
    let steam = format!("{}/user_keys_0_slot0.vcfg", account(1001));
    let game = format!("{CITADEL}/cfg/user_keys_0_slot0.vcfg");
    for f in &mut files {
        if f.path == game {
            (f.what, f.locked) = (What::Text(4), true);
        }
        if f.path == steam {
            f.locked = false;
        }
    }
    every_step_of(files, false, &[FIRST], &[How::Kill]);
}

/// A program holds a keybind file in Steam's folder only while it is written over and looked at again: the file stays
/// write-protected.
#[cfg(windows)]
#[test]
fn a_file_held_for_a_moment_while_carried_over_stays_write_protected() {
    use std::os::windows::fs::OpenOptionsExt;
    let case = Case {
        sol: false,
        snow: false,
        files: all_of_it(),
        ops: Vec::new(),
    };
    let m = Machine::new(&case);
    let target = m.root.join(account(1001)).join("user_keys_0_slot0.vcfg");
    assert!(read_only(&target));
    let held: Rc<RefCell<Option<std::fs::File>>> = Default::default();
    let (hold, file) = (held.clone(), target.clone());
    hooks::set(move |what, path| {
        if what == "copy" && path == file {
            let mut nobody = std::fs::File::options();
            *hold.borrow_mut() = Some(nobody.read(true).share_mode(0).open(&file).unwrap());
        }
        // (the first step after the way back: the other program lets go)
        if what == "settle" {
            hold.borrow_mut().take();
        }
        Ok(())
    });
    let ran = m.run(FIRST);
    hooks::clear();
    held.borrow_mut().take();
    assert!(read_only(&target), "after {ran:?}");
}

/// The flush is the slow part of settling a file, and the program can end or the power can go in it: the file has its
/// write protection on by then.
#[test]
fn a_file_is_write_protected_while_it_is_flushed() {
    use std::sync::atomic::AtomicBool;
    static SEEN: AtomicBool = AtomicBool::new(false);
    let file = std::env::temp_dir().join(format!("dlp-flushed-{}", std::process::id()));
    std::fs::write(&file, "mine").unwrap();
    lock(&file);
    super::fsops::AT_FLUSH.set(Some(|path| {
        assert!(read_only(path), "flushed with its write protection off");
        SEEN.store(true, Ordering::Relaxed);
    }));
    super::fsops::settle(&file).unwrap();
    super::fsops::AT_FLUSH.set(None);
    assert!(SEEN.load(Ordering::Relaxed), "the file was not flushed");
    assert!(read_only(&file));
    set_read_only(&file, false).unwrap();
    std::fs::remove_file(file).unwrap();
}
