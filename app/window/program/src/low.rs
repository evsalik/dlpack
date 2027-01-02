//! A panel higher than the screen, in the real window: the wheel moves it and it stays where it was put,
//! another tab begins at its top, and what the keyboard comes to and a picture that opens are brought into
//! sight. The pretend screen is 1080 high, so the panel is made long: many mods.

use dlpack_kit::gpui::{
    ElementId, Entity, Modifiers, MouseButton, ScrollDelta, ScrollEvent, TestAppContext, VisualTestContext,
    point, px,
};
use dlpack_kit::{Key, Kit, KitOptions, zoom};
use dlpack_model::flow::{Act, Link};
use dlpack_model::{Action, Model, Panel, Pictures};
use dlpack_text::BAR_WIDTH;
use serde_json::{Value, json};

use crate::presses::alone;
use crate::{Args, Frame, WIDTH};

const MODS: usize = 45;

/// The PC with the pack and forty-five mods more, each with a picture.
fn model() -> Model {
    let setup = include_str!("../../../model/tests/setups/installed-1080.json");
    let mut setup: Value = serde_json::from_str(setup).expect("a setup");
    let mods = setup["mods"].as_array_mut().expect("mods");
    mods.extend((0..MODS).map(|n| {
        json!({"name": format!("Extra {n}"), "group": "qol", "tip": "", "fps": "", "tab": "mods",
            "about": "", "start": false, "recommended": false})
    }));
    let mut model = Model::new();
    model.apply(Action::Load {
        setup: serde_json::from_value(setup).expect("the engine's setup"),
        picks: None,
    });
    let pictures = (0..MODS).map(|n| {
        (
            format!("mod-extra-{n}"),
            vec!["off".to_string(), "on".to_string()],
        )
    });
    model.apply(Action::Pictures(Pictures(pictures.collect())));
    model.apply(Action::Toggle(Panel::Mods));
    model
}

fn frames(cx: &mut VisualTestContext) {
    for _ in 0..3 {
        cx.update(|window, _| window.refresh());
        cx.run_until_parked_with_frame();
    }
}

fn settle(cx: &mut VisualTestContext) {
    frames(cx);
    cx.update(|_, cx| {
        let kit = Kit::of(cx);
        kit.stop();
        kit.advance(3000.0);
        kit.run();
    });
    frames(cx);
}

fn open(cx: &mut TestAppContext) -> (Entity<Frame>, VisualTestContext) {
    cx.update(|cx| Kit::install(cx, KitOptions::default()).expect("the kit"));
    let model = model();
    let view = model.view();
    let (frame, mut cx) = cx.add_window_view(|_, cx| {
        let mut frame = Frame::new(Args::default(), None, view, cx);
        frame.played = Some(model);
        frame
    });
    cx.update(|window, _| window.activate_window());
    settle(&mut cx);
    alone(&mut cx);
    settle(&mut cx);
    (frame, cx)
}

fn press(key: &str, cx: &mut VisualTestContext) {
    cx.simulate_keystrokes(key);
    settle(cx);
}

/// The keyboard comes to this one, as by the Tab key: with the ring, which is what says where it is seen.
fn come_to(id: &str, cx: &mut VisualTestContext) {
    let key = Key::new(&ElementId::Name(id.to_string().into()));
    cx.update(|window, cx| Kit::of(cx).focus_handle(key, cx).focus(window, cx));
    settle(cx);
    press("tab", cx);
    press("shift-tab", cx);
}

/// Where the ring was seen in the last picture: its upper and lower edge under the window's.
fn ring(cx: &mut VisualTestContext) -> (f32, f32) {
    // the kit says where it was in the picture before this one, so one more may be needed
    for _ in 0..3 {
        if let Some((_, ring)) = cx.update(|_, cx| Kit::of(cx).ring_drawn()) {
            return (f32::from(ring.top()), f32::from(ring.bottom()));
        }
        cx.update(|window, _| window.refresh());
        cx.run_until_parked_with_frame();
    }
    panic!("no ring is seen");
}

fn high(cx: &mut VisualTestContext) -> f32 {
    f32::from(cx.update(|window, _| window.viewport_size()).height)
}

#[gpui::test]
fn the_wheel_moves_the_panel_it_stays_and_another_tab_begins_at_its_top(cx: &mut TestAppContext) {
    let (frame, mut cx) = open(cx);
    let cx = &mut cx;
    assert_eq!(high(cx), 1080.0, "the panel is higher than the screen");
    come_to("settings-mod-Extra 0", cx);
    let at = ring(cx).0;
    let wheel = |by: f32, cx: &mut VisualTestContext| {
        cx.simulate_scroll(point(px(100.0), px(900.0)), point(px(0.0), px(by)));
        settle(cx);
    };
    wheel(-100.0, cx);
    assert_eq!(ring(cx).0, at - 100.0, "the wheel moved it");
    // on until the row the keyboard is on has left the screen: it stays there all the same
    wheel(-400.0, cx);
    assert_eq!(ring(cx).0, at - 500.0, "the wheel went on");
    settle(cx);
    assert_eq!(ring(cx).0, at - 500.0, "and there it stays");

    for panel in [Panel::Network, Panel::Mods] {
        cx.update(|_, cx| frame.update(cx, |frame, cx| frame.act(Action::Toggle(panel), cx)));
        settle(cx);
    }
    come_to("settings-mod-Extra 0", cx);
    assert_eq!(ring(cx).0, at, "opened again it begins at its top");
}

