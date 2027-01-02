//! The player's own mods: what their rows and every other place call them.

use dlpack_model::flow::text::plain;
use dlpack_model::flow::{Act, Block, Link};
use dlpack_model::setup::OwnName;
use dlpack_model::view::{RowKey, RowView};
use dlpack_model::{Action, Effect, Model, Panel};
use serde_json::{Value, json};

/// The key is what the picks know the mod by, the title what is shown.
fn skin(key: &str, file: &str, title: &str, about: &str, source: &str) -> Value {
    json!({"name": key, "file": file, "title": title, "about": about, "source": source})
}

fn own(skins: Vec<Value>) -> Model {
    let mut setup: Value = serde_json::from_str(include_str!("setups/first-4k.json")).unwrap();
    let picks: serde_json::Map<_, _> = skins
        .iter()
        .map(|s| {
            let on = s["recommended"].as_bool().unwrap_or(true);
            (s["name"].as_str().unwrap().to_string(), json!(on))
        })
        .collect();
    setup["choices"]["skins"] = picks.into();
    setup["skins"] = skins.into();
    let mut model = Model::new();
    model.apply(Action::Load {
        setup: Box::new(serde_json::from_value(setup).unwrap()),
        picks: None,
    });
    model.apply(Action::Toggle(Panel::Yours));
    model
}

fn two() -> Model {
    own(vec![
        skin(
            "sounds + HUD",
            "pak17",
            "Bhop timer",
            "By someone. Sounds and HUD, pak17",
            "inside",
        ),
        skin(
            "Venator skin",
            "pak23",
            "Venator skin",
            "Changes Venator's model, pak23",
            "none",
        ),
    ])
}

fn rows(model: &Model) -> Vec<RowView> {
    model.view().rows.map(|r| r.rows).unwrap_or_default()
}

fn row(model: &Model, key: &str) -> RowView {
    let key = RowKey::Skin(key.into());
    rows(model).into_iter().find(|r| r.key == key).expect("the row")
}

fn line(model: &Model) -> String {
    plain(&model.view().main.sub)
}

fn flip(model: &mut Model, key: &str) {
    model.apply(Action::Skin(key.into()));
}

fn kept(fx: &[Effect]) -> Vec<(&str, &str)> {
    fx.iter()
        .filter_map(|e| match e {
            Effect::KeepName { file, text } => Some((file.as_str(), text.as_str())),
            _ => None,
        })
        .collect()
}

