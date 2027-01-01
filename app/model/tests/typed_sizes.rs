//! A size or a number as players write it, typed or pasted: read as it is meant, never as another number.

use dlpack_model::view::{Control, SizeView};
use dlpack_model::{Action, Effect, Model, Panel, Side, Val, flow::Act};
use serde_json::{Value, json};

/// An installed game at 1920×1080 with Graphics open and "Custom" picked, both boxes holding that size.
fn model() -> Model {
    let setup: Value = serde_json::from_str(include_str!("setups/installed-1080.json")).unwrap();
    load(setup)
}

fn load(setup: Value) -> Model {
    let mut model = Model::new();
    model.apply(Action::Load {
        setup: serde_json::from_value(setup).unwrap(),
        picks: None,
    });
    model.apply(Action::Toggle(Panel::Graphics));
    model.apply(Action::Pick {
        id: "res".into(),
        value: Val::text("custom"),
    });
    model
}

fn size(model: &Model) -> SizeView {
    let rows = model.view().rows.expect("Graphics is open").rows;
    let found = rows.into_iter().find_map(|r| match r.control {
        Control::Choice(c) => c.size,
        _ => None,
    });
    found.expect("the row of the picture size")
}

fn boxes(model: &Model) -> (String, String) {
    let size = size(model);
    (size.width, size.height)
}

fn both(width: &str, height: &str) -> (String, String) {
    (width.into(), height.into())
}

fn type_in(model: &mut Model, side: Side, text: &str) {
    model.apply(Action::Size {
        side,
        text: text.into(),
    });
}

fn enter(model: &mut Model, side: Side, text: &str) {
    type_in(model, side, text);
    model.apply(Action::SizeDone(side));
}

const SIDES: [Side; 2] = [Side::Width, Side::Height];
const REFUSED: Option<&str> = Some("480 to 16384 only");

#[test]
fn two_numbers_are_a_whole_size_in_either_box() {
    let texts = [
        "1440x1080",
        " 1440 x 1080 ",
        "1440X1080",
        "1440*1080",
        "1440×1080",
        "1440х1080",
        "1440Х1080",
        "1,440 x 1,080",
        "1440 1080",
        "1440, 1080",
        "1440:1080",
        "1440x1080 px",
        "1440px x 1080px",
    ];
    for side in SIDES {
        for text in texts {
            let mut m = model();
            enter(&mut m, side, text);
            assert_eq!(boxes(&m), both("1440", "1080"), "{side:?} {text:?}");
            assert_eq!(size(&m).refused, None, "{side:?} {text:?}");
        }
    }
}

#[test]
fn anything_else_is_one_number_made_of_its_digits() {
    for side in SIDES {
        for text in ["1920", "1 920", "1,920", "1920 px"] {
            let mut m = model();
            enter(&mut m, side, text);
            let want = match side {
                Side::Width => both("1920", "1080"),
                Side::Height => both("1920", "1920"),
            };
            assert_eq!(boxes(&m), want, "{side:?} {text:?}");
        }
    }
}

#[test]
fn while_typing_only_the_boxs_own_side_follows() {
    let mut m = model();
    type_in(&mut m, Side::Width, "1440x900");
    assert_eq!(boxes(&m), both("1440", "1080"));
    let mut m = model();
    type_in(&mut m, Side::Height, "1440x900");
    assert_eq!(boxes(&m), both("1920", "900"));
}

#[test]
fn a_whole_size_shortened_to_one_number_leaves_the_other_side() {
    let mut m = model();
    type_in(&mut m, Side::Width, "1440x10");
    enter(&mut m, Side::Width, "1440");
    assert_eq!(boxes(&m), both("1440", "1080"));
}

#[test]
fn a_pair_with_a_number_outside_the_limits_is_not_taken() {
    for side in SIDES {
        for text in [
            "1440x100",
            "100x1080",
            "20000x1080",
            "1440x20000",
            "100 000",
            "14401080",
            "1440x1080x32",
            "1440x1080 @144",
        ] {
            let mut m = model();
            enter(&mut m, Side::Width, "1600");
            enter(&mut m, Side::Height, "1200");
            enter(&mut m, side, text);
            let want = match side {
                Side::Width => both("1920", "1200"),
                Side::Height => both("1600", "1080"),
            };
            assert_eq!(boxes(&m), want, "{side:?} {text:?}");
            assert_eq!(size(&m).refused.as_deref(), REFUSED, "{side:?} {text:?}");
        }
    }
}

