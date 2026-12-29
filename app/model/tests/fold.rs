//! "Full list" with the pack in the game: what stays as it is waits behind "Show it".

use dlpack_model::flow::{Act, Block, Link, LinkPiece};
use dlpack_model::{Action, Model, Panel, Setup};

fn open(change: impl Fn(&mut serde_json::Value)) -> Model {
    let mut s: serde_json::Value = serde_json::from_str(include_str!("setups/installed-1080.json")).unwrap();
    s["choices"]["own"] = serde_json::json!({ "fps": false });
    change(&mut s);
    let setup: Setup = serde_json::from_value(s).unwrap();
    let mut m = Model::new();
    m.apply(Action::Load {
        setup: Box::new(setup),
        picks: None,
    });
    m.apply(Action::Toggle(Panel::Full));
    m
}

fn blocks(m: &Model) -> Vec<Block> {
    m.view().main.panel.expect("the full list").blocks
}

/// The headings and the labels of the list, from the top. The switch and the total have none of their own.
fn labels(m: &Model) -> Vec<String> {
    blocks(m)
        .into_iter()
        .filter_map(|b| match b {
            Block::Lead { text, .. } => Some(text),
            Block::Say(say) => Some(say.name),
            _ => None,
        })
        .collect()
}

fn show_it(m: &Model) -> Option<(String, LinkPiece)> {
    blocks(m).into_iter().find_map(|b| match b {
        Block::Lead { text, link } => link.map(|l| (text, l)),
        _ => None,
    })
}

fn press(m: &mut Model, link: Link) {
    m.apply(Action::Flow(Act::Link(link)));
}

#[test]
fn what_stays_waits_behind_show_it() {
    let mut m = open(|_| {});
    let short = ["FPS", "Your game already has all of this", "Share"];
    assert_eq!(labels(&m), short);
    let (_, link) = show_it(&m).expect("Show it");
    assert_eq!((link.label.as_str(), link.expanded), ("Show it", None));

    press(&mut m, link.act);
    let long = labels(&m);
    assert!(long.len() > short.len(), "{long:?}");
    for name in ["More FPS", "Map", "Graphics"] {
        assert!(long.iter().any(|l| l == name), "{name} in {long:?}");
    }
    assert_eq!(long.last().map(String::as_str), Some("Share"));
    assert_eq!(show_it(&m).expect("still there").1.expanded, Some(true));
    // a second press leaves it open, as with "Earlier versions"
    press(&mut m, Link::Rest);
    assert_eq!(labels(&m), long);

    // left and opened again, it is short
    m.apply(Action::Toggle(Panel::Full));
    m.apply(Action::Toggle(Panel::Full));
    assert_eq!(labels(&m), short);
}

#[test]
fn what_changes_stays_in_sight() {
    let mut m = open(|_| {});
    m.apply(Action::Mod("HUD++".into()));
    let list = labels(&m);
    assert_eq!(
        list,
        [
            "FPS",
            "This install changes",
            "Off",
            "The rest stays as it is",
            "Share"
        ]
    );
    assert_eq!(show_it(&m).expect("Show it").0, "The rest stays as it is");
}

/// Everything is new on a first install: there is nothing to fold, and neither config files nor the backup's
/// folder have a line.
#[test]
fn a_first_install_lists_everything() {
    let m = open(|s| {
        s["choices"]["fresh"] = serde_json::json!(true);
    });
    assert_eq!(show_it(&m), None);
    let list = labels(&m);
    for name in ["More FPS", "Map", "Graphics", "Share"] {
        assert!(list.iter().any(|l| l == name), "{name} in {list:?}");
    }
    assert!(
        !list.iter().any(|l| l == "Config files" || l == "Backup"),
        "{list:?}"
    );
}