/// A mouse wheel tells lines, where a touchpad tells pixels.
#[gpui::test]
fn a_mouse_wheel_moves_the_panel_the_way_it_is_turned(cx: &mut TestAppContext) {
    let (_, mut cx) = open(cx);
    let cx = &mut cx;
    come_to("settings-mod-Extra 0", cx);
    let at = ring(cx).0;
    let turn = |lines: f32, cx: &mut VisualTestContext| {
        cx.simulate_event(ScrollEvent {
            position: point(px(100.0), px(900.0)),
            delta: ScrollDelta::Lines(point(0.0, lines)),
            ..Default::default()
        });
        settle(cx);
    };
    turn(-3.0, cx);
    let down = ring(cx).0;
    assert!(
        down < at,
        "turned down, the panel's lines move up: {at} then {down}"
    );
    turn(3.0, cx);
    assert_eq!(ring(cx).0, at, "and back");
}

/// Where a screen reader says this is, its upper and lower edge under the window's: the ring, which says it
/// elsewhere, goes away once the pointer is used.
fn place(label: &str, cx: &mut VisualTestContext) -> (f32, f32) {
    let tree = cx.update(|window, _| window.last_a11y_tree_update().cloned().expect("a tree"));
    let mut nodes = tree.nodes.iter().map(|(_, node)| node);
    let node = nodes.find(|node| node.label() == Some(label));
    let place = node.expect("it is read").bounds().expect("a place");
    let scale = f64::from(cx.update(|window, _| window.scale_factor()));
    ((place.y0 / scale) as f32, (place.y1 / scale) as f32)
}

#[gpui::test]
fn the_bar_s_handle_takes_the_panel_with_the_pointer(cx: &mut TestAppContext) {
    let (_, mut cx) = open(cx);
    let cx = &mut cx;
    cx.simulate_accessibility_activation();
    settle(cx);
    let row = |cx: &mut VisualTestContext| place("See Extra 0 in the game", cx).0;
    let at = row(cx);
    // in the right margin, level with the panel's first line, where the handle of a panel not yet moved is
    let x = px((WIDTH - BAR_WIDTH / 2.0) * zoom());
    let y = px(place("More FPS", cx).1);
    let held = Some(MouseButton::Left);
    cx.simulate_mouse_down(point(x, y), MouseButton::Left, Modifiers::none());
    settle(cx);
    assert_eq!(row(cx), at, "taken by its handle, nothing moves yet");
    cx.simulate_mouse_move(point(x, y + px(100.0)), held, Modifiers::none());
    settle(cx);
    let moved = at - row(cx);
    assert!(
        moved > 100.0,
        "the panel is longer than what is seen of it, so it goes further than the pointer: {moved}"
    );
    cx.simulate_mouse_move(point(x, y), held, Modifiers::none());
    settle(cx);
    assert_eq!(row(cx), at, "and back with it");
    cx.simulate_mouse_up(point(x, y), MouseButton::Left, Modifiers::none());
    cx.simulate_mouse_move(point(x, y + px(100.0)), None, Modifiers::none());
    settle(cx);
    assert_eq!(row(cx), at, "let go, it stays");
}

#[gpui::test]
fn what_the_tab_key_comes_to_is_brought_into_sight(cx: &mut TestAppContext) {
    let (_, mut cx) = open(cx);
    let cx = &mut cx;
    come_to("settings-mod-Extra 0", cx);
    // the switches and eyes of the mods after it, down to the last, far past the screen's lower edge
    for n in 1..2 * MODS {
        cx.simulate_keystrokes("tab");
        frames(cx);
        let (top, foot) = ring(cx);
        assert!(
            top >= 0.0 && foot <= high(cx),
            "after {n} steps the ring is at {top}..{foot}"
        );
    }
}

#[gpui::test]
fn take_me_there_brings_all_that_is_changed_into_sight(cx: &mut TestAppContext) {
    let (frame, mut cx) = open(cx);
    let cx = &mut cx;
    cx.simulate_accessibility_activation();
    let changed = [MODS - 15, MODS - 1].map(|n| format!("Extra {n}"));
    let mut actions = changed.clone().map(Action::Mod).to_vec();
    actions.push(Action::Flow(Act::Link(Link::Plan)));
    for action in actions {
        cx.update(|_, cx| frame.update(cx, |frame, cx| frame.act(action, cx)));
        settle(cx);
    }
    let (top, foot) = place("Take me there", cx);
    let link = point(px(60.0 * zoom()), px((top + foot) / 2.0));
    cx.simulate_click(link, Modifiers::none());
    settle(cx);
    for name in changed {
        let (top, foot) = place(&format!("See {name} in the game"), cx);
        assert!(
            top >= 0.0 && foot <= high(cx),
            "the row of {name} is at {top}..{foot}"
        );
    }
}

#[gpui::test]
fn a_picture_that_opens_low_down_takes_the_panel_with_it(cx: &mut TestAppContext) {
    let (_, mut cx) = open(cx);
    let cx = &mut cx;
    come_to(&format!("settings-mod-Extra {}-eye", MODS - 1), cx);
    let at = ring(cx).0;
    press("enter", cx);
    assert!(
        ring(cx).0 < at,
        "the panel moved up to show the picture under the row: {} then {}",
        at,
        ring(cx).0
    );
}
