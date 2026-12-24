//! What apps 1.3.0, 1.3.1 and 1.3.2 leave on a player's PC, read by this one. `left/left.json.gz` holds a made-up PC a
//! version, with every file as the released program of that version wrote it, and what its window said when it was
//! started once more (see README.md beside it).
//!
//! Such a PC is no practice folder. Its places come from the environment, so every case runs as a program of its own
//! with its own. Away from Windows only: there the documents folder is not a variable.
use crate::common::server::Server;
use crate::desk::Window;
use crate::pc::{put, soon, temp};
use dlpack_engine::{Engine, Start, VERSION};
use dlpack_model::flow::{Act, Link};
use dlpack_model::view::Panel;
use dlpack_model::{Action, State};
use flate2::read::GzDecoder;
use serde_json::{Value, json};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::{Duration, UNIX_EPOCH};

/// Where that PC was when its files were written.
const PLACE: &str = "/srv/ann/pc";

/// The case that runs in the program of its own.
const CASE: &str = "DLP_LEFT_CASE";

fn all() -> Value {
    let mut text = String::new();
    let packed: &[u8] = include_bytes!("left/left.json.gz");
    GzDecoder::new(packed).read_to_string(&mut text).unwrap();
    serde_json::from_str(&text).unwrap()
}

/// Puts `files` under `root`, with the times they had: the picks of the last start count for one install only, and
/// that is told by its file's time.
fn lay(root: &Path, files: &Value, blobs: &Value) {
    for (name, file) in files.as_object().unwrap() {
        let path = root.join(name);
        match &blobs[file[0].as_u64().unwrap() as usize] {
            Value::String(text) => put(&path, text.replace(PLACE, root.to_str().unwrap())),
            bytes => put(&path, serde_json::from_value::<Vec<u8>>(bytes.clone()).unwrap()),
        }
        let time = UNIX_EPOCH + Duration::from_millis(file[1].as_u64().unwrap());
        let file = std::fs::File::options().write(true).open(&path).unwrap();
        file.set_modified(time).unwrap();
    }
}

/// Makes the PC that `version` left and runs `case` on it, as a program of its own.
fn on(version: &str, case: &str, handover: bool) {
    let root = temp(&format!("left-{case}"));
    let left = all();
    let pc = &left["versions"][version];
    for dir in pc["empty"].as_array().unwrap() {
        std::fs::create_dir_all(root.join(dir.as_str().unwrap())).unwrap();
    }
    lay(&root, &pc["pc"], &left["blobs"]);
    if handover {
        lay(&root, &pc["handoverPc"], &left["blobs"]);
    }
    let expect = pc["expect"].to_string().replace(PLACE, root.to_str().unwrap());
    put(&root.join("expect.json"), expect);
    let out = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", &format!("left::{case}"), "--nocapture"])
        .env(CASE, &root)
        .env("LOCALAPPDATA", root.join("AppData/Local"))
        .env("HOME", &root)
        .env("DLP_STEAM", root.join("Steam"))
        .env("COMPUTERNAME", "ANN-PC")
        .env("TMPDIR", root.join("AppData/Local/Temp"))
        .output()
        .unwrap();
    let said = String::from_utf8_lossy(&out.stdout) + String::from_utf8_lossy(&out.stderr);
    assert!(
        out.status.success() && said.contains("1 passed"),
        "{version}, {case}: {said}"
    );
    let _ = std::fs::remove_dir_all(&root);
}

/// The PC this program runs on, when it is one of those.
fn here() -> Option<(PathBuf, Value)> {
    let root = PathBuf::from(std::env::var_os(CASE)?);
    let expect = std::fs::read(root.join("expect.json")).unwrap();
    Some((root, serde_json::from_slice(&expect).unwrap()))
}

fn folder(root: &Path) -> PathBuf {
    root.join("AppData/Local/DeadlockPack")
}

fn engine(root: &Path, server: &Server, start: Start) -> Engine {
    let program = root.join("DeadlockPack.exe");
    put(&program, "this app");
    Engine::new(start)
        .with_net(server.net())
        .with_game(|| false)
        .with_program(program)
}

