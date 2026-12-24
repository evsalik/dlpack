//! The small questions of the window's model, answered by the engine of a made-up PC.
use crate::common::{self, need_pack};
use crate::desk::Window;
use crate::pc::{Pc, put, turn};
use dlpack_engine::Ask;
use dlpack_model::flow::back::Known;
use dlpack_model::flow::{Act, Copied, Link};
use dlpack_model::view::Panel;
use dlpack_model::{Action, State};

fn link(link: Link) -> Action {
    Action::Flow(Act::Link(link))
}

#[test]
fn the_start_menu_entry_goes_in_and_out() {
    need_pack!();
    let pc = Pc::new("desk menu");
    let mut window = Window::started(pc.with_pack().with_menu(pc.menu()));
    let menu = |window: &mut Window, want: &str| {
        window.until(want, |d| d.model().flow.world.start_menu.as_deref() == Some(want));
    };
    menu(&mut window, "out");
    window.desk.act(Action::Toggle(Panel::About));
    window.desk.act(link(Link::Menu));
    menu(&mut window, "in");
    assert!(pc.menu_entry().is_file());
    window.desk.act(link(Link::Menu));
    menu(&mut window, "out");
    assert!(!pc.menu_entry().exists());
}

#[test]
fn details_go_into_the_clipboard() {
    let pc = Pc::new("desk details");
    let mut engine = pc.start();
    engine.pack = Some(pc.root.join("no pack here"));
    let mut window = Window::started(dlpack_engine::Engine::new(engine));
    window.desk.act(link(Link::Details));
    let mut asks = Vec::new();
    while asks.is_empty() {
        window.look();
        asks = window.desk.asks();
    }
    let [Ask::Copy { what, text }] = &asks[..] else {
        panic!("{asks:?}")
    };
    assert_eq!(*what, Copied::Details);
    assert!(text.contains("The pack could not be read"), "{text}");
}

#[test]
fn old_backups_are_shown_and_deleted() {
    need_pack!();
    let _turn = turn();
    let pc = Pc::new("desk tidy");
    for i in 1..=8 {
        let backup = pc.root.join(format!("backup/2026-01-0{i}_10-00-00"));
        put(&backup.join("HOW TO RESTORE.txt"), "how");
    }
    let mut window = Window::started(pc.with_pack());
    window.desk.act(Action::Toggle(Panel::About));
    window.until("what can be undone", |d| {
        matches!(d.model().flow.back.known, Known::Is(_))
    });
    window.desk.act(link(Link::Tidy));
    window.until("the question", |d| d.view().main.state == State::Ask);
    window.desk.act(Action::Flow(Act::Go));
    window.until("the answer", |d| d.view().main.state == State::Ready);
    let left = std::fs::read_dir(pc.root.join("backup")).unwrap().count();
    assert_eq!(left, 6);
    assert!(window.desk.model().flow.back.tidied.contains("freed"));
}
