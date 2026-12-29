//! From movement.js (app 1.0.0 to 1.3.0): what the rows do when something is clicked. Nothing appears, goes
//! away or needs more room at the foot, Snow waits for Low detail map, and the marks of the sliders. Left to
//! the window's own tests: every movement (3 to 5, 6c, 7), the measured places of 1, how a slider's marks
//! step aside while it is dragged (2), and the keys (1b, 6, 6b).

use crate::page::{Page, hint, on, words};
use crate::pc::{Who, setup};
use dlpack_model::view::{Best, Control, RowKey, RowView};
use dlpack_model::{Action, GraphicsPart, Group, Panel, State, Val};
use serde_json::json;

const FOR_NARROW: &str = "4:3 menu fixes";

/// A tab, the kind of mod on Mods, the part on Graphics.
type At = (Panel, Option<Group>, Option<GraphicsPart>);

const TABS: [At; 8] = [
    (Panel::Map, None, None),
    (Panel::Graphics, None, Some(GraphicsPart::Main)),
    (Panel::Graphics, None, Some(GraphicsPart::Detail)),
    (Panel::Graphics, None, Some(GraphicsPart::More)),
    (Panel::Sound, None, None),
    (Panel::Mods, Some(Group::Fps), None),
    (Panel::Mods, Some(Group::Fix), None),
    (Panel::Mods, Some(Group::Qol), None),
];

/// The tab with everything on it that can be there.
fn open_at(who: Who, (panel, group, part): At) -> Page {
    let mut p = Page::open(who);
    p.tab(panel);
    if let Some(group) = group {
        p.act(Action::Group(group));
    }
    if let Some(part) = part {
        p.act(Action::Part(part));
    }
    p
}

/// What decides how high the window is: the rows that are there, and the longest line the foot has room for.
fn stands(p: &Page) -> (Vec<RowKey>, usize) {
    let panel = p.panel();
    let rows = panel.rows.into_iter().filter(|r| r.shown).map(|r| r.key);
    let longest = panel.foot.room.iter().map(|l| l.trim().chars().count()).max();
    (rows.collect(), longest.expect("the foot has lines"))
}

/// Every click the row offers, one after the other. Lighting and "Custom" are the two that bring something
/// else.
fn clicks(row: &RowView) -> Vec<Action> {
    match (&row.key, &row.control) {
        (RowKey::Setting(id), Control::Switch(_)) => vec![Action::Flip(id.clone())],
        (RowKey::Mod(name), Control::Switch(_)) => vec![Action::Mod(name.clone())],
        (RowKey::Setting(id), Control::Choice(c)) if id != "light" => c
            .options
            .iter()
            .filter(|o| !o.value.is("custom"))
            .map(|o| Action::Pick {
                id: id.clone(),
                value: o.value.clone(),
            })
            .collect(),
        _ => Vec::new(),
    }
}

// ---- 1. nothing shifts

/// movement.js 1: no switch and no choice makes a row come or go, or asks for a longer line at the foot. So
/// the window keeps its height, and the thing under the mouse stays there.
#[test]
fn a_click_changes_neither_the_list_nor_the_room() {
    for who in [Who::Yours, Who::First] {
        for at in TABS {
            let mut p = open_at(who, at);
            let before = stands(&p);
            let rows = p.panel().rows.into_iter().filter(|r| r.shown);
            // the 4:3 fixes leave with their switch on other screens: tests/kinds.rs
            let rows = rows.filter(|r| r.name != FOR_NARROW);
            let all: Vec<Action> = rows.flat_map(|r| clicks(&r)).collect();
            assert!(!all.is_empty(), "{at:?} has something to click");
            for click in all {
                p.act(click.clone());
                assert_eq!(stands(&p), before, "{who:?} {at:?} {click:?}");
                // a switch is set back, as somebody does who tries it out
                if !matches!(click, Action::Pick { .. }) {
                    p.act(click.clone());
                    assert_eq!(stands(&p), before, "{who:?} {at:?} {click:?} and back");
                }
            }
        }
    }
}

/// movement.js 1: every mod of a kind switched one after the other keeps the list and the room, too, though
/// every row then has its words.
#[test]
fn a_whole_kind_switched_changes_neither_the_list_nor_the_room() {
    for who in [Who::Yours, Who::First] {
        for group in [Group::Fps, Group::Fix, Group::Qol] {
            let mut p = open_at(who, (Panel::Mods, Some(group), None));
            let before = stands(&p);
            let mods = p.pack().mods.iter();
            let mods = mods.filter(|m| m.group == group && m.name != FOR_NARROW);
            let names: Vec<String> = mods.map(|m| m.name.clone()).collect();
            for time in 1..=2 {
                for name in &names {
                    p.switch(name);
                }
                assert_eq!(stands(&p), before, "{who:?} {group:?}, time {time}");
            }
        }
    }
}

