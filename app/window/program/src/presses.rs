//! Every switch, choice, slider and eye of the six panels, worked by the keyboard in the real window with the
//! real model: the row that has the keyboard changes by one step, no other row does, and what a screen reader
//! is told of it is what the model then says.

use dlpack_kit::gpui::accesskit::{Node, Role, Toggled};
use dlpack_kit::gpui::{
    AppContext as _, ElementId, Entity, Modifiers, MouseButton, TestAppContext, VisualTestContext, point, px,
};
use dlpack_kit::{Key, Kit, KitOptions, Tabs};
use dlpack_model::flow::{Act, Fetch, Link, Timer};
use dlpack_model::view::{Control, NoteKind, RowKey, RowView};
use dlpack_model::{Action, GraphicsPart, Group, Model, Panel, Pictures, View};
use dlpack_pictures::Album;
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::sync::{Arc, Mutex};

use crate::{Args, Frame};

/// The PC with the pack, two network settings, two skins of the player's own and the published pictures.
fn model() -> Model {
    changed(|_| {})
}

/// The same, after `change` of what the engine says of the PC.
fn changed(change: impl FnOnce(&mut Value)) -> Model {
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
    // the draw distance takes any number from a drawer of its own, as in the pack
    setup["exact"] = json!([{"id": "farz", "line": "r_farz", "from": 6000, "to": 12000, "step": 100, "unit": "",
        "at": {"6000": 6000}, "last": "default"}]);
    change(&mut setup);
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
    alone(&mut cx);
    (frame, cx)
}

/// Shuts the window the frame opens for itself, as it does in the app: with the test's own there would be two
/// that share the frame, what it is asked to do and the kit's memory of the focus ring.
pub(crate) fn alone(cx: &mut VisualTestContext) {
    let ours = cx.update(|window, _| window.window_handle());
    for other in cx.windows().into_iter().filter(|window| *window != ours) {
        let gone = cx.update_window(other, |_, window, _| window.remove_window());
        gone.expect("the frame's own window");
    }
}

fn view(frame: &Entity<Frame>, cx: &mut VisualTestContext) -> View {
    cx.update(|_, cx| frame.read(cx).played.as_ref().expect("a model").view())
}

fn focus(id: &str, cx: &mut VisualTestContext) {
    let key = Key::new(&ElementId::Name(id.to_string().into()));
    cx.update(|window, cx| Kit::of(cx).focus_handle(key, cx).focus(window, cx));
    frames(cx);
}

fn press(key: &str, cx: &mut VisualTestContext) {
    cx.simulate_keystrokes(key);
    settle(cx);
}

/// What has the keyboard, as a screen reader is told of it.
fn focused(cx: &mut VisualTestContext) -> Node {
    let tree = cx.update(|window, _| window.last_a11y_tree_update().cloned().expect("a tree"));
    let at = tree.nodes.iter().find(|(id, _)| *id == tree.focus);
    at.expect("the focus").1.clone()
}

/// The name a row's controls have in the window.
fn id(key: &RowKey) -> String {
    match key {
        RowKey::Setting(id) => format!("settings-set-{id}"),
        RowKey::Mod(name) => format!("settings-mod-{name}"),
        RowKey::Skin(name) => format!("settings-skin-{name}"),
        RowKey::Own(id) => format!("settings-own-{id}"),
        RowKey::SolNote => "settings-sol".into(),
    }
}

/// What a row is set to.
fn set_to(row: &RowView) -> String {
    match &row.control {
        Control::Switch(s) => s.on.to_string(),
        Control::Choice(c) => format!("{:?}", c.options.iter().position(|o| o.picked)),
        Control::Aside(_) => String::new(),
    }
}

fn rows(frame: &Entity<Frame>, cx: &mut VisualTestContext) -> Vec<RowView> {
    let rows = view(frame, cx).rows.expect("rows");
    rows.rows.into_iter().filter(|row| row.shown).collect()
}

/// Works the row by one key and says what that must do to it.
fn work(frame: &Entity<Frame>, row: &RowView, cx: &mut VisualTestContext) {
    let name = &row.name;
    let (control, key, wanted) = match &row.control {
        Control::Switch(s) => (id(&row.key), "space", (!s.on).to_string()),
        Control::Choice(c) => {
            let at = c.options.iter().position(|o| o.picked).expect("a picked choice");
            let (key, to) = if at + 1 < c.options.len() {
                ("right", at + 1)
            } else {
                ("left", at - 1)
            };
            (format!("{}-pick", id(&row.key)), key, format!("{:?}", Some(to)))
        }
        Control::Aside(_) => return,
    };
    // the hidden ones too: a mod for another shape of screen goes once it is off
    let all = |cx: &mut VisualTestContext| view(frame, cx).rows.expect("rows").rows;
    let before: Vec<(RowKey, String)> = all(cx).iter().map(|r| (r.key.clone(), set_to(r))).collect();
    focus(&control, cx);
    press(key, cx);
    let after = all(cx);
    let changed: Vec<&RowKey> = after
        .iter()
        .filter(|r| before.iter().any(|(k, was)| *k == r.key && *was != set_to(r)))
        .map(|r| &r.key)
        .collect();
    // a preset sets other rows with it, and says by itself when one of those is changed
    let preset = RowKey::Setting("preset".into());
    if row.key == preset {
        assert!(changed.contains(&&row.key), "{name}: {key}");
    } else {
        let others: Vec<&RowKey> = changed.iter().copied().filter(|k| **k != preset).collect();
        assert_eq!(others, [&row.key], "{name}: {key} on {control}");
    }
    let now = after.iter().find(|r| r.key == row.key).expect("the row");
    assert_eq!(set_to(now), wanted, "{name}: {key}");

    // what is shown as chosen
    if !now.shown {
        return;
    }
    let told = focused(cx);
    match &now.control {
        Control::Switch(s) => assert_eq!(told.toggled(), Some(Toggled::from(s.on)), "{name}"),
        Control::Choice(c) => {
            let picked = c.options.iter().find(|o| o.picked).expect("a picked choice");
            // where there is a drawer of numbers, the picked one is the button that opens it
            match c.tune {
                None => assert_eq!(told.toggled(), Some(Toggled::True), "{name}"),
                Some(_) => assert_eq!(told.role(), Role::Button, "{name}"),
            }
            assert!(
                told.label().unwrap_or_default().starts_with(&picked.label),
                "{name}: {told:?}"
            );
        }
        Control::Aside(_) => {}
    }
}