/// The rows, switches and words of that window, against this one's.
fn same_picks(window: &Window, page: &Value) {
    let model = window.desk.model();
    let (pack, picks) = (&model.pack, &model.s);
    for (id, row) in page["rows"].as_object().unwrap() {
        let value = pack.value(picks, id).map(|v| json!(v));
        assert_eq!(value.as_ref(), Some(&row["pick"]), "{id}");
        assert_eq!(pack.label(picks, id), row["label"], "{id}");
    }
    for (name, on) in page["mods"].as_object().unwrap() {
        assert_eq!(picks.has(name), *on, "{name}");
    }
    assert_eq!(json!(picks.skins), page["own"]);
    let changes = pack.changes(picks);
    assert_eq!(json!(changes), page["changes"]);
}

/// What the game has, what was picked and not installed, and what can be undone.
#[test]
fn this_pc_is_read() {
    let Some((root, expect)) = here() else { return };
    let server = Server::new();
    let app = engine(&root, &server, Start::default());
    let setup = json!(app.setup().unwrap().expect("a setup"));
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
        assert_eq!(setup[key], expect["setup"][key], "{key}");
    }
    let mut back = json!(app.going_back().unwrap().expect("what can be undone"));
    // the backups name the place they are in, and here it is longer
    back["backups"]["bytes"] = expect["goingBack"]["backups"]["bytes"].clone();
    assert_eq!(back, expect["goingBack"]);

    let mut window = Window::started(app);
    same_picks(&window, &expect["page"]);
    assert_eq!(window.heading(), expect["page"]["main"]["heading"]);
    // the window is up: what only the old one had goes, the rest stays
    window.desk.painted();
    window.rest();
    let dir = folder(&root);
    assert!(!dir.join("webview").exists(), "the old window's own folder");
    for kept in ["last-picks.json", "memory.json", "state.json", "sets"] {
        assert!(dir.join(kept).exists(), "{kept}");
    }

    // the last install of that app, undone by this one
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
    let undone = engine(&root, &server, Start::default()).setup().unwrap().unwrap();
    assert_eq!(json!(undone.pack_in_game), expect["goingBack"]["undo"]["to"]);
}

/// A practice start on such a PC keeps to its own folder.
#[test]
fn practice_leaves_it_alone() {
    let Some((root, _)) = here() else { return };
    let (server, dir) = (Server::new(), folder(&root));
    let practice = crate::pc::temp("left-practice");
    crate::pc::put(&practice.join("webview/a"), "a");
    let mut start = Start::default();
    start.options.sandbox = Some(practice.clone());
    engine(&root, &server, start).shown();
    assert!(!practice.join("webview").exists() && dir.join("webview").exists());
    std::fs::remove_dir_all(practice).unwrap();
}

/// That app has downloaded this one and started it: the picks come along, and it hears that the window is up.
#[test]
fn the_picks_come_along() {
    let Some((root, expect)) = here() else { return };
    let (server, dir) = (Server::new(), folder(&root));
    // the last picks are the same in that file: without it, it is seen that they come from the other
    std::fs::remove_file(dir.join("last-picks.json")).unwrap();
    let drawn = dir.join("up-1");
    let start = || Start {
        drawn: Some(drawn.clone()),
        ..Start::default()
    };
    let mut window = Window::started(engine(&root, &server, start()));
    same_picks(&window, &expect["page"]);
    assert!(!dir.join("picks.json").exists(), "it is given out once");
    window.desk.painted();
    soon("the answer", || {
        std::fs::read(&drawn).is_ok_and(|b| b == VERSION.as_bytes())
    });
    window.rest();
    assert!(
        dir.join("webview").exists(),
        "the old window may still be there, or come back"
    );
}

#[test]
fn what_1_3_0_left() {
    on("1.3.0", "this_pc_is_read", false);
    on("1.3.0", "the_picks_come_along", true);
}

#[test]
fn what_1_3_1_left() {
    on("1.3.1", "this_pc_is_read", false);
    on("1.3.1", "the_picks_come_along", true);
}

#[test]
fn what_1_3_2_left() {
    on("1.3.2", "this_pc_is_read", false);
    on("1.3.2", "practice_leaves_it_alone", false);
    on("1.3.2", "the_picks_come_along", true);
}