// ---- 1b. Snow is part of Low detail map

/// movement.js 1b: with Low detail map off, Snow keeps its place, is dimmed and says why, in the row and at
/// the foot.
#[test]
fn snow_waits_for_low_detail_map() {
    for who in [Who::Yours, Who::First] {
        let mut p = Page::open(who);
        p.tab(Panel::Map);
        let before = p.seen();
        assert!(on(&p.row("low")));
        assert!(!p.row("snow").waits);
        p.flip("low");
        let snow = p.row("snow");
        assert!(snow.shown && snow.waits, "{who:?}");
        assert_eq!(words(&snow), "needs Low detail map", "{who:?}");
        assert_eq!(
            hint(&snow),
            "How much snow there is on the map. It is part of Low detail map, which is off.",
            "{who:?}"
        );
        assert_eq!(p.seen(), before, "{who:?}: it keeps its place");
        p.flip("low");
        assert!(p.panel().rows.iter().all(|r| !r.waits), "{who:?}: and back");
        assert_eq!(p.seen(), before);
    }
}

/// movement.js 1b: dimmed, it cannot be picked. Once Low detail map is on again it can.
#[test]
fn snow_cannot_be_picked_while_it_waits() {
    for (who, was) in [(Who::Yours, "off"), (Who::First, "ground")] {
        let mut p = Page::open(who);
        p.tab(Panel::Map).flip("low").pick("snow", "falling");
        assert_eq!(p.val("snow"), was, "{who:?}");
        p.flip("low").pick("snow", "falling");
        assert_eq!(p.val("snow"), "falling", "{who:?}");
    }
}

// ---- 2. the marks of a slider

/// movement.js 2: the field of view shows its recommended range all the time, and the ring for what is in the
/// game as soon as another number is picked, inside the range or not.
#[test]
fn marks_of_the_field_of_view() {
    let near = |a: f64, b: f64| (a - b).abs() < 1e-9;
    let mut p = Page::open(Who::Yours);
    p.tab(Panel::Graphics);
    assert_eq!(p.fov().marks.ring, None, "1.8 is in the game and picked");
    for picked in [1.8, 2.6, 2.4, 2.8, 3.0] {
        p.act(Action::Fov(picked));
        assert_eq!(p.s().fov(), picked);
        let marks = p.fov().marks;
        let Some(Best {
            from,
            to: Some(to),
            off: false,
        }) = marks.best
        else {
            panic!("{picked}: the range is {:?}", marks.best);
        };
        assert!(
            near(from, 0.3 / 1.4) && near(to, 0.9 / 1.4),
            "1.9 to 2.5: {from} to {to}"
        );
        match marks.ring {
            None => assert_eq!(picked, 1.8),
            Some(at) => assert!(picked != 1.8 && near(at, 0.2 / 1.4), "{picked}: ring at {at}"),
        }
    }
}

/// movement.js 2: the voices have only the ring, on the 50 % that are in the game, once they are at 100 %.
#[test]
fn marks_of_the_voices() {
    let mut p = Page::open(Who::Yours);
    p.tab(Panel::Sound);
    assert_eq!(p.slider("voice").marks.ring, None);
    p.act(Action::Slide {
        id: "voice".into(),
        step: 3,
    });
    assert_eq!(p.s().get("voice"), Some(&Val::Num(100.0)));
    let voice = p.slider("voice");
    assert_eq!(voice.text, "100%");
    assert_eq!(voice.marks.best, None);
    assert!((voice.marks.ring.expect("the ring") - 1.0 / 3.0).abs() < 1e-9);
}

// ---- 6c. the finished screen

/// movement.js 6c: the figure of the finished screen, once it has counted up, is the engine's own.
#[test]
fn the_figure_ends_on_what_the_engine_said() {
    let mut p = Page::open(Who::Yours);
    let gain = json!({"first": false, "change": 0.0448, "total": 0.4866, "changeLow": null, "totalLow": null,
        "rows": []});
    let reply = json!({"ok": true, "title": "", "why": "", "notes": [], "gain": gain});
    p.install(setup(Who::Yours), reply);
    assert_eq!(p.state(), State::Done);
    assert_eq!(p.figure().expect("a figure").number, "+4.5%");
}
