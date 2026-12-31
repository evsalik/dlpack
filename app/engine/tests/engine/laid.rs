//! A PC that an older version of the app has left, laid out in a temp folder, and a case of a test that runs on it.
//! Such a PC has surroundings of its own (the computer's name and the temp folder, for one), so every case runs as a
//! program of its own.
use crate::common::server::Server;
use crate::desk::Window;
use crate::pc::{put, temp};
use dlpack_engine::{Engine, Start};

use dlpack_model::flow::{Act, Link};
use dlpack_model::view::Panel;
use dlpack_model::{Action, State};
use flate2::read::GzDecoder;
use serde_json::{Value, json};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, UNIX_EPOCH};

/// The place of the PC, for the program that runs a case on it.
const CASE: &str = "DLP_LEFT_CASE";
/// What the old version said on it.
const EXPECT: &str = "expect.json";

/// Made-up PCs in one packed file, one a version (see left/README.md).
pub struct Left {
    pub packed: &'static [u8],
    /// Where they were when their files were written.
    pub place: &'static str,
    /// The module with the cases.
    pub module: &'static str,
    /// What such a PC has in its environment.
    pub surroundings: fn(&Path, &mut Command),
}

impl Left {
    /// `text` with this PC's place in it. A path stands in JSON with its `\` doubled.
    fn moved(&self, text: &str, root: &Path) -> String {
        let root = root.to_str().unwrap();
        let double = |path: &str| path.replace('\\', r"\\");
        text.replace(&double(self.place), &double(root))
            .replace(self.place, root)
    }

    /// Puts `files` under `root`, with the times they had: the picks of the last start count for one install only, and
    /// that is told by its file's time.
    fn lay(&self, root: &Path, files: &Value, blobs: &Value) {
        for (name, file) in files.as_object().unwrap() {
            let path = root.join(name);
            match &blobs[file[0].as_u64().unwrap() as usize] {
                Value::String(text) => put(&path, self.moved(text, root)),
                bytes => put(&path, serde_json::from_value::<Vec<u8>>(bytes.clone()).unwrap()),
            }
            let time = UNIX_EPOCH + Duration::from_millis(file[1].as_u64().unwrap());
            let file = std::fs::File::options().write(true).open(&path).unwrap();
            file.set_modified(time).unwrap();
        }
    }

    /// Makes the PC that `version` left and runs `case` on it. `handover`: as it was when that version had downloaded
    /// a newer app and started it.
    pub fn on(&self, version: &str, case: &str, handover: bool) {
        let mut text = String::new();
        GzDecoder::new(self.packed).read_to_string(&mut text).unwrap();
        let left: Value = serde_json::from_str(&text).unwrap();
        let pc = &left["versions"][version];
        let root = as_on_disk(temp(&format!("left-{case}")));
        for dir in pc["empty"].as_array().unwrap() {
            std::fs::create_dir_all(root.join(dir.as_str().unwrap())).unwrap();
        }
        self.lay(&root, &pc["pc"], &left["blobs"]);
        if handover {
            self.lay(&root, &pc["handoverPc"], &left["blobs"]);
        }
        put(&root.join(EXPECT), self.moved(&pc["expect"].to_string(), &root));
        let mut program = Command::new(std::env::current_exe().unwrap());
        program
            .args(["--exact", &format!("{}::{case}", self.module), "--nocapture"])
            .env(CASE, &root)
            .env("COMPUTERNAME", "ANN-PC");
        (self.surroundings)(&root, &mut program);
        let out = program.output().unwrap();
        let said = String::from_utf8_lossy(&out.stdout) + String::from_utf8_lossy(&out.stderr);
        assert!(
            out.status.success() && said.contains("1 passed"),
            "{version}, {case}: {said}"
        );
        let _ = std::fs::remove_dir_all(&root);
    }
}

/// `dir` as the disk spells it: the app says the game's folder so, and on Windows a temp folder can be given with a
/// short name (`RUNNER~1` on GitHub's machines).
fn as_on_disk(dir: PathBuf) -> PathBuf {
    let full = std::fs::canonicalize(&dir).unwrap();
    match full.to_str().unwrap().strip_prefix(r"\\?\") {
        Some(plain) => plain.into(),
        None => full,
    }
}

