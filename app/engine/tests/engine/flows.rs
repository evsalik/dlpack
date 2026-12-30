//! Whole flows as the player goes through them: what is pressed, what the window says, what is in the game afterwards.
use crate::common::server::Server;
use crate::common::{self, need_pack};
use crate::desk::Window;
use crate::mods::whole;
use crate::pc::{Pc, turn};
use crate::update::app;
use dlpack_engine::{Ask, Desk};
use dlpack_model::flow::{Act, Link};
use dlpack_model::view::{Control, Panel, RowKey, TuneView};
use dlpack_model::{Action, State};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

fn go(window: &mut Window) {
    window.desk.act(Action::Flow(Act::Go));
}

fn press(window: &mut Window, link: Link) {
    window.desk.act(Action::Flow(Act::Link(link)));
}

fn is(state: State) -> impl Fn(&Desk) -> bool {
    move |d| d.view().main.state == state
}

/// The versions panel, once it knows what can be undone.
fn ways(window: &mut Window) {
    window.desk.act(Action::Toggle(Panel::About));
    let known = |d: &Desk| {
        !matches!(
            d.model().flow.back.known,
            dlpack_model::flow::back::Known::Unasked
        )
    };
    window.until("what can be undone", known);
}

#[test]
fn install_undo_install_and_remove() {
    need_pack!();
    let _turn = turn();
    let pc = Pc::new("flow");
    let before = pc.files();
    let mut window = Window::started(pc.with_pack().with_menu(pc.menu()));
    go(&mut window);
    assert_eq!(window.desk.view().main.state, State::Installing);
    window.until("the finished screen", is(State::Done));
    assert_eq!(window.heading(), "Practice install done");
    let menu = window.desk.model().flow.world.start_menu.clone();
    assert_eq!(menu.as_deref(), Some("in"));
    assert!(pc.files() != before);

    press(&mut window, Link::Again);
    ways(&mut window);
    press(&mut window, Link::Back);
    window.until("the question", is(State::Ask));
    go(&mut window);
    window.until("the undo", is(State::Went));
    assert_eq!(window.heading(), "Undone");
    assert!(pc.files() == before);

    press(&mut window, Link::Again);
    go(&mut window);
    window.until("the second install", is(State::Done));
    press(&mut window, Link::Again);
    ways(&mut window);
    press(&mut window, Link::Out);
    window.until("the question", is(State::Ask));
    go(&mut window);
    window.until("the removal", is(State::Went));
    assert_eq!(window.heading(), "The pack is out");
    press(&mut window, Link::Steam);
    let says = |d: &Desk| {
        let went = d.model().flow.back.went.as_ref();
        went.is_some_and(|w| w.steam == "Not in a practice run.")
    };
    window.until("why Steam does not check", says);
    window.desk.asks();
    // "Close" takes a press only a second after it appears, so that clicks on "Remove" don't close the app
    std::thread::sleep(std::time::Duration::from_secs(1));
    go(&mut window);
    assert_eq!(window.asks(), [Ask::Close]);
}

#[test]
fn an_install_waits_until_deadlock_is_closed() {
    need_pack!();
    let _turn = turn();
    let pc = Pc::new("flow wait");
    let runs = Arc::new(AtomicBool::new(true));
    let game = runs.clone();
    let mut window = Window::started(pc.with_pack().with_game(move || game.load(Ordering::SeqCst)));
    let before = pc.files();
    let waits = |d: &Desk| d.view().main.waits;
    go(&mut window);
    window.until("the wait", waits);
    assert_eq!(window.heading(), "Close Deadlock first");
    assert!(window.desk.may_close(), "nothing is written yet");
    press(&mut window, Link::Hold);
    assert_eq!(window.desk.view().main.state, State::Ready);

    // the wait that was called off does not install when the game is closed
    go(&mut window);
    window.until("the second wait", waits);
    assert!(pc.files() == before);
    runs.store(false, Ordering::SeqCst);
    window.until("the finished screen", is(State::Done));
}

#[test]
fn a_game_that_starts_in_the_last_moment_is_waited_for_again() {
    need_pack!();
    let _turn = turn();
    let pc = Pc::new("flow again");
    // closed when Install is pressed, running when the install looks, then closed again
    let looks = AtomicUsize::new(0);
    let game = move || looks.fetch_add(1, Ordering::SeqCst) == 1;
    let mut window = Window::started(pc.with_pack().with_game(game));
    go(&mut window);
    window.until("the wait", |d| d.view().main.waits);
    window.until("the finished screen", is(State::Done));
}

