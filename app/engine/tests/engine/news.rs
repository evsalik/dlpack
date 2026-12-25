//! What comes over the network, through the desk: the first mods, a newer pack, a newer app.
use crate::common::server::Server;
use crate::desk::Window;
use crate::mods::pack;
use crate::pc::{Pc, soon};
use crate::update::app;
use dlpack_engine::Desk;
use dlpack_model::flow::Act;
use dlpack_model::{Action, State};
use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

fn up(desk: &Desk) -> &str {
    &desk.model().flow.update.up.state
}

/// A window on a PC with pack 1.0.0, once its first look has ended.
fn with_mods(pc: &Pc, server: &Server) -> Window {
    server.publish(&pack("1.0.0"), 1, "");
    app(pc, server).fetch(&mut |_| {}).unwrap();
    let mut window = Window::started(app(pc, server));
    window.until("the first look", |d| up(d) == "current");
    window
}

#[test]
fn a_first_start_gets_the_mods() {
    let (pc, server) = (Pc::new("news first"), Server::new());
    // nothing is published yet
    let mut window = Window::started(app(&pc, &server));
    window.until("the failure", |d| d.view().main.state == State::Nonet);
    server.publish(&pack("1.0.0"), 1, "");
    window.desk.act(Action::Flow(Act::Go));
    window.until("the mods", |d| {
        d.view().main.state == State::Ready && d.model().first().is_none()
    });
    assert_eq!(window.desk.model().pack.pack, "1.0.0");
}

#[test]
fn a_newer_pack_is_taken_into_use_as_soon_as_it_is_here() {
    let (pc, server) = (Pc::new("news pack"), Server::new());
    let mut window = with_mods(&pc, &server);
    server.publish(&pack("1.1.0"), 2, "");
    window.desk.act(Action::Flow(Act::Check));
    window.until("the pack", |d| up(d) == "pack");
    assert_eq!(window.desk.model().pack.pack, "1.1.0");
    let at = &window.desk.model().flow.update.up.at;
    assert!(at.len() == 5 && at.as_bytes()[2] == b':', "{at}");
}

#[test]
fn the_round_arrow_finishes_its_turn() {
    let (pc, server) = (Pc::new("news arrow"), Server::new());
    server.publish(&pack("1.0.0"), 1, "");
    app(&pc, &server).fetch(&mut |_| {}).unwrap();
    let clock = Rc::new(Cell::new(5000));
    let now = clock.clone();
    let mut desk = Desk::with_clock(Arc::new(app(&pc, &server)), || {}, move || now.get());
    // the answer is here once there is something to wait for on the desk's own clock, which stands still
    soon("the answer", || {
        desk.poll();
        desk.next().is_some()
    });
    assert_eq!(
        (up(&desk), desk.next()),
        ("checking", Some(Duration::from_millis(900)))
    );
    clock.set(5899);
    desk.poll();
    assert_eq!(up(&desk), "checking");
    clock.set(5900);
    assert!(desk.poll());
    assert_eq!(up(&desk), "current");
}

#[test]
fn a_pack_that_cannot_be_read_is_reported() {
    let (pc, server) = (Pc::new("news unreadable"), Server::new());
    let mut window = with_mods(&pc, &server);
    let mut broken = pack("1.1.0");
    broken.insert("gameinfo.gi".into(), Vec::new());
    let manifest = br#"{"title": "t", "version": "1.1.0 (x)", "mods": 5}"#;
    broken.insert("manifest.json".into(), manifest.to_vec());
    server.publish(&broken, 2, "");
    window.desk.act(Action::Flow(Act::Check));
    window.until("the failure", |d| up(d) == "failed");
    assert_eq!(window.desk.model().pack.pack, "1.0.0");
}
