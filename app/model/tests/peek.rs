//! The picture behind a row's eye: which rows have one and what is left and right.

use dlpack_model::view::{RowKey, Sides};
use dlpack_model::{Action, Model, Panel, Pictures, Setup};
use serde_json::{Value, json};

/// The engine's own answer for a made-up PC: pack 6.6.1 installed as recommended at 1920×1080, or never installed.
fn setup(installed: bool, change: impl Fn(&mut Value)) -> Setup {
    let text = if installed {
        include_str!("setups/installed-1080.json")
    } else {
        include_str!("setups/first-4k.json")
    };
    let mut setup: Value = serde_json::from_str(text).unwrap();
    change(&mut setup);
    serde_json::from_value(setup).unwrap()
}

fn pictures() -> Pictures {
    serde_json::from_value(json!({
        "light": ["game", "brighter", "sol"], "solv": ["1.2", "1.1"], "solc": ["today", "richer", "vibrant"],
        "low": ["off", "on"], "snow": ["off", "ground", "falling"], "thick": ["off", "1", "1.5", "2"],
        "see-far": ["off", "on"], "farz": ["6000", "default"], "preset": ["comp", "bal", "qual"],
        "textures": ["4", "2", "0"], "fov": ["3"], "mod-hud": ["off", "on"], "mod-flat-hp-bars": ["off", "on"],
    }))
    .unwrap()
}

fn model(installed: bool, change: impl Fn(&mut Value)) -> Model {
    let mut model = Model::new();
    model.apply(Action::Load {
        setup: Box::new(setup(installed, change)),
        picks: None,
    });
    model.apply(Action::Pictures(pictures()));
    model
}

fn row(id: &str) -> RowKey {
    RowKey::Setting(id.to_string())
}

fn words(model: &Model, key: &RowKey) -> (String, String) {
    let Sides {
        left_words,
        right_words,
        ..
    } = model.sides(key).unwrap();
    (left_words, right_words)
}

fn pair(left: &str, right: &str) -> (String, String) {
    (left.to_string(), right.to_string())
}

#[test]
fn with_the_pack_in_the_game_left_is_now_and_right_the_nearest_other_choice() {
    let m = model(true, |s| s["sol"] = json!(true));
    assert_eq!(words(&m, &row("light")), pair("Now: Brighter", "Game default"));
    assert_eq!(words(&m, &row("low")), pair("Off", "Now: On"));
    assert_eq!(
        words(&m, &row("snow")),
        pair("Now: On the ground", "Snow + falling")
    );
    assert_eq!(words(&m, &row("thick")), pair("Now: 1x", "Off"));
    assert_eq!(words(&m, &row("see-far")), pair("Now: Off", "On"));
    assert_eq!(words(&m, &row("farz")), pair("Now: 6000", "Game's own"));
    assert_eq!(words(&m, &row("preset")), pair("Now: Competitive", "Quality"));
    assert_eq!(words(&m, &RowKey::Mod("HUD++".into())), pair("Off", "Now: On"));
    assert_eq!(
        words(&m, &RowKey::Mod("Flat HP bars".into())),
        pair("Off", "Now: On")
    );
}

/// Every row that has pictures, with the words on both sides: as on the approved page of the design.
#[test]
fn the_words_on_all_thirteen_pictures() {
    let setting = |id: &str| row(id);
    let of_mod = |name: &str| RowKey::Mod(name.to_string());
    let all = [
        (
            setting("light"),
            pair("Game default", "Brighter"),
            pair("Now: Brighter", "Game default"),
        ),
        (setting("low"), pair("Off", "On"), pair("Off", "Now: On")),
        (
            setting("snow"),
            pair("Snow + falling", "On the ground"),
            pair("Now: On the ground", "Snow + falling"),
        ),
        (setting("fov"), pair("2.4", ""), pair("Now: 1.9", "")),
        (
            setting("preset"),
            pair("Quality", "Competitive"),
            pair("Now: Competitive", "Quality"),
        ),
        (
            setting("textures"),
            pair("0 highest", "4 lowest"),
            pair("Now: 4 lowest", "0 highest"),
        ),
        (setting("shader"), pair("High", "Low"), pair("Now: Low", "High")),
        (
            setting("farz"),
            pair("Game's own", "6000"),
            pair("Now: 6000", "Game's own"),
        ),
        (setting("see-far"), pair("Off", "On"), pair("Now: Off", "On")),
        (setting("see-heroes"), pair("Off", "On"), pair("Now: Off", "On")),
        (of_mod("HUD++"), pair("Off", "On"), pair("Off", "Now: On")),
        (
            of_mod("Particle Pruning"),
            pair("Off", "On"),
            pair("Off", "Now: On"),
        ),
        (of_mod("Flat HP bars"), pair("Off", "On"), pair("Off", "Now: On")),
    ];
    let pictures: Pictures = serde_json::from_value(json!({
        "light": ["game", "brighter", "sol"], "low": ["off", "on"], "snow": ["off", "ground", "falling"],
        "fov": ["3"], "preset": ["comp", "bal", "qual"], "textures": ["4", "3", "2", "1", "0"],
        "shader": ["low", "med", "high"], "farz": ["6000", "default"], "see-far": ["off", "on"],
        "see-heroes": ["off", "on"], "mod-hud": ["off", "on"], "mod-particle-pruning": ["off", "on"],
        "mod-flat-hp-bars": ["off", "on"],
    }))
    .unwrap();
    assert_eq!(pictures.0.len(), all.len());
    let mut new = model(false, |_| {});
    let mut has = model(true, |s| s["choices"]["fov"] = json!(1.9));
    for m in [&mut new, &mut has] {
        m.apply(Action::Pictures(pictures.clone()));
        // nothing was seen to change with these, so they have no pictures
        for id in ["filter", "thick", "see-glow", "see-effects"] {
            assert_eq!(m.eye(&row(id)), None, "{id}");
        }
    }
    for (key, first, installed) in all {
        assert_eq!(words(&new, &key), first, "{key:?}, a new player");
        assert_eq!(words(&has, &key), installed, "{key:?}, with the pack in the game");
    }
}

