//! What a screen reader is told of the parts, in a window that nobody sees.

use dlpack_kit::gpui::accesskit::{Action, Live, Node, Role, Toggled, TreeUpdate};
use dlpack_kit::gpui::prelude::*;
use dlpack_kit::gpui::{self, Context, IntoElement, Render, TestAppContext, VisualTestContext, Window, div};
use dlpack_kit::{
    Choice, ChoiceRow, Eye, FootLine, Kit, KitOptions, Link, Note, NumberBox, Plates, Slider, SliderRow,
    SwitchRow, Tabs, root, words,
};

struct Parts;

impl Render for Parts {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        Kit::of(cx).frame(window);
        let quality = Plates::new("quality-pick")
            .choices([
                Choice::from("Low").small("+4%").described("recommended"),
                Choice::from("High"),
            ])
            .picked(Some(1));
        let volume = Slider::new("volume-slide", 5).at(3).described("recommended 50%");
        let fov = Slider::new("fov-slide", 29).at(10).ends(1.6, 3.0);
        root(window, cx).size_full().child(
            div()
                .child(
                    div()
                        .relative()
                        .child(words("title", "Ready to install").heading().told()),
                )
                .child(div().relative().child(words("nothing", "")))
                .child(
                    Tabs::thick("tabs")
                        .called("Settings")
                        .tab("Graphics")
                        .tab("Mods")
                        .open(Some(0)),
                )
                .child(
                    Tabs::thin("kinds")
                        .called("Kind of mod")
                        .tabs(["Performance", "Interface"])
                        .open(Some(1)),
                )
                .child(
                    SwitchRow::new("bloom", "Blo…")
                        .called("Bloom")
                        .on(true)
                        .gain("+2%")
                        .note(Note::plain("needs a restart"))
                        .hint("Light around lamps"),
                )
                .child(SwitchRow::new("waits", "Waits").waiting(true))
                .child(ChoiceRow::new("quality", "Quality", quality))
                .child(SliderRow::new("volume", "Volume", volume).value("75%"))
                .child(SliderRow::new("fov", "Field of view", fov.value("2.1")))
                .child(NumberBox::new("width", "1920 px").called("Width"))
                .child(Link::new("more", "Fine-tune").opens(Some(false)))
                .child(Eye::new("eye", "Bloom, see the difference"))
                .child(FootLine::new(30.0)),
        )
    }
}

fn window(cx: &mut TestAppContext) -> VisualTestContext {
    cx.update(|cx| Kit::install(cx, KitOptions::default()).expect("the kit"));
    let (_, mut cx) = cx.add_window_view(|_, _| Parts);
    cx.update(|window, _| window.activate_window());
    cx.simulate_accessibility_activation();
    frames(&mut cx);
    cx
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

/// The one part with this role and name.
fn part<'a>(tree: &'a TreeUpdate, role: Role, name: &str) -> &'a Node {
    let mut found = tree.nodes.iter().map(|(_, node)| node).filter(|node| {
        let said = if role == Role::Label {
            node.value()
        } else {
            node.label()
        };
        node.role() == role && said == Some(name)
    });
    let node = found
        .next()
        .unwrap_or_else(|| panic!("no {role:?} \"{name}\" in {tree:#?}"));
    assert!(found.next().is_none(), "two of {role:?} \"{name}\"");
    node
}

fn can(node: &Node, actions: &[Action]) {
    for action in actions {
        assert!(node.supports_action(*action), "{action:?} on {node:?}");
    }
}

