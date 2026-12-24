//! What is done once the window's first picture is on the screen. All of it is done or left out by the end of
//! `Window::rest`. A part is left out while a copy of the app installs, so these tests take turns with those that do.
use crate::common::server::Server;
use crate::common::{self, need_pack};
use crate::desk::Window;
use crate::mods::pack;
use crate::pc::{Pc, put, turn};
use crate::update::app;
use dlpack_engine::{Engine, Start, VERSION};
use dlpack_model::State;
use std::path::Path;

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
