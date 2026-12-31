//! The whole window for someone who does not see it: every panel and every state of an install, walked with Tab,
//! with what a screen reader is told of each.

use dlpack_kit::gpui::accesskit::{Action as Does, Live, Node, Role, TreeUpdate};
use dlpack_kit::gpui::{self, Entity, TestAppContext, VisualTestContext};
use dlpack_kit::{Kit, KitOptions};
use dlpack_model::flow::{Act, Link, MainView, Piece};
use dlpack_model::view::Control;
use dlpack_model::{Action, GraphicsPart, Group, Model, Panel, State, View};

use crate::{Args, Frame};

#[path = "../../flows/examples/flows/asked.rs"]
mod asked;
#[path = "../../flows/examples/flows/finished.rs"]
mod finished;
#[path = "../../flows/examples/flows/sample.rs"]
mod sample;

/// More stops than any panel has.
const MOST: usize = 120;

fn model() -> Model {
    let setup = include_str!("../../../model/tests/setups/installed-1080.json");
    let mut model = Model::new();
    model.apply(Action::Load {
        setup: serde_json::from_str(setup).expect("the engine's setup"),
        picks: None,
    });
    model
}

fn open(cx: &mut TestAppContext) -> (Entity<Frame>, VisualTestContext) {
    cx.update(|cx| Kit::install(cx, KitOptions::default()).expect("the kit"));
    let view = model().view();
    let (frame, mut cx) = cx.add_window_view(|_, cx| Frame::new(Args::default(), None, view, cx));
    cx.update(|window, _| window.activate_window());
    cx.simulate_accessibility_activation();
    (frame, cx)
}

