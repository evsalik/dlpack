//! The app replaces itself with a version it has downloaded. Here the new one is a shell script, so these run where
//! there is a shell; ../../../shell/tests/swap.rs does the same with real programs, on Windows too.
use crate::common::server::{Server, sha};
use crate::desk::Window;
use crate::mods::pack;
use crate::pc::{Pc, put, turn};
use crate::update::{app, check};
use dlpack_engine::{Ask, VERSION};
use dlpack_model::Picks;
use dlpack_shell::update::Staged;

/// Version 99.0.0 of the app was downloaded: a script that `does` something.
fn stage(pc: &Pc, does: &str) {
    let script = format!("#!/bin/sh\n{does}\n");
    let store = pc.store();
    let app = Staged {
        version: "99.0.0".into(),
        path: "app/new".into(),
        size: script.len() as u64,
        sha256: sha(script.as_bytes()),
    };
    put(&store.dir.join(&app.path), script);
    store.change(|m| m.app = Some(app)).unwrap();
}

/// Says that the window is up, as the new version does: its number, in the file behind --drawn.
const COMES_UP: &str = "while [ \"$1\" != --drawn ]; do shift; done\nprintf 99.0.0 > \"$2\"";

#[test]
fn a_restart_puts_the_new_version_in_place_and_hands_the_picks_over() {
    let _turn = turn();
    let (pc, server) = (Pc::new("restart"), Server::new());
    let exe = pc.root.join("program");
    std::fs::write(&exe, "the old one").unwrap();
    let engine = app(&pc, &server).with_program(exe.clone());
    stage(&pc, COMES_UP);
    // a look says that it waits
    let news = check(&engine);
    let last = news.last().unwrap();
    assert_eq!(
        (last.state.as_str(), last.version.as_deref()),
        ("restart", Some("99.0.0"))
    );
    let mut picks = Picks::default();
    picks.set("light", "sol");
    engine.restart(&picks, Some((10, 20))).unwrap();
    assert!(std::fs::read_to_string(&exe).unwrap().starts_with("#!/bin/sh"));
    let kept = std::fs::read(pc.root.join("picks.json")).unwrap();
    assert_eq!(serde_json::from_slice::<Picks>(&kept).unwrap(), picks);
    assert!(engine.changing(), "nothing may begin any more");
}

#[test]
fn a_new_version_that_does_not_come_up_leaves_the_old_one() {
    let _turn = turn();
    let (pc, server) = (Pc::new("stays"), Server::new());
    let exe = pc.root.join("program");
    std::fs::write(&exe, "the old one").unwrap();
    let engine = app(&pc, &server).with_program(exe.clone());
    stage(&pc, "exit 1");
    let why = engine.restart(&Picks::default(), None).unwrap_err();
    assert!(why.contains("99.0.0") && why.contains(VERSION), "{why}");
    assert_eq!(std::fs::read(&exe).unwrap(), b"the old one");
    assert!(!engine.changing() && !pc.root.join("picks.json").exists());
    // it is said once, and that version is not tried again
    assert!(
        check(&engine)
            .iter()
            .all(|n| n.state != "restart" && n.why.is_none())
    );
}

#[test]
fn a_version_from_last_time_takes_over_before_there_is_a_window() {
    let _turn = turn();
    let (pc, server) = (Pc::new("waiting"), Server::new());
    let exe = pc.root.join("program");
    std::fs::write(&exe, "the old one").unwrap();
    let start = || app(&pc, &server).with_program(exe.clone());
    assert!(!start().start_waiting_update());
    stage(&pc, COMES_UP);
    assert!(start().start_waiting_update());
    assert!(std::fs::read_to_string(&exe).unwrap().starts_with("#!/bin/sh"));
}

#[test]
fn the_window_restarts_by_itself_when_nobody_has_touched_it() {
    let _turn = turn();
    let (pc, server) = (Pc::new("restart desk"), Server::new());
    let exe = pc.root.join("program");
    std::fs::write(&exe, "the old one").unwrap();
    server.publish(&pack("1.0.0"), 1, "");
    app(&pc, &server).fetch(&mut |_| {}).unwrap();
    stage(
        &pc,
        &format!("printf '%s ' \"$@\" > \"$(dirname \"$0\")/said\"\n{COMES_UP}"),
    );
    let mut window = Window::started(app(&pc, &server).with_program(exe.clone()));
    window.desk.moved(30, -40);
    while !window.asks().contains(&Ask::Close) {}
    assert!(!window.desk.may_close(), "the app ends, nothing else begins");
    let said = std::fs::read_to_string(pc.root.join("said")).unwrap();
    assert!(said.contains("30") && said.contains("-40"), "{said}");
}

#[test]
fn the_window_says_that_a_restart_failed_and_goes_on() {
    let _turn = turn();
    let (pc, server) = (Pc::new("restart no"), Server::new());
    let exe = pc.root.join("program");
    std::fs::write(&exe, "the old one").unwrap();
    server.publish(&pack("1.0.0"), 1, "");
    app(&pc, &server).fetch(&mut |_| {}).unwrap();
    stage(&pc, "exit 1");
    let mut window = Window::started(app(&pc, &server).with_program(exe.clone()));
    window.until("the failure", |d| d.model().flow.update.up.state == "failed");
    assert!(window.desk.may_close());
    assert!(!window.desk.asks().contains(&Ask::Close));
}

/// Without a game the window has least to lose by a restart, and a fixed app matters most: the game may be what
/// this version does not find.
#[test]
fn the_window_restarts_by_itself_also_when_deadlock_is_not_found() {
    let _turn = turn();
    for (tag, fetched) in [("restart lost", true), ("restart lost first", false)] {
        let (pc, server) = (Pc::new(tag), Server::new());
        let exe = pc.root.join("program");
        std::fs::write(&exe, "the old one").unwrap();
        server.publish(&pack("1.0.0"), 1, "");
        if fetched {
            app(&pc, &server).fetch(&mut |_| {}).unwrap();
        }
        std::fs::remove_dir_all(pc.root.join("game")).unwrap();
        stage(&pc, COMES_UP);
        let mut window = Window::started(app(&pc, &server).with_program(exe.clone()));
        window.until("Deadlock not found", |d| {
            d.view().main.heading == "Deadlock not found"
        });
        window.until("the restart", |d| d.model().flow.update.up.state == "restart");
        let mut asked = Vec::new();
        for _ in 0..500 {
            window.look();
            asked.extend(window.asks());
            if asked.contains(&Ask::Close) {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert!(
            asked.contains(&Ask::Close),
            "{tag}: {:?}",
            window.desk.view().main.title
        );
    }
}
