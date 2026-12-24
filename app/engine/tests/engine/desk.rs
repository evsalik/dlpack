use crate::common::server::Server;
use crate::common::{self, need_pack};
use crate::mods::pack;
use crate::pc::{Pc, put};
use crate::update::app;
use dlpack_engine::{Desk, Engine, Start, VERSION};
use dlpack_model::State;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, channel};
use std::time::Duration;

/// A desk, and what a window's thread does with it: it sleeps until it is woken, then looks in.
pub struct Window {
    pub desk: Desk,
    woken: Receiver<()>,
}

impl Window {
    pub fn new(engine: Engine) -> Window {
        let (wake, woken) = channel();
        let wake = move || {
            let _ = wake.send(());
        };
        Window {
            desk: Desk::new(Arc::new(engine), wake),
            woken,
        }
    }

    /// Looks in until it is so.
    pub fn until(&mut self, what: &str, so: impl Fn(&Desk) -> bool) {
        while !so(&self.desk) {
            let woken = self.woken.recv_timeout(Duration::from_secs(60));
            let main = self.desk.view().main;
            woken.unwrap_or_else(|_| panic!("waited for: {what}. The window says {main:?}"));
            self.desk.poll();
        }
    }

    pub fn started(engine: Engine) -> Window {
        let mut window = Window::new(engine);
        window.until("the start", Desk::started);
        window
    }

    pub fn heading(&self) -> String {
        self.desk.view().main.heading
    }
}

#[test]
fn a_start_reads_this_pc() {
    need_pack!();
    let pc = Pc::new("desk");
    let mut window = Window::new(pc.with_pack().with_menu(pc.menu()));
    assert!(!window.desk.started());
    window.until("the start", Desk::started);
    let view = window.desk.view().main;
    assert_eq!(
        (view.state, view.heading.as_str()),
        (State::Ready, "Ready to install")
    );
    assert_eq!(view.title.version, format!("{VERSION} · Practice"));
    let menu = |desk: &Desk| desk.model().flow.world.start_menu.clone();
    window.until("the Start menu", |desk| menu(desk).is_some());
    assert_eq!(menu(&window.desk).as_deref(), Some("out"));
}

#[test]
fn a_start_without_mods_gets_them() {
    let pc = Pc::new("desk empty");
    let window = Window::started(Engine::new(pc.start()));
    assert_eq!(window.desk.view().main.state, State::Getting);
}

#[test]
fn a_start_that_cannot_read_the_pack_says_so() {
    let pc = Pc::new("desk unreadable");
    let window = Window::started(Engine::new(Start {
        pack: Some(pc.root.join("no pack here")),
        ..pc.start()
    }));
    assert_eq!(window.heading(), "The pack could not be read");
}

#[test]
fn a_start_after_a_restart_has_the_picks_of_before() {
    let (pc, server) = (Pc::new("desk picks"), Server::new());
    server.publish(&pack("1.0.0"), 1, "");
    app(&pc, &server).fetch(&mut |_| {}).unwrap();
    put(&pc.root.join("picks.json"), r#"{"fov":2.35}"#);
    let window = Window::started(Engine::new(Start {
        drawn: Some(pc.root.join("up-1")),
        ..pc.start()
    }));
    assert_eq!(window.desk.model().s.fov(), 2.35);
}