fn show(frame: &Entity<Frame>, view: &View, cx: &mut VisualTestContext) {
    frame.update_in(cx, |frame, window, cx| {
        frame.shows(view.clone());
        window.blur(cx);
        cx.notify();
    });
    frames(cx);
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

fn name(node: &Node) -> &str {
    let name = if node.role() == Role::Label {
        node.value()
    } else {
        node.label()
    };
    name.unwrap_or_default()
}

/// Everything that is read, a line for each.
fn said(tree: &TreeUpdate) -> String {
    let mut all = String::new();
    for (_, node) in &tree.nodes {
        let words = [name(node), node.description().unwrap_or_default()].join(" | ");
        all += &format!("{:?}: {words}\n", node.role());
    }
    all
}

/// Walks through the window with Tab until it is round. What it stood on.
fn walk(what: &str, cx: &mut VisualTestContext) -> Vec<(Role, String)> {
    let mut first = None;
    let mut stops = Vec::new();
    for _ in 0..MOST {
        cx.simulate_keystrokes("tab");
        frames(cx);
        let tree = tree(cx);
        if first == Some(tree.focus) {
            return stops;
        }
        let first = *first.get_or_insert(tree.focus);
        let (_, node) = tree
            .nodes
            .iter()
            .find(|(id, _)| *id == tree.focus)
            .expect("the focus");
        let before = stops.last();
        assert!(
            node.role() != Role::Window && !name(node).is_empty(),
            "{what}: after {before:?} Tab stands on something without a name ({first:?}): {node:?}"
        );
        // one of several choices has the keyboard by its group
        assert!(
            // and so has the picked one that opens a drawer
            node.supports_action(Does::Focus)
                || node.role() == Role::RadioButton
                || node.is_expanded().is_some(),
            "{what}: {node:?}"
        );
        stops.push((node.role(), name(node).to_string()));
    }
    panic!("{what}: Tab does not come round: {stops:?}");
}

/// What the view shows as words, as far as it is easy to say.
fn shown(view: &View) -> Vec<String> {
    let mut all = vec![
        view.main.heading.clone(),
        format!("Deadlock Pack {}", view.main.title.version)
            .trim_end()
            .to_string(),
    ];
    all.extend(
        view.main
            .panel
            .iter()
            .flat_map(|panel| &panel.blocks)
            .filter_map(|block| match block {
                dlpack_model::flow::Block::Say(say) => say.body.iter().find_map(|piece| match piece {
                    Piece::Text(words) => Some(words.trim().to_string()),
                    _ => None,
                }),
                _ => None,
            }),
    );
    if let Some(rows) = &view.rows {
        for row in rows.rows.iter().filter(|row| row.shown) {
            all.push(row.name.clone());
            match &row.control {
                Control::Aside(words) => all.push(words.clone()),
                Control::Choice(choice) => all.extend(choice.options.iter().map(|o| o.label.clone())),
                _ => {}
            }
        }
    }
    // the line under the heading, and at its right end what an install would change for the FPS
    all.extend(view.main.sub.iter().filter_map(|piece| match piece {
        Piece::Text(words) => Some(words.trim().to_string()),
        _ => None,
    }));
    let total = view.main.total.iter().filter_map(|piece| match piece {
        Piece::Tick(words) | Piece::Text(words) => Some(words.as_str()),
        _ => None,
    });
    all.push(total.collect::<String>().trim().to_string());
    all.retain(|words| !words.is_empty());
    all
}

fn check(what: &str, frame: &Entity<Frame>, view: &View, cx: &mut VisualTestContext) {
    show(frame, view, cx);
    let said = said(&tree(cx));
    if std::env::var_os("DLP_READ").is_some() {
        println!("== {what}\n{said}");
    }
    for words in shown(view) {
        let on_one_line = words.replace('\n', " ");
        assert!(
            said.contains(&on_one_line),
            "{what}: \"{words}\" is not read:\n{said}"
        );
    }
    let stops = walk(what, cx);
    assert!(stops.len() >= 3, "{what}: {stops:?}");
}

#[gpui::test]
fn every_panel_of_settings_is_read_and_walked(cx: &mut TestAppContext) {
    let (frame, cx) = &mut open(cx);
    for panel in Panel::TABS {
        let mut model = model();
        model.apply(Action::Toggle(panel));
        check(&format!("{panel:?}"), &frame.clone(), &model.view(), cx);
        if panel == Panel::Graphics {
            for part in [GraphicsPart::Detail, GraphicsPart::More] {
                model.apply(Action::Part(part));
                check(&format!("{part:?}"), &frame.clone(), &model.view(), cx);
            }
        }
        if panel != Panel::Mods {
            continue;
        }
        model.apply(Action::What);
        for group in Group::ALL {
            model.apply(Action::Group(group));
            check(&format!("{group:?}"), &frame.clone(), &model.view(), cx);
        }
    }
}

#[gpui::test]
fn every_panel_of_text_is_read_and_walked(cx: &mut TestAppContext) {
    let (frame, cx) = &mut open(cx);
    let link = |link| Action::Flow(Act::Link(link));
    let ways = [
        link(Link::About),
        link(Link::Plan),
        link(Link::Changes),
        Action::Toggle(Panel::Full),
    ];
    for way in ways {
        let mut model = model();
        model.apply(Action::Pick {
            id: "light".into(),
            value: "game".into(),
        });
        model.apply(way.clone());
        check(&format!("{way:?}"), &frame.clone(), &model.view(), cx);
    }
}

#[gpui::test]
fn news_in_the_title_bar_are_read_out_without_the_share(cx: &mut TestAppContext) {
    let (frame, cx) = &mut open(cx);
    let mut view = model().view();
    view.main.title.line = vec![
        Piece::text("New app version "),
        Piece::link(Link::About, "What's new"),
    ];
    show(frame, &view, cx);
    let live = |cx: &mut VisualTestContext| -> Vec<String> {
        let tree = tree(cx);
        let nodes = tree.nodes.iter().map(|(_, node)| node);
        let live = nodes.filter(|node| node.live() == Some(Live::Polite));
        live.map(|node| name(node).to_string()).collect()
    };
    let said_now = live(cx);
    assert!(said_now.contains(&"New app version".to_string()), "{said_now:?}");
    assert!(said(&tree(cx)).contains("Button: What's new"));

    view.main.title.up = "downloading".into();
    view.main.title.line = vec![Piece::text("New mods 47%")];
    show(frame, &view, cx);
    let said = live(cx);
    assert!(said.contains(&"New mods".to_string()), "{said:?}");
    assert!(!said.iter().any(|words| words.contains("47")), "{said:?}");
}

#[gpui::test]
fn the_arrow_that_checks_goes_during_an_install_and_stays_without_a_connection(cx: &mut TestAppContext) {
    let (frame, cx) = &mut open(cx);
    for (state, hidden, there) in [
        (State::Ready, false, true),
        (State::Installing, true, false),
        // where the line goes, the arrow stays: it tries again
        (State::Nonet, true, true),
    ] {
        let mut view = model().view();
        view.main.state = state;
        view.main.title.hidden = hidden;
        view.main.title.line = vec![Piece::text("New app version")];
        show(frame, &view, cx);
        let said = said(&tree(cx));
        assert_eq!(said.contains("Button: Check for updates"), there, "{state:?}");
        assert_eq!(said.contains("New app version"), !hidden, "{state:?}: {said}");
    }
}

#[gpui::test]
fn every_state_of_an_install_is_read_and_walked(cx: &mut TestAppContext) {
    let (frame, cx) = &mut open(cx);
    let states = sample::NAMES.iter().map(|name| (name, sample::view(name)));
    let asked = asked::NAMES.iter().map(|name| (name, asked::view(name)));
    let finished = finished::NAMES.iter().map(|name| (name, finished::view(name)));
    for (name, main) in states.chain(asked).chain(finished) {
        let main: MainView = main.expect("a sample");
        let mut view = model().view();
        view.main = main;
        check(name, &frame.clone(), &view, cx);
    }
}

#[gpui::test]
fn the_introduction_is_read_and_its_switch_is_a_stop(cx: &mut TestAppContext) {
    let (frame, cx) = &mut open(cx);
    let setup = include_str!("../../../model/tests/setups/first-4k.json");
    let mut with: serde_json::Value = serde_json::from_str(setup).expect("the engine's setup");
    with["choices"]["clean"] = "on".into();
    let mut off = with.clone();
    off["choices"]["clean"] = "off".into();
    with["clean"] = serde_json::json!({ "on": true, "other": off });
    let mut model = Model::new();
    model.apply(Action::Load {
        setup: serde_json::from_value(with).expect("a setup"),
        picks: None,
    });
    let view = model.view();
    let intro = view.intro.clone().expect("the introduction");
    check("the introduction", frame, &view, cx);

    let read = said(&tree(cx));
    let how = intro.how.expect("how to go on");
    for words in [&intro.title, &intro.what, &how, &intro.safe] {
        assert!(read.contains(words.as_str()), "\"{words}\" is not read:\n{read}");
    }
    let stops = walk("the introduction", cx);
    let switch = stops.iter().find(|(role, _)| *role == Role::Switch);
    let (_, name) = switch.unwrap_or_else(|| panic!("no switch among {stops:?}"));
    assert!(name.starts_with("Start clean (recommended)"), "{name}");
}

/// The Graphics tab at one of its parts.
fn graphics(part: GraphicsPart) -> View {
    let mut model = model();
    model.apply(Action::Toggle(Panel::Graphics));
    model.apply(Action::Part(part));
    model.view()
}

/// The line with the parts is one stop between the tabs and the rows, as the kinds of mod are on Mods.
#[gpui::test]
fn the_tab_key_goes_from_the_tabs_to_the_parts_and_on_to_the_rows_of_one(cx: &mut TestAppContext) {
    let (frame, cx) = &mut open(cx);
    let parts = [
        (GraphicsPart::Main, "Main", "1920×1080"),
        (GraphicsPart::Detail, "Detail", "4, lowest"),
        (
            GraphicsPart::More,
            "Show more (costs FPS)",
            "Small things far away, −6% FPS",
        ),
    ];
    for (part, label, first) in parts {
        show(frame, &graphics(part), cx);
        let stops = walk(label, cx);
        let at = stops
            .iter()
            .position(|(role, _)| *role == Role::Tab)
            .unwrap_or_else(|| panic!("no stop on the parts: {stops:?}"));
        assert_eq!(stops[at].1, label);
        assert_eq!(stops[at - 1].1, "Full list", "{stops:?}");
        assert_eq!(stops[at + 1].1, first, "{stops:?}");
        let tabs = stops.iter().filter(|(role, _)| *role == Role::Tab).count();
        assert_eq!(tabs, 1, "{stops:?}");
    }
}

/// How high the window is, in px of the design, once it has stopped moving.
fn height(frame: &Entity<Frame>, view: &View, cx: &mut VisualTestContext) -> f32 {
    // as after a key: there at once, with nothing to wait for
    cx.update(|_, cx| Kit::of(cx).key_down("x"));
    show(frame, view, cx);
    cx.update(|window, _| f32::from(window.viewport_size().height))
}

/// The window is as high as the open part, not as all of Graphics: Detail has five rows to Main's three.
/// "Show more" has one row fewer than Detail here, and no line of marks under it. The test's letters are
/// wider than the real ones, so the heading and a line at the foot fold here as they do not on a screen.
#[gpui::test]
fn the_window_is_as_high_as_the_open_part(cx: &mut TestAppContext) {
    let (frame, cx) = &mut open(cx);
    let heights = [GraphicsPart::Main, GraphicsPart::Detail, GraphicsPart::More]
        .map(|part| height(frame, &graphics(part), cx));
    assert_eq!(heights, [450.0, 536.0, 510.0]);
}
