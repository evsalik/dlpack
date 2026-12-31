//! Before anything is undone or taken out, in the real window with the real model: the keyboard stands on
//! "Cancel", so Enter backs out, and then it is back on the link the question came from.

use dlpack_kit::gpui::accesskit::Node;
use dlpack_kit::gpui::{Entity, TestAppContext, VisualTestContext};
use dlpack_kit::{Key, Kit, KitOptions};
use dlpack_model::flow::{Act, Link};
use dlpack_model::{Action, Effect, Model, Panel, State};
use serde_json::{Value, json};

use crate::{Args, Frame};

fn setup() -> Value {
    let setup = include_str!("../../../model/tests/setups/installed-1080.json");
    serde_json::from_str(setup).expect("a setup")
}

fn loaded() -> Model {
    let mut model = Model::new();
    model.apply(Action::Load {
        setup: serde_json::from_value(setup()).expect("the engine's setup"),
        picks: None,
    });
    model
}

/// The page About, with the engine's answer to what can be taken back.
/// What the engine says can be taken back, as its answer to the look it was asked for.
fn answer(look: u64) -> Action {
    let back = json!({"undo": {"what": "install", "when": "2026-12-24_03-12-05", "pack": "6.6.1", "to": "6.6.0"},
        "remove": {"own": 2}, "backups": {"count": 4, "old": {"count": 1}}});
    Action::Flow(Act::Back {
        look,
        back: Some(Box::new(
            serde_json::from_value(back).expect("the engine's answer"),
        )),
    })
}

/// The page About, once the engine has answered.
fn about() -> Model {
    let mut model = loaded();
    let effects = model.apply(Action::Toggle(Panel::About));
    let look = effects.iter().find_map(|effect| match effect {
        Effect::GoingBack { look } => Some(*look),
        _ => None,
    });
    model.apply(answer(look.expect("About asks what can be taken back")));
    model
}

/// The screen after an install that worked.
fn done() -> Model {
    let mut model = loaded();
    model.apply(Action::Flow(Act::Touched));
    let waits = model.apply(Action::Flow(Act::Go));
    let run = waits.iter().find_map(|effect| match effect {
        Effect::AwaitGame { run, .. } => Some(*run),
        _ => None,
    });
    let run = run.expect("it looks whether the game runs");
    let installs = model.apply(Action::Flow(Act::GameClosed { run, closed: true }));
    let run = installs.iter().find_map(|effect| match effect {
        Effect::Install { run, .. } => Some(*run),
        _ => None,
    });
    let run = run.expect("it installs");
    let effects = model.apply(Action::Flow(Act::Installed {
        run,
        reply: Box::new(serde_json::from_value(json!({"ok": true})).expect("the engine's answer")),
        setup: Some(Box::new(
            serde_json::from_value(setup()).expect("the engine's setup"),
        )),
    }));
    // the bar is seen full for a moment first
    for effect in effects {
        if let Effect::After { act, .. } = effect {
            model.apply(Action::Flow(*act));
        }
    }
    assert_eq!(model.view().main.state, State::Done);
    model
}

fn frames(cx: &mut VisualTestContext) {
    for _ in 0..3 {
        cx.update(|window, _| window.refresh());
        cx.run_until_parked_with_frame();
    }
}

pub(crate) fn settle(cx: &mut VisualTestContext) {
    frames(cx);
    cx.update(|_, cx| {
        let kit = Kit::of(cx);
        kit.stop();
        kit.advance(3000.0);
        kit.run();
    });
    frames(cx);
}

pub(crate) fn open(model: Model, cx: &mut TestAppContext) -> (Entity<Frame>, VisualTestContext) {
    cx.update(|cx| Kit::install(cx, KitOptions::default()).expect("the kit"));
    let view = model.view();
    let (frame, mut cx) = cx.add_window_view(|_, cx| {
        let mut frame = Frame::new(Args::default(), None, view, cx);
        frame.played = Some(model);
        frame
    });
    cx.update(|window, _| window.activate_window());
    cx.simulate_accessibility_activation();
    settle(&mut cx);
    crate::presses::alone(&mut cx);
    (frame, cx)
}

fn press(key: &str, cx: &mut VisualTestContext) {
    cx.simulate_keystrokes(key);
    settle(cx);
}

fn focus(key: Key, cx: &mut VisualTestContext) {
    cx.update(|window, cx| Kit::of(cx).focus_handle(key, cx).focus(window, cx));
    settle(cx);
}

/// What has the keyboard, by the name a screen reader is told of it.
fn focused(cx: &mut VisualTestContext) -> String {
    let tree = cx.update(|window, _| window.last_a11y_tree_update().cloned().expect("a tree"));
    let at: Option<&(_, Node)> = tree.nodes.iter().find(|(id, _)| *id == tree.focus);
    at.expect("the focus").1.label().unwrap_or_default().to_string()
}

fn state(frame: &Entity<Frame>, cx: &mut VisualTestContext) -> State {
    cx.update(|_, cx| frame.read(cx).played.as_ref().expect("a model").view().main.state)
}

/// Enter on the link: the question, with the keyboard on "Cancel". Enter again, or Escape: nothing was done,
/// and the keyboard is on the link.
fn ask_and_back_out(link: Key, name: &str, frame: &Entity<Frame>, cx: &mut VisualTestContext) {
    let before = state(frame, cx);
    for back in ["enter", "escape"] {
        focus(link, cx);
        press("enter", cx);
        // away from About the engine is asked first what can be taken back; only the newest look counts
        for look in 1..=8 {
            cx.update(|_, cx| frame.update(cx, |frame, cx| frame.act(answer(look), cx)));
        }
        settle(cx);
        assert_eq!(state(frame, cx), State::Ask, "{name}");
        assert_eq!(focused(cx), "Cancel", "{name}: Enter has to back out");
        press(back, cx);
        assert_eq!(state(frame, cx), before, "{name}: backed out by {back}");
        assert_eq!(focused(cx), name, "{back}: the keyboard is back where it was");
    }
}

#[gpui::test]
fn on_about_every_question_starts_on_cancel_and_goes_back_to_its_link(cx: &mut TestAppContext) {
    let (frame, mut cx) = open(about(), cx);
    let cx = &mut cx;
    for (link, name) in [
        (Link::Back, "Undo the last install"),
        (Link::Out, "Remove everything"),
        (Link::Tidy, "Clean up"),
    ] {
        let key = Key::new(&dlpack_text::link_id(link));
        ask_and_back_out(key, name, &frame, cx);
    }
}

#[gpui::test]
fn on_the_finished_screen_too(cx: &mut TestAppContext) {
    let (frame, mut cx) = open(done(), cx);
    let cx = &mut cx;
    let key = dlpack_flows::FlowPanel::focus_key(Link::Back);
    ask_and_back_out(key, "Undo this install", &frame, cx);
}
