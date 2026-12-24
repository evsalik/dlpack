//! From advice.js (app 1.2.1): recommended and "starts with" are two things, a range for the field of view, the
//! 4:3 menu fixes by the shape of the picture, the room at the foot, the explained Sol colours, the title bar.
//! Left to the window's own tests: 4 (the light on every row), the measured heights of 5, the gap of 6, "fits" of 7.

use crate::page::{Hear, Page, hint, on, words};
use crate::pc::{Who, setup, with};
use dlpack_model::view::Mark;
use dlpack_model::{Action, Group, Panel, Side, Val};
use serde_json::json;

const SHAPE: &str = "4:3 menu fixes";
const NOT_ADVISED: [&str; 3] = ["Kill sounds", "No music, quieter guns", SHAPE];

// ---- 1. a first install

/// advice.js 1: nothing differs from what is recommended, and what is not recommended starts off.
#[test]
fn first_install_starts_as_recommended() {
    let p = Page::open(Who::First);
    assert_eq!(p.changes(), 0);
    for (id, start) in [
        ("flash", "classic"),
        ("thick", "1"),
        ("fov", "2.4"),
        ("light", "brighter"),
        ("low", "on"),
    ] {
        assert_eq!(p.val(id), start, "{id}");
    }
    for name in NOT_ADVISED {
        assert!(!p.s().has(name), "{name} starts off");
    }
}

/// advice.js 1: "17 mods, recommended settings" under the heading.
#[test]
fn first_install_says_recommended_settings() {
    assert_eq!(Page::open(Who::First).sub(), "17 mods, recommended settings");
}

/// advice.js 1: the 4:3 mod goes with the picked size, also while a size is typed.
#[test]
fn shape_mod_goes_with_the_resolution_before_the_first_install() {
    let mut p = Page::open(Who::First);
    p.tab(Panel::Graphics).pick("res", "1440x1080");
    assert!(p.s().has(SHAPE), "1440×1080 brings it");
    assert_eq!(p.changes(), 0);
    p.pick("res", "keep");
    assert!(!p.s().has(SHAPE), "16:9 takes it away");
    for (w, h, is) in [
        ("1280", "1024", true),
        ("1920", "1200", false),
        ("1360", "1024", true),
        ("1776", "1332", true),
        ("1680", "1050", false),
        ("1024", "768", true),
        ("2560", "1080", false),
        ("1440", "1080", true),
    ] {
        p.pick("res", "custom")
            .typing(Side::Width, w)
            .typing(Side::Height, h);
        assert_eq!(p.s().has(SHAPE), is, "{w}×{h} while it is typed");
        p.act(Action::SizeDone(Side::Height));
        assert_eq!(p.s().has(SHAPE), is, "{w}×{h}");
        assert_eq!(p.changes(), 0, "{w}×{h} is no change");
    }
}

/// advice.js 1: switched by hand, it no longer goes with the resolution, and is only a change at 4:3.
#[test]
fn shape_mod_switched_by_hand_stays() {
    let mut p = Page::open(Who::First);
    p.type_size("1440", "1080").mods(Group::Qol);
    assert_eq!(words(&p.mod_row(SHAPE)), "", "on at 4:3: no words");
    p.switch(SHAPE);
    assert_eq!(words(&p.mod_row(SHAPE)), "recommended on");
    assert_eq!(p.changes(), 1);
    p.tab(Panel::Graphics).pick("res", "keep");
    assert!(!p.s().has(SHAPE));
    assert_eq!(p.changes(), 0, "at 16:9 that is no change");
    p.pick("res", "1440x1080");
    assert!(!p.s().has(SHAPE), "it no longer follows");
    assert_eq!(p.changes(), 1);
}

/// advice.js 1: "Use everything recommended" switches it on and leaves the picture's size alone.
#[test]
fn everything_recommended_keeps_the_size() {
    let mut p = Page::open(Who::First);
    p.type_size("1440", "1080")
        .pick("res", "1440x1080")
        .mods(Group::Qol)
        .switch(SHAPE);
    assert!(p.sub().starts_with("1 change"), "{}", p.sub());
    p.press("1 change from recommended")
        .press("Use everything recommended");
    assert!(p.s().has(SHAPE));
    assert_eq!(p.val("res"), "1440x1080");
}

