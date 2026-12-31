//! A picked choice that opens a slider, its slider with a box, under real key presses and a real pointer, in
//! a window that nobody sees.

use dlpack_kit::gpui::{self, Context, IntoElement, Render, TestAppContext, VisualTestContext, Window, div};
use dlpack_kit::gpui::{ElementId, Modifiers, point, prelude::*, px};
use dlpack_kit::{Key, Kit, KitOptions, Label, NumberBox, Plates, Slider, root, spot};

#[derive(Default)]
struct Parts {
    picked: usize,
    open: bool,
    tuned: usize,
    at: usize,
    typed: Vec<String>,
    /// Escapes that reached the window.
    escapes: usize,
}

/// The slider stands off the window's edge: the pointer's place counts from its track.
const SLIDER_X: f32 = 16.0;

fn slider_id() -> ElementId {
    "slider".into()
}

fn box_id() -> ElementId {
    "box".into()
}

impl Render for Parts {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        Kit::of(cx).frame(window);
        let plates = Plates::new("plates")
            .choices(["6000", "Game's own"])
            .picked(self.picked)
            .tuning(self.open)
            .on_tune(cx.listener(|this, _: &usize, _, cx| {
                this.open = !this.open;
                this.tuned += 1;
                cx.notify();
            }))
            .on_pick(cx.listener(|this, n: &usize, _, cx| {
                this.picked = *n;
                cx.notify();
            }));
        let slider = Slider::new(slider_id(), 62)
            .width(416.0)
            .apart(0.72)
            .page(10)
            .at(self.at)
            .labels([
                Label::new(0, "6000"),
                Label::new(60, "12000").unnamed(),
                Label::new(61, "Game's own"),
            ])
            .on_slide(cx.listener(|this, place: &usize, _, cx| {
                this.at = *place;
                cx.notify();
            }))
            .on_digit(|digit, window, cx| {
                NumberBox::type_into(&box_id(), digit.to_string(), window, cx);
            });
        let number = NumberBox::new(box_id(), "7500")
            .width(64.0)
            .escape_reverts()
            .on_done(cx.listener(|this, text: &str, _, cx| {
                this.typed.push(text.to_string());
                cx.notify();
            }));
        let escaped = cx.listener(|this, ev: &gpui::KeyDownEvent, _, _| {
            if ev.keystroke.key == "escape" {
                this.escapes += 1;
            }
        });
        root(window, cx).size_full().child(
            div()
                .size_full()
                .on_key_down(escaped)
                .child(spot(0.0, 0.0, plates))
                .child(spot(SLIDER_X, 50.0, slider))
                .child(spot(440.0, 50.0, number)),
        )
    }
}

fn parts(cx: &mut TestAppContext) -> (gpui::Entity<Parts>, VisualTestContext) {
    cx.update(|cx| Kit::install(cx, KitOptions::default()).expect("the kit"));
    let (parts, mut cx) = cx.add_window_view(|_, _| Parts::default());
    cx.update(|window, _| window.activate_window());
    frames(&mut cx);
    (parts, cx)
}

fn frames(cx: &mut VisualTestContext) {
    for _ in 0..3 {
        cx.run_until_parked_with_frame();
    }
}

fn press(cx: &mut VisualTestContext, keys: &str) {
    cx.simulate_keystrokes(keys);
    frames(cx);
}

fn click(cx: &mut VisualTestContext, x: f32, y: f32) {
    cx.simulate_click(point(px(x), px(y)), Modifiers::none());
    frames(cx);
}

fn focus(cx: &mut VisualTestContext, id: ElementId) {
    cx.update(|window, cx| Kit::of(cx).focus_handle(Key::new(&id), cx).focus(window, cx));
    frames(cx);
}

#[gpui::test]
fn a_press_on_the_picked_choice_opens_and_on_another_picks(cx: &mut TestAppContext) {
    let (parts, mut cx) = parts(cx);
    click(&mut cx, 10.0, 16.0);
    cx.read(|cx| {
        let p = parts.read(cx);
        assert_eq!((p.picked, p.open, p.tuned), (0, true, 1));
    });
    // Enter and Space open and shut it too, the arrows pick as ever
    press(&mut cx, "enter");
    cx.read(|cx| assert_eq!((parts.read(cx).open, parts.read(cx).tuned), (false, 2)));
    press(&mut cx, "space");
    cx.read(|cx| assert_eq!((parts.read(cx).open, parts.read(cx).tuned), (true, 3)));
    press(&mut cx, "right");
    cx.read(|cx| assert_eq!((parts.read(cx).picked, parts.read(cx).tuned), (1, 3)));
}