#[test]
fn typed_over_an_earlier_refusal() {
    let mut m = model();
    enter(&mut m, Side::Width, "99");
    assert_eq!(size(&m).refused.as_deref(), REFUSED);
    enter(&mut m, Side::Width, "1440x1080");
    assert_eq!(boxes(&m), both("1440", "1080"));
    assert_eq!(size(&m).refused, None);
}

#[test]
fn nothing_typed() {
    for side in SIDES {
        let mut m = model();
        enter(&mut m, side, "");
        assert_eq!(boxes(&m), both("1920", "1080"));
        assert_eq!(size(&m).refused, None);
        m.apply(Action::SizeDone(side));
        assert_eq!(boxes(&m), both("1920", "1080"));
    }
}

#[test]
fn install_writes_the_size_that_was_meant() {
    for side in SIDES {
        let mut m = model();
        enter(&mut m, side, "1440x1080");
        let asked = m.apply(Action::Flow(Act::Go));
        let run = asked.iter().find_map(|e| match e {
            Effect::AwaitGame { run, .. } => Some(*run),
            _ => None,
        });
        let run = run.expect("the wait for the game");
        let effects = m.apply(Action::Flow(Act::GameClosed { run, closed: true }));
        let picks = effects.iter().find_map(|e| match e {
            Effect::Install { picks, .. } => Some(picks),
            _ => None,
        });
        let picks = picks.expect("an install");
        // what the engine reads as res_w and res_h
        assert_eq!(picks.get("cw"), Some(&"1440".into()));
        assert_eq!(picks.get("ch"), Some(&"1080".into()));
    }
}

/// Graphics with the part "Detail" open, on a pack whose draw distance can be typed.
fn with_far(from: u32, to: u32) -> Model {
    let mut setup: Value = serde_json::from_str(include_str!("setups/measured-1080.json")).unwrap();
    setup["exact"] = json!([{"id": "farz", "line": "r_farz", "from": from, "to": to, "step": 100,
        "unit": "", "at": {"6000": 6000}, "last": "default"}]);
    load(setup)
}

fn typed(model: &mut Model, id: &str, text: &str) -> (String, bool) {
    model.apply(Action::ExactTyped {
        id: id.into(),
        text: text.into(),
    });
    let now = model
        .pack
        .value(&model.s, id)
        .map_or(String::new(), |v| v.to_string());
    (now, model.ui.refused.as_deref() == Some(id))
}

#[test]
fn marks_between_the_thousands_are_read_over() {
    for text in [
        "6 000",
        "6\u{a0}000",
        "6\u{202f}000",
        "6,000",
        "6.000",
        "6'000",
        " 6 000 ",
    ] {
        let mut m = with_far(4500, 12000);
        typed(&mut m, "farz", "9000");
        assert_eq!(typed(&mut m, "farz", text), ("6000".into(), false), "{text:?}");
    }
    let mut m = with_far(4500, 12000);
    assert_eq!(typed(&mut m, "farz", "10,000"), ("=10000".into(), false));
}

#[test]
fn what_is_no_number_with_thousands_is_refused_as_before() {
    for text in ["6k", "5 500x", "6 00", "6  000", "6,0000", "1,000,000", "4 400"] {
        let mut m = with_far(4500, 12000);
        typed(&mut m, "farz", "9000");
        assert_eq!(typed(&mut m, "farz", text), ("=9000".into(), true), "{text:?}");
    }
    let mut m = with_far(6000, 12000);
    assert!(typed(&mut m, "farz", "5 500").1, "below the limit");
}

#[test]
fn a_comma_or_a_point_in_the_field_of_view_is_still_a_point() {
    for text in ["2,4", "2.400", "2,400"] {
        let mut m = model();
        m.apply(Action::FovTyped("3".into()));
        m.apply(Action::FovTyped(text.into()));
        assert_eq!(m.s.fov(), 2.4, "{text:?}");
        assert_eq!(m.ui.refused, None);
    }
}
