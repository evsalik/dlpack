//! A panel higher than the screen, in the real window: the wheel moves it and it stays where it was put,
//! another tab begins at its top, and what the keyboard comes to and a picture that opens are brought into
//! sight. The pretend screen is 1080 high, so the panel is made long: many mods.

use dlpack_kit::gpui::{ElementId, Entity, TestAppContext, VisualTestContext, point, px};
use dlpack_kit::{Key, Kit, KitOptions};
use dlpack_model::{Action, Model, Panel, Pictures};
use serde_json::{Value, json};

use crate::presses::alone;
use crate::{Args, Frame};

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