#[gpui::test]
fn the_knob_goes_by_keys_and_by_its_labels(cx: &mut TestAppContext) {
    let (parts, mut cx) = parts(cx);
    focus(&mut cx, slider_id());
    let at = |cx: &mut VisualTestContext| cx.read(|cx| parts.read(cx).at);
    press(&mut cx, "right");
    press(&mut cx, "pageup");
    assert_eq!(at(&mut cx), 11);
    press(&mut cx, "end");
    assert_eq!(at(&mut cx), 61);
    press(&mut cx, "left");
    assert_eq!(at(&mut cx), 60);
    press(&mut cx, "home");
    // the words under the track, at the right end and under the end of the numbers
    click(&mut cx, SLIDER_X + 400.0, 50.0 + Slider::LABELS_TOP + 9.0);
    assert_eq!(at(&mut cx), 61);
    click(
        &mut cx,
        SLIDER_X + 8.0 + 400.0 * 0.72,
        50.0 + Slider::LABELS_TOP + 9.0,
    );
    assert_eq!(at(&mut cx), 60);
    click(&mut cx, SLIDER_X + 8.0 + 400.0 * 0.18, 62.0);
    assert_eq!(at(&mut cx), 15);
}

#[gpui::test]
fn a_digit_on_the_knob_goes_on_in_the_box(cx: &mut TestAppContext) {
    let (parts, mut cx) = parts(cx);
    focus(&mut cx, slider_id());
    press(&mut cx, "9");
    cx.simulate_input("000");
    frames(&mut cx);
    press(&mut cx, "enter");
    cx.read(|cx| assert_eq!(parts.read(cx).typed, ["9000"]));
}

#[gpui::test]
fn the_first_escape_in_a_changed_box_brings_the_old_number_back(cx: &mut TestAppContext) {
    let (parts, mut cx) = parts(cx);
    focus(&mut cx, box_id());
    cx.simulate_input("12");
    frames(&mut cx);
    press(&mut cx, "escape");
    cx.read(|cx| assert_eq!(parts.read(cx).escapes, 0));
    press(&mut cx, "escape");
    cx.read(|cx| assert_eq!(parts.read(cx).escapes, 1));
    press(&mut cx, "enter");
    cx.read(|cx| assert!(parts.read(cx).typed.is_empty()));
}

/// The keys every box of Windows has, on a Russian keyboard too, and a click puts the caret where it is made.
#[gpui::test]
fn the_box_is_edited_as_any_box_of_windows(cx: &mut TestAppContext) {
    let (parts, mut cx) = parts(cx);
    // what the box hands over at Enter, after these keys in it
    let edit = |keys: &str, cx: &mut VisualTestContext| {
        focus(cx, box_id());
        press(cx, keys);
        press(cx, "enter");
        cx.update(|_, cx| parts.update(cx, |parts, _| parts.typed.pop()))
    };
    let is = |text: &str| Some(text.to_string());
    assert_eq!(edit("home delete", &mut cx), is("500"));
    // one to the left, and with Shift one more is selected on the way
    assert_eq!(edit("end left delete", &mut cx), is("750"));
    assert_eq!(edit("end shift-left shift-left 9", &mut cx), is("759"));
    assert_eq!(edit("home end 9", &mut cx), is("75009"));
    assert_eq!(edit("end ctrl-left delete", &mut cx), is("500"));
    assert_eq!(edit("end ctrl-a 6", &mut cx), is("6"));
    // cut takes what is selected out, and nothing when nothing is
    assert_eq!(edit("ctrl-a ctrl-x", &mut cx), is(""));
    assert_eq!(edit("home ctrl-x", &mut cx), None);
    assert_eq!(edit("ctrl-a ctrl-x ctrl-v ctrl-v", &mut cx), is("75007500"));
    assert_eq!(edit("ctrl-ф ctrl-ч ctrl-м ctrl-м", &mut cx), is("75007500"));
    // copy takes what is selected and leaves it there, and Shift+Home selects back to the start
    assert_eq!(edit("end shift-left ctrl-c home ctrl-v", &mut cx), is("07500"));
    assert_eq!(
        edit("end shift-left shift-left ctrl-с home ctrl-v", &mut cx),
        is("007500")
    );
    assert_eq!(edit("end left shift-home 9", &mut cx), is("90"));
    // a click behind the number, then a letter: it goes where the click was
    click(&mut cx, 440.0 + 60.0, 50.0 + 12.0);
    press(&mut cx, "1");
    press(&mut cx, "enter");
    assert_eq!(
        cx.update(|_, cx| parts.update(cx, |parts, _| parts.typed.pop())),
        is("75001")
    );
}
