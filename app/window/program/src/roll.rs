//! The height of the whole window when it changes: it rolls, a shut panel stays a moment, and after a key
//! everything is there at once.

use dlpack_kit::gpui::accesskit::Node;
use dlpack_kit::gpui::{self, Entity, Modifiers, TestAppContext, VisualTestContext, point, px};
use dlpack_kit::{Kit, KitOptions, Tabs};
use dlpack_model::{Action, Group, Model, Panel, View};

use crate::{Args, Frame};

fn model() -> Model {
    let setup = include_str!("../../../model/tests/setups/installed-1080.json");
    let mut model = Model::new();
    model.apply(Action::Load {
        setup: serde_json::from_str(setup).expect("the engine's setup"),
        picks: None,
    });
    model
}

/// The view with this panel open, none for a shut window.
fn with(panel: Option<Panel>) -> View {
    let mut model = model();
    if let Some(panel) = panel {
        model.apply(Action::Toggle(panel));
    }
    model.view()
}

struct Window {
    frame: Entity<Frame>,
    cx: VisualTestContext,
}

impl Window {
    /// Open on a stopped clock with this panel, at rest.
    fn open(panel: Option<Panel>, cx: &mut TestAppContext) -> Window {
        let options = KitOptions {
            stopped_clock: true,
            ..KitOptions::default()
        };
        cx.update(|cx| Kit::install(cx, options).expect("the kit"));
        let view = with(panel);
        let (frame, cx) = cx.add_window_view(|_, cx| Frame::new(Args::default(), None, view, cx));
        let mut cx = cx.clone();
        cx.update(|window, _| window.activate_window());
        cx.simulate_accessibility_activation();
        let mut window = Window { frame, cx };
        window.draw();
        window.pass(1000.0);
        window
    }

    fn draw(&mut self) {
        for _ in 0..2 {
            self.cx.update(|window, _| window.refresh());
            self.cx.run_until_parked_with_frame();
        }
    }

    fn pass(&mut self, ms: f64) {
        self.cx.update(|_, cx| Kit::of(cx).advance(ms));
        self.draw();
    }

    fn show(&mut self, view: View) {
        self.frame.update(&mut self.cx, |frame, cx| {
            frame.shows(view);
            cx.notify();
        });
        self.draw();
    }

    fn height(&mut self) -> f32 {
        self.cx
            .update(|window, _| f32::from(window.viewport_size().height))
    }

    /// The heights every 10 ms for `ms`.
    fn run(&mut self, ms: u32) -> Vec<f32> {
        let mut heights = vec![self.height()];
        for _ in 0..ms / 10 {
            self.pass(10.0);
            heights.push(self.height());
        }
        heights
    }

    fn pointer(&mut self) {
        self.cx.update(|_, cx| Kit::of(cx).pointer_down());
    }
}

fn steps(heights: &[f32]) -> f32 {
    heights
        .windows(2)
        .map(|w| (w[1] - w[0]).abs())
        .fold(0.0, f32::max)
}

#[gpui::test]
fn a_tab_that_opens_rolls_the_window_open(cx: &mut TestAppContext) {
    let mut w = Window::open(None, cx);
    let shut = w.height();
    w.pointer();
    w.show(with(Some(Panel::Map)));
    assert_eq!(w.height(), shut, "nothing has moved yet");
    let heights = w.run(400);
    let open = heights[heights.len() - 1];
    assert!(open - shut > 200.0, "{shut} {open}");
    let share = |ms: usize| (heights[ms / 10] - shut) / (open - shut);
    assert!((0.7..0.9).contains(&share(100)), "{heights:?}");
    assert!(share(240) > 0.98, "{heights:?}");
    assert!(
        heights.windows(2).all(|w| w[1] >= w[0]),
        "never past the end: {heights:?}"
    );
}

#[gpui::test]
fn turned_round_half_way_nothing_leaps(cx: &mut TestAppContext) {
    let mut w = Window::open(None, cx);
    let shut = w.height();
    w.pointer();
    w.show(with(Some(Panel::Map)));
    let mut heights = w.run(80);
    w.show(with(None));
    heights.extend(w.run(60));
    w.show(with(Some(Panel::Mods)));
    heights.extend(w.run(400));
    assert!(steps(&heights) <= 40.0, "{heights:?}");
    w.show(with(None));
    let heights = w.run(400);
    assert!((heights[heights.len() - 1] - shut).abs() < 1.0);
    assert!(steps(&heights) <= 60.0, "{heights:?}");
}

#[gpui::test]
fn from_tab_to_tab_and_within_one_it_glides(cx: &mut TestAppContext) {
    let mut w = Window::open(Some(Panel::Mods), cx);
    let before = w.height();
    w.pointer();
    w.show(with(Some(Panel::Sound)));
    assert_eq!(w.height(), before);
    let heights = w.run(400);
    assert!((heights[heights.len() - 1] - before).abs() > 40.0, "{heights:?}");
    assert!(steps(&heights) < (heights[heights.len() - 1] - before).abs() * 0.5);
    // another kind of mods in the same panel
    w.show(with(Some(Panel::Mods)));
    w.pass(1000.0);
    let before = w.height();
    let mut model = model();
    model.apply(Action::Toggle(Panel::Mods));
    model.apply(Action::Group(Group::Qol));
    w.show(model.view());
    assert_eq!(w.height(), before);
}