// ---- 2. a pack in the game

/// A player with every mod, who then changed all the things the pack has no opinion on.
fn without_opinion() -> Page {
    let mut p = Page::open(Who::Same);
    p.tab(Panel::Map).pick("light", "game").flip("low");
    p.tab(Panel::Sound).act(Action::Slide {
        id: "voice".into(),
        step: 0,
    });
    p.flip("bind").type_size("1920", "1200");
    p.mods(Group::Qol);
    for name in NOT_ADVISED {
        p.switch(name);
    }
    p
}

/// advice.js 2: nothing moves by itself in a setup that is in the game.
#[test]
fn shape_mod_does_not_follow_once_installed() {
    let mut p = Page::open(Who::Same);
    assert_eq!(p.changes(), 0, "all mods of 6.5.0 on: no change");
    assert!(p.s().has(SHAPE));
    p.tab(Panel::Graphics)
        .pick("res", "1440x1080")
        .pick("res", "keep");
    assert!(p.s().has(SHAPE), "the size does not switch it");
}

/// advice.js 2: what has no recommendation is never a change: no dot on a tab, no words in a row.
#[test]
fn no_recommendation_is_never_a_change() {
    let p = without_opinion();
    assert_eq!(p.changes(), 0);
    assert_eq!(p.mine_tabs(), Vec::<String>::new());
    for name in NOT_ADVISED {
        assert!(!on(&p.mod_row(name)), "{name} is off");
        assert_eq!(words(&p.mod_row(name)), "", "{name}");
    }
}

/// advice.js 2: the field of view is the only change then, said with the whole range; everything else is left alone
/// by "Use everything recommended", and "Put mine back" brings the 2.9 back.
#[test]
fn plan_lists_only_what_is_recommended() {
    let mut p = without_opinion();
    p.tab(Panel::Graphics).type_fov("2.9");
    p.press("1 change from recommended");
    assert_eq!(
        p.says("Your picks").as_deref(),
        Some("Field of view 2.9, recommended 1.9 to 2.5")
    );
    p.press("Use everything recommended");
    for (id, stays) in [
        ("fov", "2.4"),
        ("light", "game"),
        ("low", "off"),
        ("voice", "25"),
        ("bind", "on"),
        ("res", "custom"),
    ] {
        assert_eq!(p.val(id), stays, "{id}");
    }
    assert!(!p.s().has("Kill sounds"));
    p.press("Put mine back");
    assert_eq!(p.val("fov"), "2.9");
}

/// advice.js 2: a field of view inside the range is as recommended, and stays when everything else is reset.
#[test]
fn inside_the_range_is_as_recommended() {
    let mut p = Page::open(Who::Same);
    p.tab(Panel::Graphics).type_fov("2.1");
    assert_eq!(p.changes(), 0);
    let mut s = p.s().clone();
    p.pack().reset(&mut s);
    assert_eq!(s.fov(), 2.1);
}

// ---- 3. no mark, no words where nothing is recommended

/// advice.js 3: Lighting and Low detail map carry no mark and no words, whatever they stand at.
#[test]
fn no_mark_without_a_recommendation_on_the_map_tab() {
    let mut p = Page::open(Who::Same);
    p.tab(Panel::Map);
    assert!(p.choices("light").options.iter().all(|o| !o.recommended));
    let tip = p.option("light", "game").hint.line();
    assert!(!tip.contains("ecommended"), "{tip}");
    p.flip("low");
    assert!(!on(&p.row("low")));
    assert_eq!(words(&p.row("low")), "");
}