#[test]
fn an_install_that_crashes_says_so_and_offers_the_details() {
    need_pack!();
    let _turn = turn();
    let pc = Pc::new("flow crash");
    let looks = AtomicUsize::new(0);
    let game = move || {
        assert!(looks.fetch_add(1, Ordering::SeqCst) != 1, "fell over");
        false
    };
    let mut window = Window::started(pc.with_pack().with_game(game));
    go(&mut window);
    window.until("the failure", is(State::Failed));
    let page = dlpack_shell::run::broke_off("x");
    assert_eq!(window.heading(), page.title);
    assert!(window.desk.may_close());
    go(&mut window);
    window.until("the finished screen", is(State::Done));
}

/// A PC with pack 1.0.0 from the pretend GitHub, on which 1.1.0 is published meanwhile.
fn with_a_newer_pack(pc: &Pc, server: &Server, runs: &Arc<AtomicBool>) -> Window {
    server.publish(&whole("1.0.0"), 1, "");
    app(pc, server).fetch(&mut |_| {}).unwrap();
    let game = runs.clone();
    let engine = app(pc, server).with_game(move || game.load(Ordering::SeqCst));
    let mut window = Window::started(engine);
    window.until("the first look", |d| d.model().flow.update.up.state == "current");
    server.publish(&whole("1.1.0"), 2, "");
    window
}

fn in_the_game(pc: &Pc) -> String {
    let setup = app(pc, &Server::new()).setup().unwrap().unwrap();
    setup.pack_in_game
}

#[test]
fn a_pack_that_comes_while_an_install_waits_is_the_one_that_goes_in() {
    need_pack!();
    let _turn = turn();
    let (pc, server) = (Pc::new("flow newer"), Server::new());
    let runs = Arc::new(AtomicBool::new(true));
    let mut window = with_a_newer_pack(&pc, &server, &runs);
    go(&mut window);
    window.until("the wait", |d| d.view().main.waits);
    window.desk.act(Action::Flow(Act::Check));
    window.until("the pack", |d| d.model().flow.update.up.state == "pack");
    runs.store(false, Ordering::SeqCst);
    window.until("the finished screen", is(State::Done));
    assert_eq!(in_the_game(&pc), "1.1.0");
}

#[test]
fn a_pack_that_comes_during_an_install_is_taken_into_use_after_it() {
    need_pack!();
    let _turn = turn();
    let (pc, server) = (Pc::new("flow after"), Server::new());
    let runs = Arc::new(AtomicBool::new(false));
    let mut window = with_a_newer_pack(&pc, &server, &runs);
    // both are asked for in the same moment, and the look's answer comes in while the model installs
    go(&mut window);
    window.desk.act(Action::Flow(Act::Check));
    window.until("the finished screen", is(State::Done));
    window.until("the pack", |d| d.model().flow.update.up.state == "pack");
    let model = window.desk.model();
    let packs = (model.pack.pack.as_str(), model.pack.pack_in_game.as_str());
    assert!(packs == ("1.1.0", "1.0.0"), "{packs:?}");
}

/// The drawer of the hero voices.
fn voices(window: &Window) -> TuneView {
    let rows = window.desk.view().rows.expect("a tab is open").rows;
    let key = RowKey::Setting("voice".into());
    match rows.into_iter().find(|r| r.key == key).expect("the row").control {
        Control::Choice(view) => *view.tune.expect("a drawer"),
        _ => panic!("no row of choices"),
    }
}

/// The pack in this repository: the hero voices go in steps of 5 with a box, one of the finer files goes into the
/// game and is read back, and the draw distance has its stretch.
#[test]
fn the_packs_finer_voices_and_stretch_reach_the_window() {
    need_pack!();
    let _turn = turn();
    let pc = Pc::new("finer");
    let mut window = Window::started(pc.with_pack());
    assert!(window.desk.model().pack.by("farz").unwrap().exact.is_some());
    window.desk.act(Action::Toggle(Panel::Sound));
    let drawer = voices(&window);
    assert_eq!((drawer.min, drawer.max), (25.0, 100.0));
    assert_eq!(drawer.places, 16);
    let mut shown = Vec::new();
    for step in 0..16 {
        let id = "voice".into();
        window.desk.act(Action::Slide { id, step });
        shown.push(voices(&window).text);
    }
    let all: Vec<String> = (25..=100).step_by(5).map(|n| format!("{n}%")).collect();
    assert_eq!(shown, all);
    let id = "voice".into();
    window.desk.act(Action::Slide { id, step: 2 });
    go(&mut window);
    window.until("the finished screen", is(State::Done));
    let mut again = Window::started(pc.with_pack());
    again.desk.act(Action::Toggle(Panel::Sound));
    assert_eq!(voices(&again).text, "35%");
}
