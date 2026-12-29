//! The drawer under a row, by keys and as a screen reader hears it, in the real window with the real model.

use dlpack_kit::gpui::accesskit::{Node, Role};
use dlpack_kit::gpui::{ElementId, Entity, TestAppContext, VisualTestContext};
use dlpack_kit::{Key, Kit, KitOptions};
use dlpack_model::view::{Control, TuneView};
use dlpack_model::{Action, GraphicsPart, Model, Panel, Pictures};
use serde_json::json;

use crate::{Args, Frame};

/// The measured PC with a stretch for the draw distance, on Graphics, Detail.
fn model() -> Model {
    let setup = include_str!("../../../model/tests/setups/measured-1080.json");
    let mut setup: serde_json::Value = serde_json::from_str(setup).expect("a setup");
    setup["exact"] = json!([{"id": "farz", "line": "r_farz", "from": 6000, "to": 12000, "step": 100,
        "unit": "", "at": {"6000": 6000}, "last": "default"}]);
    let mut model = Model::new();
    model.apply(Action::Load {
        setup: serde_json::from_value(setup).expect("the engine's setup"),
        picks: None,
    });
    model.apply(Action::Pictures(Pictures(
        [(
            "farz".to_string(),
            vec!["6000".to_string(), "default".to_string()],
        )]
        .into(),
    )));
    model.apply(Action::Toggle(Panel::Graphics));
    model.apply(Action::Part(GraphicsPart::Detail));
    model
}

fn open(cx: &mut TestAppContext) -> (Entity<Frame>, VisualTestContext) {
    cx.update(|cx| Kit::install(cx, KitOptions::default()).expect("the kit"));
    window(cx)
}

/// One more window, with the kit installed already.
fn window(cx: &mut TestAppContext) -> (Entity<Frame>, VisualTestContext) {
    let model = model();
    let view = model.view();
    let (frame, mut cx) = cx.add_window_view(|_, cx| {
        let mut frame = Frame::new(Args::default(), None, view, cx);
        frame.played = Some(model);
        frame
    });
    cx.update(|window, _| window.activate_window());
    cx.simulate_accessibility_activation();
    frames(&mut cx);
    (frame, cx)
}

fn frames(cx: &mut VisualTestContext) {
    for _ in 0..3 {
        cx.update(|window, _| window.refresh());
        cx.run_until_parked_with_frame();
    }
}

fn press(keys: &str, cx: &mut VisualTestContext) {
    for key in keys.split(' ') {
        cx.simulate_keystrokes(key);
        frames(cx);
    }
}

fn focus(id: &str, cx: &mut VisualTestContext) {
    let key = Key::new(&ElementId::Name(id.to_string().into()));
    cx.update(|window, cx| {
        let kit = Kit::of(cx);
        kit.focus_handle(key, cx).focus(window, cx);
    });
    frames(cx);
}

/// What has the keyboard, as a screen reader is told of it.
fn focused(cx: &mut VisualTestContext) -> Node {
    let tree = cx.update(|window, _| window.last_a11y_tree_update().cloned().expect("a tree"));
    let at = tree.nodes.iter().find(|(id, _)| *id == tree.focus);
    at.expect("the focus").1.clone()
}

/// The choices of numbers that open something, as a screen reader is told of them: buttons with a yes or a no.
fn openers(cx: &mut VisualTestContext) -> Vec<Node> {
    let tree = cx.update(|window, _| window.last_a11y_tree_update().cloned().expect("a tree"));
    let nodes = tree.nodes.iter().map(|(_, node)| node);
    let opens = nodes.filter(|node| node.role() == Role::Button && node.is_expanded().is_some());
    let numbers = opens.filter(|node| label(node).starts_with(|c: char| c.is_ascii_digit()));
    numbers.cloned().collect()
}

fn picked(cx: &mut VisualTestContext) -> Node {
    openers(cx)
        .into_iter()
        .next()
        .expect("a choice that opens something")
}

fn tune(frame: &Entity<Frame>, cx: &mut VisualTestContext) -> TuneView {
    let view = cx.update(|_, cx| frame.read(cx).played.as_ref().expect("a model").view());
    let rows = view.rows.expect("rows");
    let row = rows.rows.into_iter().find(|row| row.name == "Draw distance");
    match row.expect("the row").control {
        Control::Choice(choice) => *choice.tune.expect("a drawer"),
        _ => panic!("no choices"),
    }
}

fn label(node: &Node) -> &str {
    node.label().unwrap_or_default()
}

const PICK: &str = "settings-set-farz-pick";

