//! "Only my changes": the switch of "Full list". The list keeps its two columns, with only what differs from
//! recommended left in it, what each costs beside it, and under each category the way to its tab.

use dlpack_model::action::Cue;
use dlpack_model::flow::text::{Piece, Say, SayKind, plain};
use dlpack_model::flow::{Act, Block, Link};
use dlpack_model::pack::Group;
use dlpack_model::view::RowKey;
use dlpack_model::{Action, Effect, GraphicsPart, Model, Panel, Val};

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

fn says(m: &Model) -> Vec<Say> {
    let of = |b| match b {
        Block::Say(say) => Some(say),
        _ => None,
    };
    blocks(m).into_iter().filter_map(of).collect()
}

/// Every value in the list: the category it stands in, and its words.
fn said(m: &Model) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for say in says(m).into_iter().filter(|s| !s.name.is_empty()) {
        for piece in say.body {
            if let Piece::Chip(chip) = piece {
                // the cost is small and grey, with its own room before it
                let words: Vec<String> = chip
                    .pieces
                    .iter()
                    .map(|p| match p {
                        Piece::Soft(cost) => format!(" {cost}"),
                        other => plain(std::slice::from_ref(other)),
                    })
                    .collect();
                out.push((say.name.clone(), words.concat()));
            }
        }
    }
    out
}

fn names(m: &Model) -> Vec<String> {
    says(m)
        .into_iter()
        .map(|s| s.name)
        .filter(|n| !n.is_empty())
        .collect()
}

/// The links of the rows that have no label.
fn under(m: &Model) -> Vec<String> {
    let body = says(m)
        .into_iter()
        .filter(|s| s.name.is_empty())
        .flat_map(|s| s.body);
    let link = |p| match p {
        Piece::Link(l) => Some(l.label),
        _ => None,
    };
    body.filter_map(link).collect()
}

/// Presses "Take me there" under this category.
fn go(m: &mut Model, category: &str) -> Vec<Effect> {
    let say = says(m)
        .into_iter()
        .find(|s| s.name == category)
        .expect("a category");
    let link = say.go.expect("a way there");
    assert_eq!(link.label, "Take me there");
    m.apply(Action::Flow(Act::Link(link.act)))
}

fn setting(id: &str) -> RowKey {
    RowKey::Setting(id.into())
}

fn group_of(m: &Model, name: &str) -> Group {
    m.pack.mod_named(name).unwrap().group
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
    assert!(says(&m).iter().all(|s| s.go.is_none()));
}

