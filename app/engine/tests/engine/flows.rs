//! Whole flows as the player goes through them: what is pressed, what the window says, what is in the game afterwards.
use crate::common::{self, need_pack};
use crate::desk::Window;
use crate::pc::{Pc, turn};
use dlpack_engine::{Ask, Desk};
use dlpack_model::flow::{Act, Link};
use dlpack_model::view::Panel;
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