#[gpui::test]
fn enter_opens_it_the_knob_has_the_keyboard_and_escape_goes_back(cx: &mut TestAppContext) {
    let (frame, cx) = &mut open(cx);
    focus(PICK, cx);
    assert_eq!(picked(cx).is_expanded(), Some(false));
    press("enter", cx);
    assert!(tune(&frame.clone(), cx).open);
    assert_eq!(picked(cx).is_expanded(), Some(true));
    let knob = focused(cx);
    assert_eq!(knob.role(), Role::Slider);
    assert_eq!(label(&knob), "Draw distance");
    assert_eq!(knob.value(), Some("6000"));
    assert_eq!(knob.description(), Some("recommended 6000"));
    assert_eq!(
        (knob.min_numeric_value(), knob.max_numeric_value()),
        (Some(6000.0), Some(12000.0))
    );
    // the ring is all inside the window, at the left end of the track and at the right
    for keys in ["home", "end"] {
        press(keys, cx);
        let ring = cx.update(|_, cx| Kit::of(cx).ring_drawn());
        let (_, ring) = ring.expect("a ring");
        assert!(f32::from(ring.left()) >= 0.0 && f32::from(ring.right()) <= crate::WIDTH);
    }
    assert_eq!(focused(cx).value(), Some("Game's own"));
    assert_eq!(tune(&frame.clone(), cx).text, "Own");

    press("home right right pageup", cx);
    assert_eq!(tune(&frame.clone(), cx).text, "7200");
    press("pagedown left", cx);
    assert_eq!(tune(&frame.clone(), cx).text, "6100");

    press("escape", cx);
    assert!(!tune(&frame.clone(), cx).open);
    let back = focused(cx);
    assert!(label(&back).starts_with("6100"), "{back:?}");
    assert_eq!(picked(cx).is_expanded(), Some(false));
    // the space bar does as Enter does, and Enter on the choice shuts it again
    press("space", cx);
    assert_eq!(focused(cx).role(), Role::Slider);
    focus(PICK, cx);
    press("enter", cx);
    assert!(!tune(&frame.clone(), cx).open);
}

#[gpui::test]
fn a_digit_on_the_knob_types_in_the_box_and_escape_there_brings_the_number_back(cx: &mut TestAppContext) {
    let (frame, cx) = &mut open(cx);
    focus(PICK, cx);
    press("enter 7", cx);
    let typing = focused(cx);
    assert_eq!(typing.role(), Role::TextInput);
    assert_eq!(typing.value(), Some("7"));
    cx.simulate_input("500");
    frames(cx);
    press("enter", cx);
    assert_eq!(tune(&frame.clone(), cx).text, "7500");

    focus("settings-set-farz-slide", cx);
    press("9", cx);
    press("escape", cx);
    // the first Escape was the box's
    assert!(tune(&frame.clone(), cx).open);
    assert_eq!(focused(cx).value(), Some("7500"));
    press("escape", cx);
    assert!(!tune(&frame.clone(), cx).open);
    assert!(label(&focused(cx)).starts_with("7500"));

    // out of the stretch: refused, the old number back, the reason until something is typed
    press("enter 9", cx);
    cx.simulate_input("00");
    press("enter", cx);
    let t = tune(&frame.clone(), cx);
    assert_eq!(
        (t.text.as_str(), t.refused.as_deref()),
        ("7500", Some("6000 to 12000 only"))
    );
    focus("settings-set-farz-slide", cx);
    press("tab", cx);
    cx.simulate_input("8");
    frames(cx);
    assert_eq!(tune(&frame.clone(), cx).refused, None);
}

#[gpui::test]
fn tab_goes_from_the_choice_to_the_knob_the_box_and_on(cx: &mut TestAppContext) {
    let (_, cx) = &mut open(cx);
    focus(PICK, cx);
    press("enter", cx);
    focus(PICK, cx);
    press("tab", cx);
    assert_eq!(focused(cx).role(), Role::Slider);
    press("tab", cx);
    let number = focused(cx);
    assert_eq!(
        (number.role(), label(&number)),
        (Role::TextInput, "Draw distance")
    );
    press("tab", cx);
    assert!(!matches!(focused(cx).role(), Role::Slider | Role::TextInput));
}

/// The window is higher by the drawer, also with the picture of the row under it, and Escape shuts the drawer
/// before the picture.
#[gpui::test]
fn the_window_is_higher_by_the_drawer_and_escape_shuts_it_before_the_picture(cx: &mut TestAppContext) {
    let (frame, cx) = &mut open(cx);
    let height = |cx: &mut VisualTestContext| cx.update(|window, _| f32::from(window.viewport_size().height));
    let shut = height(cx);
    focus(PICK, cx);
    press("enter", cx);
    assert_eq!(height(cx), shut + 62.0);
    focus("settings-set-farz-eye", cx);
    press("enter", cx);
    let both = height(cx);
    assert!(both > shut + 200.0, "{both}");
    press("escape", cx);
    assert!(!tune(&frame.clone(), cx).open);
    assert_eq!(height(cx), both - 62.0);
    press("escape", cx);
    assert_eq!(height(cx), shut);
}