#[test]
fn switched_on_the_list_keeps_its_columns_with_only_the_changes() {
    let mut m = model();
    off(&mut m, "HUD++");
    pick(&mut m, "low", "off");
    open(&mut m, Panel::Full);
    let full = names(&m);
    press(&mut m, Link::Only);
    assert_eq!(switch(&m), Some((ELSE.to_string(), true)));
    assert!(full_tab_lit(&m));
    let group = group_of(&m, "HUD++").title();
    let all = said(&m);
    assert_eq!(all.len(), 2);
    assert_eq!(
        all[0],
        (group.to_string(), "HUD++ Off \u{2212}7.3% FPS".to_string())
    );
    assert_eq!(all[1].0, "Map");
    assert!(all[1].1.starts_with("Low detail map Off"), "{}", all[1].1);
    // the categories stand in the order they have in the whole list, and no other is left
    let kept: Vec<String> = full.into_iter().filter(|n| names(&m).contains(n)).collect();
    assert_eq!(kept, names(&m));
    assert_eq!(under(&m), ["Use everything recommended"]);
    assert!(says(&m).iter().all(|s| {
        s.body
            .iter()
            .all(|p| !matches!(p, Piece::Link(l) if l.label == "Put back"))
    }));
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
fn take_me_there_opens_the_mods_tab_at_the_changed_group() {
    let mut m = model();
    off(&mut m, "HUD++");
    let group = group_of(&m, "HUD++");
    m.apply(Action::Group(if group == Group::Fps {
        Group::Qol
    } else {
        Group::Fps
    }));
    press(&mut m, Link::Plan);
    go(&mut m, group.title());
    assert_eq!(m.ui.open, Some(Panel::Mods));
    assert_eq!(m.ui.group, group);
}

#[test]
fn take_me_there_opens_the_tab_of_a_setting_and_names_its_row() {
    let mut m = model();
    pick(&mut m, "preset", "qual");
    press(&mut m, Link::Plan);
    let fx = go(&mut m, "Graphics");
    assert_eq!(m.ui.open, Some(Panel::Graphics));
    assert!(fx.contains(&Effect::FocusRow("preset".to_string())), "{fx:?}");
}

#[test]
fn take_me_there_opens_the_part_of_graphics_the_change_is_in() {
    let mut m = model();
    pick(&mut m, "textures", "1");
    press(&mut m, Link::Plan);
    let fx = go(&mut m, "Graphics");
    assert_eq!(m.ui.part, GraphicsPart::Detail);
    assert!(fx.contains(&Effect::FocusRow("textures".to_string())), "{fx:?}");
}

/// The rows of the open tab that are lit.
fn lit(m: &Model) -> Vec<RowKey> {
    let rows = m.view().rows.map(|panel| panel.rows).unwrap_or_default();
    rows.into_iter().filter(|r| r.lit).map(|r| r.key).collect()
}

/// What the model wants to hear after a while, and after how many ms.
fn later(fx: Vec<Effect>) -> (u32, Act) {
    let mut after = fx.into_iter().filter_map(|effect| match effect {
        Effect::After { ms, act } => Some((ms, *act)),
        _ => None,
    });
    let first = after.next().expect("it is called back");
    assert_eq!(after.next(), None);
    first
}

#[test]
fn take_me_there_lights_every_row_that_is_changed_there_and_only_for_a_moment() {
    let mut m = model();
    pick(&mut m, "textures", "1");
    pick(&mut m, "filter", "0");
    off(&mut m, "HUD++");
    press(&mut m, Link::Plan);
    assert_eq!(lit(&m), []);
    let fx = go(&mut m, "Graphics");
    assert_eq!(lit(&m), [setting("textures"), setting("filter")]);
    assert!(fx.contains(&Effect::Cue(Cue::Led)), "{fx:?}");
    let (ms, due) = later(fx);
    assert!((1000..=1500).contains(&ms), "about a second: {ms}");
    m.apply(Action::Flow(due));
    assert_eq!(lit(&m), []);
}

#[test]
fn take_me_there_lights_the_changed_mods_of_the_group_it_opens() {
    let mut m = model();
    let group = group_of(&m, "HUD++");
    let (mut same, mut other): (Vec<String>, Vec<String>) = m
        .pack
        .mods
        .iter()
        .filter(|one| m.s.has(&one.name) && group_of(&m, &one.name) != Group::Extras)
        .map(|one| one.name.clone())
        .partition(|name| group_of(&m, name) == group);
    same.truncate(2);
    other.truncate(1);
    for name in same.iter().chain(&other) {
        off(&mut m, name);
    }
    press(&mut m, Link::Plan);
    go(&mut m, group.title());
    assert_eq!(lit(&m), same.into_iter().map(RowKey::Mod).collect::<Vec<_>>());
}

#[test]
fn who_goes_there_twice_sees_the_second_rows_as_long_as_the_first() {
    let mut m = model();
    pick(&mut m, "textures", "1");
    pick(&mut m, "low", "off");
    press(&mut m, Link::Plan);
    let (_, first) = later(go(&mut m, "Graphics"));
    press(&mut m, Link::Plan);
    let (_, second) = later(go(&mut m, "Map"));
    m.apply(Action::Flow(first));
    assert_eq!(lit(&m), [setting("low")]);
    m.apply(Action::Flow(second));
    assert_eq!(lit(&m), []);
}

#[test]
fn take_me_there_opens_the_map_tab() {
    let mut m = model();
    pick(&mut m, "low", "off");
    press(&mut m, Link::Plan);
    go(&mut m, "Map");
    assert_eq!(m.ui.open, Some(Panel::Map));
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

/// What a value costs is what the total moves by without that change.
#[test]
fn each_change_says_what_it_costs() {
    let mut m = model();
    off(&mut m, "HUD++");
    off(&mut m, "Flat HP bars");
    off(&mut m, "No camera shake");
    press(&mut m, Link::Plan);
    let words = |name: &str| {
        let all = said(&m);
        all.into_iter().find(|(_, w)| w.starts_with(name)).unwrap().1
    };
    // 1 / 1.079 - 1, the pack's figure of HUD++ the other way round
    assert_eq!(words("HUD++"), "HUD++ Off \u{2212}7.3% FPS");
    // the pack's figure is an estimate, "~+1%"
    assert_eq!(words("Flat HP bars"), "Flat HP bars Off about \u{2212}1% FPS");
    // no figure, no words
    assert_eq!(words("No camera shake"), "No camera shake Off");
}

#[test]
fn a_preset_is_one_value() {
    let mut m = model();
    pick(&mut m, "preset", "qual");
    press(&mut m, Link::Plan);
    let all = said(&m);
    assert_eq!(all.len(), 1);
    assert!(all[0].1.starts_with("Preset Quality"), "{}", all[0].1);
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
    let old = says(&m);
    assert!(old.iter().all(|s| s.go.is_none()));
    assert!(
        old.iter()
            .filter(|s| !s.name.is_empty())
            .all(|s| s.kind == SayKind::Past)
    );
    assert_eq!(said(&m).len(), 2);
    assert_eq!(under(&m), ["Put mine back"]);
    press(&mut m, Link::Undo);
    assert_eq!(said(&m), mine);
}
