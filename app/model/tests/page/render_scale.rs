//! "Keep your render scale of 60%": a player who had the game draw fewer pixels can keep it that way.

use crate::page::Page;
use crate::pc::{Who, setup};
use crate::share::{code, paste_setup};
use dlpack_model::view::RowKey;
use dlpack_model::{GraphicsPart, Panel, Picks};
use serde_json::{Value, json};

/// This PC with a render scale of its own, as the engine says it: the switch starts on.
fn scaled(who: Who, scale: &str) -> Value {
    let mut s = setup(who);
    s["renderScale"] = json!(scale);
    s["choices"]["own"]["scale"] = json!(true);
    s
}

fn key(id: &str) -> RowKey {
    RowKey::Own(id.into())
}

fn main_rows(p: &mut Page) -> Vec<RowKey> {
    p.tab(Panel::Graphics);
    let rows = p.panel().rows.into_iter().filter(|r| r.shown);
    rows.map(|r| r.key).collect()
}

#[test]
fn the_row_stands_in_main_under_the_frame_limit() {
    let mut s = scaled(Who::First, "0.600000");
    s["fpsLimit"] = json!("240");
    s["choices"]["own"]["fps"] = json!(true);
    let mut p = Page::with(s);
    let rows = main_rows(&mut p);
    let at = rows.iter().position(|k| *k == key("fps")).expect("the limit");
    assert_eq!(rows[at + 1], key("scale"));
    let row = p.row_at(key("scale"));
    assert_eq!(row.name, "Keep your render scale of 60%");
    assert_eq!(
        row.hint.line(),
        "Off draws every pixel: sharper, but slower on a weak graphics card."
    );
    p.own("scale");
    assert_eq!(p.s().own.get("scale"), Some(&false));
}

#[test]
fn without_a_limit_it_stands_under_the_field_of_view() {
    let mut s = scaled(Who::First, "0.75");
    s["choices"]["own"].as_object_mut().unwrap().remove("fps");
    let mut p = Page::with(s);
    let rows = main_rows(&mut p);
    let at = rows.iter().position(|k| *k == key("scale")).expect("the row");
    assert_eq!(rows[at - 1], RowKey::Setting("fov".into()));
    assert_eq!(p.row_at(key("scale")).name, "Keep your render scale of 75%");
}

#[test]
fn a_player_at_full_scale_sees_no_row() {
    let mut p = Page::open(Who::First);
    p.tab(Panel::Graphics);
    p.act(dlpack_model::Action::Part(GraphicsPart::Main));
    assert!(p.try_row(&key("scale")).is_none());
}

#[test]
fn switching_it_off_is_no_change_from_the_recommended() {
    let mut p = Page::with(scaled(Who::First, "0.6"));
    p.tab(Panel::Graphics);
    let (tip, marked) = {
        let tab = p.tab_view(Panel::Graphics);
        (tab.tip, tab.mine)
    };
    p.own("scale");
    let tab = p.tab_view(Panel::Graphics);
    assert_eq!((tab.tip, tab.mine), (tip, marked));
}

#[test]
fn the_full_list_names_the_scale_that_stays() {
    let mut p = Page::with(scaled(Who::Yours, "0.6"));
    p.tab(Panel::Full);
    let said = p.lines().join("\n");
    assert!(said.contains("Your render scale 60%"), "{said}");
    p.tab(Panel::Graphics);
    p.own("scale");
    p.tab(Panel::Full);
    let said = p.lines().join("\n");
    assert!(!said.contains("Your render scale 60%"), "{said}");
    assert!(said.contains("Your render scale"), "switched off: {said}");
}

/// Picks kept by an app that had no such row say nothing of it: the switch stays on.
#[test]
fn old_picks_leave_the_switch_on() {
    let s = scaled(Who::Yours, "0.6");
    let mut old: Picks = serde_json::from_value(s["choices"].clone()).unwrap();
    old.own.remove("scale");
    let mut p = Page::empty();
    p.load_after_restart(s, old);
    assert_eq!(p.s().own.get("scale"), Some(&true));
}

#[test]
fn a_pasted_setup_leaves_the_scale_as_it_is() {
    let mut p = Page::with(scaled(Who::First, "0.6"));
    paste_setup(&mut p, Some(code("sol for first")));
    let stays = p.says("Stays as it is").expect("what stays");
    assert!(stays.contains("render scale"), "{stays}");
    p.press("Use this setup");
    assert_eq!(p.s().own.get("scale"), Some(&true));
}
