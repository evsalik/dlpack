//! The share code of the model's setup.

use dlpack_model::view::RowKey;
use dlpack_model::{Action, Model, Setup};
use dlpack_setup_code as code;
use serde_json::json;

fn model() -> Model {
    let setup: Setup = serde_json::from_value(json!({
        "found": true,
        "pack": "6.6.1",
        "now": "2560×1440",
        "sol": true,
        "mods": [
            {"name": "HUD++", "group": "fps", "tab": "mods", "start": true, "recommended": true},
            {"name": "Kill sounds", "group": "qol", "tab": "mods", "start": false},
            {"name": "4:3 menu fixes", "group": "qol", "tab": "mods", "start": true, "recommended": true, "at": ["4:3"]},
        ],
        "choices": {"fresh": true, "now": "2560×1440", "res": "keep", "fov": 2.4, "light": "brighter", "low": "on",
            "snow": "ground", "textures": 4, "filter": "bi", "shader": "low", "farz": "6000", "voice": 100,
            "mods": {"HUD++": true, "Kill sounds": false, "4:3 menu fixes": false}},
    }))
    .unwrap();
    let mut model = Model::new();
    model.apply(Action::Load {
        setup: Box::new(setup),
        picks: None,
    });
    model
}

#[test]
fn a_code_carries_the_picks_to_another_setup() {
    let mut from = model();
    from.apply(Action::Pick {
        id: "light".into(),
        value: "sol".into(),
    });
    from.apply(Action::Pick {
        id: "textures".into(),
        value: 2.into(),
    });
    from.apply(Action::Flip("low".into()));
    from.apply(Action::Mod("Kill sounds".into()));
    from.apply(Action::Fov(1.9));
    let text = from.share_code();
    assert!(text.starts_with("DLP"), "{text}");

    let to = model();
    let code = code::read(&format!("try this: {text} thanks")).unwrap();
    let used = to.with_code(&code);
    assert_eq!(used.unknown, 0);
    let s = &used.next.s;
    assert!(s.is("light", "sol") && s.is("low", "off") && s.has("Kill sounds"));
    // the mip bias is a number in a setup, also when it comes out of a code
    assert_eq!(s.get("textures"), Some(&2.into()));
    assert_eq!(s.fov(), 1.9);
    // the setup it was asked of is as it was
    assert!(to.s.is("light", "brighter"));
}

#[test]
fn what_belongs_to_the_pc_stays() {
    let mut from = model();
    from.apply(Action::Pick {
        id: "res".into(),
        value: "1440x1080".into(),
    });
    from.apply(Action::Flip("bind".into()));
    let code = code::read(&from.share_code()).unwrap();
    let s = model().with_code(&code).next.s;
    assert!(s.is("res", "keep") && s.is("bind", "off"));
    // a mod for one shape of picture stays with the player's own resolution
    assert!(!s.has("4:3 menu fixes"));
}

/// The same setup as an engine that knows the row of the hero icons says it.
fn with_icons() -> Model {
    let mut model = Model::new();
    let mut choices = serde_json::to_value(&self::model().s).unwrap();
    choices["heroicons"] = json!("game");
    let setup: Setup = serde_json::from_value(json!({
        "found": true, "pack": "6.6.1", "now": "2560×1440", "sol": true, "choices": choices,
        "mods": [
            {"name": "HUD++", "group": "fps", "tab": "mods", "start": true, "recommended": true},
            {"name": "Kill sounds", "group": "qol", "tab": "mods", "start": false},
            {"name": "4:3 menu fixes", "group": "qol", "tab": "mods", "start": true, "recommended": true, "at": ["4:3"]},
        ],
    }))
    .unwrap();
    model.apply(Action::Load {
        setup: Box::new(setup),
        picks: None,
    });
    model
}

#[test]
fn hero_icons_travel_in_a_code_and_codes_with_and_without_them_load() {
    let mut from = with_icons();
    from.apply(Action::Pick {
        id: "heroicons".into(),
        value: "small".into(),
    });
    let new = code::read(&from.share_code()).unwrap();
    let to = with_icons();
    let used = to.with_code(&new);
    assert!(used.unknown == 0 && used.next.s.is("heroicons", "small"));
    // an app without the row (2.4.0): the code loads, and one pick is one it doesn't have
    let older = model();
    let old = older.with_code(&new);
    assert_eq!(old.unknown, 1);
    assert!(!old.next.s.knows("heroicons"));
    // a code from such an app says nothing of the row: it stays
    let theirs = code::read(&model().share_code()).unwrap();
    let kept = from.with_code(&theirs).next.s;
    assert!(kept.is("heroicons", "small"));
}

#[test]
fn the_hero_icons_row_is_there_only_where_the_engine_says_it_and_nothing_recommends_it() {
    assert!(model().pack.by("heroicons").is_none());
    let m = with_icons();
    let row = m.pack.by("heroicons").unwrap();
    assert_eq!(row.rec, dlpack_model::pack::Rec::None);
    let labels: Vec<_> = row.opts.iter().map(|o| o.label.as_str()).collect();
    assert_eq!(labels, ["Game's own", "Smaller", "Larger"]);
    assert!(m.s.is("heroicons", "game"));
}

#[test]
fn the_hero_icons_row_shows_its_pictures_with_the_games_own_on_the_left() {
    let mut m = with_icons();
    let key = RowKey::Setting("heroicons".into());
    assert_eq!(m.eye(&key), None, "no pictures on this PC yet");
    let pictures = serde_json::from_value(json!({"heroicons": ["game", "small", "large"]})).unwrap();
    m.apply(Action::Pictures(pictures));
    assert_eq!(m.eye(&key), Some(false));
    let sides = m.sides(&key).unwrap();
    assert_eq!(
        (sides.left_words.as_str(), sides.right_words.as_str()),
        ("Game's own", "Larger")
    );
}
