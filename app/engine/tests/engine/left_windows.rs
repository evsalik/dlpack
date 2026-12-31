//! What apps 1.2.1 and 1.3.2 leave on a Windows PC, read by this one on Windows. `left/windows.json.gz` holds a
//! made-up PC of each, with every file as the released code of that version wrote it there, and what that version said
//! when it was started once more (see left/README.md). left.rs does the same away from Windows.
//!
//! On Windows the documents folder is not a variable, so these PCs are practice folders: everything is inside of one.
use crate::common::server::Server;
use crate::desk::Window;
use crate::laid::{Left, as_said, engine, here, same_answers, same_picks, undo};
use crate::pc::soon;
use dlpack_engine::{Start, VERSION};
use dlpack_shell::setup::Options;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

const LEFT: Left = Left {
    packed: include_bytes!("left/windows.json.gz"),
    place: r"B:\Ann\PC",
    module: "left_windows",
    surroundings: |root, program| {
        program
            .env("TEMP", root.join("temp"))
            .env("TMP", root.join("temp"))
            // the files were written on a PC with such a processor, and "Auto" depends on it
            .env("DLP_CPU", "Intel(R) Xeon(R) Processor");
    },
};

fn start(root: &Path, drawn: Option<PathBuf>) -> Start {
    let options = Options {
        sandbox: Some(root.to_path_buf()),
        ..Options::default()
    };
    Start {
        options,
        drawn,
        ..Start::default()
    }
}

/// Every file of the game and of Steam by its checksum, and the folders with nothing in them, as "name/".
fn files(root: &Path, dir: &Path, out: &mut BTreeMap<String, String>) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        let name = path.strip_prefix(root).unwrap().to_str().unwrap();
        let name = name.replace('\\', "/");
        if !path.is_dir() {
            let sum = Sha256::digest(std::fs::read(&path).unwrap());
            out.insert(name, sum.iter().map(|b| format!("{b:02x}")).collect());
        } else if path.read_dir().unwrap().next().is_none() {
            out.insert(format!("{name}/"), String::new());
        } else {
            files(root, &path, out);
        }
    }
}

/// What the game has, what was picked and not installed, and what can be undone. 1.3.2 undid the last install on a
/// copy of its PC: the same files are there after this app's undo.
#[test]
fn this_pc_is_read() {
    let Some((root, expect)) = here() else { return };
    let server = Server::new();
    let app = engine(&root, &server, start(&root, None));
    same_answers(&app, &expect);

    let mut window = Window::started(app);
    same_picks(&window, &expect["page"]);
    assert_eq!(window.heading(), expect["page"]["main"]["heading"]);
    window.desk.painted();
    window.rest();
    for kept in ["last-picks.json", "memory.json", "state.json", "sets"] {
        assert!(root.join(kept).exists(), "{kept}");
    }

    // 1.2.1 kept no notes for an undo
    if expect["undone"] == Value::Null {
        return;
    }
    undo(&mut window);
    let setup = engine(&root, &server, start(&root, None)).setup();
    let mut setup = json!(setup.unwrap().unwrap());
    // the row of the hero icons is new: no older app said where it stands
    if let Some(choices) = setup["choices"].as_object_mut() {
        choices.remove("heroicons");
    }
    for (key, value) in expect["undone"]["setup"].as_object().unwrap() {
        assert_eq!(as_said(key, &setup[key]), as_said(key, value), "{key}");
    }
    let mut now = BTreeMap::new();
    for dir in ["game", "steam"] {
        files(&root, &root.join(dir), &mut now);
    }
    assert_eq!(json!(now), expect["undone"]["files"]);
}

/// That app has downloaded this one and started it: the picks come along once, and it hears that the window is up.
#[test]
fn the_picks_come_along() {
    let Some((root, expect)) = here() else { return };
    let server = Server::new();
    // the last picks are the same in that file: without it, it is seen that they come from the other
    std::fs::remove_file(root.join("last-picks.json")).unwrap();
    let up = root.join("up-1");
    let mut window = Window::started(engine(&root, &server, start(&root, Some(up.clone()))));
    same_picks(&window, &expect["page"]);
    assert!(!root.join("picks.json").exists(), "it is given out once");
    window.desk.painted();
    soon("the answer", || {
        std::fs::read(&up).is_ok_and(|b| b == VERSION.as_bytes())
    });
    window.rest();
}

#[test]
fn what_1_2_1_left() {
    LEFT.on("1.2.1", "this_pc_is_read", false);
    LEFT.on("1.2.1", "the_picks_come_along", true);
}

#[test]
fn what_1_3_2_left() {
    LEFT.on("1.3.2", "this_pc_is_read", false);
    LEFT.on("1.3.2", "the_picks_come_along", true);
}