/// Each row is read by its name, and with the keyboard on it the foot of the window says what it is about: the
/// row, or for a row of choices the one that is picked.
#[gpui::test]
fn every_row_is_read_by_its_name_and_explained_at_the_foot(cx: &mut TestAppContext) {
    let (frame, cx) = &mut open(cx);
    let mut explained = 0;
    for opened in pages() {
        anew(frame, &opened, cx);
        for row in rows(frame, cx) {
            anew(frame, &opened, cx);
            let (control, about) = match &row.control {
                Control::Switch(_) => (id(&row.key), row.hint.line()),
                Control::Choice(c) => {
                    let picked = c.options.iter().find(|o| o.picked).expect("a picked choice");
                    (format!("{}-pick", id(&row.key)), picked.hint.line())
                }
                Control::Aside(_) => continue,
            };
            // by the Tab key, as a player without a mouse comes to it
            focus(&control, cx);
            press("tab", cx);
            press("shift-tab", cx);
            let tree = cx.update(|window, _| window.last_a11y_tree_update().cloned().expect("a tree"));
            let named = |node: &Node| node.label().is_some_and(|label| label.starts_with(&row.name));
            assert!(
                tree.nodes.iter().any(|(_, node)| named(node)),
                "no name: {}",
                row.name
            );
            if !about.is_empty() {
                let foot = cx.update(|_, cx| Kit::of(cx).hint());
                assert_eq!(foot.as_deref(), Some(about.as_str()), "{}", row.name);
                explained += 1;
            }
        }
    }
    assert!(explained >= 40, "only {explained} rows are explained");
}

/// The drawer of exact numbers under the draw distance: there only while it is open, its slider and its box
/// set the number, and a number it does not take is said.
#[gpui::test]
fn a_drawer_of_numbers_takes_a_number_and_is_there_only_while_open(cx: &mut TestAppContext) {
    let (frame, cx) = &mut open(cx);
    let farz = RowKey::Setting("farz".to_string());
    let page = pages().into_iter().find(|page| {
        anew(frame, page, cx);
        rows(frame, cx).iter().any(|row| row.key == farz)
    });
    assert!(page.is_some(), "no page with the draw distance");
    let name = row_of(frame, &farz, cx).name;
    let tune = |frame: &Entity<Frame>, cx: &mut VisualTestContext| match row_of(frame, &farz, cx).control {
        Control::Choice(choice) => *choice.tune.expect("a drawer"),
        _ => panic!("no choices"),
    };
    let there = |cx: &mut VisualTestContext| {
        let tree = cx.update(|window, _| window.last_a11y_tree_update().cloned().expect("a tree"));
        let own = tree
            .nodes
            .iter()
            .filter(|(_, node)| node.label() == Some(name.as_str()));
        own.filter(|(_, node)| matches!(node.role(), Role::Slider | Role::TextInput))
            .count()
    };
    assert_eq!(there(cx), 0, "shut: nothing of it to read or to walk to");

    // by the keyboard: it opens with the keyboard on its slider
    focus("settings-set-farz-pick", cx);
    press("enter", cx);
    assert!(tune(frame, cx).open);
    assert_eq!(there(cx), 2);
    assert_eq!(focused(cx).role(), Role::Slider);
    let at = tune(frame, cx).at;
    press("right", cx);
    assert_eq!(tune(frame, cx).at, at + 1, "the slider");
    // a digit on the slider goes on in the box
    press("8", cx);
    assert_eq!(focused(cx).role(), Role::TextInput);
    cx.simulate_keystrokes("0 0 0");
    press("enter", cx);
    assert_eq!(tune(frame, cx).text, "8000", "the box");
    // a number out of reach is told
    focus("settings-set-farz-box", cx);
    cx.simulate_keystrokes("ctrl-a 9 9 9 9 9");
    press("enter", cx);
    let said = tune(frame, cx).refused.expect("the number is refused");
    let tree = cx.update(|window, _| window.last_a11y_tree_update().cloned().expect("a tree"));
    assert!(
        tree.nodes
            .iter()
            .any(|(_, node)| node.value() == Some(said.as_str())),
        "{said}"
    );

    // shut again by the keyboard: it stays where it was
    focus("settings-set-farz-pick", cx);
    press("enter", cx);
    assert!(!tune(frame, cx).open);
    assert_eq!(there(cx), 0);
    assert_eq!(
        focused(cx).role(),
        Role::Button,
        "the keyboard stays on the choice"
    );
    // opened by the pointer, the keyboard stays where it was, too
    let tree = cx.update(|window, _| window.last_a11y_tree_update().cloned().expect("a tree"));
    let picked = tree.nodes.iter().map(|(_, node)| node).find(|node| {
        node.role() == Role::Button
            && node
                .label()
                .is_some_and(|label| label.contains(&tune(frame, cx).text))
    });
    let place = picked.expect("the picked choice").bounds().expect("a place");
    let scale = f64::from(cx.update(|window, _| window.scale_factor()));
    let middle = point(
        px(((place.x0 + place.x1) / 2.0 / scale) as f32),
        px(((place.y0 + place.y1) / 2.0 / scale) as f32),
    );
    cx.simulate_click(middle, Modifiers::none());
    settle(cx);
    assert!(tune(frame, cx).open);
    assert_eq!(
        focused(cx).role(),
        Role::Button,
        "the keyboard stays on the choice"
    );
}

