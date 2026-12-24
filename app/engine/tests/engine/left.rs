//! What apps 1.3.0, 1.3.1 and 1.3.2 leave on a player's PC, read by this one. `left/left.json.gz` holds a made-up PC a
//! version, with every file as the released program of that version wrote it, and what its window said when it was
//! started once more (see README.md beside it).
//!
//! Such a PC is no practice folder. Its places come from the environment, so every case runs as a program of its own
//! with its own. Away from Windows only: there the documents folder is not a variable.
use crate::common::server::{Server, sha};
use crate::desk::Window;
use crate::laid::{Left, engine, here, same_answers, same_picks, undo};
use crate::pc::soon;
use dlpack_engine::{Start, VERSION};
use serde_json::json;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

const LEFT: Left = Left {
    packed: include_bytes!("left/left.json.gz"),
    place: "/srv/ann/pc",
    module: "left",
    surroundings: |root, program| {
        program
            .env("LOCALAPPDATA", root.join("AppData/Local"))
            .env("HOME", root)
            .env("DLP_STEAM", root.join("Steam"))
            .env("TMPDIR", root.join("AppData/Local/Temp"));
    },
};

fn on(version: &str, case: &str, handover: bool) {
    LEFT.on(version, case, handover);
}

fn folder(root: &Path) -> PathBuf {
    root.join("AppData/Local/DeadlockPack")
}

/// What the game has, what was picked and not installed, and what can be undone.
#[test]
fn this_pc_is_read() {
    let Some((root, expect)) = here() else { return };
    let server = Server::new();
    let app = engine(&root, &server, Start::default());
    same_answers(&app, &expect);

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
    undo(&mut window);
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

/// More PCs that app 1.3.2 left: after a removal, after a game update, and where a change of the game was cut off.
const STATES: Left = Left {
    packed: include_bytes!("left/states.json.gz"),
    ..LEFT
};

/// The checksums of the files of the game and of Steam, as they are in the place where the old version read them.
fn game(root: &Path) -> BTreeMap<String, String> {
    let (mut files, mut dirs) = (BTreeMap::new(), vec![root.join("Steam")]);
    while let Some(dir) = dirs.pop() {
        for path in std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().path()) {
            if path.is_dir() {
                dirs.push(path);
                continue;
            }
            let bytes = std::fs::read(&path).unwrap();
            let bytes = match std::str::from_utf8(&bytes) {
                Ok(text) => text.replace(root.to_str().unwrap(), LEFT.place).into_bytes(),
                Err(_) => bytes,
            };
            let name = path.strip_prefix(root).unwrap().to_str().unwrap();
            files.insert(name.to_string(), sha(&bytes));
        }
    }
    files
}

/// It is read as the old version read it, what was cut off is put right in the same way, and the undo leads to the
/// same files.
#[test]
fn it_goes_on_from_there() {
    let Some((root, expect)) = here() else { return };
    let app = engine(&root, &Server::new(), Start::default());
    same_answers(&app, &expect);
    assert_eq!(json!(game(&root)), expect["game"]);
    if !expect["undone"].is_null() {
        assert!(app.undo(&mut |_| {}).unwrap().ok);
        assert_eq!(json!(game(&root)), expect["undone"]);
    }
}

#[test]
fn after_a_removal() {
    STATES.on("removed, own mods kept", "it_goes_on_from_there", false);
    STATES.on("removed, own mods too", "it_goes_on_from_there", false);
}

#[test]
fn after_a_game_update() {
    STATES.on("switched off by a game update", "it_goes_on_from_there", false);
}

#[test]
fn after_a_change_that_was_cut_off() {
    for state in [
        "an install was cut off",
        "an undo was cut off",
        "an undo was cut off at the end",
        "a removal was cut off",
    ] {
        STATES.on(state, "it_goes_on_from_there", false);
    }
}