/// Without a stretch for it a row is what it was.
#[gpui::test]
fn a_row_without_a_stretch_has_no_arrow(cx: &mut TestAppContext) {
    let (_, cx) = &mut open(cx);
    let names: Vec<String> = openers(cx).iter().map(|n| label(n).to_string()).collect();
    assert_eq!(names.len(), 1, "{names:?}");
}

/// With finer steps the hero voices have their plates and the drawer, with a box.
#[gpui::test]
fn the_hero_voices_have_the_drawer_with_its_box(cx: &mut TestAppContext) {
    let (frame, cx) = &mut open(cx);
    let setup = include_str!("../../../model/tests/setups/measured-1080.json");
    let mut setup: serde_json::Value = serde_json::from_str(setup).expect("a setup");
    let steps: Vec<_> = (5..=20)
        .map(|n| json!({"id": n * 5, "label": format!("{}%", n * 5), "tip": ""}))
        .collect();
    let mods = setup["choiceMods"].as_array_mut().expect("rows of choices");
    mods.retain(|row| row["id"] != "voice");
    mods.push(
        json!({"mod": "Voice lines", "id": "voice", "name": "Hero voices", "tab": "sound",
        "rec": 100, "recommended": false, "options": steps}),
    );
    let mut with = Model::new();
    with.apply(Action::Load {
        setup: serde_json::from_value(setup).expect("the engine's setup"),
        picks: None,
    });
    with.apply(Action::Toggle(Panel::Sound));
    frame.update(cx, |frame, cx| {
        frame.shows(with.view());
        frame.played = Some(with);
        cx.notify();
    });
    frames(cx);
    focus("settings-set-voice-pick", cx);
    press("enter", cx);
    press("left tab", cx);
    let number = focused(cx);
    assert_eq!((number.role(), label(&number)), (Role::TextInput, "Hero voices"));
    assert_eq!(number.value(), Some("95%"));
    cx.simulate_input("68");
    press("enter", cx);
    focus("settings-set-voice-box", cx);
    assert_eq!(focused(cx).value(), Some("70%"));
    cx.simulate_input("24");
    press("enter", cx);
    focus("settings-set-voice-box", cx);
    let refused = focused(cx);
    assert_eq!(
        (refused.value(), refused.description()),
        (Some("70%"), Some("25 to 100 only"))
    );
}

/// Types `digits` one by one into the box that has the keyboard, with a picture after each and `between` ms
/// of the kit's clock between two.
fn type_slowly(digits: &str, between: f64, cx: &mut VisualTestContext) {
    for digit in digits.chars() {
        cx.simulate_input(&digit.to_string());
        frames(cx);
        cx.update(|_, cx| Kit::of(cx).advance(between));
        frames(cx);
    }
}

fn clock(cx: &mut VisualTestContext, what: impl FnOnce(&Kit)) {
    cx.update(|_, cx| what(&Kit::of(cx)));
}

/// Whatever of its arrival a panel has behind it when somebody begins to type into a box in it, from
/// above or from the side, every digit stays.
#[gpui::test]
fn digits_typed_while_a_panel_comes_in_are_kept(cx: &mut TestAppContext) {
    cx.update(|cx| Kit::install(cx, KitOptions::default()).expect("the kit"));
    for from_the_side in [false, true] {
        // past the end of the longest arrival, a picture at a time
        for ms in (0..=320).step_by(16) {
            for between in [0.0, 100.0] {
                let (frame, cx) = &mut window(cx);
                let mut with = model();
                with.apply(Action::Part(GraphicsPart::Main));
                with.apply(Action::Pick {
                    id: "res".into(),
                    value: "custom".into(),
                });
                let open = with.view();
                let was = if from_the_side {
                    Panel::Sound
                } else {
                    Panel::Graphics
                };
                with.apply(Action::Toggle(was));
                let before = with.view();
                with.apply(Action::Toggle(Panel::Graphics));
                frame.update(cx, |frame, cx| {
                    frame.shows(before);
                    cx.notify();
                });
                frames(cx);
                // as after a click: after a key nothing comes in, it is just there
                clock(cx, |kit| {
                    kit.pointer_down();
                    kit.stop();
                    kit.advance(2000.0);
                });
                frames(cx);
                frame.update(cx, |frame, cx| {
                    frame.shows(open);
                    frame.played = Some(with);
                    cx.notify();
                });
                frames(cx);
                clock(cx, |kit| kit.advance(f64::from(ms)));
                frames(cx);
                focus("settings-set-res-width", cx);
                type_slowly("1280", between, cx);
                assert_eq!(
                    focused(cx).value(),
                    Some("1280"),
                    "from the side: {from_the_side}, after {ms} ms, {between} ms between digits"
                );
                clock(cx, |kit| kit.run());
                cx.update(|window, _| window.remove_window());
            }
        }
    }
}
