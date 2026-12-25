use crate::common::server::Server;
use crate::common::{self, need_pack};
use crate::mods::pack;
use crate::pc::{Pc, pack_dir, put, soon, turn};
use crate::update::app;
use dlpack_engine::{Ask, Desk, Engine, Start, VERSION};
use dlpack_model::flow::back::Known;
use dlpack_model::flow::{Act, Copied, Link, Piece, Update};
use dlpack_model::view::Panel;
use dlpack_model::{Action, State};
use serde_json::{Value, json};
use std::cell::Cell;
use std::rc::Rc;
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Weak};
use std::time::{Duration, Instant};

/// A desk, and what a window's thread does with it: it sleeps until it is woken, then looks in.
pub struct Window {
    pub desk: Desk,
    woken: Receiver<()>,
    engine: Weak<Engine>,
}

impl Window {
    pub fn new(engine: Engine) -> Window {
        let (wake, woken) = channel();
        let wake = move || {
            let _ = wake.send(());
        };
        let engine = Arc::new(engine);
        Window {
            woken,
            engine: Arc::downgrade(&engine),
            desk: Desk::new(engine, wake),
        }
    }

    /// Sleeps until there is something to do, then looks in.
    pub fn look(&mut self) {
        let next = self.desk.next();
        let woken = self.woken.recv_timeout(next.unwrap_or(Duration::from_secs(20)));
        let main = || self.desk.view().main;
        assert!(woken.is_ok() || next.is_some(), "nothing comes. {:?}", main());
        self.desk.poll();
    }

    /// Looks in until it is so.
    pub fn until(&mut self, what: &str, so: impl Fn(&Desk) -> bool) {
        let end = Instant::now() + Duration::from_secs(60);
        while !so(&self.desk) {
            let main = || self.desk.view().main;
            assert!(Instant::now() < end, "waited for: {what}. {:?}", main());
            self.look();
        }
    }

    /// Waits until all work of the engine is done: then only the desk has it.
    pub fn rest(&self) {
        soon("the end of the work", || self.engine.strong_count() == 1);
    }

