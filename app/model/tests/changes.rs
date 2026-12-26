//! What counts as a change from the recommended setup.

use dlpack_model::flow::text::{Piece, plain};
use dlpack_model::flow::{Act, Block, Link};
use dlpack_model::{Action, Model, Panel, Val};
use serde_json::json;

fn model(setup: &str) -> Model {
    let mut model = Model::new();
    model.apply(Action::Load {
        setup: Box::new(serde_json::from_str(setup).unwrap()),
        picks: None,
    });
    model
}

fn first() -> Model {
    model(include_str!("setups/first-4k.json"))
}

fn line(model: &Model) -> String {
    plain(&model.view().main.sub)
}

fn pick(model: &mut Model, id: &str, value: &str) {
    model.apply(Action::Pick {
        id: id.into(),
        value: Val::text(value),
    });
}

/// The words of the panel of the player's changes.
fn listed(model: &mut Model) -> String {
    model.apply(Action::Toggle(Panel::Plan));
    let blocks = model.view().main.panel.map(|p| p.blocks).unwrap_or_default();
    model.apply(Action::Toggle(Panel::Plan));
    blocks
        .iter()
        .filter_map(|b| match b {
            Block::Say(say) => Some(say.body.clone()),
            _ => None,
        })
        .flatten()
        .filter_map(|p| match p {
            Piece::Chip(chip) => Some(plain(&chip.pieces)),
            _ => None,
        })
        .collect()
}

/// The two map rows carry no "recommended" mark, yet leaving what the pack puts in is a change like any other.
#[test]
fn a_map_mod_switched_off_is_a_change() {
    for (id, value, said) in [
        ("low", "off", "Low detail map Off"),
        ("light", "game", "Lighting Game default"),
    ] {
        let mut m = first();
        assert!(line(&m).ends_with("mods, recommended settings"), "{}", line(&m));
        pick(&mut m, id, value);
        assert!(line(&m).contains("1 change from recommended"), "{}", line(&m));
        assert!(listed(&mut m).contains(said), "{}", listed(&mut m));
    }
}

#[test]
fn both_off_are_two_changes_and_everything_recommended_brings_them_back() {
    let mut m = first();
    pick(&mut m, "low", "off");
    pick(&mut m, "light", "game");
    assert!(line(&m).contains("2 changes from recommended"), "{}", line(&m));
    m.apply(Action::Flow(Act::Link(Link::Reset)));
    assert_eq!(m.s.word("low"), "on");
    assert_eq!(m.s.word("light"), "brighter");
    assert!(line(&m).contains("0 changes"), "{}", line(&m));
}

#[test]
fn project_sol_is_not_the_lighting_switched_off() {
    let mut m = first();
    pick(&mut m, "light", "sol");
    assert!(line(&m).ends_with("mods, recommended settings"), "{}", line(&m));
}

/// The first setup with mods of the player's own: (name, what is recommended), each switched as recommended.
fn with_own(own: &[(&str, bool)]) -> Model {
    let mut setup: serde_json::Value = serde_json::from_str(include_str!("setups/first-4k.json")).unwrap();
    setup["skins"] = own
        .iter()
        .enumerate()
        .map(|(i, (name, on))| json!({"name": name, "file": format!("pak{}", 50 + i), "recommended": on}))
        .collect();
    let picked: serde_json::Map<_, _> = own.iter().map(|(n, on)| (n.to_string(), json!(on))).collect();
    setup["choices"]["skins"] = picked.into();
    model(&setup.to_string())
}

fn flip(model: &mut Model, name: &str) {
    model.apply(Action::Skin(name.into()));
}

fn use_recommended(model: &mut Model) {
    model.apply(Action::Flow(Act::Link(Link::Reset)));
}

fn switched(model: &mut Model, name: &str) -> bool {
    model.apply(Action::Toggle(Panel::Yours));
    let on = model.s.skins[name];
    model.apply(Action::Toggle(Panel::Yours));
    on
}

fn dot(model: &Model) -> bool {
    model
        .view()
        .tabs
        .iter()
        .any(|t| t.panel == Panel::Yours && t.mine)
}

#[test]
fn an_own_mod_that_starts_off_is_no_change() {
    let mut m = with_own(&[("Damage sounds", false)]);
    assert!(!line(&m).contains("change"), "{}", line(&m));
    assert!(!dot(&m));
    pick(&mut m, "light", "game");
    use_recommended(&mut m);
    assert!(!switched(&mut m, "Damage sounds"));
}

#[test]
fn an_own_mod_switched_against_the_recommendation_is_a_change() {
    let mut m = with_own(&[("Damage sounds", false)]);
    flip(&mut m, "Damage sounds");
    assert!(line(&m).contains("1 change from recommended"), "{}", line(&m));
    assert!(dot(&m));
    assert!(listed(&mut m).contains("Damage sounds On"), "{}", listed(&mut m));

    let mut m = with_own(&[("Minimap", true)]);
    flip(&mut m, "Minimap");
    assert!(line(&m).contains("1 change from recommended"), "{}", line(&m));
    assert!(listed(&mut m).contains("Minimap Off"), "{}", listed(&mut m));
    use_recommended(&mut m);
    assert!(switched(&mut m, "Minimap"));
}

#[test]
fn the_line_under_the_heading_counts_the_players_own_mods() {
    for (own, said) in [
        (vec![], "mods, recommended settings"),
        (vec![("A", true)], "mods, and 1 of your own stays"),
        (vec![("A", true), ("B", true)], "mods, and 2 of your own stay"),
        (vec![("A", true), ("B", false)], "mods, 1 of your own is left out"),
        (
            vec![("A", false), ("B", false)],
            "mods, 2 of your own are left out",
        ),
    ] {
        let m = with_own(&own);
        assert!(line(&m).ends_with(said), "{own:?}: {}", line(&m));
    }
}

/// An optional mod is marked neither way on its row, yet the recommended setup does not have it: switched on, it is
/// a change.
#[test]
fn an_optional_mod_switched_on_is_a_change() {
    let mut m = model(include_str!("setups/installed-1080.json"));
    assert!(line(&m).ends_with("mods, recommended settings"), "{}", line(&m));
    m.apply(Action::Mod("Kill sounds".into()));
    assert!(line(&m).contains("1 change from recommended"), "{}", line(&m));
    assert!(listed(&mut m).contains("Kill sounds On"), "{}", listed(&mut m));
    m.apply(Action::Flow(Act::Link(Link::Reset)));
    assert!(!m.s.has("Kill sounds"));
    assert!(line(&m).contains("0 changes"), "{}", line(&m));
}

/// Found in the game after a restart, it counts just the same.
#[test]
fn an_optional_mod_already_in_the_game_counts_too() {
    let mut setup: serde_json::Value =
        serde_json::from_str(include_str!("setups/installed-1080.json")).unwrap();
    setup["choices"]["mods"]["Kill sounds"] = json!(true);
    let m = model(&setup.to_string());
    assert!(line(&m).contains("1 change from recommended"), "{}", line(&m));
}