#[gpui::test]
fn after_a_key_it_is_there_in_one_picture(cx: &mut TestAppContext) {
    let mut w = Window::open(None, cx);
    let shut = w.height();
    w.cx.update(|_, cx| Kit::of(cx).key_down("x"));
    w.show(with(Some(Panel::Map)));
    let open = w.height();
    assert!(open - shut > 200.0);
    w.pass(100.0);
    assert_eq!(w.height(), open);
    w.show(with(None));
    assert_eq!(w.height(), shut);
    assert!(w.frame.read_with(&w.cx, |frame, _| frame.leaving.is_none()));
}

/// Windows gives the window its new height only after the picture: a picture that is already lower is
/// seen in the window as it was, and what is under it there must not be the title's colour.
#[gpui::test]
fn while_the_window_shrinks_the_panel_ground_reaches_its_old_foot(cx: &mut TestAppContext) {
    let mut w = Window::open(Some(Panel::Mods), cx);
    w.pointer();
    // to a lower panel, and then shut: the ground while it glides, the leaving panel while it fades
    let mut checked = 0;
    for panel in [Some(Panel::Sound), None] {
        w.show(with(panel));
        for _ in 0..8 {
            let before = w.height();
            // one picture, drawn in the window as the picture before it left it
            w.cx.update(|window, cx| {
                Kit::of(cx).advance(10.0);
                window.refresh();
            });
            w.cx.run_until_parked_with_frame();
            let faded = panel.is_none() && w.frame.read_with(&w.cx, |frame, _| frame.leaving.is_none());
            if w.height() < before - 0.5 && !faded {
                let name = if panel.is_some() {
                    "frame-ground"
                } else {
                    "frame-gone"
                };
                let under = w.cx.debug_bounds(name).expect(name);
                assert!(
                    f32::from(under.bottom()) >= before - 0.5,
                    "{name}: {under:?}, {before}"
                );
                checked += 1;
            }
        }
        w.pass(1000.0);
    }
    assert!(checked >= 4, "{checked}");
}

fn named(cx: &mut VisualTestContext, name: &str) -> Option<(bool, bool)> {
    let tree = cx.update(|window, _| window.last_a11y_tree_update().cloned().expect("a tree"));
    let node = |id| tree.nodes.iter().find(|(n, _)| *n == id).map(|(_, node)| node);
    // whether it is there, and whether it lies under a node that is hidden
    fn under(
        id: gpui::accesskit::NodeId,
        hidden: bool,
        name: &str,
        node: &dyn Fn(gpui::accesskit::NodeId) -> Option<Node>,
    ) -> Option<bool> {
        let n = node(id)?;
        let hidden = hidden || n.is_hidden();
        if n.label().is_some_and(|l| l.contains(name)) {
            return Some(hidden);
        }
        n.children().iter().find_map(|c| under(*c, hidden, name, node))
    }
    let root = tree.tree.as_ref().map(|t| t.root)?;
    under(root, false, name, &|id| node(id).cloned()).map(|hidden| (true, hidden))
}

/// The panel of Map is shut with the pointer.
#[gpui::test]
fn a_panel_that_is_shut_fades_and_is_nobodys(cx: &mut TestAppContext) {
    let mut w = Window::open(Some(Panel::Map), cx);
    let row = with(Some(Panel::Map)).rows.expect("rows").rows[0].name.clone();
    assert_eq!(named(&mut w.cx, &row), Some((true, false)), "{row}");
    w.pointer();
    w.show(with(None));
    w.pass(60.0);
    assert!(w.frame.read_with(&w.cx, |frame, _| frame.leaving.is_some()));
    // no screen reader is told of it
    assert_ne!(named(&mut w.cx, &row), Some((true, false)));
    // the pointer finds nothing: the foot line says nothing
    for y in (200..440).step_by(12) {
        w.cx.simulate_mouse_move(point(px(100.0), px(y as f32)), None, Modifiers::default());
        w.draw();
        assert_eq!(w.cx.update(|_, cx| Kit::of(cx).hint()), None, "{y}");
    }
    w.pass(70.0);
    assert!(w.frame.read_with(&w.cx, |frame, _| frame.leaving.is_none()));
    assert_eq!(named(&mut w.cx, &row), None);
}

#[gpui::test]
fn tab_does_not_come_to_a_panel_that_leaves(cx: &mut TestAppContext) {
    let mut w = Window::open(Some(Panel::Map), cx);
    w.pointer();
    // the keyboard stands on the last tab, as after a click on it: what comes next is the panel
    let last = with(None).tabs.iter().filter(|tab| !tab.hidden).count() - 1;
    w.cx.update(|window, cx| {
        let key = Tabs::key("tabs", last);
        Kit::of(cx).focus_handle(key, cx).focus(window, cx);
    });
    w.draw();
    w.show(with(None));
    w.pass(30.0);
    assert!(w.frame.read_with(&w.cx, |frame, _| frame.leaving.is_some()));
    w.cx.simulate_keystrokes("tab");
    w.draw();
    let tree =
        w.cx.update(|window, _| window.last_a11y_tree_update().cloned().expect("a tree"));
    let focus = tree.nodes.iter().find(|(id, _)| *id == tree.focus);
    let name = focus
        .and_then(|(_, node)| node.label())
        .unwrap_or_default()
        .to_string();
    let rows = with(Some(Panel::Map)).rows.expect("rows");
    let row = rows.rows.iter().find(|row| row.shown && name.contains(&row.name));
    assert!(row.is_none() && !name.is_empty(), "{name}");
}
