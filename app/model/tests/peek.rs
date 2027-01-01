//! The picture behind a row's eye: which rows have one and what is left and right.

use dlpack_model::view::{RowKey, Sides};
use dlpack_model::{Action, Model, Panel, Pictures, Setup, Val};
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
        "light": ["game", "brighter", "sol"], "solc": ["today", "richer", "vibrant"],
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
        json!({"light": ["brighter", "sol"], "low": ["on"], "snow": ["falling"], "mod-hud": ["on"],
            "mod-flat-hp-bars": ["off"]}),
    );
    let mods = [RowKey::Mod("HUD++".into()), RowKey::Mod("Flat HP bars".into())];
    for key in [row("light"), row("low"), row("snow")].into_iter().chain(mods) {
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

// ---- places ----

/// Lighting in three places, the last one without Project Sol; a mod in two.
fn placed() -> Model {
    let mut m = model(true, |s| s["sol"] = json!(true));
    let names = json!({"light": ["Street", "Avenue", "Roof"], "mod-hud": ["Near", "Far"], "low": ["One", "Two"],
        "fov": ["One", "Two"]});
    m.apply(Action::PlaceNames(serde_json::from_value(names).unwrap()));
    let pictures = json!({
        "light": ["game", "brighter", "sol"], "light--2": ["game", "brighter", "sol"],
        "light--3": ["game", "brighter"], "low": ["off", "on"], "low--2": ["on"], "mod-hud": ["off", "on"],
        "mod-hud--2": ["off", "on"], "fov": ["3"], "fov--2": ["3"],
    });
    m.apply(Action::Pictures(serde_json::from_value(pictures).unwrap()));
    m.apply(Action::Toggle(Panel::Map));
    m
}

/// The names on the open picture, the one shown, and the folder the halves are read from.
fn places(m: &Model, key: &RowKey) -> (String, String) {
    let shown = m.sides(key).unwrap().folder;
    let places = m.places(key).map_or(String::new(), |p| {
        assert_eq!(p.folders[p.open], shown);
        format!("{} of {}", p.names[p.open], p.names.join(", "))
    });
    (places, shown)
}

fn at(names: &str, folder: &str) -> (String, String) {
    (names.to_string(), folder.to_string())
}

#[test]
fn a_picture_opens_at_its_first_place_and_shows_the_one_pressed() {
    let mut m = placed();
    let light = row("light");
    // shut: no names
    assert_eq!(places(&m, &light), at("", "light"));
    m.apply(Action::Peek(light.clone()));
    assert_eq!(places(&m, &light), at("Street of Street, Avenue, Roof", "light"));
    let words_before = words(&m, &light);
    m.apply(Action::Place(light.clone(), 1));
    assert_eq!(
        places(&m, &light),
        at("Avenue of Street, Avenue, Roof", "light--2")
    );
    assert_eq!(words(&m, &light), words_before);
    let view = m.view().rows.unwrap().rows;
    let with: Vec<_> = view.iter().filter(|r| r.places.is_some()).collect();
    assert_eq!((with.len(), &with[0].key), (1, &light));
    // a number that is not there, and a row that is not open
    m.apply(Action::Place(light.clone(), 3));
    m.apply(Action::Place(row("low"), 1));
    assert_eq!(places(&m, &light).1, "light--2");
}

#[test]
fn one_place_and_the_field_of_view_have_no_names() {
    let mut m = placed();
    // the second has no picture of the plain game's "off"
    m.apply(Action::Peek(row("low")));
    assert_eq!(places(&m, &row("low")), at("", "low"));
    m.apply(Action::Toggle(Panel::Graphics));
    m.apply(Action::Peek(row("fov")));
    assert_eq!(m.places(&row("fov")), None);
}

#[test]
fn another_choice_keeps_the_place_and_one_without_it_falls_back_and_returns() {
    let mut m = placed();
    let light = row("light");
    let pick = |m: &mut Model, value: &str| {
        m.apply(Action::Pick {
            id: "light".into(),
            value: value.into(),
        });
    };
    m.apply(Action::Peek(light.clone()));
    m.apply(Action::Place(light.clone(), 2));
    assert_eq!(places(&m, &light).1, "light--3");
    pick(&mut m, "game");
    assert_eq!(places(&m, &light).1, "light--3");
    pick(&mut m, "sol");
    assert_eq!(places(&m, &light), at("Street of Street, Avenue, Roof", "light"));
    pick(&mut m, "game");
    assert_eq!(places(&m, &light).1, "light--3");
}

#[test]
fn the_place_is_not_remembered() {
    let mut m = placed();
    let light = row("light");
    let avenue = |m: &mut Model| {
        m.apply(Action::Peek(row("light")));
        m.apply(Action::Place(row("light"), 1));
    };
    avenue(&mut m);
    // shut and opened again
    m.apply(Action::Peek(light.clone()));
    m.apply(Action::Peek(light.clone()));
    assert_eq!(places(&m, &light).1, "light");
    // another row in between
    m.apply(Action::Place(light.clone(), 1));
    m.apply(Action::Peek(row("low")));
    m.apply(Action::Peek(light.clone()));
    assert_eq!(places(&m, &light).1, "light");
    // another tab
    m.apply(Action::Place(light.clone(), 1));
    m.apply(Action::Toggle(Panel::Graphics));
    m.apply(Action::Toggle(Panel::Map));
    assert_eq!(places(&m, &light), at("", "light"));
}

// ---- where the line starts ----

#[test]
fn each_place_says_where_its_line_starts() {
    let mut m = placed();
    let lines = json!({"light--2": 72, "mod-hud": 57, "fov": 30});
    m.apply(Action::LineStarts(serde_json::from_value(lines).unwrap()));
    let light = row("light");
    let line = |m: &Model, key: &RowKey| m.sides(key).unwrap().line;
    m.apply(Action::Peek(light.clone()));
    assert_eq!(line(&m, &light), None);
    m.apply(Action::Place(light.clone(), 1));
    assert_eq!(line(&m, &light), Some(72));
    assert_eq!(line(&m, &RowKey::Mod("HUD++".into())), Some(57));
    // one picture alone has no line
    m.apply(Action::Toggle(Panel::Graphics));
    assert_eq!(line(&m, &row("fov")), None);
}

/// The pack's own rows of choices: a mod with choices of its own ("opt:<name>"), and the headshot flash.
fn with_choice_rows(installed: bool) -> Model {
    model(installed, |s| {
        s["choiceMods"].as_array_mut().unwrap().push(json!({
            "mod": "Minimap icon size", "id": "opt:Minimap icon size", "name": "Minimap icon size", "about": "",
            "more": "", "tab": "mods", "group": "", "rec": "off", "recommended": false, "base": "large", "off": true,
            "options": [
                {"id": "off", "label": "Game's own", "tip": ""},
                {"id": "large", "label": "Larger", "tip": ""},
                {"id": "small", "label": "Smaller", "tip": ""},
            ],
        }));
    })
}

const SIZES: &str = "opt:Minimap icon size";

fn both(model: &Model, key: &RowKey) -> (String, Option<String>, String) {
    let s = model.sides(key).unwrap();
    (s.left.to_string(), s.right.map(|r| r.to_string()), s.folder)
}

#[test]
fn a_mod_with_choices_has_its_pictures_under_the_mods_name() {
    for installed in [false, true] {
        let mut m = with_choice_rows(installed);
        assert_eq!(m.eye(&row(SIZES)), None, "no pictures, no eye");
        m.apply(Action::Pictures(
            serde_json::from_value(json!({"mod-minimap-icon-size": ["off", "large", "small"]})).unwrap(),
        ));
        assert_eq!(m.eye(&row(SIZES)), Some(false), "installed {installed}");
        // left is the game's own, whatever choice stands last
        assert_eq!(
            both(&m, &row(SIZES)),
            ("off".into(), Some("small".into()), "mod-minimap-icon-size".into())
        );
    }
}

#[test]
fn the_picked_choice_stands_on_the_right_and_the_line_and_places_count() {
    let mut m = with_choice_rows(false);
    m.apply(Action::Pick {
        id: SIZES.to_string(),
        value: Val::text("large"),
    });
    m.apply(Action::Pictures(
        serde_json::from_value(json!({
            "mod-minimap-icon-size": ["off", "large", "small"],
            "mod-minimap-icon-size--2": ["off", "large", "small"],
        }))
        .unwrap(),
    ));
    m.apply(Action::LineStarts(
        [("mod-minimap-icon-size".to_string(), 80)].into(),
    ));
    m.apply(Action::PlaceNames(
        [(
            "mod-minimap-icon-size".to_string(),
            vec!["Near".to_string(), "Far".to_string()],
        )]
        .into(),
    ));
    let s = m.sides(&row(SIZES)).unwrap();
    assert_eq!(s.right.map(|r| r.to_string()), Some("large".to_string()));
    assert_eq!(s.line, Some(80));
}

#[test]
fn pictures_without_the_games_own_give_no_eye() {
    let mut m = with_choice_rows(false);
    m.apply(Action::Pictures(
        serde_json::from_value(json!({"mod-minimap-icon-size": ["large", "small"]})).unwrap(),
    ));
    assert_eq!(m.eye(&row(SIZES)), None);
}

#[test]
fn the_headshot_flash_starts_from_the_games_own() {
    let mut m = model(false, |_| {});
    m.apply(Action::Pictures(
        serde_json::from_value(json!({"flash": ["off", "full", "classic"]})).unwrap(),
    ));
    assert_eq!(
        m.sides(&row("flash")).map(|s| s.left.to_string()),
        Some("off".to_string())
    );
}

#[test]
fn six_places_are_all_shown_and_picked() {
    let mut m = model(true, |_| {});
    let names = ["A", "B", "C", "D", "E", "F"];
    m.apply(Action::PlaceNames(
        serde_json::from_value(json!({"mod-hud": names})).unwrap(),
    ));
    let both = ["off", "on"];
    let pictures = json!({"mod-hud": both, "mod-hud--2": both, "mod-hud--3": both, "mod-hud--4": both,
        "mod-hud--5": both, "mod-hud--6": both});
    m.apply(Action::Pictures(serde_json::from_value(pictures).unwrap()));
    m.apply(Action::Toggle(Panel::Mods));
    let hud = RowKey::Mod("HUD++".into());
    m.apply(Action::Peek(hud.clone()));
    for (n, name) in names.iter().enumerate() {
        m.apply(Action::Place(hud.clone(), n));
        let folder = if n == 0 {
            "mod-hud".to_string()
        } else {
            format!("mod-hud--{}", n + 1)
        };
        assert_eq!(
            places(&m, &hud),
            at(&format!("{} of A, B, C, D, E, F", name), &folder)
        );
    }
}
