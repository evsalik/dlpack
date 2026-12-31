//! The settings panels in the real window with the real model.

use dlpack_kit::gpui::accesskit::Node;
use dlpack_kit::gpui::{Entity, TestAppContext, VisualTestContext};
use dlpack_kit::{Kit, KitOptions};
use dlpack_model::view::RowView;
use dlpack_model::{Action, Model, Panel, Pictures, View};
use serde_json::{Value, json};

use crate::{Args, Frame};

/// The PC with the pack, two network settings, two mods of the player's own and the published pictures.
fn model() -> Model {
    let setup = include_str!("../../../model/tests/setups/installed-1080.json");
    let mut setup: Value = serde_json::from_str(setup).expect("a setup");
    let at = |id: &str| json!({"id": id, "label": id, "tip": format!("What {id} does.")});
    let step = |id: &str| {
        json!({"id": id, "name": id, "tip": "", "tab": "network", "start": "normal",
            "positions": [at("exact"), at("normal"), at("smooth")]})
    };
    setup["steps"] = json!([step("enemies"), step("inputs")]);
    setup["skins"] =
        json!([{"name": "Wraith skin", "file": "pak21"}, {"name": "Haze skin", "file": "pak22"}]);
    setup["choices"]["skins"] = json!({"Wraith skin": true, "Haze skin": true});
    let mut model = Model::new();
    model.apply(Action::Load {
        setup: serde_json::from_value(setup).expect("the engine's setup"),
        picks: None,
    });
    // the published pictures: previews.json names them setting/choice.webp
    let list: Value = serde_json::from_str(include_str!("../../../../previews.json")).expect("previews.json");
    let mut pictures = std::collections::BTreeMap::<String, Vec<String>>::new();
    for file in list["files"].as_array().expect("files") {
        let path = file["path"].as_str().expect("a path");
        let (row, choice) = path.split_once('/').expect("setting/choice.webp");
        let choice = choice.trim_end_matches(".webp").to_string();
        pictures.entry(row.to_string()).or_default().push(choice);
    }
    model.apply(Action::Pictures(Pictures(pictures)));
    model
}

fn frames(cx: &mut VisualTestContext) {
    for _ in 0..3 {
        cx.update(|window, _| window.refresh());
        cx.run_until_parked_with_frame();
    }
}

/// Everything that moves is let arrive: a row on its way would not hear a key.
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
    cx.simulate_accessibility_activation();
    settle(&mut cx);
    (frame, cx)
}

fn view(frame: &Entity<Frame>, cx: &mut VisualTestContext) -> View {
    cx.update(|_, cx| frame.read(cx).played.as_ref().expect("a model").view())
}

fn rows(frame: &Entity<Frame>, cx: &mut VisualTestContext) -> Vec<RowView> {
    let rows = view(frame, cx).rows.expect("rows");
    rows.rows.into_iter().filter(|row| row.shown).collect()
}

/// The window shows the model as it was at the start, with these opened.
fn anew(frame: &Entity<Frame>, opened: &[Action], cx: &mut VisualTestContext) {
    let mut with = model();
    for action in opened {
        with.apply(action.clone());
    }
    frame.update(cx, |frame, cx| {
        frame.shows(with.view());
        frame.played = Some(with);
        cx.notify();
    });
    settle(cx);
}

/// Two rows of one panel with a line that always stands under them: each line is read out.
#[gpui::test]
fn every_explanation_on_the_network_tab_reaches_a_screen_reader(cx: &mut TestAppContext) {
    let (frame, cx) = &mut open(cx);
    anew(frame, &[Action::Toggle(Panel::Network)], cx);
    let told: Vec<String> = rows(frame, cx)
        .iter()
        .filter_map(|row| row.what.as_ref().filter(|what| what.always))
        .map(|what| what.text.clone())
        .collect();
    assert_eq!(told.len(), 2);
    let tree = cx.update(|window, _| window.last_a11y_tree_update().cloned().expect("a tree"));
    for line in &told {
        let read = |node: &Node| node.value() == Some(line.as_str()) || node.label() == Some(line.as_str());
        assert!(tree.nodes.iter().any(|(_, node)| read(node)), "not read: {line}");
    }
}
