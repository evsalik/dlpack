//! The small mark "stock": a choice or a value that is Deadlock's own.

use dlpack_model::view::{Control, NoteKind, RowKey, RowView};
use dlpack_model::{Action, Model, Panel, Val};
use serde_json::{Value, json};

fn pick(id: &str, value: impl Into<Val>) -> Action {
    Action::Pick {
        id: id.into(),
        value: value.into(),
    }
}

fn model(panel: Panel, steps: Value) -> Model {
    let mut setup: Value = serde_json::from_str(include_str!("setups/installed-1080.json")).unwrap();
    setup["steps"] = steps;
    let mut model = Model::new();
    model.apply(Action::Load {
        setup: serde_json::from_value(setup).unwrap(),
        picks: None,
    });
    model.apply(Action::Toggle(panel));
    model
}

fn network() -> Model {
    let at = |id: &str, tip: &str| json!({ "id": id, "label": id, "tip": tip });
    let row = |id: &str| {
        json!({ "id": id, "name": id, "tip": "What it is.", "tab": "network", "start": "normal",
            "positions": [at("exact", "Less."), at("normal", "The middle."), at("smooth", "More.")] })
    };
    let mut inputs = row("inputs");
    inputs["positions"][1] = at("normal", "One in reserve, the game's own value.");
    model(Panel::Network, json!([row("enemies"), inputs, row("unheard")]))
}

fn row(model: &Model, id: &str) -> RowView {
    let rows = model.view().rows.expect("the tab is open").rows;
    let key = RowKey::Setting(id.into());
    rows.into_iter().find(|r| r.key == key).expect("the row")
}

/// Of each choice of a row: whether it has the mark, and what the foot says when it is pointed at.
fn choices(row: &RowView) -> Vec<(bool, String)> {
    let Control::Choice(view) = &row.control else {
        panic!("no choices");
    };
    view.options.iter().map(|o| (o.stock, o.hint.line())).collect()
}

fn stock_note(row: &RowView) -> Option<&str> {
    let note = row.notes.iter().find(|n| n.kind == NoteKind::Stock)?;
    assert_eq!(note.text, "stock");
    note.hint.as_deref()
}

#[test]
fn network_marks_the_games_own_choice() {
    let model = network();
    let enemies = choices(&row(&model, "see-enemies"));
    assert_eq!(
        enemies.iter().map(|c| c.0).collect::<Vec<_>>(),
        [false, true, false]
    );
    assert_eq!(enemies[1].1, "The middle. Deadlock's own value. Recommended.");
    // a tip that says it itself is not said twice
    let inputs = choices(&row(&model, "see-inputs"));
    assert!(inputs[1].0);
    assert_eq!(inputs[1].1, "One in reserve, the game's own value. Recommended.");
    // a row the window knows nothing of has no mark
    assert!(choices(&row(&model, "see-unheard")).iter().all(|c| !c.0));
}

#[test]
fn the_mark_stays_on_its_choice_when_another_is_picked() {
    let mut model = network();
    model.apply(pick("see-enemies", Val::text("smooth")));
    let enemies = choices(&row(&model, "see-enemies"));
    assert!(enemies[1].0 && !enemies[2].0);
    assert_eq!(stock_note(&row(&model, "see-enemies")), None);
}

#[test]
fn the_voices_say_it_on_their_plate() {
    let mut model = model(Panel::Sound, json!([]));
    let marked = |m: &Model| {
        let plates = choices(&row(m, "voice"));
        plates.iter().map(|c| c.0).collect::<Vec<_>>()
    };
    assert_eq!(marked(&model), [false, false, false, true]);
    assert_eq!(stock_note(&row(&model, "voice")), None);
    model.apply(Action::Slide {
        id: "voice".into(),
        step: 1,
    });
    assert_eq!(marked(&model), [false, false, false, true]);
}

/// The values the marked choices stand for in the pack that is here, against Deadlock's: a pack that changes
/// one of them must not keep the mark. The two network lines are in Valve's gameinfo.gi; the others are
/// lines Valve's file does not have, so the game's own is what it does without them.
#[test]
fn the_packs_marked_values_are_still_the_ones_meant() {
    let manifest: Value = serde_json::from_str(include_str!("../../../pack/manifest.json")).unwrap();
    let controls = manifest["quality"]["controls"].as_array().unwrap();
    let lines = |id: &str, position: &str| {
        let control = controls.iter().find(|c| c["id"] == id).expect(id);
        let positions = control["positions"].as_array().unwrap();
        positions.iter().find(|p| p["id"] == position).expect(position)["gameinfo"].clone()
    };
    assert_eq!(
        lines("enemies", "normal"),
        json!({ "cl_clock_buffer_ticks": "1" })
    );
    assert_eq!(
        lines("inputs", "normal"),
        json!({ "cl_tickpacket_desired_queuelength": "1" })
    );
    assert_eq!(lines("far", "on")["r_size_cull_threshold"], "0.8");
    assert_eq!(lines("heroes", "on")["sc_screen_size_lod_scale_override"], "-1");
    assert_eq!(lines("effects", "on")["r_particle_timescale"], "1");
    assert_eq!(lines("glow", "on")["citadel_trooper_glow_disabled"], "0");
    assert_eq!(lines("shadows", "on")["r_ssao"], "true");
}
