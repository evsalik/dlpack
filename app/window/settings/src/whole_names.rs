//! No row with an eye has its name cut: the rows of the real pack, measured with the kit's own fonts.

use std::collections::HashMap;

use dlpack_kit::{ARCHIVO_400, ARCHIVO_500, ARCHIVO_600, Type, gap_in};
use dlpack_model::view::{Control, RowKey, RowView};
use dlpack_model::{Action, Model, Panel, Val};
use harfrust::{FontRef, ShaperData, UnicodeBuffer};
use serde_json::{Value, json};

use crate::choice::{beside_choices, choice};
use crate::picture::behind_width;
use crate::row::name_room;
use crate::switch::beside_switch;

/// How wide words are in the kit's own font files.
fn fonts() -> impl Fn(&str, Type) -> f32 {
    let read = |file: &str| {
        let path = format!("{}/../kit/fonts/{file}", env!("CARGO_MANIFEST_DIR"));
        std::fs::read(path).expect("the kit's font")
    };
    let files = HashMap::from([
        (ARCHIVO_400, read("archivo-400.ttf")),
        (ARCHIVO_500, read("archivo-500.ttf")),
        (ARCHIVO_600, read("archivo-600.ttf")),
    ]);
    move |words, ty| {
        let font = FontRef::new(&files[ty.family]).expect("a font");
        let data = ShaperData::new(&font);
        let mut buffer = UnicodeBuffer::new();
        buffer.push_str(words);
        buffer.guess_segment_properties();
        let shaped = data.shaper(&font).build().shape(buffer, &[]);
        let sum: i32 = shaped.glyph_positions().iter().map(|p| p.x_advance).sum();
        sum as f32 * ty.size / 1000.0
    }
}

/// The rows that have pictures, on a PC that has the pack or never had it.
fn model(installed: bool) -> Model {
    let setup = if installed {
        include_str!("../../../model/tests/setups/installed-1080.json")
    } else {
        include_str!("../../../model/tests/setups/first-4k.json")
    };
    let mut model = Model::new();
    model.apply(Action::Load {
        setup: serde_json::from_str(setup).expect("the engine's setup"),
        picks: None,
    });
    let pictures: Value = json!({
        "light": ["game", "brighter", "sol"], "low": ["off", "on"], "snow": ["off", "ground", "falling"],
        "fov": ["3"], "preset": ["comp", "bal", "qual"], "textures": ["4", "3", "2", "1", "0"],
        "shader": ["low", "med", "high"], "farz": ["6000", "default"], "see-far": ["off", "on"],
        "see-heroes": ["off", "on"], "mod-hud": ["off", "on"], "mod-particle-pruning": ["off", "on"],
        "mod-flat-hp-bars": ["off", "on"],
    });
    model.apply(Action::Pictures(
        serde_json::from_value(pictures).expect("rows and choices"),
    ));
    model
}

/// Every row with an eye that is shown, on all tabs.
fn rows(model: &mut Model) -> Vec<RowView> {
    let mut rows = Vec::new();
    for panel in [Panel::Map, Panel::Graphics, Panel::Mods] {
        model.apply(Action::Toggle(panel));
        model.apply(Action::Fine);
        rows.extend(model.view().rows.expect("a panel with rows").rows);
    }
    rows.retain(|row| row.shown && row.eye.is_some() && !row.half);
    rows
}

/// How much room the name of a row has beyond what it needs. None: this kind of row never cuts it.
fn spare(row: &RowView, width: &dyn Fn(&str, Type) -> f32) -> Option<f32> {
    let room = match &row.control {
        Control::Choice(view) => {
            let choices: Vec<_> = view.options.iter().map(choice).collect();
            beside_choices(&choices, width)
        }
        Control::Switch(view) => beside_switch(row, view, width),
        _ => return None,
    };
    let room = name_room(row, 4.0 + behind_width(row.waits, 0.0), room, width);
    Some(room - width(&row.name, Type::NAME))
}

fn check(model: &mut Model, state: &str) -> usize {
    let width = fonts();
    let rows = rows(model);
    for row in &rows {
        if let Some(spare) = spare(row, &width) {
            assert!(spare >= 0.0, "{state}: {} lacks {} px", row.name, -spare);
        }
    }
    rows.len()
}

#[test]
fn a_row_with_an_eye_has_its_whole_name_whatever_is_picked() {
    for installed in [true, false] {
        let mut m = model(installed);
        assert_eq!(check(&mut m, "at the start"), 13, "rows with an eye");
        for row in ["light", "snow", "preset", "textures", "shader", "farz"] {
            let options = &m.pack.by(row).expect("a row of the pack").opts;
            let values: Vec<Val> = options.iter().map(|o| o.id.clone()).collect();
            for value in values {
                let state = format!("{row} at {value}");
                let id = row.to_string();
                m.apply(Action::Pick { id, value });
                check(&mut m, &state);
            }
        }
    }
}

#[test]
fn a_row_that_waits_for_another_switch_has_its_whole_name() {
    for installed in [true, false] {
        let mut m = model(installed);
        m.apply(Action::Flip("low".into()));
        let rows = rows(&mut m);
        let snow = rows.iter().find(|row| row.key == RowKey::Setting("snow".into()));
        assert!(snow.is_some_and(|row| row.waits && !row.notes.is_empty()));
        check(&mut m, "without the Low detail map");
    }
}

/// The main tabs are 26 apart where there is room, and "Full list" ends where the rows end.
#[test]
fn the_line_of_tabs_has_room_for_network_beside_the_players_own_mods() {
    let mut setup: Value =
        serde_json::from_str(include_str!("../../../model/tests/setups/installed-1080.json"))
            .expect("a setup");
    setup["steps"] = json!([{ "id": "x", "name": "X", "tab": "network", "start": "a",
        "positions": [{ "id": "a", "label": "A", "tip": "." }] }]);
    setup["skins"] = json!([{ "name": "Ivy skin", "file": "pak80_dir.vpk", "note": "" }]);
    setup["choices"]["skins"] = json!({ "Ivy skin": true });
    let mut model = Model::new();
    model.apply(Action::Load {
        setup: serde_json::from_value(setup).expect("the engine's setup"),
        picks: None,
    });
    let width = fonts();
    let tabs: Vec<_> = model.view().tabs.into_iter().filter(|tab| !tab.hidden).collect();
    assert_eq!(tabs.len(), 7);
    let widths: Vec<f32> = tabs.iter().map(|tab| width(&tab.label, Type::NAME)).collect();
    let gap = gap_in(crate::ROW, &widths, 26.0);
    assert!(gap > 25.0, "{gap} px apart");
}
