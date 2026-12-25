//! "Only my changes": the switch of "Full list". The list is then only what differs from recommended, each line with
//! what it costs in FPS and its own way back.

use dlpack_model::flow::text::{ChangeRow, plain};
use dlpack_model::flow::{Act, Block, Link};
use dlpack_model::{Action, Model, Panel, Val};

const ELSE: &str = "Everything else is as recommended";
const ALL: &str = "Everything an install puts into the game";

fn model() -> Model {
    let mut model = Model::new();
    model.apply(Action::Load {
        setup: Box::new(serde_json::from_str(include_str!("setups/first-4k.json")).unwrap()),
        picks: None,
    });
    model
}

fn press(m: &mut Model, link: Link) {
    m.apply(Action::Flow(Act::Link(link)));
}

fn open(m: &mut Model, panel: Panel) {
    m.apply(Action::Toggle(panel));
}

fn off(m: &mut Model, name: &str) {
    m.apply(Action::Mod(name.into()));
}

fn pick(m: &mut Model, id: &str, value: &str) {
    m.apply(Action::Pick {
        id: id.into(),
        value: Val::text(value),
    });
}

fn blocks(m: &Model) -> Vec<Block> {
    m.view().main.panel.map(|p| p.blocks).unwrap_or_default()
}

/// The switch of the panel that is open: its words on the left, and whether it is on. None: no switch.
fn switch(m: &Model) -> Option<(String, bool)> {
    blocks(m).into_iter().find_map(|b| match b {
        Block::Mine(bar) => Some((bar.text, bar.on)),
        _ => None,
    })
}

fn rows(m: &Model) -> Vec<ChangeRow> {
    let of = |b| match b {
        Block::Change(row) => Some(row),
        _ => None,
    };
    blocks(m).into_iter().filter_map(of).collect()
}

fn said(m: &Model) -> Vec<(String, String, String)> {
    let line = |r: ChangeRow| (r.name, r.said, r.fps);
    rows(m).into_iter().map(line).collect()
}

fn under(m: &Model) -> Vec<String> {
    let of = |b| match b {
        Block::Act(link) => Some(link.label),
        _ => None,
    };
    blocks(m).into_iter().filter_map(of).collect()
}

/// The link "Put back" of the row with this name.
fn put(m: &mut Model, name: &str) {
    let row = rows(m).into_iter().find(|r| r.name == name).expect("a row");
    let link = row.put.expect("a way back");
    assert_eq!(link.label, "Put back");
    press(m, link.act);
}

fn full_tab_lit(m: &Model) -> bool {
    m.view().tabs.iter().any(|t| t.panel == Panel::Full && t.open)
}

#[test]
fn with_nothing_changed_there_is_no_switch() {
    let mut m = model();
    open(&mut m, Panel::Full);
    assert_eq!(switch(&m), None);
}

#[test]
fn a_change_brings_the_switch_off_over_the_whole_list() {
    let mut m = model();
    off(&mut m, "HUD++");
    open(&mut m, Panel::Full);
    assert_eq!(switch(&m), Some((ALL.to_string(), false)));
    assert!(rows(&m).is_empty());
}

#[test]
fn switched_on_the_list_is_only_the_changes() {
    let mut m = model();
    off(&mut m, "HUD++");
    pick(&mut m, "low", "off");
    open(&mut m, Panel::Full);
    press(&mut m, Link::Only);
    assert_eq!(switch(&m), Some((ELSE.to_string(), true)));
    assert!(full_tab_lit(&m));
    let names: Vec<_> = rows(&m).into_iter().map(|r| (r.name, r.said)).collect();
    let want = [
        ("Low detail map", "Off, recommended on"),
        ("HUD++", "Off, recommended on"),
    ];
    assert_eq!(names, want.map(|(a, b)| (a.to_string(), b.to_string())));
    assert!(
        blocks(&m).iter().all(|b| !matches!(b, Block::Say(_))),
        "nothing else"
    );
    assert_eq!(under(&m), ["Put everything back"]);
}

#[test]
fn switched_off_again_the_whole_list_is_back() {
    let mut m = model();
    off(&mut m, "HUD++");
    open(&mut m, Panel::Full);
    let all = blocks(&m);
    press(&mut m, Link::Only);
    press(&mut m, Link::Only);
    assert_eq!(blocks(&m), all);
}

