//! What is done once the window's first picture is on the screen. All of it is done or left out by the end of
//! `Window::rest`. A part is left out while a copy of the app installs, so these tests take turns with those that do.
use crate::common::server::Server;
use crate::common::{self, need_pack};
use crate::desk::Window;
use crate::mods::pack;
use crate::pc::{Pc, put, soon, turn};
use crate::update::app;
use dlpack_engine::{Engine, Start, VERSION};
use dlpack_model::State;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

fn restarted(pc: &Pc, pack: Option<&Path>) -> Start {
    Start {
        pack: pack.map(Path::to_path_buf),
        drawn: Some(pc.root.join("up")),
        ..pc.start()
    }
}

#[test]
fn the_old_version_hears_that_the_window_is_up() {
    let _turn = turn();
    let (pc, server) = (Pc::new("shown"), Server::new());
    server.publish(&pack("1.0.0"), 1, "");
    app(&pc, &server).fetch(&mut |_| {}).unwrap();
    let engine = Engine::new(restarted(&pc, None)).with_net(server.net());
    let up = pc.root.join("up");
    let mut window = Window::new(engine);
    window.desk.painted();
    window.until("the start", dlpack_engine::Desk::started);
    window.rest();
    assert!(!up.exists(), "an empty window is no window");
    window.desk.painted();
    window.rest();
    assert!(std::fs::read_to_string(&up).unwrap().contains(VERSION));
    // once: the old version takes the file away when it has read it
    std::fs::remove_file(&up).unwrap();
    window.desk.painted();
    window.rest();
    assert!(!up.exists());
}

#[test]
fn a_window_that_can_show_nothing_does_not_replace_the_old_version() {
    let pc = Pc::new("shown not");
    let mut window = Window::started(Engine::new(restarted(&pc, Some(&pc.root.join("none")))));
    window.desk.painted();
    window.rest();
    assert!(!pc.root.join("up").exists());
}

#[test]
fn a_window_without_mods_is_up_before_they_are_here() {
    let _turn = turn();
    let (pc, server) = (Pc::new("shown empty"), Server::new());
    let mut window = Window::started(Engine::new(restarted(&pc, None)).with_net(server.net()));
    assert!(matches!(
        window.desk.view().main.state,
        State::Getting | State::Nonet
    ));
    window.desk.painted();
    window.rest();
    assert!(pc.root.join("up").exists());
}

#[test]
fn an_entry_whose_program_is_gone_gets_this_one() {
    need_pack!();
    let _turn = turn();
    let pc = Pc::new("shown menu");
    let menu = pc.menu();
    put(
        &pc.menu_entry(),
        pc.root.join("gone.exe").to_string_lossy().as_bytes(),
    );
    let mut window = Window::started(pc.with_pack().with_menu(menu));
    window.desk.painted();
    let own = pc.root.join("app.exe");
    window.rest();
    assert_eq!(
        std::fs::read_to_string(pc.menu_entry()).unwrap(),
        own.to_string_lossy()
    );
}

/// The reason goes where the installs write theirs, so "Open log" and "Copy details" of the version that comes
/// back show it.
#[test]
fn why_no_window_opened_is_in_the_log() {
    let pc = Pc::new("no window");
    // on a PC without any mods too: nothing has made the folder yet
    let engine = Engine::new(pc.start());
    assert!(engine.no_window(&["no window: no\r\ngraphics".into(), "second".into()]));
    let log = std::fs::read_to_string(pc.root.join("backup/install-log.txt")).unwrap();
    let lines: Vec<&str> = log.lines().collect();
    assert_eq!(lines.len(), 2, "a reason is one line: {log}");
    assert!(lines[0].ends_with("  no window: no graphics"), "{log}");
    assert!(lines[1].ends_with("  second"), "{log}");
}

#[test]
fn a_folder_that_is_no_practice_folder_gets_no_log() {
    let pc = Pc::new("no window, no practice");
    std::fs::remove_file(pc.root.join(dlpack_shell::setup::MARKER)).unwrap();
    assert!(!Engine::new(pc.start()).no_window(&["no".into()]));
    assert!(!pc.root.join("backup").exists());
}

#[test]
fn only_a_version_that_was_started_by_another_leaves_the_words_to_it() {
    let pc = Pc::new("started by");
    assert!(Engine::new(restarted(&pc, None)).old_version_waits());
    assert!(!Engine::new(pc.start()).old_version_waits());
}

type Files = BTreeMap<PathBuf, Option<Vec<u8>>>;

/// Every file and folder under `dir` with what is in it. A link counts as what it is, not as what it leads to.
fn all(dir: &Path) -> Files {
    let mut out = BTreeMap::new();
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let (path, kind) = (entry.path(), entry.file_type().unwrap());
        if kind.is_dir() {
            out.extend(all(&path));
        }
        out.insert(
            path.clone(),
            kind.is_file().then(|| std::fs::read(&path).unwrap()),
        );
    }
    out
}

/// A PC with the folder that the browser of the old window kept in the app's own folder.
fn with_browser(tag: &str) -> (Pc, PathBuf) {
    let pc = Pc::new(tag);
    let folder = pc.root.join("webview");
    for name in [
        "Default/Cache/data_0",
        "Default/Preferences",
        "Local State",
        "lockfile",
    ] {
        put(&folder.join("EBWebView").join(name), name);
    }
    (pc, folder)
}