#[test]
fn project_sol_in_the_game() {
    let m = model(true, |s| {
        s["sol"] = json!(true);
        s["choices"]["light"] = json!("sol");
    });
    assert_eq!(words(&m, &row("light")), pair("Now: Project Sol", "Brighter"));
    assert_eq!(words(&m, &row("solv")), pair("Now: 1.2", "1.1"));
    // the recommended colours are the left side already, so the last choice comes
    assert_eq!(words(&m, &row("solc")), pair("Now: Sol's own", "Vibrant"));
}

#[test]
fn a_new_player_sees_the_plain_game_on_the_left() {
    let mut m = model(false, |s| s["sol"] = json!(true));
    assert!(m.was.is_none());
    assert_eq!(words(&m, &row("light")), pair("Game default", "Brighter"));
    assert_eq!(words(&m, &row("low")), pair("Off", "On"));
    assert_eq!(words(&m, &row("snow")), pair("Snow + falling", "On the ground"));
    assert_eq!(words(&m, &row("thick")), pair("Off", "1x"));
    assert_eq!(words(&m, &row("farz")), pair("Game's own", "6000"));
    assert_eq!(words(&m, &row("preset")), pair("Quality", "Competitive"));
    assert_eq!(words(&m, &RowKey::Mod("HUD++".into())), pair("Off", "On"));
    m.apply(Action::Pick {
        id: "light".into(),
        value: "sol".into(),
    });
    assert_eq!(words(&m, &row("solv")), pair("1.1", "1.2"));
    assert_eq!(words(&m, &row("solc")), pair("Sol's own", "Vibrant"));
}

#[test]
fn a_dropped_pack_counts_as_the_plain_game() {
    let m = model(true, |s| s["choices"]["dropped"] = json!("gameinfo"));
    assert_eq!(words(&m, &row("light")), pair("Game default", "Brighter"));
}

#[test]
fn a_new_row_has_nothing_in_the_game() {
    let m = model(true, |s| {
        s["choices"].as_object_mut().unwrap().remove("farz");
    });
    assert!(m.is_new("farz"));
    assert_eq!(words(&m, &row("farz")), pair("Game's own", "6000"));
}

#[test]
fn a_pick_changes_the_right_side_and_now_stays_left() {
    let mut m = model(true, |_| {});
    m.apply(Action::Pick {
        id: "snow".into(),
        value: "off".into(),
    });
    assert_eq!(words(&m, &row("snow")), pair("Now: On the ground", "None"));
    m.apply(Action::Pick {
        id: "light".into(),
        value: "game".into(),
    });
    assert_eq!(words(&m, &row("light")), pair("Now: Brighter", "Game default"));
}

#[test]
fn a_pick_without_a_picture_shows_the_left_one_alone() {
    // filtering has no pictures at all: no eye
    let mut m = model(true, |_| {});
    assert_eq!(m.eye(&row("filter")), None);
    // the mip bias has none for 3
    m.apply(Action::Pick {
        id: "textures".into(),
        value: 3.into(),
    });
    let sides = m.sides(&row("textures")).unwrap();
    assert_eq!((sides.left, sides.right), (4.into(), None));
    assert_eq!(
        (sides.left_words.as_str(), sides.right_words.as_str()),
        ("Now: 4 lowest", "No picture of 3")
    );
    // and the preset is then a mix of its own
    assert_eq!(
        words(&m, &row("preset")),
        pair("Now: Competitive", "No picture of Your own mix")
    );
}

