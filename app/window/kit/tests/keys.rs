//! The parts under real key presses, in a window that nobody sees.

use dlpack_kit::gpui::{self, Context, IntoElement, Render, TestAppContext, VisualTestContext, Window, div};
use dlpack_kit::gpui::{ElementId, prelude::*};
use dlpack_kit::{Key, Kit, KitOptions, Link, NumberBox, Plates, Tabs, root};

/// A window with one of each, and what was done in it.
#[derive(Default)]
struct Parts {
    group: usize,
    picked: Option<usize>,
    /// "Fine-tune": pressed, it goes and two others stand in its place.
    fine: bool,
    typed: Vec<String>,
    /// The panel with the box is shut.
    shut: bool,
}

impl Render for Parts {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        Kit::of(cx).frame(window);
        let mut all = div()
            .child(Link::new("first", "First"))
            .child(
                Tabs::thin("groups")
                    .tabs(["Performance", "Interface", "Sound"])
                    .open(Some(self.group))
                    .on_pick(cx.listener(|this, n: &usize, _, cx| {
                        this.group = *n;
                        cx.notify();
                    })),
            )
            .child(
                Plates::new("preset")
                    .choices(["Low", "High"])
                    .picked(self.picked)
                    .on_pick(cx.listener(|this, n: &usize, _, cx| {
                        this.picked = Some(*n);
                        cx.notify();
                    })),
            );
        if self.fine {
            all = all
                .child(Link::new("shadows", "Shadows"))
                .child(Link::new("water", "Water"));
        } else {
            all = all.child(
                Link::new("fine", "Fine-tune").on_click(cx.listener(|this, _, _, cx| {
                    this.fine = true;
                    cx.notify();
                })),
            );
        }
        if !self.shut {
            all = all.child(NumberBox::new("box", "90").on_done({
                let this = cx.entity().downgrade();
                move |text, _, cx| {
                    let text = text.to_string();
                    let _ = this.update(cx, |this, _| this.typed.push(text));
                }
            }));
        }
        root(window, cx)
            .size_full()
            .child(all.child(Link::new("last", "Last")))
    }
}

fn parts(cx: &mut TestAppContext) -> (gpui::Entity<Parts>, VisualTestContext) {
    cx.update(|cx| Kit::install(cx, KitOptions::default()).expect("the kit"));
    let (parts, mut cx) = cx.add_window_view(|_, _| Parts::default());
    cx.update(|window, _| window.activate_window());
    frames(&mut cx);
    (parts, cx)
}

/// A few pictures, as a screen takes them: what waits for the next one happens.
fn frames(cx: &mut VisualTestContext) {
    for _ in 0..3 {
        cx.run_until_parked_with_frame();
    }
}

/// Presses the keys one after another, each in a picture of its own.
fn press(cx: &mut VisualTestContext, keys: &str) {
    for key in keys.split(' ') {
        cx.simulate_keystrokes(key);
        frames(cx);
    }
}

fn stands_on(cx: &mut VisualTestContext, key: Key) -> bool {
    cx.update(|window, cx| Kit::of(cx).focus_handle(key, cx).is_focused(window))
}

fn id(name: &'static str) -> Key {
    Key::new(&ElementId::from(name))
}

#[gpui::test]
fn the_kinds_of_mod_are_one_stop_and_arrows_go_round_them(cx: &mut TestAppContext) {
    let (parts, cx) = &mut parts(cx);
    press(cx, "tab tab");
    assert!(stands_on(cx, Tabs::key("groups", 0)));
    press(cx, "right");
    assert_eq!(parts.read_with(cx, |p, _| p.group), 1);
    assert!(stands_on(cx, Tabs::key("groups", 1)));
    press(cx, "right right");
    assert_eq!(parts.read_with(cx, |p, _| p.group), 0);
    press(cx, "left");
    assert_eq!(parts.read_with(cx, |p, _| p.group), 2);
    // the next stop is behind all three, and the way back leads to the open one
    press(cx, "tab");
    assert!(stands_on(cx, id("preset")));
    press(cx, "shift-tab");
    assert!(stands_on(cx, Tabs::key("groups", 2)));
    press(cx, "shift-tab");
    assert!(stands_on(cx, id("first")));
}

#[gpui::test]
fn space_picks_where_nothing_is_picked(cx: &mut TestAppContext) {
    let (parts, cx) = &mut parts(cx);
    press(cx, "tab tab tab space");
    assert_eq!(parts.read_with(cx, |p, _| p.picked), Some(0));
    press(cx, "right");
    assert_eq!(parts.read_with(cx, |p, _| p.picked), Some(1));
    // what is picked stays when it is pressed
    press(cx, "enter");
    assert_eq!(parts.read_with(cx, |p, _| p.picked), Some(1));
}

#[gpui::test]
fn tab_goes_on_from_a_link_that_has_gone(cx: &mut TestAppContext) {
    let (parts, cx) = &mut parts(cx);
    press(cx, "tab tab tab tab");
    assert!(stands_on(cx, id("fine")));
    press(cx, "enter");
    assert!(parts.read_with(cx, |p, _| p.fine));
    press(cx, "tab");
    assert!(stands_on(cx, id("shadows")));
}

#[gpui::test]
fn tab_goes_on_from_a_box_that_enter_was_pressed_in(cx: &mut TestAppContext) {
    let (parts, cx) = &mut parts(cx);
    press(cx, "tab tab tab tab tab");
    assert!(stands_on(cx, id("box")));
    press(cx, "backspace enter");
    assert!(!stands_on(cx, id("box")));
    assert_eq!(parts.read_with(cx, |p, _| p.typed.clone()), [""]);
    press(cx, "tab");
    assert!(stands_on(cx, id("last")));
}

#[gpui::test]
fn a_number_half_typed_is_kept_when_its_panel_shuts(cx: &mut TestAppContext) {
    let (parts, cx) = &mut parts(cx);
    press(cx, "tab tab tab tab tab backspace 8");
    assert!(parts.read_with(cx, |p, _| p.typed.is_empty()));
    // as Escape does it: the panel goes, and the keyboard goes to what opened it
    cx.update(|window, cx| {
        parts.update(cx, |p, cx| {
            p.shut = true;
            cx.notify();
        });
        Kit::of(cx).focus_handle(id("first"), cx).focus(window, cx);
    });
    frames(cx);
    assert_eq!(parts.read_with(cx, |p, _| p.typed.clone()), ["8"]);
}