fn listed(model: &mut Model, panel: Panel) -> String {
    model.apply(Action::Toggle(panel));
    let blocks = model.view().main.panel.map(|p| p.blocks).unwrap_or_default();
    blocks
        .iter()
        .filter_map(|b| match b {
            Block::Say(say) => Some(plain(&say.body)),
            _ => None,
        })
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn a_row_shows_the_name_and_the_line_under_it() {
    let m = two();
    let r = row(&m, "sounds + HUD");
    assert_eq!(r.name, "Bhop timer");
    let what = r.what.expect("the line");
    assert_eq!(
        (what.text.as_str(), what.always),
        ("By someone. Sounds and HUD, pak17", true)
    );
    assert!(r.notes.is_empty());
}

#[test]
fn a_setup_without_names_shows_the_keys() {
    let m = own(vec![
        json!({"name": "Wraith skin", "file": "pak21", "note": "3 shared files"}),
    ]);
    let r = row(&m, "Wraith skin");
    assert_eq!(r.name, "Wraith skin");
    assert_eq!(r.what, None);
    assert!(r.notes.is_empty());
}

#[test]
fn the_foot_says_what_the_switch_does() {
    let why = "Off because HUD++ changes the same files.";
    let mut m = own(vec![
        json!({"name": "a", "file": "pak50", "hud": true}),
        json!({"name": "b", "file": "pak51"}),
        json!({"name": "c", "file": "pak52", "recommended": false, "why": why}),
    ]);
    let hint = |m: &Model, key: &str| row(m, key).hint.line();
    assert_eq!(
        hint(&m, "a"),
        "If the game crashes after an update, try without it."
    );
    assert_eq!(hint(&m, "b"), "Stays as it is.");
    assert_eq!(hint(&m, "c"), format!("{why} Moves to the backup."));
    flip(&mut m, "a");
    assert_eq!(hint(&m, "a"), "Moves to the backup.");
    // switched off by the player, the reason is not theirs
    flip(&mut m, "c");
    flip(&mut m, "c");
    assert_eq!(hint(&m, "c"), "Moves to the backup.");
}

#[test]
fn every_place_uses_the_shown_name() {
    let mut m = two();
    flip(&mut m, "sounds + HUD");
    assert_eq!(m.mine(dlpack_model::Topic::Yours), ["Bhop timer off"]);
    assert!(line(&m).contains("1 change"), "{}", line(&m));
    assert!(listed(&mut m, Panel::Plan).contains("Bhop timer Off"));
    // "Only my changes" is the Full list tab switched on: pressed once more it shuts, so shut it first
    m.apply(Action::Toggle(Panel::Plan));
    let full = listed(&mut m, Panel::Full);
    assert!(
        full.contains("Venator skin") && full.contains("Bhop timer"),
        "{full}"
    );
    assert!(!full.contains("sounds + HUD"), "{full}");
    // the picks still know it by its key
    assert_eq!(m.s.skins.get("sounds + HUD"), Some(&false));
}

#[test]
fn the_full_list_names_the_ones_that_stay_too() {
    let mut m = two();
    let full = listed(&mut m, Panel::Full);
    assert!(full.contains("Bhop timer"), "{full}");
    assert!(!full.contains("sounds + HUD"), "{full}");
}

#[test]
fn a_typed_name_is_kept_and_an_empty_box_gives_the_found_one_back() {
    let mut m = two();
    m.apply(Action::Rename("Venator skin".into()));
    assert_eq!(row(&m, "Venator skin").rename, Some(true));
    assert_eq!(row(&m, "sounds + HUD").rename, Some(false));
    let fx = m.apply(Action::Renamed {
        key: "Venator skin".into(),
        text: "  My   Venator ".into(),
    });
    assert_eq!(kept(&fx), [("pak23", "My Venator")]);
    assert_eq!(row(&m, "Venator skin").name, "My Venator");
    assert_eq!(row(&m, "Venator skin").rename, Some(false));
    // what the engine answers then
    m.apply(Action::OwnNames(vec![OwnName {
        key: "Venator skin".into(),
        title: "My Venator".into(),
        about: "Changes Venator's model, pak23".into(),
        source: "typed".into(),
    }]));
    assert_eq!(row(&m, "Venator skin").name, "My Venator");
    m.apply(Action::Rename("Venator skin".into()));
    let fx = m.apply(Action::Renamed {
        key: "Venator skin".into(),
        text: "".into(),
    });
    assert_eq!(kept(&fx), [("pak23", "")]);
}

#[test]
fn a_box_left_as_it_was_or_dropped_keeps_nothing() {
    let mut m = two();
    m.apply(Action::Rename("Venator skin".into()));
    let fx = m.apply(Action::Renamed {
        key: "Venator skin".into(),
        text: "Venator skin".into(),
    });
    assert!(kept(&fx).is_empty());
    m.apply(Action::Rename("Venator skin".into()));
    m.apply(Action::RenameLeft);
    assert_eq!(row(&m, "Venator skin").rename, Some(false));
    // words that come after that are for no box
    let fx = m.apply(Action::Renamed {
        key: "Venator skin".into(),
        text: "late".into(),
    });
    assert!(kept(&fx).is_empty());
}

#[test]
fn another_tab_install_and_close_keep_what_is_typed() {
    for leave in [
        Action::Toggle(Panel::Graphics),
        Action::Flow(Act::Go),
        Action::Flow(Act::Link(Link::Plan)),
        Action::KeepTyped,
    ] {
        let mut m = two();
        m.apply(Action::Rename("Venator skin".into()));
        m.apply(Action::Typing("Half".into()));
        let what = format!("{leave:?}");
        let fx = m.apply(leave);
        assert_eq!(kept(&fx), [("pak23", "Half")], "{what}");
        assert_eq!(m.ui.naming, None, "{what}");
        // the box reports it once more as it goes
        let fx = m.apply(Action::Renamed {
            key: "Venator skin".into(),
            text: "Half".into(),
        });
        assert!(kept(&fx).is_empty(), "{what}");
    }
}

#[test]
fn the_foot_tells_of_the_names() {
    let mut m = two();
    let rest = |m: &Model| {
        let foot = m.view().rows.expect("rows").foot;
        foot.legend.iter().map(|k| k.text.clone()).collect::<Vec<_>>()
    };
    assert_eq!(rest(&m), ["Click a name to write your own."]);
    m.apply(Action::Rename("Venator skin".into()));
    m.apply(Action::Flow(Act::Link(Link::Plan)));
    assert_eq!(m.ui.naming, None, "another panel");
}

/// Two of a kind without a name of their own are one line in the list, and two rows on the tab.
#[test]
fn take_me_there_lights_every_own_mod_of_the_line() {
    let keys = ["HUD, 3 files", "HUD, 3 files 2", "sounds, 2 files"];
    let mut m = own(keys.map(|key| skin(key, "pak21", "", "", "")).to_vec());
    for key in &keys[..2] {
        m.apply(Action::Skin(key.to_string()));
    }
    m.apply(Action::Flow(Act::Link(Link::Plan)));
    let way = |b| match b {
        Block::Say(say) => say.go.map(|link| link.act),
        _ => None,
    };
    let blocks = m.view().main.panel.expect("the list").blocks;
    let link = blocks.into_iter().find_map(way).expect("a way there");
    m.apply(Action::Flow(Act::Link(link)));
    let lit = rows(&m).into_iter().filter(|r| r.lit).map(|r| r.key);
    let both = keys[..2].iter().map(|key| RowKey::Skin(key.to_string()));
    assert_eq!(lit.collect::<Vec<_>>(), both.collect::<Vec<_>>());
}
