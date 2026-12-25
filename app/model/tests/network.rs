//! The Network tab: rows of choices the window knows nothing of but what the pack says.

use dlpack_model::view::{Control, NoteKind, RowKey, RowView};
use dlpack_model::{Action, Model, Panel, Topic, Val};
use serde_json::{Value, json};

/// The engine's setup with two rows on the Network tab. `see`: what it says of them on this PC.
fn model(installed: bool, see: Value, yours: Value) -> Model {
    let text = if installed {
        include_str!("setups/installed-1080.json")
    } else {
        include_str!("setups/first-4k.json")
    };
    let mut setup: Value = serde_json::from_str(text).unwrap();
    let at = |id: &str| json!({ "id": id, "label": id.to_uppercase(), "tip": format!("What {id} does.") });
    let row = |id: &str, name: &str, tab: &str| {
        json!({ "id": id, "name": name, "tip": "What it is.", "tab": tab, "start": "normal",
            "positions": [at("exact"), at("normal"), at("smooth")] })
    };
    setup["steps"] = json!([
        row("enemies", "Enemy movement", "network"),
        row("inputs", "Your inputs", "network"),
        row("later", "Not for this window", "radar"),
    ]);
    for (id, at) in see.as_object().unwrap() {
        setup["choices"]["see"][id] = at.clone();
    }
    for (id, value) in yours.as_object().unwrap() {
        setup["yours"][id] = value.clone();
    }
    let mut model = Model::new();
    model.apply(Action::Load {
        setup: serde_json::from_value(setup).unwrap(),
        picks: None,
    });
    model.apply(Action::Toggle(Panel::Network));
    model
}

fn pick(id: &str, value: &str) -> Action {
    Action::Pick {
        id: id.into(),
        value: Val::text(value),
    }
}

fn row(model: &Model, id: &str) -> RowView {
    let rows = model.view().rows.expect("the tab is open").rows;
    let key = RowKey::Setting(id.into());
    rows.into_iter().find(|r| r.key == key).expect("the row")
}

/// The labels of a row's choices: "*" in front of the picked one, "!" of the recommended one, "o" of the one in the game.
fn choices(row: &RowView) -> Vec<String> {
    let Control::Choice(view) = &row.control else {
        panic!("no choices");
    };
    let mark = |on: bool, sign: &'static str| if on { sign } else { "" };
    let said = view.options.iter().map(|o| {
        let marks = [
            mark(o.picked, "*"),
            mark(o.recommended, "!"),
            mark(o.in_game, "o"),
        ];
        marks.concat() + &o.label
    });
    said.collect()
}

fn is_new(row: &RowView) -> bool {
    row.notes.iter().any(|n| n.kind == NoteKind::New)
}

#[test]
fn the_tab_stands_beside_graphics_and_has_the_packs_rows() {
    let m = model(
        false,
        json!({ "enemies": "normal", "inputs": "normal" }),
        json!({}),
    );
    let labels: Vec<String> = m.view().tabs.into_iter().map(|t| t.label).collect();
    assert_eq!(labels[..4], ["Map", "Graphics", "Network", "Sound"]);
    let rows = m.view().rows.unwrap().rows;
    let shown: Vec<&str> = rows.iter().filter(|r| r.shown).map(|r| r.name.as_str()).collect();
    assert_eq!(shown, ["Enemy movement", "Your inputs"]);
    assert_eq!(choices(&rows[0]), ["EXACT", "*!NORMAL", "SMOOTH"]);
    let what = rows[0].what.as_ref().unwrap();
    assert!(what.always);
    assert_eq!(what.text, "What it is.\nNORMAL: What normal does.");
    assert!(m.all_mine().is_empty() && !is_new(&rows[0]));
}

#[test]
fn without_such_rows_there_is_no_tab() {
    let mut m = Model::new();
    let setup = serde_json::from_str(include_str!("setups/first-4k.json")).unwrap();
    m.apply(Action::Load { setup, picks: None });
    assert!(m.view().tabs.iter().all(|t| t.panel != Panel::Network));
}

#[test]
fn a_pick_is_explained_counted_and_handed_to_the_engine() {
    let mut m = model(
        true,
        json!({ "enemies": "normal", "inputs": "normal" }),
        json!({}),
    );
    m.apply(pick("see-enemies", "smooth"));
    let r = row(&m, "see-enemies");
    assert_eq!(choices(&r), ["EXACT", "!oNORMAL", "*SMOOTH"]);
    assert_eq!(r.what.unwrap().text, "What it is.\nSMOOTH: What smooth does.");
    assert_eq!(m.mine(Topic::Network), ["Enemy movement: SMOOTH"]);
    assert_eq!(m.s.for_engine()["see"]["enemies"], json!("smooth"));
    let turns = m.turns().unwrap();
    assert_eq!(turns.from.len(), 1);
    assert_eq!(turns.from[0].0, "Enemy movement");

    // in a code for a friend, too
    let code = m.share_code();
    let mut friend = model(
        false,
        json!({ "enemies": "normal", "inputs": "normal" }),
        json!({}),
    );
    let read = dlpack_setup_code::read(&code).expect("a code");
    friend.s = friend.with_code(&read).next.s;
    assert_eq!(friend.s.see["enemies"], "smooth");

    m.pack.reset(&mut m.s);
    assert!(m.mine(Topic::Network).is_empty());
}

#[test]
fn a_row_the_installed_pack_did_not_have_is_new_until_it_was_seen() {
    let mut m = model(true, json!({ "inputs": "normal" }), json!({}));
    assert_eq!(m.news(Topic::Network, None), ["Enemy movement"]);
    let r = row(&m, "see-enemies");
    assert!(is_new(&r) && !is_new(&row(&m, "see-inputs")));
    assert_eq!(choices(&r), ["EXACT", "*!NORMAL", "SMOOTH"]);
    assert_eq!(m.s.for_engine()["see"]["enemies"], json!("normal"));
    m.apply(Action::Toggle(Panel::Map));
    assert!(m.news(Topic::Network, None).is_empty());
}

#[test]
fn a_value_of_the_players_own_is_a_choice_that_says_which() {
    let m = model(
        true,
        json!({ "enemies": "yours", "inputs": "normal" }),
        json!({ "enemies": "4" }),
    );
    let r = row(&m, "see-enemies");
    assert_eq!(choices(&r), ["EXACT", "!NORMAL", "SMOOTH", "*Yours: 4"]);
    assert_eq!(r.what.unwrap().text, "What it is.\nAs you have it now.");
    assert_eq!(m.s.for_engine()["see"]["enemies"], json!("yours"));
}