/// advice.js 3: the voices have no recommended dot; the ring for what is in the game is explained alone.
#[test]
fn no_mark_without_a_recommendation_on_the_sound_tab() {
    let mut p = Page::open(Who::Same);
    p.tab(Panel::Sound);
    assert_eq!(p.slider("voice").marks.best, None);
    p.act(Action::Slide {
        id: "voice".into(),
        step: 2,
    });
    assert_eq!(
        p.s().get("voice"),
        Some(&Val::Num(75.0)),
        "the volume stays a number"
    );
    assert!(!hint(&p.row("voice")).contains("ecommended"));
    assert_eq!(p.legend(), "In your game now");
    assert_eq!(p.legend_marks(), [[Mark::Ball]]);
    p.flip("bind");
    assert_eq!(words(&p.row("bind")), "", "the keybind on: no words");
}

/// advice.js 3: choices and the recommended range of the field of view share one entry in the legend.
#[test]
fn one_legend_for_choices_and_range() {
    let mut p = Page::open(Who::Same);
    p.tab(Panel::Graphics);
    assert_eq!(p.legend(), "Recommended");
    assert!(p.choices("res").options.iter().all(|o| !o.recommended));
}

// ---- 5. the foot

/// advice.js 5: whatever is pointed at, its line is one the foot keeps room for. (That it fits is for the window.)
#[test]
fn the_foot_has_room_for_every_line() {
    use dlpack_model::view::Control;
    for (panel, group) in [
        (Panel::Map, None),
        (Panel::Graphics, None),
        (Panel::Sound, None),
        (Panel::Mods, Some(Group::Fps)),
        (Panel::Mods, Some(Group::Fix)),
        (Panel::Mods, Some(Group::Qol)),
    ] {
        let mut p = Page::open(Who::Same);
        p.tab(panel);
        if let Some(group) = group {
            p.act(Action::Group(group));
        }
        let rows = p
            .panel()
            .rows
            .into_iter()
            .filter(|r| r.shown && !matches!(r.control, Control::Link(_)));
        for row in rows {
            assert!(
                p.has_room_for(&hint(&row)),
                "{panel:?} {}: {}",
                row.name,
                hint(&row)
            );
            if let Control::Choice(c) = &row.control {
                for o in &c.options {
                    let line = o.hint.line();
                    assert!(
                        p.has_room_for(&line),
                        "{panel:?} {} {}: {line}",
                        row.name,
                        o.label
                    );
                }
            }
        }
    }
}

// ---- 6. Sol colours

/// advice.js 6: three colours, explained in the row and not a second time at the foot.
#[test]
fn sol_colours_are_explained_in_their_row() {
    let mut p = Page::open(Who::Same);
    p.tab(Panel::Map).pick("light", "sol");
    let options = p.choices("solc").options;
    let labels: Vec<&str> = options.iter().map(|o| o.label.as_str()).collect();
    assert_eq!(labels, ["Sol's own", "Richer", "Vibrant"]);
    let marked: Vec<&str> = options
        .iter()
        .filter(|o| o.recommended)
        .map(|o| o.label.as_str())
        .collect();
    assert_eq!(marked, ["Sol's own"]);
    let row = p.row("solc");
    let what = row.what.as_ref().expect("explained");
    assert!(what.always);
    assert_eq!(
        what.text,
        "How strong the map's colours are. The textures stay the same."
    );
    assert!(!hint(&row).contains("textures"), "not twice: {}", hint(&row));
    p.pick("solc", "richer");
    assert_eq!(p.changes(), 1);
    assert!(p.option("solc", "richer").hint.line().starts_with("Halfway"));
}

// ---- 7. the title bar

/// advice.js 7: it never leaves open whether it is about the app or the pack.
#[test]
fn title_bar_names_the_pack() {
    for v in ["6.5.0", "6.6.0"] {
        let same = with(setup(Who::Same), json!({"pack": v, "packInGame": v}));
        let mut p = Page::with(same);
        p.hear(Hear::Update(json!({"state": "checking"}), "12:00"))
            .wait(1000);
        p.hear(Hear::Update(json!({"state": "current"}), "12:00"));
        assert_eq!(p.bar(), format!("You have the latest pack, {v}"));
    }
}