#[test]
fn a_value_of_the_players_own_in_the_game_gives_way_to_the_plain_game() {
    let m = model(true, |s| {
        s["choices"]["farz"] = json!("keep");
        s["yours"]["farz"] = json!("4500");
    });
    let sides = m.sides(&row("farz")).unwrap();
    assert_eq!(sides.left_words, "Game's own");
    assert_eq!(
        (sides.right, sides.right_words.as_str()),
        (None, "No picture of Yours: 4500")
    );
}

#[test]
fn the_field_of_view_is_one_picture_of_the_picked_number() {
    let mut m = model(true, |_| {});
    let sides = m.sides(&row("fov")).unwrap();
    assert_eq!((sides.left, sides.right), (2.4.into(), None));
    assert_eq!(
        (sides.left_words.as_str(), sides.right_words.as_str()),
        ("Now: 2.4", "")
    );
    m.apply(Action::Fov(1.9));
    assert_eq!(m.sides(&row("fov")).unwrap().left_words, "1.9");
}

#[test]
fn every_row_with_an_eye_says_what_its_picture_shows() {
    let mut m = model(true, |_| {});
    m.apply(Action::Toggle(Panel::Map));
    let rows = m.view().rows.unwrap().rows;
    assert!(rows.iter().any(|r| r.eye == Some(false)));
    for r in rows {
        assert_eq!(r.sides, m.sides(&r.key));
        assert_eq!(r.sides.is_some(), r.eye.is_some(), "{:?}", r.key);
    }
}

#[test]
fn an_eye_needs_the_plain_picture_and_one_more() {
    let mut m = model(true, |_| {});
    let with = |m: &mut Model, list: Value| {
        m.apply(Action::Pictures(serde_json::from_value(list).unwrap()));
    };
    with(
        &mut m,
        json!({"light": ["brighter", "sol"], "low": ["on"], "snow": ["falling"], "mod-hud": ["on"]}),
    );
    for key in [row("light"), row("low"), row("snow"), RowKey::Mod("HUD++".into())] {
        assert_eq!(m.eye(&key), None, "{key:?}");
    }
    with(
        &mut m,
        json!({"light": ["game", "sol"], "low": ["off", "on"], "fov": ["3"], "mod-hud": ["off", "on"]}),
    );
    for key in [row("light"), row("low"), row("fov"), RowKey::Mod("HUD++".into())] {
        assert_eq!(m.eye(&key), Some(false), "{key:?}");
    }
    // a row or a choice the app does not know is no error
    with(
        &mut m,
        json!({"nothing": ["a", "b"], "light": ["game", "brighter", "moonlight"]}),
    );
    assert_eq!(m.eye(&row("light")), Some(false));
}

#[test]
fn the_eye_opens_one_picture_at_a_time_and_only_on_a_row_that_counts() {
    let mut m = model(true, |_| {});
    let open = |m: &Model| {
        m.view().rows.map(|p| {
            p.rows
                .into_iter()
                .filter(|r| r.eye == Some(true))
                .map(|r| r.key)
                .collect::<Vec<_>>()
        })
    };
    m.apply(Action::Toggle(Panel::Map));
    assert_eq!(open(&m), Some(vec![]));
    m.apply(Action::Peek(row("light")));
    assert_eq!(open(&m), Some(vec![row("light")]));
    m.apply(Action::Peek(row("snow")));
    assert_eq!(open(&m), Some(vec![row("snow")]));
    // a press on the eye never flips the switch, and a pick elsewhere leaves the picture open
    m.apply(Action::Pick {
        id: "light".into(),
        value: "game".into(),
    });
    assert_eq!(m.ui.peek, Some(row("snow")));
    // Low detail map off: Snow no longer counts, its picture shuts and its eye takes no press
    m.apply(Action::Flip("low".into()));
    assert_eq!(m.ui.peek, None);
    m.apply(Action::Peek(row("snow")));
    assert_eq!(m.ui.peek, None);
    // pressed again it shuts; another tab shuts it too, and it is not remembered
    m.apply(Action::Peek(row("low")));
    m.apply(Action::Peek(row("low")));
    assert_eq!(m.ui.peek, None);
    m.apply(Action::Peek(row("low")));
    m.apply(Action::Toggle(Panel::Graphics));
    m.apply(Action::Toggle(Panel::Map));
    assert_eq!(open(&m), Some(vec![]));
    // a row on another tab has no press to take
    m.apply(Action::Peek(row("farz")));
    assert_eq!(m.ui.peek, None);
}

#[test]
fn a_mods_folder_is_its_name_in_small_letters() {
    assert_eq!(dlpack_model::folder_of("HUD++"), "mod-hud");
    assert_eq!(dlpack_model::folder_of("Flat HP bars"), "mod-flat-hp-bars");
    assert_eq!(
        dlpack_model::folder_of("Alive counter (R6 style)"),
        "mod-alive-counter-r6-style"
    );
}