/// The PC this program runs on and what the old version said there, when it is the program of a case.
pub fn here() -> Option<(PathBuf, Value)> {
    let root = PathBuf::from(std::env::var_os(CASE)?);
    let expect = std::fs::read(root.join(EXPECT)).unwrap();
    Some((root, serde_json::from_slice(&expect).unwrap()))
}

pub fn engine(root: &Path, server: &Server, start: Start) -> Engine {
    let program = root.join("DeadlockPack.exe");
    put(&program, "this app");
    Engine::new(start)
        .with_net(server.net())
        .with_game(|| false)
        .with_program(program)
}

/// The setup's `key` as an old app could say it: without what it did not know of the player's own mods.
pub fn as_said(key: &str, value: &Value) -> Value {
    let mut said = value.clone();
    if key == "skins" {
        for skin in said.as_array_mut().into_iter().flatten() {
            let skin = skin.as_object_mut().expect("a mod");
            for new in ["recommended", "why", "title", "about", "source", "hud"] {
                skin.remove(new);
            }
        }
    }
    // the row for Sol's version is gone: what an old app kept or said of it is passed over
    if key == "choices" || key == "lastPicks" {
        said.as_object_mut().map(|said| said.remove("solv"));
    }
    said
}

/// What the game has, what was picked and not installed, and what can be undone.
pub fn same_answers(app: &Engine, expect: &Value) {
    let mut setup = json!(app.setup().unwrap().expect("a setup"));
    // the "Start clean" switch is new: a PC the pack was taken from can start over, and no older app said so. So is
    // the row of the hero icons
    if let Some(choices) = setup["choices"].as_object_mut() {
        choices.remove("clean");
        choices.remove("heroicons");
    }
    for key in [
        "found",
        "practice",
        "path",
        "pack",
        "packInGame",
        "serial",
        "newer",
        "now",
        "hz",
        "backup",
        "fpsLimit",
        "choices",
        "yours",
        "skins",
        "old",
        "lastPicks",
        "whatsNew",
        "sol",
    ] {
        assert_eq!(
            as_said(key, &setup[key]),
            as_said(key, &expect["setup"][key]),
            "{key}"
        );
    }
    let mut back = json!(app.going_back().unwrap().expect("what can be undone"));
    // the backups name the place they are in, and here it is longer
    back["backups"]["bytes"] = expect["goingBack"]["backups"]["bytes"].clone();
    assert_eq!(back, expect["goingBack"]);
}

/// The rows, switches and words of the old window, against this one's.
pub fn same_picks(window: &Window, page: &Value) {
    let model = window.desk.model();
    let (pack, picks) = (&model.pack, &model.s);
    for (id, row) in page["rows"].as_object().unwrap() {
        if id == "solv" {
            continue;
        }
        let value = pack.value(picks, id).map(|v| json!(v));
        assert_eq!(value.as_ref(), Some(&row["pick"]), "{id}");
        assert_eq!(pack.label(picks, id), row["label"], "{id}");
    }
    for (name, on) in page["mods"].as_object().unwrap() {
        assert_eq!(picks.has(name), *on, "{name}");
    }
    assert_eq!(json!(picks.skins), page["own"]);
    let mut changes = pack.changes(picks);
    // a map mod that is left out counts as a change now; the old window did not list it
    for (id, off) in [("low", "off"), ("light", "game")] {
        if page["rows"][id]["pick"] == off {
            let at = changes.iter().position(|c| c == id).expect(id);
            changes.remove(at);
        }
    }
    assert_eq!(json!(changes), page["changes"]);
}

/// The last install of the old version, undone as a player does it.
pub fn undo(window: &mut Window) {
    window.desk.act(Action::Toggle(Panel::About));
    window.until("what can be undone", |d| {
        json!(d.view().main.panel)
            .to_string()
            .contains("Undo the last install")
    });
    window.desk.act(Action::Flow(Act::Link(Link::Back)));
    window.until("the question", |d| d.view().main.state == State::Ask);
    window.desk.act(Action::Flow(Act::Go));
    window.until("the undo", |d| d.view().main.state == State::Went);
    assert_eq!(window.heading(), "Undone");
}
