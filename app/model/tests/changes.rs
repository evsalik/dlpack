//! What counts as a change from the recommended setup.

use dlpack_model::flow::text::{Piece, plain};
use dlpack_model::flow::{Act, Block, Link};
use dlpack_model::{Action, Model, Panel, Val};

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
