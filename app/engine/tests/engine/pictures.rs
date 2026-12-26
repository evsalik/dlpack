//! The pictures of the settings, through the desk: when they are fetched, and what the window can read of them.
use crate::common::server::{Server, sha};
use crate::common::{self, need_pack};
use crate::desk::Window;
use crate::mods::{pack, whole};
use crate::pc::{Pc, turn};
use crate::update::app;
use dlpack_core::download::HttpDownloader;
use dlpack_engine::{Desk, Engine};
use dlpack_model::flow::{Act, Link};
use dlpack_model::view::Panel;
use dlpack_model::{Action, State};
use dlpack_shell::update::Redirect;

const LIGHT: [(&str, &[u8]); 2] = [
    ("light/game.webp", b"the plain game"),
    ("light/brighter.webp", b"a brighter one"),
];

/// "light: brighter game", what the model knows of.
fn known(desk: &Desk) -> String {
    let rows = desk.model().ui.pictures.0.iter();
    let rows: Vec<String> = rows.map(|(row, of)| format!("{row}: {}", of.join(" "))).collect();
    rows.join(", ")
}

/// A PC that has the pack `files` already.
fn with(pc: &Pc, server: &Server, files: &std::collections::BTreeMap<String, Vec<u8>>) -> Engine {
    server.publish(files, 1, "");
    app(pc, server).fetch(&mut |_| {}).unwrap();
    server.take_asked();
    app(pc, server)
}

#[test]
fn they_come_after_the_look_for_updates() {
    let (pc, server) = (Pc::new("pictures come"), Server::new());
    server.publish_previews(&LIGHT, 1);
    let mut window = Window::started(with(&pc, &server, &pack("1.0.0")));
    window.until("the pictures", |d| known(d) == "light: brighter game");
    let asked = server.take_asked();
    let at = |name: &str| asked.iter().position(|p| p.contains(name));
    assert!(
        at("mods.json").unwrap() < at("previews.json").unwrap(),
        "{asked:?}"
    );
    // one is read without the desk, on another thread
    let reader = window.desk.pictures();
    let read = std::thread::spawn(move || (reader.read("light", "game"), reader.read("light", "sol")));
    assert_eq!(read.join().unwrap(), (Some(b"the plain game".to_vec()), None));
}

#[test]
fn the_saved_ones_are_there_without_a_connection() {
    let (pc, server) = (Pc::new("pictures saved"), Server::new());
    server.publish_previews(&LIGHT, 1);
    let mut window = Window::started(with(&pc, &server, &pack("1.0.0")));
    window.until("the pictures", |d| !known(d).is_empty());
    // a row shows before the list of pictures is saved, and the next start reads the saved list
    window.rest();
    drop(window);
    // nothing listens on port 9 of this PC
    let nowhere = Redirect {
        inner: HttpDownloader,
        server: "http://127.0.0.1:9/".into(),
    };
    let mut window = Window::started(app(&pc, &server).with_net(nowhere));
    window.until("the pictures", |d| known(d) == "light: brighter game");
}

#[test]
fn a_damaged_one_takes_its_row_away() {
    let (pc, server) = (Pc::new("pictures damaged"), Server::new());
    server.publish_previews(&LIGHT, 1);
    let mut window = Window::started(with(&pc, &server, &pack("1.0.0")));
    window.until("the pictures", |d| !known(d).is_empty());
    let file = pc.root.join("previews").join(format!("{}.webp", sha(LIGHT[1].1)));
    std::fs::write(&file, b"a brighter 0ne").unwrap();
    let reader = window.desk.pictures();
    assert_eq!(reader.read("light", "brighter"), None);
    window.until("the row to go", |d| known(d).is_empty());
}

#[test]
fn a_pack_of_ones_own_has_none() {
    need_pack!();
    let pc = Pc::new("pictures none");
    let window = Window::started(pc.with_pack());
    assert_eq!(window.desk.pictures().read("light", "game"), None);
    assert_eq!(known(&window.desk), "");
}

#[test]
fn none_is_fetched_while_the_game_is_changed_and_a_removal_takes_them_away() {
    need_pack!();
    let _turn = turn();
    let (pc, server) = (Pc::new("pictures wait"), Server::new());
    let mut window = Window::started(with(&pc, &server, &whole("1.0.0")).with_menu(pc.menu()));
    window.until("the look", |d| d.model().flow.update.up.state == "current");
    server.publish_previews(&LIGHT, 1);
    crate::own::publish_names(&server, b"a mod", "A mod");
    let is = |state: State| move |d: &Desk| d.view().main.state == state;
    window.desk.act(Action::Flow(Act::Go));
    window.until("the finished screen", is(State::Done));
    // they are looked for again once the install is over
    window.until("the pictures", |d| known(d) == "light: brighter game");
    let names = pc.root.join("modnames/names.txt");
    window.until("the names", move |_| names.is_file());
    window.desk.act(Action::Flow(Act::Link(Link::Again)));
    window.desk.act(Action::Toggle(Panel::About));
    window.until("what can be undone", |d| {
        !matches!(
            d.model().flow.back.known,
            dlpack_model::flow::back::Known::Unasked
        )
    });
    window.desk.act(Action::Flow(Act::Link(Link::Out)));
    window.until("the question", is(State::Ask));
    window.desk.act(Action::Flow(Act::Go));
    window.until("the removal", is(State::Went));
    window.until("the pictures to go", |d| known(d).is_empty());
    assert!(!pc.root.join("previews").exists());
    // and the downloaded names with them
    assert!(!pc.root.join("modnames").exists());
}