/// The window shows the model as it was at the start, with these opened.
fn anew(frame: &Entity<Frame>, opened: &[Action], cx: &mut VisualTestContext) {
    show(frame, model(), opened, cx);
}

/// The window shows this model, with these opened.
fn show(frame: &Entity<Frame>, mut with: Model, opened: &[Action], cx: &mut VisualTestContext) {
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

/// The panels, each with what opens every page of it: the kinds of mods, the parts of Graphics.
fn pages() -> Vec<Vec<Action>> {
    let part = |panel, page| vec![Action::Toggle(panel), page];
    vec![
        vec![Action::Toggle(Panel::Map)],
        part(Panel::Graphics, Action::Part(GraphicsPart::Main)),
        part(Panel::Graphics, Action::Part(GraphicsPart::Detail)),
        part(Panel::Graphics, Action::Part(GraphicsPart::More)),
        vec![Action::Toggle(Panel::Network)],
        vec![Action::Toggle(Panel::Sound)],
        part(Panel::Mods, Action::Group(Group::Fps)),
        part(Panel::Mods, Action::Group(Group::Fix)),
        part(Panel::Mods, Action::Group(Group::Qol)),
        vec![Action::Toggle(Panel::Yours)],
    ]
}

#[gpui::test]
fn every_row_of_every_panel_does_what_it_shows(cx: &mut TestAppContext) {
    let (frame, cx) = &mut open(cx);
    let mut worked = 0;
    for opened in pages() {
        anew(frame, &opened, cx);
        for row in rows(frame, cx) {
            anew(frame, &opened, cx);
            work(frame, &row, cx);
            worked += 1;
        }
    }
    assert!(worked >= 40, "only {worked} rows: a page did not open");
}

fn said(frame: &Entity<Frame>, cx: &mut VisualTestContext) -> (Vec<Option<bool>>, Vec<String>) {
    let all = view(frame, cx).rows.expect("rows").rows;
    (
        all.iter().map(|r| r.eye).collect(),
        all.iter().map(set_to).collect(),
    )
}

fn row_of(frame: &Entity<Frame>, key: &RowKey, cx: &mut VisualTestContext) -> RowView {
    let all = view(frame, cx).rows.expect("rows").rows;
    all.into_iter().find(|r| r.key == *key).expect("the row")
}

/// A key on a tab of the thick or the thin line.
fn focus_tab(line: &str, nth: usize, cx: &mut VisualTestContext) {
    let key = Tabs::key(ElementId::Name(line.to_string().into()), nth);
    cx.update(|window, cx| Kit::of(cx).focus_handle(key, cx).focus(window, cx));
    frames(cx);
}

#[gpui::test]
fn the_tabs_open_their_own_panel_and_page(cx: &mut TestAppContext) {
    let (frame, cx) = &mut open(cx);
    let order = [
        Panel::Map,
        Panel::Graphics,
        Panel::Network,
        Panel::Sound,
        Panel::Mods,
        Panel::Yours,
    ];
    for (nth, panel) in order.into_iter().enumerate().rev() {
        focus_tab("tabs", nth, cx);
        press("enter", cx);
        let open = view(frame, cx).rows.map(|rows| rows.panel);
        assert_eq!(open, Some(panel), "tab {nth}");
    }
    anew(frame, &[Action::Toggle(Panel::Mods)], cx);
    for wanted in [Group::Fix, Group::Qol, Group::Fps] {
        let open = view(frame, cx).rows.expect("rows").groups.expect("kinds");
        let at = open.tabs.iter().position(|tab| tab.open).expect("an open kind");
        focus_tab("settings-groups", at, cx);
        press("right", cx);
        let now = view(frame, cx).rows.expect("rows").groups.expect("kinds");
        let open: Vec<Group> = now.tabs.iter().filter(|t| t.open).map(|t| t.group).collect();
        assert_eq!(open, [wanted]);
    }
    anew(frame, &[Action::Toggle(Panel::Graphics)], cx);
    for (at, wanted) in [
        (0, GraphicsPart::Detail),
        (1, GraphicsPart::More),
        (2, GraphicsPart::Main),
    ] {
        focus_tab("settings-parts", at, cx);
        press("right", cx);
        let now = view(frame, cx).rows.expect("rows").parts.expect("parts");
        let open: Vec<GraphicsPart> = now.tabs.iter().filter(|t| t.open).map(|t| t.part).collect();
        assert_eq!(open, [wanted]);
    }
}

#[gpui::test]
fn an_eye_opens_the_picture_of_its_row_and_escape_shuts_it(cx: &mut TestAppContext) {
    let (frame, cx) = &mut open(cx);
    for id in ["light", "low"] {
        let key = RowKey::Setting(id.to_string());
        anew(frame, &[Action::Toggle(Panel::Map)], cx);
        let (_, set) = said(frame, cx);
        focus(&format!("settings-set-{id}-eye"), cx);
        press("enter", cx);
        assert_eq!(row_of(frame, &key, cx).eye, Some(true), "{id}");
        let (eyes, after) = said(frame, cx);
        assert_eq!(eyes.iter().filter(|e| **e == Some(true)).count(), 1, "{id}");
        assert_eq!(after, set, "an eye changes no setting");
        focus(&format!("settings-set-{id}-pick"), cx);
        press("escape", cx);
        assert_eq!(row_of(frame, &key, cx).eye, Some(false), "{id}");
        let told = focused(cx);
        assert!(
            told.label().unwrap_or_default().starts_with("See "),
            "{id}: the keyboard is not back on the eye: {told:?}"
        );
    }
}

#[gpui::test]
fn the_size_and_the_field_of_view_take_what_is_typed(cx: &mut TestAppContext) {
    let (frame, cx) = &mut open(cx);
    anew(frame, &[Action::Toggle(Panel::Graphics)], cx);
    let res = RowKey::Setting("res".into());
    let size = |frame: &Entity<Frame>, cx: &mut VisualTestContext| {
        let Control::Choice(choice) = row_of(frame, &res, cx).control else {
            panic!("no choices");
        };
        choice.size.expect("the boxes")
    };
    focus("settings-set-res-pick", cx);
    press("right", cx);
    press("right", cx);
    assert!(size(frame, cx).shown, "the last choice is a size of one's own");
    // who goes over the choices by arrow keys stays on them
    assert_eq!(focused(cx).toggled(), Some(Toggled::True));
    for (part, typed) in [("width", "1600"), ("height", "900")] {
        focus(&format!("settings-set-res-{part}"), cx);
        press("ctrl-a", cx);
        cx.simulate_input(typed);
        settle(cx);
        press("enter", cx);
    }
    let now = size(frame, cx);
    assert_eq!((now.width.as_str(), now.height.as_str()), ("1600", "900"));

    let fov = RowKey::Setting("fov".into());
    // its number is typed in the drawer under its choices
    let drawer = |frame: &Entity<Frame>, cx: &mut VisualTestContext| match row_of(frame, &fov, cx).control {
        Control::Choice(choice) => *choice.tune.expect("a drawer"),
        _ => panic!("no field of view"),
    };
    // what is refused is said under the box, and the size stays
    focus("settings-set-res-width", cx);
    press("ctrl-a", cx);
    cx.simulate_input("100");
    settle(cx);
    press("enter", cx);
    let refused = size(frame, cx).refused.expect("a width under 480 is refused");
    assert!(read_out(&refused, cx), "not said: {refused}");

    focus("settings-set-fov-pick", cx);
    press("enter", cx);
    for typed in ["2.2", "9"] {
        focus("settings-set-fov-box", cx);
        press("ctrl-a", cx);
        cx.simulate_input(typed);
        settle(cx);
        press("enter", cx);
        assert_eq!(drawer(frame, cx).text, "2.2", "{typed}");
    }
    let limits = drawer(frame, cx).refused.expect("9 is refused");
    assert!(read_out(&limits, cx), "not said: {limits}");
}

/// Whether these words stand in the window as words of their own.
fn read_out(words: &str, cx: &mut VisualTestContext) -> bool {
    let tree = cx.update(|window, _| window.last_a11y_tree_update().cloned().expect("a tree"));
    tree.nodes
        .iter()
        .any(|(_, node)| node.role() == Role::Label && node.value() == Some(words))
}

#[gpui::test]
fn an_own_mod_takes_the_name_typed_for_it(cx: &mut TestAppContext) {
    let (frame, cx) = &mut open(cx);
    anew(frame, &[Action::Toggle(Panel::Yours)], cx);
    let key = RowKey::Skin("Wraith skin".into());
    let name = |frame: &Entity<Frame>, cx: &mut VisualTestContext| row_of(frame, &key, cx).name;
    focus("settings-skin-Wraith skin-name", cx);
    press("enter", cx);
    assert_eq!(row_of(frame, &key, cx).rename, Some(true));
    press("ctrl-a", cx);
    cx.simulate_input("Blue Wraith");
    settle(cx);
    press("enter", cx);
    assert_eq!(name(frame, cx), "Blue Wraith");
    assert_eq!(row_of(frame, &key, cx).rename, Some(false));
    // Escape drops what was typed
    focus("settings-skin-Wraith skin-name", cx);
    press("enter", cx);
    press("ctrl-a", cx);
    cx.simulate_input("Red Wraith");
    settle(cx);
    press("escape", cx);
    assert_eq!(name(frame, cx), "Blue Wraith");
    assert_eq!(row_of(frame, &key, cx).rename, Some(false));
    // a press on another tab keeps it, and so does one on the tab that is open
    for (typed, tab) in [("Green Wraith", "Sound"), ("Grey Wraith", "Your mods")] {
        focus("settings-skin-Wraith skin-name", cx);
        press("enter", cx);
        press("ctrl-a", cx);
        cx.simulate_input(typed);
        settle(cx);
        for tab in [tab, "Your mods"] {
            let at = middle(Role::Button, tab, cx);
            cx.simulate_click(at, Modifiers::none());
            settle(cx);
        }
        assert_eq!(name(frame, cx), typed, "{tab}");
    }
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

/// The eye of a row reads the two pictures the model names for it, from that row's own folder, and no others.
#[gpui::test]
fn an_eye_reads_the_pictures_of_its_own_row(cx: &mut TestAppContext) {
    let (frame, cx) = &mut open(cx);
    let asked: Arc<Mutex<BTreeSet<String>>> = Arc::default();
    let heard = asked.clone();
    cx.update(|_, cx| {
        let read = move |row: &str, choice: &str| {
            heard.lock().expect("the list").insert(format!("{row}/{choice}"));
            None
        };
        Album::install(cx, Arc::new(read));
    });
    for id in ["light", "low"] {
        let key = RowKey::Setting(id.to_string());
        anew(frame, &[Action::Toggle(Panel::Map)], cx);
        asked.lock().expect("the list").clear();
        focus(&format!("settings-set-{id}-eye"), cx);
        press("enter", cx);
        let sides = row_of(frame, &key, cx).sides.expect("pictures of this row");
        let right = sides.right.expect("two pictures");
        let wanted = [format!("{id}/{}", sides.left), format!("{id}/{right}")];
        assert_eq!(*asked.lock().expect("the list"), BTreeSet::from(wanted), "{id}");
    }
}

/// "Recommended" and "in your game now" are marks on a choice: a screen reader gets them as the choice's
/// description, also after another one is picked.
#[gpui::test]
fn a_choice_is_read_with_its_marks(cx: &mut TestAppContext) {
    let (frame, cx) = &mut open(cx);
    anew(frame, &[Action::Toggle(Panel::Graphics)], cx);
    let preset = RowKey::Setting("preset".into());
    for key in [None, Some("right"), Some("left")] {
        if let Some(key) = key {
            focus("settings-set-preset-pick", cx);
            press(key, cx);
        }
        let Control::Choice(choice) = row_of(frame, &preset, cx).control else {
            panic!("no choices");
        };
        let tree = cx.update(|window, _| window.last_a11y_tree_update().cloned().expect("a tree"));
        let mut marked = 0;
        for option in &choice.options {
            let read =
                tree.nodes.iter().map(|(_, node)| node).find(|node| {
                    node.role() == Role::RadioButton && node.label() == Some(option.label.as_str())
                });
            let read = read.expect("the choice is read");
            let marks = read.description().unwrap_or_default();
            assert_eq!(marks, option.described, "{}", option.label);
            marked += usize::from(!marks.is_empty());
        }
        assert!(marked > 0, "no choice is marked: nothing was tried");
    }
}

/// "What they do" puts a line under every mod's name, and each takes its room.
#[gpui::test]
fn what_they_do_gives_every_mod_its_line(cx: &mut TestAppContext) {
    let (frame, cx) = &mut open(cx);
    let opened = [Action::Toggle(Panel::Mods), Action::Group(Group::Fps)];
    anew(frame, &opened, cx);
    let tops = |cx: &mut VisualTestContext| -> Vec<f64> {
        let tree = cx.update(|window, _| window.last_a11y_tree_update().cloned().expect("a tree"));
        let switches = tree.nodes.iter().filter(|(_, node)| node.role() == Role::Switch);
        switches
            .map(|(_, node)| node.bounds().expect("a place").y0)
            .collect()
    };
    let shut = tops(cx);
    focus("settings-what", cx);
    press("enter", cx);
    let open = tops(cx);
    assert!(shut.len() > 2);
    let gaps = |tops: &[f64]| tops.windows(2).map(|two| two[1] - two[0]).collect::<Vec<_>>();
    for (now, was) in gaps(&open).into_iter().zip(gaps(&shut)) {
        assert!(
            now > was,
            "a row without its line: {now} px, {was} without the lines"
        );
    }

    // and it is read, on every page, by a row of choices too
    let mut read = 0;
    for group in [Group::Fps, Group::Fix, Group::Qol] {
        anew(
            frame,
            &[Action::Toggle(Panel::Mods), Action::Group(group), Action::What],
            cx,
        );
        let tree = cx.update(|window, _| window.last_a11y_tree_update().cloned().expect("a tree"));
        let bare = |text: &str| text.split_whitespace().collect::<String>();
        let told: Vec<String> = tree
            .nodes
            .iter()
            // a switch's line is its description, a row of choices has it as words of their own
            .filter_map(|(_, node)| node.description().or(node.value()).map(bare))
            .collect();
        for row in rows(frame, cx) {
            let Some(what) = row.what.as_ref().filter(|what| !what.always) else {
                continue;
            };
            let line = bare(&what.text);
            assert!(
                told.iter().any(|said| said.contains(&line)),
                "not read: {}",
                row.name
            );
            read += 1;
        }
    }
    assert!(read > 10, "only {read} lines");
}

#[gpui::test]
fn a_size_of_ones_own_picked_by_the_pointer_puts_the_caret_in_the_width_box(cx: &mut TestAppContext) {
    let (frame, cx) = &mut open(cx);
    anew(frame, &[Action::Toggle(Panel::Graphics)], cx);
    // as a click on the choice does: no key has gone down
    let custom = Action::Pick {
        id: "res".into(),
        value: "custom".into(),
    };
    cx.update(|_, cx| frame.update(cx, |frame, cx| frame.act(custom, cx)));
    settle(cx);
    cx.simulate_input("1600");
    press("enter", cx);
    let Control::Choice(choice) = row_of(frame, &RowKey::Setting("res".into()), cx).control else {
        panic!("no choices");
    };
    assert_eq!(choice.size.expect("the boxes").width, "1600");
}

/// The middle of the one part with this role and name.
fn middle(
    role: Role,
    name: &str,
    cx: &mut VisualTestContext,
) -> dlpack_kit::gpui::Point<dlpack_kit::gpui::Pixels> {
    let tree = cx.update(|window, _| window.last_a11y_tree_update().cloned().expect("a tree"));
    let mut nodes = tree.nodes.iter().map(|(_, node)| node);
    let part = nodes.find(|node| node.role() == role && node.label() == Some(name));
    let place = part
        .unwrap_or_else(|| panic!("no {name}"))
        .bounds()
        .expect("a place");
    let scale = f64::from(cx.update(|window, _| window.scale_factor()));
    point(
        px(((place.x0 + place.x1) / 2.0 / scale) as f32),
        px(((place.y0 + place.y1) / 2.0 / scale) as f32),
    )
}

/// What can be opened on a page besides: "What they do", and of every row its drawer, its picture and the boxes for
/// a size or a name.
fn openings(view: &View) -> Vec<Action> {
    let panel = view.rows.as_ref().expect("rows");
    let mut all: Vec<Action> = panel.groups.iter().map(|_| Action::What).collect();
    for row in panel.rows.iter().filter(|row| row.shown) {
        all.extend(row.eye.map(|_| Action::Peek(row.key.clone())));
        match (&row.key, &row.control) {
            (RowKey::Setting(id), Control::Choice(choice)) => {
                all.extend(choice.tune.as_ref().map(|_| Action::Tune(id.clone())));
                all.extend(choice.size.as_ref().map(|_| Action::Pick {
                    id: id.clone(),
                    value: "custom".into(),
                }));
            }
            (RowKey::Skin(name), _) => all.push(Action::Rename(name.clone())),
            _ => {}
        }
    }
    all
}

/// The pairs of parts that answer at one place of the window. What lies on a row answers alone there, and lies on it
/// whole.
fn on_one_place(cx: &mut VisualTestContext) -> Vec<String> {
    let spots = cx.update(|_, cx| Kit::of(cx).spots());
    let shown: Vec<(&str, [f32; 4])> = spots
        .iter()
        .map(|spot| {
            let ([x, y, w, h], [left, top, wide, tall]) = (spot.room, spot.clip);
            let end = [(x + w).min(left + wide), (y + h).min(top + tall)];
            (&*spot.name, [x.max(left), y.max(top), end[0], end[1]])
        })
        .collect();
    let on_row = |part: &str, row: &str| {
        let part = part.strip_prefix(row).and_then(|part| part.strip_prefix('-'));
        part.is_some_and(|part| {
            part.starts_with("pick#") || ["eye", "name", "box", "width", "height"].contains(&part)
        })
    };
    let mut found = Vec::new();
    for (n, (one, a)) in shown.iter().enumerate() {
        for (other, b) in &shown[..n] {
            let both = [a[0].max(b[0]), a[1].max(b[1]), a[2].min(b[2]), a[3].min(b[3])];
            // places are whole pixels of the screen, and that has two to each of these
            let [wide, tall] = [both[2] - both[0], both[3] - both[1]];
            let whole = on_row(one, other) && both == *a || on_row(other, one) && both == *b;
            if wide > 0.25 && tall > 0.25 && !whole {
                found.push(format!("{other} and {one}: {wide} x {tall}"));
            }
        }
    }
    found
}

/// No place belongs to two parts, or one would be pressed in the place of the other. The letters here are wider than
/// the app's own: with those the screen walk looks (walk/walk.py, "press").
#[gpui::test]
fn no_place_of_a_panel_belongs_to_two_parts(cx: &mut TestAppContext) {
    dlpack_kit::watch_text();
    let (frame, cx) = &mut open(cx);
    let (mut found, mut seen) = (Vec::new(), BTreeSet::new());
    for page in pages() {
        anew(frame, &page, cx);
        let more = openings(&view(frame, cx)).into_iter();
        let opened = more.map(|more| [&page[..], &[more]].concat());
        for opened in std::iter::once(page.clone()).chain(opened) {
            anew(frame, &opened, cx);
            for pair in on_one_place(cx) {
                found.push(format!("{opened:?}: {pair}"));
            }
            let spots = cx.update(|_, cx| Kit::of(cx).spots());
            seen.extend(spots.into_iter().map(|spot| spot.name));
        }
    }
    assert!(found.is_empty(), "{found:#?}");
    for part in ["-what", "-eye", "-game", "-slide", "-box", "-width", "-name"] {
        assert!(
            seen.iter().any(|name| name.ends_with(part)),
            "{part} was never there"
        );
    }
}

/// A pack brings names the app has never seen: one letter more at a time, until the name is cut.
#[gpui::test]
fn an_eye_ends_before_the_choices_however_long_the_name_is(cx: &mut TestAppContext) {
    dlpack_kit::watch_text();
    let (frame, cx) = &mut open(cx);
    // the plain game's picture and one more: then there is an eye
    let two = ["on", "exact"].map(String::from).to_vec();
    let pictures = Action::Pictures(Pictures([("see-enemies".to_string(), two)].into()));
    let opened = [pictures, Action::Toggle(Panel::Network)];
    let mut apart = Vec::new();
    for letters in 1..40 {
        let model = changed(|setup| {
            setup["steps"][0]["name"] = "n".repeat(letters).into();
            // nothing is new about it, and no note stands between the eye and the choices
            setup["choices"]["see"]["enemies"] = "normal".into();
        });
        show(frame, model, &opened, cx);
        assert_eq!(on_one_place(cx), Vec::<String>::new(), "{letters} letters");
        let spots = cx.update(|_, cx| Kit::of(cx).spots());
        let room = |name: &str| {
            let name = format!("settings-set-see-enemies-{name}");
            spots.iter().find(|spot| spot.name == name).expect(&name).room
        };
        let ([left, _, wide, _], [choice, ..]) = (room("eye"), room("pick#16"));
        // the eye itself is 18 wide, and 13 px inside of what answers
        assert!(wide >= 13.0 + 18.0, "{letters} letters: {wide}");
        apart.push(choice - (left + wide));
    }
    // it came as near as it can
    let nearest = apart.iter().copied().fold(f32::INFINITY, f32::min);
    assert!(nearest < 4.0 && apart[0] > 100.0, "{apart:?}");
}

/// A tab acts before the box learns that the keyboard has left it, and Escape shuts the panel around it. What was
/// typed counts all the same, and of a size both numbers.
#[gpui::test]
fn what_was_typed_counts_whatever_is_pressed_next(cx: &mut TestAppContext) {
    let (frame, cx) = &mut open(cx);
    let graphics = || Action::Toggle(Panel::Graphics);
    let own_size = || Action::Pick {
        id: "res".into(),
        value: "custom".into(),
    };
    let tune = |id: &str| Action::Tune(id.into());
    let size: &[(&str, &str)] = &[("cw", "1440"), ("ch", "900")];
    let boxes = [
        (vec![graphics(), own_size()], "res-width", "1440x900", size),
        (vec![graphics(), own_size()], "res-height", "1440x900", size),
        (vec![graphics(), tune("fov")], "fov-box", "2.2", &[("fov", "2.2")]),
        (
            vec![graphics(), Action::Part(GraphicsPart::Detail), tune("farz")],
            "farz-box",
            "8000",
            &[("farz", "=8000")],
        ),
    ];
    for (opened, name, typed, wanted) in &boxes {
        let part = if *name == "farz-box" { "Main" } else { "Detail" };
        for next in [
            Some((Role::Button, "Map")),
            Some((Role::Button, "Graphics")),
            Some((Role::Tab, part)),
            None,
        ] {
            // in a drawer Escape puts the old number back
            if next.is_none() && name.ends_with("box") {
                continue;
            }
            anew(frame, opened, cx);
            focus(&format!("settings-set-{name}"), cx);
            press("ctrl-a", cx);
            cx.simulate_input(typed);
            settle(cx);
            match next {
                // the button goes down and stays down
                Some((role, tab)) => {
                    let at = middle(role, tab, cx);
                    cx.simulate_mouse_move(at, None, Modifiers::none());
                    cx.simulate_mouse_down(at, MouseButton::Left, Modifiers::none());
                    settle(cx);
                    cx.simulate_mouse_up(at, MouseButton::Left, Modifiers::none());
                }
                None => cx.simulate_keystrokes("escape"),
            }
            settle(cx);
            let what = format!("{name}, then {next:?}");
            let now = cx.update(|_, cx| {
                let model = frame.read(cx).played.as_ref().expect("a model");
                assert_eq!(model.ui.refused, None, "{what}");
                let held = |id: &str| {
                    let row = model.pack.value(&model.s, id);
                    row.or(model.s.get(id).cloned()).map(|value| value.to_string())
                };
                wanted.iter().map(|(id, _)| held(id)).collect::<Vec<_>>()
            });
            let wanted: Vec<_> = wanted.iter().map(|(_, to)| Some(to.to_string())).collect();
            assert_eq!(now, wanted, "{what}");
        }
    }
}

/// "New", "stock" and the other small words behind a name are read with it.
#[gpui::test]
fn the_marks_behind_a_name_are_read_with_it(cx: &mut TestAppContext) {
    let (frame, cx) = &mut open(cx);
    let mut marks = 0;
    for opened in pages() {
        anew(frame, &opened, cx);
        let tree = cx.update(|window, _| window.last_a11y_tree_update().cloned().expect("a tree"));
        for row in rows(frame, cx) {
            for note in row.notes.iter().filter(|note| note.kind != NoteKind::Limits) {
                let read = |said: Option<&str>| {
                    said.is_some_and(|said| said.contains(&row.name) && said.contains(&note.text))
                };
                assert!(
                    tree.nodes
                        .iter()
                        .any(|(_, node)| read(node.label()) || read(node.value())),
                    "{}: {} is not read",
                    row.name,
                    note.text
                );
                marks += 1;
            }
        }
    }
    assert!(marks >= 2, "only {marks} marks: the pages are not the ones meant");
}

/// The arrow in the title bar looks for an update. With no connection at the first start that is another try to
/// get the mods, which the button below shows.
#[gpui::test]
fn a_click_on_the_arrow_in_the_title_bar_tries_again(cx: &mut TestAppContext) {
    let (frame, mut cx) = open(cx);
    let cx = &mut cx;
    let mut offline = Model::new();
    offline.apply(Action::Flow(Act::Empty));
    let event = Fetch {
        state: "offline".into(),
        ..Fetch::default()
    };
    offline.apply(Action::Flow(Act::Fetched { event, setup: None }));
    frame.update(cx, |frame, cx| {
        frame.shows(offline.view());
        frame.played = Some(offline);
        cx.notify();
    });
    settle(cx);
    assert_eq!(view(&frame, cx).main.button.label, "Try again");

    let tree = cx.update(|window, _| window.last_a11y_tree_update().cloned().expect("a tree"));
    let mut nodes = tree.nodes.iter().map(|(_, node)| node);
    let arrow = nodes.find(|node| node.label() == Some("Check for updates"));
    let place = arrow.expect("the arrow").bounds().expect("a place");
    let scale = f64::from(cx.update(|window, _| window.scale_factor()));
    let middle = point(
        px(((place.x0 + place.x1) / 2.0 / scale) as f32),
        px(((place.y0 + place.y1) / 2.0 / scale) as f32),
    );
    cx.simulate_click(middle, Modifiers::none());
    settle(cx);
    assert_eq!(view(&frame, cx).main.button.label, "Checking");
}

/// The rows that stand in a light: their name, the first words in them, is white.
fn lit(frame: &Entity<Frame>, cx: &mut VisualTestContext) -> Vec<RowKey> {
    let (spots, texts) = cx.update(|_, cx| (Kit::of(cx).spots(), Kit::of(cx).text_boxes()));
    let white = |row: &RowView| {
        let name = id(&row.key);
        let [_, top, _, height] = spots.iter().find(|spot| spot.name == name).expect("a row").room;
        let mut words = texts.iter().filter(|text| {
            let middle = text.room[1] + text.room[3] / 2.0;
            (top..top + height).contains(&middle)
        });
        let first = words.next().expect("its name");
        assert!(row.name.starts_with(first.words.trim_end_matches('\u{2026}')));
        first.colour[..3] == [1.0; 3]
    };
    let rows = view(frame, cx).rows.expect("rows").rows;
    let lit = rows.into_iter().filter(|row| row.shown && white(row));
    lit.map(|row| row.key).collect()
}

/// The pointer stays where the link was, and another row comes to lie there.
#[gpui::test]
fn take_me_there_lights_the_changed_row_and_not_the_one_under_the_pointer(cx: &mut TestAppContext) {
    dlpack_kit::watch_text();
    let (frame, cx) = &mut open(cx);
    let changed = Action::Pick {
        id: "cpu".into(),
        value: "0".into(),
    };
    anew(frame, &[changed, Action::Flow(Act::Link(Link::Plan))], cx);
    let at = middle(Role::Button, "Take me there", cx);
    cx.simulate_mouse_move(at, None, Modifiers::none());
    cx.simulate_click(at, Modifiers::none());
    settle(cx);
    let hint = |cx: &mut VisualTestContext| cx.update(|_, cx| Kit::of(cx).hint());
    let (there, under) = (["cpu", "textures"].map(|id| RowKey::Setting(id.into()))).into();
    assert_eq!(lit(frame, cx), [there]);
    assert_eq!(hint(cx), None, "the foot line speaks of no row either");
    // that one is pointed at as soon as the pointer moves
    cx.simulate_mouse_move(at + point(px(10.0), px(0.0)), None, Modifiers::none());
    settle(cx);
    assert!(hint(cx).is_some());
    let both = lit(frame, cx);
    assert_eq!(both, [under, both[1].clone()]);
    // and a moment later it is the only one that is lit
    let over = Action::Flow(Act::Timer(Timer::Lit(1)));
    cx.update(|_, cx| frame.update(cx, |frame, cx| frame.act(over, cx)));
    settle(cx);
    assert_eq!(lit(frame, cx), both[..1]);
}

/// A switch, a mod and a row that has one light with its drawer: each is lit when its change is led to.
#[gpui::test]
fn take_me_there_lights_a_row_of_every_kind(cx: &mut TestAppContext) {
    dlpack_kit::watch_text();
    let (frame, cx) = &mut open(cx);
    let setting = |id: &str| RowKey::Setting(id.into());
    let far = Action::Pick {
        id: "farz".into(),
        value: "default".into(),
    };
    for (change, row) in [
        (Action::Flip("low".into()), setting("low")),
        (Action::Mod("HUD++".into()), RowKey::Mod("HUD++".into())),
        (far, setting("farz")),
    ] {
        let light = Key::new(&ElementId::from(id(&row))).part(dlpack_settings::DRAWER_LIGHT);
        anew(frame, &[change, Action::Flow(Act::Link(Link::Plan))], cx);
        let at = middle(Role::Button, "Take me there", cx);
        cx.simulate_mouse_move(at, None, Modifiers::none());
        cx.simulate_click(at, Modifiers::none());
        settle(cx);
        assert_eq!(lit(frame, cx), std::slice::from_ref(&row));
        let Control::Choice(choice) = row_of(frame, &row, cx).control else {
            continue;
        };
        assert!(choice.tune.is_some(), "a drawer");
        // where it is before it is asked to go on
        let strength = cx.update(|_, cx| Kit::of(cx).fade(light, 1.0));
        assert_eq!(strength, 1.0);
    }
}