#[test]
fn the_link_in_the_heading_opens_the_list_with_the_switch_on() {
    let mut m = model();
    off(&mut m, "HUD++");
    press(&mut m, Link::Plan);
    assert_eq!(switch(&m), Some((ELSE.to_string(), true)));
    assert!(full_tab_lit(&m));
    // the same link shuts it
    press(&mut m, Link::Plan);
    assert!(m.view().main.panel.is_none());
}

#[test]
fn the_link_turns_the_switch_on_when_the_whole_list_is_open() {
    let mut m = model();
    off(&mut m, "HUD++");
    open(&mut m, Panel::Full);
    press(&mut m, Link::Plan);
    assert_eq!(switch(&m), Some((ELSE.to_string(), true)));
}

#[test]
fn the_lit_tab_and_escape_shut_it() {
    for action in [Action::Toggle(Panel::Full), Action::Flow(Act::Escape)] {
        let mut m = model();
        off(&mut m, "HUD++");
        press(&mut m, Link::Plan);
        m.apply(action);
        assert!(m.view().main.panel.is_none());
        assert!(!full_tab_lit(&m));
    }
}

/// What a row costs is what the total moves by when it is put back.
#[test]
fn each_change_says_what_it_costs() {
    let mut m = model();
    let with = m.total().unwrap();
    off(&mut m, "HUD++");
    off(&mut m, "Flat HP bars");
    off(&mut m, "No camera shake");
    press(&mut m, Link::Plan);
    let cost = |name: &str| {
        let row = rows(&m).into_iter().find(|r| r.name == name).unwrap();
        row.fps
    };
    // 1 / 1.079 - 1, the pack's figure of HUD++ the other way round
    assert_eq!(cost("HUD++"), "\u{2212}7.3% FPS");
    // the pack's figure is an estimate, "~+1%"
    assert_eq!(cost("Flat HP bars"), "about \u{2212}1% FPS");
    // no figure, no words
    assert_eq!(cost("No camera shake"), "");
    put(&mut m, "HUD++");
    put(&mut m, "Flat HP bars");
    assert_eq!(m.total().unwrap(), with);
}

#[test]
fn put_back_takes_back_one_change_and_leaves_the_others() {
    let mut m = model();
    off(&mut m, "HUD++");
    pick(&mut m, "low", "off");
    press(&mut m, Link::Plan);
    put(&mut m, "HUD++");
    assert!(m.s.has("HUD++"));
    assert_eq!(m.s.word("low"), "off");
    assert_eq!(said(&m).len(), 1);
    assert!(plain(&m.view().main.sub).contains("1 change from recommended"));
}

#[test]
fn a_preset_is_put_back_as_a_whole_and_its_cost_is_about() {
    let mut m = model();
    pick(&mut m, "preset", "qual");
    press(&mut m, Link::Plan);
    let row = rows(&m).remove(0);
    assert_eq!(
        (row.name.as_str(), row.said.as_str()),
        ("Preset", "Quality, recommended Competitive")
    );
    assert!(row.fps.is_empty() || row.fps.starts_with("about "), "{}", row.fps);
    put(&mut m, "Preset");
    assert_eq!(m.pack.preset_of(&m.s), "comp");
}

/// Put back one by one until nothing is left: there is nothing to show only, and no switch.
#[test]
fn after_the_last_one_the_whole_list_stands() {
    let mut m = model();
    off(&mut m, "HUD++");
    press(&mut m, Link::Plan);
    put(&mut m, "HUD++");
    assert_eq!(m.view().main.panel.as_ref().map(|p| p.panel), Some(Panel::Full));
    assert_eq!(switch(&m), None);
}

#[test]
fn put_everything_back_keeps_the_way_to_mine() {
    let mut m = model();
    off(&mut m, "HUD++");
    pick(&mut m, "low", "off");
    press(&mut m, Link::Plan);
    let mine = said(&m);
    press(&mut m, Link::Reset);
    assert_eq!(
        switch(&m),
        Some(("Everything is as recommended".to_string(), true))
    );
    let old = rows(&m);
    assert!(old.iter().all(|r| r.past && r.put.is_none() && r.fps.is_empty()));
    assert_eq!(old.len(), 2);
    assert_eq!(under(&m), ["Put mine back"]);
    press(&mut m, Link::Undo);
    assert_eq!(said(&m), mine);
}
