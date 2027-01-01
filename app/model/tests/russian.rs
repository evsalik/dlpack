//! The window's own rows and mods reach `t()` through a variable, which the test of the tables cannot see.
//! One program, so that the language it sets is nobody else's.

use dlpack_model::view::RowKey;
use dlpack_model::{Action, Group, Model, Pack, Panel, Setup, Topic};
use dlpack_words::{Lang, set};
use std::collections::BTreeSet;

/// Said the same in both languages.
const AS_THEY_ARE: [&str; 10] = [
    "1x",
    "1.5x",
    "2x",
    "4x",
    "16x",
    "AMD",
    "HUD++",
    "Project Sol",
    "Sol",
    "FPS",
];

#[test]
fn every_text_of_the_windows_own_rows_has_a_russian_line() {
    let lines: BTreeSet<String> = dlpack_words::lines().map(|(en, _)| en).collect();
    let pack = Pack::built_in();
    let mut texts = vec![pack.source.clone()];
    for row in &pack.settings {
        texts.extend([row.name.clone(), row.about.clone()]);
        for o in &row.opts {
            texts.extend([o.label.clone(), o.tip.clone()]);
        }
    }
    for m in &pack.mods {
        texts.extend([m.name.clone(), m.tip.clone()]);
    }
    texts.extend(pack.row_mod.values().cloned());
    texts.extend(Topic::ALL.map(|t| t.title().to_string()));
    texts.extend(Group::ALL.map(|g| g.title().to_string()));
    let missing: Vec<&String> = texts
        .iter()
        .filter(|t| t.chars().any(|c| c.is_ascii_alphabetic()))
        .filter(|t| !AS_THEY_ARE.contains(&t.as_str()) && !lines.contains(*t))
        .collect();
    assert!(missing.is_empty(), "no Russian line for: {missing:#?}");

    // the place names on the pictures are the pack's own words (previews.json), shown by the window
    let previews: serde_json::Value = serde_json::from_str(include_str!("../../../previews.json")).unwrap();
    for name in ["places", "more"]
        .iter()
        .filter_map(|key| previews[key].as_object())
        .flatten()
        .flat_map(|(_, v)| v.as_array().unwrap())
    {
        assert!(
            lines.contains(name.as_str().unwrap()),
            "no Russian line for the place {name}"
        );
    }

    set(Lang::Ru);
    let tabs: Vec<String> = Model::new().view().tabs.into_iter().map(|t| t.label).collect();
    assert!(tabs.iter().any(|t| t == "Карта"), "{tabs:?}");
    assert_eq!(place_names(), ["За паром", "Крупный план"]);
    for mods in [true, false] {
        let notes = update_notes(mods);
        assert!(
            notes.contains("Предупреждения остаются"),
            "of a mod: {mods}, {notes}"
        );
    }
    let versions = versions_panel();
    assert!(versions.contains("Предупреждения остаются"), "{versions}");
    set(Lang::En);
}

/// The panel behind the title, with one line the tables know in the pack's newest version.
fn versions_panel() -> String {
    let mut setup: serde_json::Value =
        serde_json::from_str(include_str!("setups/installed-1080.json")).unwrap();
    setup["changelog"] = serde_json::json!([["99.0.0", ["Warnings stay; glow, smoke and sparks go."], ""]]);
    let mut model = Model::new();
    model.apply(Action::Load {
        setup: Box::new(serde_json::from_value(setup).unwrap()),
        picks: None,
    });
    model.apply(Action::Toggle(Panel::About));
    serde_json::to_string(&model.view().main.panel).unwrap()
}

/// "What's new" with one line the tables know, as a mod's note or else as the pack's.
fn update_notes(mods: bool) -> String {
    let line = "Warnings stay; glow, smoke and sparks go.";
    let mut setup: serde_json::Value =
        serde_json::from_str(include_str!("setups/installed-1080.json")).unwrap();
    let news = serde_json::json!({"name": "Particle Pruning", "version": "2", "lines": [line]});
    setup["whatsNew"] = serde_json::Value::Array(if mods { vec![news] } else { Vec::new() });
    setup["changelog"] = serde_json::json!([["99.0.0", [line], ""]]);
    let mut model = Model::new();
    model.apply(Action::Load {
        setup: Box::new(serde_json::from_value(setup).unwrap()),
        picks: None,
    });
    model.apply(Action::Toggle(Panel::Changes));
    serde_json::to_string(&model.view().main.panel).unwrap()
}

/// The names on an open picture of a row that has two places.
fn place_names() -> Vec<String> {
    let setup: Setup = serde_json::from_str(include_str!("setups/installed-1080.json")).unwrap();
    let mut model = Model::new();
    model.apply(Action::Load {
        setup: Box::new(setup),
        picks: None,
    });
    let names = serde_json::json!({"light": ["Hero behind", "Close up"]});
    model.apply(Action::PlaceNames(serde_json::from_value(names).unwrap()));
    let pictures = serde_json::json!({"light": ["game", "brighter"], "light--2": ["game", "brighter"]});
    model.apply(Action::Pictures(serde_json::from_value(pictures).unwrap()));
    model.apply(Action::Toggle(Panel::Map));
    let light = RowKey::Setting("light".into());
    model.apply(Action::Peek(light.clone()));
    model.places(&light).expect("two places").names
}