#[gpui::test]
fn every_part_has_its_role_name_and_state(cx: &mut TestAppContext) {
    let cx = &mut window(cx);
    let tree = tree(cx);
    let title = part(&tree, Role::Heading, "Ready to install");
    assert_eq!((title.level(), title.live()), (Some(1), Some(Live::Polite)));

    part(&tree, Role::Navigation, "Settings");
    let open = part(&tree, Role::Button, "Graphics");
    assert_eq!(open.is_expanded(), Some(true));
    can(open, &[Action::Click, Action::Collapse, Action::Focus]);
    let shut = part(&tree, Role::Button, "Mods");
    assert_eq!(shut.is_expanded(), Some(false));
    can(shut, &[Action::Click, Action::Expand, Action::Focus]);

    part(&tree, Role::TabList, "Kind of mod");
    assert_eq!(part(&tree, Role::Tab, "Performance").is_selected(), Some(false));
    assert_eq!(part(&tree, Role::Tab, "Interface").is_selected(), Some(true));

    // the whole name, with what stands behind it
    let bloom = part(&tree, Role::Switch, "Bloom, needs a restart, +2%");
    assert_eq!(bloom.toggled(), Some(Toggled::True));
    can(bloom, &[Action::Click, Action::Focus]);
    let waits = part(&tree, Role::Switch, "Waits");
    assert!(waits.is_disabled() && !waits.supports_action(Action::Click));

    part(&tree, Role::RadioGroup, "Quality");
    let low = part(&tree, Role::RadioButton, "Low, +4%");
    assert_eq!(
        (low.toggled(), low.description()),
        (Some(Toggled::False), Some("recommended"))
    );
    can(low, &[Action::Click]);
    assert_eq!(
        part(&tree, Role::RadioButton, "High").toggled(),
        Some(Toggled::True)
    );

    let volume = part(&tree, Role::Slider, "Volume");
    assert_eq!(
        (volume.value(), volume.description()),
        (Some("75%"), Some("recommended 50%"))
    );
    assert_eq!(
        (volume.numeric_value(), volume.max_numeric_value()),
        (Some(3.0), Some(4.0))
    );
    let fov = part(&tree, Role::Slider, "Field of view");
    assert_eq!(
        (fov.min_numeric_value(), fov.numeric_value()),
        (Some(1.6), Some(2.1))
    );
    can(
        fov,
        &[
            Action::Increment,
            Action::Decrement,
            Action::SetValue,
            Action::Focus,
        ],
    );

    let more = part(&tree, Role::Button, "Fine-tune");
    assert_eq!(more.is_expanded(), Some(false));
    can(more, &[Action::Click, Action::Expand, Action::Focus]);
    can(
        part(&tree, Role::Button, "Bloom, see the difference"),
        &[Action::Click, Action::Expand],
    );
}

#[gpui::test]
fn a_box_tells_its_letters_and_the_caret(cx: &mut TestAppContext) {
    let cx = &mut window(cx);
    let now = tree(cx);
    let width = part(&now, Role::TextInput, "Width");
    assert_eq!(width.value(), Some("1920 px"));
    can(width, &[Action::SetValue, Action::Focus]);
    assert!(width.text_selection().is_none());

    // Tab from the last thing before it: everything in it is selected
    while !cx.update(|window, _| {
        let tree = window.last_a11y_tree_update().expect("a tree");
        tree.nodes
            .iter()
            .any(|(id, node)| *id == tree.focus && node.role() == Role::TextInput)
    }) {
        cx.simulate_keystrokes("tab");
        frames(cx);
    }
    let caret = |cx: &mut VisualTestContext| {
        let tree = tree(cx);
        let width = part(&tree, Role::TextInput, "Width");
        let at = width.text_selection().expect("a caret");
        let (_, run) = tree
            .nodes
            .iter()
            .find(|(id, _)| *id == at.focus.node)
            .expect("its text");
        assert_eq!(run.role(), Role::TextRun);
        assert_eq!(run.word_starts(), [0, 5]);
        (at.anchor.character_index, at.focus.character_index)
    };
    assert_eq!(caret(cx), (0, 7));
    cx.simulate_keystrokes("home right right");
    frames(cx);
    assert_eq!(caret(cx), (2, 2));
}

#[gpui::test]
fn the_focus_on_choices_is_read_as_the_one_that_is_picked(cx: &mut TestAppContext) {
    let cx = &mut window(cx);
    let mut seen = Vec::new();
    for _ in 0..12 {
        cx.simulate_keystrokes("tab");
        frames(cx);
        let tree = tree(cx);
        let (_, on) = tree
            .nodes
            .iter()
            .find(|(id, _)| *id == tree.focus)
            .expect("the focus");
        seen.push((on.role(), on.label().unwrap_or_default().to_string()));
    }
    assert!(seen.contains(&(Role::RadioButton, "High".into())), "{seen:?}");
    // nothing Tab stands on is without a name
    assert!(
        seen.iter()
            .all(|(role, name)| *role != Role::Window && !name.is_empty()),
        "{seen:?}"
    );
}

#[gpui::test]
fn the_foot_line_is_read_out_as_it_changes(cx: &mut TestAppContext) {
    let cx = &mut window(cx);
    let before = tree(cx);
    let line = |tree: &TreeUpdate| {
        let said = |node: &&Node| node.value() == Some("Light around lamps");
        tree.nodes.iter().map(|(_, node)| node).find(said).cloned()
    };
    assert!(line(&before).is_none());
    // two main tabs, the open kind of mod, the switch
    for _ in 0..4 {
        cx.simulate_keystrokes("tab");
        frames(cx);
    }
    let now = line(&tree(cx)).expect("the hint of the switch");
    assert_eq!(now.live(), Some(Live::Polite));
}
