//! Where the line of a picture starts, in a window that nobody sees: each place has its own until
//! the line is moved.

use dlpack_kit::gpui::accesskit::{Role, TreeUpdate};
use dlpack_kit::gpui::prelude::*;
use dlpack_kit::gpui::{
    self, Context, IntoElement, Modifiers, Render, TestAppContext, VisualTestContext, Window, div, point, px,
};
use dlpack_kit::{GamePicture, Kit, KitOptions, Side, root};

/// A picture at the window's upper left corner, 504 wide and 284 high.
struct Picture {
    start: Option<u8>,
}

impl Render for Picture {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        Kit::of(cx).frame(window);
        let picture = GamePicture::new("game", "Lighting, before and after", Side::new(None, "Off"))
            .against(Side::new(None, "On"))
            .start(self.start);
        root(window, cx)
            .size_full()
            .child(div().relative().child(picture))
    }
}

fn window(cx: &mut TestAppContext, start: Option<u8>) -> (gpui::Entity<Picture>, VisualTestContext) {
    cx.update(|cx| Kit::install(cx, KitOptions::default()).expect("the kit"));
    let (view, cx) = cx.add_window_view(|_, _| Picture { start });
    let mut cx = cx.clone();
    cx.update(|window, _| window.activate_window());
    cx.simulate_accessibility_activation();
    frames(&mut cx);
    (view, cx)
}

fn frames(cx: &mut VisualTestContext) {
    for _ in 0..3 {
        cx.update(|window, _| window.refresh());
        cx.run_until_parked_with_frame();
    }
}

/// Where the line is told to be, in percent.
fn line(cx: &mut VisualTestContext) -> f64 {
    frames(cx);
    let tree: TreeUpdate = cx.update(|window, _| window.last_a11y_tree_update().cloned().expect("a tree"));
    tree.nodes
        .iter()
        .map(|(_, node)| node)
        .find(|node| node.role() == Role::Slider)
        .and_then(|node| node.numeric_value())
        .expect("a value")
}

fn another(view: &gpui::Entity<Picture>, cx: &mut VisualTestContext, start: Option<u8>) {
    view.update(cx, |this, cx| {
        this.start = start;
        cx.notify();
    });
}

#[gpui::test]
fn a_line_nobody_moved_starts_where_each_place_says(cx: &mut TestAppContext) {
    let (view, mut cx) = window(cx, Some(72));
    let cx = &mut cx;
    assert_eq!(line(cx), 72.0);
    another(&view, cx, Some(57));
    assert_eq!(line(cx), 57.0);
    another(&view, cx, None);
    assert_eq!(line(cx), 50.0);
}

#[gpui::test]
fn a_line_that_was_dragged_stays(cx: &mut TestAppContext) {
    let (view, mut cx) = window(cx, Some(72));
    let cx = &mut cx;
    cx.simulate_click(point(px(101.0), px(150.0)), Modifiers::default());
    assert_eq!(line(cx), 20.0);
    another(&view, cx, Some(57));
    assert_eq!(line(cx), 20.0);
}

#[gpui::test]
fn a_press_where_the_line_stands_already_holds_it_there(cx: &mut TestAppContext) {
    let (view, mut cx) = window(cx, None);
    let cx = &mut cx;
    cx.simulate_click(point(px(252.0), px(150.0)), Modifiers::default());
    frames(cx);
    another(&view, cx, Some(72));
    assert_eq!(line(cx), 50.0);
}

#[gpui::test]
fn a_key_moves_the_line_from_its_start_and_it_stays(cx: &mut TestAppContext) {
    let (view, mut cx) = window(cx, Some(72));
    let cx = &mut cx;
    cx.simulate_keystrokes("tab right");
    assert_eq!(line(cx), 77.0);
    another(&view, cx, Some(30));
    assert_eq!(line(cx), 77.0);
}

/// Windows has a slider say its value text and not its number, so the text has the number in it too.
#[gpui::test]
fn what_a_screen_reader_says_of_the_line_begins_with_the_percent(cx: &mut TestAppContext) {
    let (_, mut cx) = window(cx, Some(72));
    let cx = &mut cx;
    let said = |cx: &mut VisualTestContext| {
        frames(cx);
        let tree: TreeUpdate =
            cx.update(|window, _| window.last_a11y_tree_update().cloned().expect("a tree"));
        tree.nodes
            .iter()
            .map(|(_, node)| node)
            .find(|node| node.role() == Role::Slider)
            .and_then(|node| node.value().map(str::to_string))
            .expect("a value text")
    };
    assert_eq!(said(cx), "72%, Off left, On right");
    cx.simulate_keystrokes("tab right");
    assert_eq!(said(cx), "77%, Off left, On right");
}