    /// What the window has to do itself, once there is something.
    pub fn asks(&mut self) -> Vec<Ask> {
        loop {
            let asks = self.desk.asks();
            if !asks.is_empty() {
                return asks;
            }
            self.look();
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

/// A window of a PC with a pack, and its clock, which only the test moves.
pub fn on_a_clock(pc: &Pc) -> (Desk, Rc<Cell<u64>>) {
    let clock = Rc::new(Cell::new(5000));
    let now = clock.clone();
    let engine = pc.with_pack().with_menu(pc.menu());
    let mut desk = Desk::with_clock(Arc::new(engine), || {}, move || now.get());
    // the word on the Start menu is the last thing a start brings: nothing comes by itself after it
    soon("the start", || {
        desk.poll();
        desk.model().flow.world.start_menu.is_some()
    });
    desk.asks();
    (desk, clock)
}

#[test]
fn what_is_due_after_a_while_comes_at_its_time() {
    need_pack!();
    let pc = Pc::new("desk clock");
    let (mut desk, clock) = on_a_clock(&pc);
    let current = Update {
        state: "current".into(),
        ..Update::default()
    };
    desk.act(Action::Flow(Act::Update {
        update: current,
        setup: None,
    }));
    // good news in the title bar fades when it has been read
    let fades = |desk: &Desk| desk.view().main.title.bye;
    assert_eq!(desk.next(), Some(Duration::from_millis(3000)));
    clock.set(7999);
    desk.poll();
    assert!(!fades(&desk));
    clock.set(8000);
    assert!(desk.poll() && fades(&desk));
    assert_eq!(desk.next(), None);
    assert!(!desk.poll());
}

#[test]
fn what_only_the_window_can_do_is_asked_of_it_once() {
    need_pack!();
    let pc = Pc::new("desk asks");
    let (mut desk, _) = on_a_clock(&pc);
    desk.act(Action::Toggle(Panel::Full));
    desk.act(Action::Flow(Act::Link(Link::Copy)));
    let asks = desk.asks();
    let copied = |a: &Ask| matches!(a, Ask::Copy { what: Copied::Setup, text } if text.starts_with("DLP1"));
    assert!(asks.iter().any(copied), "{asks:?}");
    assert_eq!(desk.asks(), []);
    desk.act(Action::Flow(Act::Link(Link::Paste)));
    assert_eq!(desk.asks(), [Ask::ReadClipboard]);
    desk.act(Action::Fine);
    assert_eq!(desk.asks(), [Ask::FocusRow("textures".into())]);
}

/// What the next start finds. It may still be on its way to the disk.
fn kept(pc: &Pc) -> Value {
    let engine = pc.with_pack();
    let last = || engine.setup().unwrap().unwrap().last_picks;
    soon("the kept picks", || last().is_some());
    last().unwrap()
}

fn pick(id: &str, value: &str) -> Action {
    Action::Pick {
        id: id.into(),
        value: value.into(),
    }
}

#[test]
fn picks_are_kept_once_it_is_quiet() {
    need_pack!();
    let pc = Pc::new("desk keep");
    put(&pc.root.join("game/game/citadel/addons/pak07_dir.vpk"), "a skin");
    let (mut desk, clock) = on_a_clock(&pc);
    let skin = desk.model().pack.skins[0].clone();
    let on = desk.model().s.skins[&skin.name];
    desk.act(pick("bind", "e"));
    clock.set(5300);
    desk.act(Action::Skin(skin.name.clone()));
    clock.set(5699);
    desk.poll();
    assert_eq!(desk.next(), Some(Duration::from_millis(1)));
    clock.set(5700);
    assert!(!desk.poll(), "nothing to draw");
    assert_eq!(desk.next(), None);
    let kept = kept(&pc);
    assert_eq!(kept["skins"], json!({ &skin.name: !on }));
    assert_eq!(kept["files"], json!({ &skin.name: skin.file }));
    assert_eq!(kept["bind"], "e");
}

#[test]
fn an_undo_right_after_a_change_leaves_no_picks_behind() {
    need_pack!();
    let _turn = turn();
    let pc = Pc::new("desk undo kept");
    let (mut desk, clock) = on_a_clock(&pc);
    desk.act(Action::Flow(Act::Go));
    soon("the install", || {
        clock.set(clock.get() + 50);
        desk.poll();
        desk.view().main.state == State::Done
    });
    // the clock stands from here on: the change is not due to be written when the undo is asked for
    desk.act(pick("bind", "e"));
    desk.act(Action::Toggle(Panel::About));
    soon("what can be undone", || {
        desk.poll();
        json!(desk.view().main.panel)
            .to_string()
            .contains("Undo the last install")
    });
    desk.act(Action::Flow(Act::Link(Link::Back)));
    soon("the question", || {
        desk.poll();
        desk.view().main.state == State::Ask
    });
    desk.act(Action::Flow(Act::Go));
    soon("the undo", || {
        desk.poll();
        desk.view().main.state == State::Went
    });
    clock.set(clock.get() + 1000);
    desk.poll();
    // closing answers once everything asked for before it is done
    desk.close();
    soon("all of it written", || {
        desk.poll();
        desk.asks().contains(&Ask::Close)
    });
    assert_eq!(pc.with_pack().setup().unwrap().unwrap().last_picks, None);
}

#[test]
fn closing_keeps_the_last_picks_first() {
    need_pack!();
    let pc = Pc::new("desk close");
    let mut window = Window::started(pc.with_pack());
    window.desk.asks();
    window.desk.act(pick("bind", "e"));
    window.desk.close();
    assert_eq!(window.asks(), [Ask::Close]);
    let last = pc.with_pack().setup().unwrap().unwrap().last_picks;
    assert_eq!(last, Some(json!({"bind": "e"})));
}

#[test]
fn closing_does_not_wait_longer_than_a_second() {
    need_pack!();
    let pc = Pc::new("desk slow");
    let (go, gate) = channel::<()>();
    let gate = std::sync::Mutex::new(gate);
    // what is asked for next takes as long as the test wants
    let menu = pc.slow_menu(move || {
        let _ = gate.lock().unwrap().recv();
    });
    let clock = Rc::new(Cell::new(0));
    let now = clock.clone();
    let mut desk = Desk::with_clock(Arc::new(pc.with_pack().with_menu(menu)), || {}, move || now.get());
    soon("the start", || {
        desk.poll();
        desk.started()
    });
    desk.asks();
    desk.close();
    clock.set(999);
    desk.poll();
    assert_eq!(
        (desk.asks(), desk.next()),
        (vec![], Some(Duration::from_millis(1)))
    );
    clock.set(1000);
    assert!(desk.poll());
    assert_eq!(desk.asks(), [Ask::Close]);
    drop(go);
}

#[test]
fn the_window_stays_while_something_waits_to_be_deleted() {
    need_pack!();
    let pc = Pc::new("desk stays");
    let (go, gate) = channel::<()>();
    let gate = std::sync::Mutex::new(gate);
    let menu = pc.slow_menu(move || {
        let _ = gate.lock().unwrap().recv();
    });
    let mut window = Window::started(pc.with_pack().with_menu(menu));
    for i in 1..=7 {
        put(
            &pc.root
                .join(format!("backup/2026-01-0{i}_10-00-00/HOW TO RESTORE.txt")),
            "how",
        );
    }
    // the line is held up by the Start menu, then by nothing until the question is there
    go.send(()).unwrap();
    window.desk.act(Action::Toggle(Panel::About));
    window.until("what can be undone", |d| {
        matches!(d.model().flow.back.known, Known::Is(_))
    });
    window.desk.act(Action::Flow(Act::Link(Link::Tidy)));
    window.until("the question", |d| d.view().main.state == State::Ask);
    window.desk.act(Action::Flow(Act::Link(Link::Menu)));
    window.desk.act(Action::Flow(Act::Go));
    window.desk.asks();
    assert!(!window.desk.may_close());
    window.desk.close();
    drop(go);
    window.until("the answer", |d| d.view().main.state == State::Ready);
    assert!(window.desk.may_close() && !window.desk.asks().contains(&Ask::Close));
}

#[test]
fn the_app_can_start_with_something_open() {
    need_pack!();
    let open = |what: &str| {
        let pc = Pc::new(what);
        let start = Start {
            pack: Some(pack_dir()),
            open: Some(what.into()),
            ..pc.start()
        };
        let mut window = Window::started(Engine::new(start).with_game(|| true));
        window.until(what, |d| {
            d.model().ui.open.is_some() || d.view().main.state != State::Ready
        });
        let model = window.desk.model();
        (model.ui.open, model.flow.state)
    };
    assert_eq!(open("graphics"), (Some(Panel::Graphics), State::Ready));
    assert_eq!(open("about"), (Some(Panel::About), State::Ready));
    assert_eq!(open("install").1, State::Installing);
}

#[test]
fn the_changes_open_at_the_start_only_where_the_window_has_a_link_to_them() {
    need_pack!();
    let open = |pc: &Pc, pack: Option<std::path::PathBuf>| {
        let mut window = Window::started(Engine::new(Start {
            pack,
            open: Some("plan".into()),
            ..pc.start()
        }));
        // the press comes right behind the first reading; a wrong one gets the time to show
        std::thread::sleep(std::time::Duration::from_millis(100));
        window.desk.poll();
        let plan = |piece: &Piece| matches!(piece, Piece::Link(link) if link.act == Link::Plan);
        (
            window.desk.view().main.sub.iter().any(plan),
            window.desk.model().ui.open,
        )
    };
    // a PC that differs from what the pack recommends: "5 changes from recommended" is a link, and it is pressed
    let (pc, server) = (Pc::new("open plan changed"), Server::new());
    server.publish(&pack("1.0.0"), 1, "");
    app(&pc, &server).fetch(&mut |_| {}).unwrap();
    assert_eq!(open(&pc, None), (true, Some(Panel::Plan)));
    // everything as recommended: the line is plain text and there is nothing to press, as on the 1.3.x page
    assert_eq!(open(&Pc::new("open plan plain"), Some(pack_dir())), (false, None));
}
