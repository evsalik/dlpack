//! Buttons: what they add to their words, where they can be pressed, and the keys.

use dlpack_kit::gpui::{
    self, Context, IntoElement, Modifiers, MouseButton, Render, TestAppContext, VisualTestContext, Window,
    point, px,
};
use dlpack_kit::gpui::{ElementId, prelude::*};
use dlpack_kit::{Eye, Key, Kit, KitOptions, Link, Look, Sign, Type, root, spot};

/// Where each button's words begin, from the window's left, and the top of its line.
const X: f32 = 100.0;
const PLATE: f32 = 40.0;
const ARROW: f32 = 100.0;
const OFF: f32 = 160.0;
const NAME: f32 = 220.0;
const EYE: f32 = 280.0;
const UPPER: f32 = 340.0;
/// From one line to the next.
const LINES: f32 = 30.0;
const BOTH: [f32; 2] = [UPPER, UPPER + LINES];

#[derive(Default)]
struct Buttons {
    pressed: Vec<&'static str>,
    /// How many presses went down on what the buttons lie on.
    under: usize,
}

impl Render for Buttons {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        Kit::of(cx).frame(window);
        let button = |name: &'static str, look, off: bool, cx: &mut Context<Self>| {
            Link::new(name, name)
                .look(look)
                .off(off)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.pressed.push(name);
                    cx.notify();
                }))
        };
        let under = cx.listener(|this, _, _, _| this.under += 1);
        root(window, cx)
            .size_full()
            .on_mouse_down(MouseButton::Left, under)
            .child(spot(
                X,
                PLATE,
                button("plate", Look::Does(Some(Sign::Copy)), false, cx),
            ))
            .child(spot(X, ARROW, button("arrow", Look::Goes, false, cx)))
            .child(spot(X, OFF, button("off", Look::Does(None), true, cx)))
            .child(spot(
                X,
                NAME,
                button("name", Look::Goes, false, cx).name_of_row(true),
            ))
            .child(spot(X, EYE, Eye::new("eye", "See it in the game")))
            .child(spot(
                X,
                UPPER,
                button("upper", Look::Does(None), false, cx).among(UPPER, &BOTH),
            ))
            .child(spot(
                X,
                UPPER + LINES,
                button("lower", Look::Does(None), false, cx).among(UPPER + LINES, &BOTH),
            ))
    }
}

fn buttons(cx: &mut TestAppContext) -> (gpui::Entity<Buttons>, VisualTestContext) {
    cx.update(|cx| Kit::install(cx, KitOptions::default()).expect("the kit"));
    let (buttons, mut cx) = cx.add_window_view(|_, _| Buttons::default());
    cx.update(|window, _| window.activate_window());
    frames(&mut cx);
    (buttons, cx)
}

fn frames(cx: &mut VisualTestContext) {
    for _ in 0..3 {
        cx.run_until_parked_with_frame();
    }
}

fn width(cx: &mut VisualTestContext, words: &str, look: Look) -> f32 {
    cx.update(|window, cx| Link::look_width(&Kit::of(cx), window, words, Type::SMALL, 0.0, look))
}

/// What a press at `x`, `y` presses.
fn click(buttons: &gpui::Entity<Buttons>, cx: &mut VisualTestContext, x: f32, y: f32) -> Vec<&'static str> {
    buttons.update(cx, |b, _| b.pressed.clear());
    cx.simulate_mouse_move(point(px(x), px(y)), None, Modifiers::default());
    cx.simulate_click(point(px(x), px(y)), Modifiers::default());
    frames(cx);
    buttons.read_with(cx, |b, _| b.pressed.clone())
}

#[test]
fn what_each_look_adds_to_the_words() {
    assert_eq!(Look::Does(None).extra(), 20.0);
    assert_eq!(Look::Does(Some(Sign::Bin)).extra(), 38.0);
    assert_eq!(Look::Goes.extra(), 12.0);
    assert_eq!(Look::Unfolds.extra(), 16.0);
}

