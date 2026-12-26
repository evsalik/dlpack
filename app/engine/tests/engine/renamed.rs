//! A pack renames a mod and says what it was called (`was`). The picks of a window that is open while it arrives,
//! and the picks a restart hands on, are under the old name.
use crate::common::server::Server;
use crate::common::{self, need_pack};
use crate::desk::Window;
use crate::mods::whole;
use crate::pc::{Pc, put, turn};
use crate::update::app;
use dlpack_engine::{Engine, Start};
use dlpack_model::flow::{Act, Link};
use dlpack_model::view::Panel;
use dlpack_model::{Action, State};
use serde_json::Value;
use std::collections::BTreeMap;

/// The small pack with one mod that is off until the player wants it: "Small", renamed to "Tiny" when `renamed`.
fn pack(version: &str, renamed: bool) -> BTreeMap<String, Vec<u8>> {
    let mut files = whole(version);
    let mut manifest: Value = serde_json::from_slice(&files["manifest.json"]).unwrap();
    manifest["mods"][1]["default"] = false.into();
    if renamed {
        manifest["mods"][1]["name"] = "Tiny".into();
        manifest["mods"][1]["was"] = "Small".into();
    }
    files.insert("manifest.json".into(), manifest.to_string().into_bytes());
    files
}

/// The files of the game that hold the mod's content.
fn holds_the_mod(pc: &Pc, content: &[u8]) -> bool {
    pc.files()
        .iter()
        .any(|(path, bytes)| path.to_string_lossy().contains("addons") && bytes == content)
}

fn install(window: &mut Window) {
    window.desk.act(Action::Flow(Act::Go));
    window.until("the finished screen", |d| d.view().main.state == State::Done);
}

fn up(window: &Window) -> String {
    window.desk.model().flow.update.up.state.clone()
}

/// A window open on a PC with "Small" installed. `on`: the player wants it.
fn open_with_the_mod(pc: &Pc, server: &Server, on: bool) -> Window {
    server.publish(&pack("1.0.0", false), 1, "");
    app(pc, server).fetch(&mut |_| {}).unwrap();
    let mut window = Window::started(app(pc, server));
    window.until("the first look", |w| w.model().flow.update.up.state == "current");
    window.desk.act(Action::Mod("Small".into()));
    install(&mut window);
    window.desk.act(Action::Flow(Act::Link(Link::Again)));
    if !on {
        // switched off and installed like that
        window.desk.act(Action::Mod("Small".into()));
        install(&mut window);
        window.desk.act(Action::Flow(Act::Link(Link::Again)));
    }
    assert_eq!(window.desk.model().s.has("Small"), on);
    window
}

fn the_new_pack_arrives(window: &mut Window, server: &Server) {
    server.publish(&pack("1.1.0", true), 2, "");
    window.desk.act(Action::Flow(Act::Check));
    window.until("the pack", |d| d.model().flow.update.up.state == "pack");
    assert_eq!(up(window), "pack");
}

#[test]
fn a_mod_renamed_under_an_open_window_stays_on() {
    need_pack!();
    let _turn = turn();
    let (pc, server) = (Pc::new("renamed open"), Server::new());
    let mut window = open_with_the_mod(&pc, &server, true);
    let content = pack("1.0.0", false)["addons/pak02_dir.vpk"].clone();
    assert!(holds_the_mod(&pc, &content));
    window.desk.act(Action::Toggle(Panel::Mods));

    the_new_pack_arrives(&mut window, &server);

    let model = window.desk.model();
    assert!(model.s.has("Tiny"), "{:?}", model.s.mods);
    assert!(!model.s.mods.contains_key("Small"));
    assert!(!model.is_new("Tiny"));
    assert!(model.was.as_ref().is_some_and(|was| was.has("Tiny")));
    assert_eq!(model.unsaved(), None, "nothing was changed by the player");
    install(&mut window);
    assert!(holds_the_mod(&pc, &content), "the install took the mod out");
}

#[test]
fn a_renamed_mod_the_player_switched_off_stays_off() {
    need_pack!();
    let _turn = turn();
    let (pc, server) = (Pc::new("renamed off"), Server::new());
    let mut window = open_with_the_mod(&pc, &server, false);

    the_new_pack_arrives(&mut window, &server);

    let model = window.desk.model();
    assert!(!model.s.has("Tiny"));
    assert!(!model.is_new("Tiny"));
    install(&mut window);
    let content = pack("1.0.0", false)["addons/pak02_dir.vpk"].clone();
    assert!(!holds_the_mod(&pc, &content));
}

/// The app restarts into a new version while the pack on the PC has the new name already: what the old version
/// handed on has the old one.
#[test]
fn picks_handed_on_by_a_restart_follow_a_renamed_mod() {
    let (pc, server) = (Pc::new("renamed restart"), Server::new());
    server.publish(&pack("1.1.0", true), 2, "");
    app(&pc, &server).fetch(&mut |_| {}).unwrap();
    put(
        &pc.root.join("picks.json"),
        r#"{"mods":{"Big":true,"Small":true}}"#,
    );
    let window = Window::started(Engine::new(Start {
        drawn: Some(pc.root.join("up-1")),
        ..pc.start()
    }));
    let model = window.desk.model();
    assert!(model.s.has("Tiny"), "{:?}", model.s.mods);
    assert!(!model.s.mods.contains_key("Small"));
}