/// A link to a folder of the player's. On Windows a junction, which needs no rights. Wine makes neither kind, so the
/// tests with a link fail there.
fn link(to: &Path, at: &Path) {
    #[cfg(unix)]
    std::os::unix::fs::symlink(to, at).unwrap();
    #[cfg(windows)]
    std::process::Command::new("cmd")
        .args(["/C", "mklink", "/J"])
        .args([at, to])
        .output()
        .unwrap();
    assert!(at.symlink_metadata().unwrap().is_symlink());
}

/// The folder goes at the next start. On Windows a virus scanner may still have a file open that was just written:
/// then it goes at the one after that.
fn goes_at_the_next_start(pc: &Pc) {
    let gone = || {
        Engine::new(pc.start()).shown();
        !pc.root.join("webview").exists() && !pc.root.join("webview.old").exists()
    };
    if cfg!(windows) {
        soon("the end of the folder", gone);
    } else {
        assert!(gone());
    }
}

/// Nothing has come, gone or changed since `before`.
fn same(pc: &Pc, before: &Files, when: &str) {
    let now = all(&pc.root);
    let other = |a: &Files, b: &Files| -> Vec<PathBuf> {
        let other = a.iter().filter(|(path, file)| b.get(*path) != Some(file));
        other.map(|(path, _)| path.clone()).collect()
    };
    let (gone, new) = (other(before, &now), other(&now, before));
    assert!(
        gone.is_empty() && new.is_empty(),
        "{when}: {gone:?} is now {new:?}"
    );
}

#[test]
fn the_folder_of_the_old_windows_browser_goes_and_nothing_else() {
    let _turn = turn();
    let (pc, folder) = with_browser("shown browser");
    // what a deletion that was cut off has left
    let old = pc.root.join("webview.old");
    put(&old.join("EBWebView/Local State"), "{}");
    for near in [
        "webview-notes/a.txt",
        "webview.old.txt",
        "webview.txt",
        "my webview/a.txt",
        "memory.json",
        "photos/webview/a.jpg",
    ] {
        put(&pc.root.join(near), near);
    }
    let mut before = all(&pc.root);

    // the old version may still be there, or come back
    Engine::new(restarted(&pc, None)).shown();
    std::fs::remove_file(pc.root.join("up")).unwrap();
    same(&pc, &before, "a start made by an update");

    goes_at_the_next_start(&pc);
    before.retain(|path, _| !path.starts_with(&folder) && !path.starts_with(&old));
    same(&pc, &before, "the next start");
}

#[test]
fn a_link_in_the_browsers_folder_leads_to_no_other() {
    let _turn = turn();
    let (pc, folder) = with_browser("shown link");
    let (photos, old) = (pc.root.join("photos"), pc.root.join("webview.old"));
    put(&photos.join("a.jpg"), "a picture");
    put(&old.join("a"), "a");
    for dir in [&folder, &old] {
        link(&photos, &dir.join("photos"));
    }
    goes_at_the_next_start(&pc);
    assert_eq!(std::fs::read(photos.join("a.jpg")).unwrap(), b"a picture");
}

#[test]
fn a_file_with_the_name_of_that_folder_stays() {
    let _turn = turn();
    let pc = Pc::new("shown file");
    put(&pc.root.join("webview"), "a file");
    let before = all(&pc.root);
    Engine::new(pc.start()).shown();
    same(&pc, &before, "webview is a file");
    // where the other name is taken, the folder stays too: it is never deleted under its own
    let (pc, _) = with_browser("shown other file");
    put(&pc.root.join("webview.old"), "a file");
    let before = all(&pc.root);
    Engine::new(pc.start()).shown();
    same(&pc, &before, "webview.old is a file");
}

#[test]
fn a_link_with_the_name_of_that_folder_stays() {
    let _turn = turn();
    for name in ["webview", "webview.old"] {
        let pc = Pc::new("shown linked");
        put(&pc.root.join("photos/a.jpg"), "a picture");
        link(&pc.root.join("photos"), &pc.root.join(name));
        let before = all(&pc.root);
        Engine::new(pc.start()).shown();
        same(&pc, &before, name);
    }
}

#[test]
fn an_app_with_its_pack_beside_it_leaves_the_browsers_folder() {
    let _turn = turn();
    let (pc, _) = with_browser("shown pack");
    put(&pc.root.join("webview.old/a"), "a");
    let before = all(&pc.root);
    let start = Start {
        pack: Some(pc.root.join("none")),
        ..pc.start()
    };
    Engine::new(start).shown();
    same(&pc, &before, "--pack");
}

/// A second copy of the old version still runs. Windows gives a folder no other name while something in it is open,
/// however it was opened. Wine does, so this fails there.
#[cfg(windows)]
#[test]
fn a_browsers_folder_in_use_stays_whole() {
    use std::os::windows::fs::OpenOptionsExt;
    let _turn = turn();
    // nobody else may do anything to that file, or all may read, write and delete it, as std opens it
    for share in [0, 1 | 2 | 4] {
        let (pc, folder) = with_browser("shown in use");
        let before = all(&pc.root);
        let mut held = std::fs::File::options();
        held.read(true).share_mode(share);
        let held = held.open(folder.join("EBWebView/lockfile")).unwrap();
        Engine::new(pc.start()).shown();
        drop(held);
        same(&pc, &before, &format!("open with {share}"));
        goes_at_the_next_start(&pc);
    }
}