#[gpui::test]
fn a_plate_is_pressed_a_little_around_it(cx: &mut TestAppContext) {
    let (buttons, cx) = &mut buttons(cx);
    let look = Look::Does(Some(Sign::Copy));
    let w = width(cx, "plate", look);
    // a 22 px line, a plate of 24: 1 px over it and 1 px under, and 8 px more that nobody sees
    let (top, foot) = (PLATE - 1.0, PLATE + 23.0);
    for (x, y) in [
        (X + 1.0, top - 7.0),
        (X + w - 1.0, foot + 7.0),
        (X - 3.0, PLATE + 11.0),
        (X + w + 3.0, PLATE + 11.0),
    ] {
        assert_eq!(click(buttons, cx, x, y), ["plate"], "{x} {y}");
    }
    for (x, y) in [
        (X - 5.0, PLATE + 11.0),
        (X + w + 5.0, PLATE + 11.0),
        (X + 5.0, top - 9.0),
        (X + 5.0, foot + 9.0),
    ] {
        assert_eq!(click(buttons, cx, x, y), [] as [&str; 0], "{x} {y}");
    }
}

#[gpui::test]
fn words_with_an_arrow_are_pressed_on_the_plate_behind_them(cx: &mut TestAppContext) {
    let (buttons, cx) = &mut buttons(cx);
    let w = width(cx, "arrow", Look::Goes);
    let y = ARROW + 11.0;
    assert_eq!(click(buttons, cx, X - 11.0, y), ["arrow"]);
    assert_eq!(click(buttons, cx, X + w + 11.0, y), ["arrow"]);
    assert_eq!(click(buttons, cx, X - 13.0, y), [] as [&str; 0]);
    assert_eq!(click(buttons, cx, X + w + 13.0, y), [] as [&str; 0]);
}

#[gpui::test]
fn two_on_neighbouring_lines_share_what_is_between_them(cx: &mut TestAppContext) {
    let (buttons, cx) = &mut buttons(cx);
    let (foot, next) = (UPPER + 23.0, UPPER + LINES - 1.0);
    assert_eq!(next - foot, 6.0);
    for (y, name) in [
        (UPPER - 8.0, "upper"),
        (foot + 2.0, "upper"),
        (next - 2.0, "lower"),
        (next + 24.0 + 7.0, "lower"),
    ] {
        assert_eq!(click(buttons, cx, X + 10.0, y), [name], "{y}");
    }
}

/// What is held down has a look of its own, and it is drawn only if the button knows of the press.
#[gpui::test]
fn a_button_knows_while_it_is_held(cx: &mut TestAppContext) {
    let (buttons, cx) = &mut buttons(cx);
    for (name, y) in [("plate", PLATE), ("arrow", ARROW), ("name", NAME), ("eye", EYE)] {
        let at = point(px(X + 10.0), px(y + 11.0));
        let held = |cx: &mut VisualTestContext| {
            frames(cx);
            cx.update(|_, cx| Kit::of(cx).pressed(Key::new(&ElementId::from(name))))
        };
        cx.simulate_mouse_move(at, None, Modifiers::default());
        assert!(!held(cx), "{name}");
        cx.simulate_mouse_down(at, MouseButton::Left, Modifiers::default());
        assert!(held(cx), "{name}");
        cx.simulate_mouse_up(at, MouseButton::Left, Modifiers::default());
        assert!(!held(cx), "{name}");
        // and what is under it still hears nothing of it
        assert_eq!(buttons.read_with(cx, |b, _| b.under), 0, "{name}");
    }
}

#[gpui::test]
fn one_that_is_off_takes_no_press_and_no_tab_stop(cx: &mut TestAppContext) {
    let (buttons, cx) = &mut buttons(cx);
    assert_eq!(click(buttons, cx, X + 5.0, OFF + 11.0), [] as [&str; 0]);
    buttons.update(cx, |b, _| b.pressed.clear());
    let stands_on = |cx: &mut VisualTestContext, name: &'static str| {
        cx.update(|window, cx| {
            Kit::of(cx)
                .focus_handle(Key::new(&ElementId::from(name)), cx)
                .is_focused(window)
        })
    };
    for keys in ["tab", "enter", "tab", "space"] {
        cx.simulate_keystrokes(keys);
        frames(cx);
    }
    assert!(stands_on(cx, "arrow"));
    cx.simulate_keystrokes("tab");
    frames(cx);
    assert!(stands_on(cx, "name"), "the one that is off is not a stop");
    assert_eq!(
        buttons.read_with(cx, |b, _| b.pressed.clone()),
        ["plate", "arrow"]
    );
}
