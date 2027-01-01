//! The names of places on a picture, in a window that nobody sees: the pointer, the keyboard, the reader.

use dlpack_kit::gpui::accesskit::{Node, Role, Toggled, TreeUpdate};
use dlpack_kit::gpui::prelude::*;
use dlpack_kit::gpui::{
    self, Context, IntoElement, Modifiers, MouseButton, Render, TestAppContext, VisualTestContext, Window,
    div, point, px,
};
use dlpack_kit::{GamePicture, Kit, KitOptions, Side, root};

/// A picture at the window's upper left corner, 504 wide and 284 high.
struct Picture {
    names: Vec<&'static str>,
    open: usize,
    picked: Vec<usize>,
}

impl Render for Picture {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        Kit::of(cx).frame(window);
        let view = cx.entity();
        let picture = GamePicture::new("game", "Lighting, before and after", Side::new(None, "Off"))
            .against(Side::new(None, "On"))
            .places(self.names.clone(), self.open, move |n, _, cx| {
                view.update(cx, |this, cx| {
                    this.open = n;
                    this.picked.push(n);
                    cx.notify();
                });
            });
        root(window, cx)
            .size_full()
            .child(div().relative().child(picture))
    }
}

fn window(cx: &mut TestAppContext) -> (gpui::Entity<Picture>, VisualTestContext) {
    window_of(cx, &["Street", "Dark corner"])
}

fn window_of(cx: &mut TestAppContext, names: &[&'static str]) -> (gpui::Entity<Picture>, VisualTestContext) {
    let names = names.to_vec();
    cx.update(|cx| Kit::install(cx, KitOptions::default()).expect("the kit"));
    let (view, cx) = cx.add_window_view(|_, _| Picture {
        names,
        open: 0,
        picked: Vec::new(),
    });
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

fn tree(cx: &mut VisualTestContext) -> TreeUpdate {
    cx.update(|window, _| window.last_a11y_tree_update().cloned().expect("a tree"))
}

fn part<'a>(tree: &'a TreeUpdate, role: Role, name: &str) -> &'a Node {
    tree.nodes
        .iter()
        .map(|(_, node)| node)
        .find(|node| node.role() == role && node.label() == Some(name))
        .unwrap_or_else(|| panic!("no {role:?} \"{name}\" in {tree:#?}"))
}

/// Where the line is, in percent.
fn line(cx: &mut VisualTestContext) -> f64 {
    frames(cx);
    let tree = tree(cx);
    part(&tree, Role::Slider, "Lighting, before and after")
        .numeric_value()
        .expect("a value")
}

fn click(cx: &mut VisualTestContext, x: f32, y: f32) {
    cx.simulate_click(point(px(x), px(y)), Modifiers::default());
    frames(cx);
}

fn press(cx: &mut VisualTestContext, keys: &str) {
    cx.simulate_keystrokes(keys);
    frames(cx);
}

#[gpui::test]
fn a_press_on_a_name_picks_it_and_leaves_the_line(cx: &mut TestAppContext) {
    let (view, mut cx) = window(cx);
    let cx = &mut cx;
    click(cx, 403.0, 150.0);
    assert_eq!(line(cx), 80.0);
    // inside "Dark corner", and in the 8 px over it
    for y in [22.0, 3.0] {
        view.update(cx, |this, _| this.open = 0);
        click(cx, 100.0, y);
        assert_eq!(view.read_with(cx, |this, _| this.open), 1, "at {y}");
        assert_eq!(line(cx), 80.0, "at {y}");
    }
    // the first one takes presses from the picture's left edge
    click(cx, 2.0, 22.0);
    assert_eq!(view.read_with(cx, |this, _| this.picked.clone()), [1, 1, 0]);
    // the open one again, and the plate's own padding: nothing
    click(cx, 30.0, 22.0);
    click(cx, 30.0, 35.0);
    assert_eq!(view.read_with(cx, |this, _| this.picked.len()), 3);
    assert_eq!(line(cx), 80.0);
    // below the plate is the line's again
    click(cx, 101.0, 60.0);
    assert_eq!(line(cx), 20.0);
}

#[gpui::test]
fn a_drag_that_began_on_the_picture_goes_on_over_the_names(cx: &mut TestAppContext) {
    let (view, mut cx) = window(cx);
    let cx = &mut cx;
    let none = Modifiers::default();
    cx.simulate_mouse_down(point(px(252.0), px(150.0)), MouseButton::Left, none);
    frames(cx);
    cx.simulate_mouse_move(point(px(101.0), px(22.0)), MouseButton::Left, none);
    assert_eq!(line(cx), 20.0);
    cx.simulate_mouse_up(point(px(101.0), px(22.0)), MouseButton::Left, none);
    assert_eq!(view.read_with(cx, |this, _| this.picked.len()), 0);
}

#[gpui::test]
fn the_names_are_one_stop_before_the_line(cx: &mut TestAppContext) {
    let (view, mut cx) = window(cx);
    let cx = &mut cx;
    let open = |cx: &mut VisualTestContext| view.read_with(cx, |this, _| this.open);
    press(cx, "tab right");
    assert_eq!(open(cx), 1);
    press(cx, "right");
    assert_eq!(open(cx), 0);
    press(cx, "end");
    assert_eq!(open(cx), 1);
    press(cx, "home");
    assert_eq!(open(cx), 0);
    assert_eq!(line(cx), 50.0);
    // the next stop is the line
    press(cx, "tab right");
    assert_eq!(open(cx), 0);
    assert_eq!(line(cx), 55.0);
    press(cx, "shift-tab end");
    assert_eq!(open(cx), 1);
    assert_eq!(line(cx), 55.0);
}

#[gpui::test]
fn a_reader_hears_a_group_of_names(cx: &mut TestAppContext) {
    let (_, mut cx) = window(cx);
    let tree = tree(&mut cx);
    part(&tree, Role::RadioGroup, "Where");
    assert_eq!(
        part(&tree, Role::RadioButton, "Street").toggled(),
        Some(Toggled::True)
    );
    assert_eq!(
        part(&tree, Role::RadioButton, "Dark corner").toggled(),
        Some(Toggled::False)
    );
}

const SIX: [&str; 6] = [
    "Прицел на свету днём",
    "Прицел в тени ночью!",
    "Точка на свету днём!",
    "Точка в тени ночью!!",
    "Весь экран с миникар",
    "Полоса здоровья свер",
];

#[gpui::test]
fn six_long_names_are_each_reached_by_key_and_by_mouse(cx: &mut TestAppContext) {
    let (view, mut cx) = window_of(cx, &SIX);
    let cx = &mut cx;
    let open = |cx: &mut VisualTestContext| view.read_with(cx, |this, _| this.open);
    press(cx, "tab end");
    assert_eq!(open(cx), 5);
    press(cx, "right");
    assert_eq!(open(cx), 0);
    press(cx, "left left");
    assert_eq!(open(cx), 4);
    press(cx, "home right right right");
    assert_eq!(open(cx), 3);
    // along the plate from the picture's left edge every name is pressed, in its order
    press(cx, "home");
    view.update(cx, |this, _| this.picked.clear());
    for x in (1..504).step_by(6) {
        click(cx, x as f32, 22.0);
    }
    assert_eq!(view.read_with(cx, |this, _| this.picked.clone()), [1, 2, 3, 4, 5]);
    assert!(line(cx) > 98.0, "right of the plate is the line's");
}
