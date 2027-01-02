//! A size or a number as players write it, typed or pasted: read as it is meant, never as another number.

use dlpack_model::flow::{Act, Link};
use dlpack_model::view::{Control, SizeView};
use dlpack_model::{Action, Effect, GraphicsPart, Model, Panel, Side, Val};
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
        "1440 x 1080 pixels",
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
        for text in [
            "1920",
            "1 920",
            "1,920",
            "1920 px",
            "1920px",
            "1920 pixels",
            "max 1920",
        ] {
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

/// What the picks hold, also while Graphics is shut.
fn held(model: &Model) -> (String, String) {
    let of = |side: Side| model.s.get(side.key()).map_or(String::new(), Val::to_string);
    (of(Side::Width), of(Side::Height))
}

/// A tab acts when the mouse button goes down, before the box says that it was left. Escape shuts the panel around
/// the box, and a tap on Install goes down and up within one picture.
#[test]
fn whatever_ends_the_typing_takes_the_whole_size_or_nothing_of_it() {
    // and whether what is picked matters before the box has said that it was left
    let ends = [
        (Action::Toggle(Panel::Sound), true),
        (Action::Toggle(Panel::Graphics), true),
        (Action::Part(GraphicsPart::Detail), false),
        (Action::Flow(Act::Escape), true),
        (Action::Flow(Act::Link(Link::Plan)), true),
        (Action::Flow(Act::Link(Link::Copy)), true),
        (Action::Flow(Act::Check), true),
        (Action::Flow(Act::Go), true),
        (Action::KeepTyped, true),
    ];
    // half a size is never taken: the box gets the game's own back, as after Enter
    let taken = |_: Side| both("1440", "900");
    let refused = |side: Side| match side {
        Side::Width => both("1920", "1200"),
        Side::Height => both("1600", "1080"),
    };
    for side in SIDES {
        for (end, at_once) in &ends {
            for (text, want) in [("1440x900", taken(side)), ("1440x100", refused(side))] {
                let what = format!("{text} in {side:?}, {end:?}");
                let mut m = model();
                enter(&mut m, Side::Width, "1600x1200");
                type_in(&mut m, side, text);
                m.apply(end.clone());
                if *at_once {
                    assert_eq!(held(&m), want, "{what}");
                }
                m.apply(Action::SizeDone(side));
                assert_eq!(held(&m), want, "{what}, and the box was left");
            }
        }
    }
}

/// The keyboard is in the other box already when the first one says that it was left.
#[test]
fn a_box_is_read_before_the_other_one_is_typed_in() {
    for (side, other) in [(Side::Width, Side::Height), (Side::Height, Side::Width)] {
        for (text, taken) in [("1440x900", true), ("1440x100", false), ("99", false)] {
            let mut m = model();
            enter(&mut m, Side::Width, "1600x1200");
            type_in(&mut m, side, text);
            type_in(&mut m, other, "1000");
            m.apply(Action::SizeDone(side));
            m.apply(Action::SizeDone(other));
            let want = match (side, taken) {
                (Side::Width, true) => both("1440", "1000"),
                (Side::Height, true) => both("1000", "900"),
                (Side::Width, false) => both("1920", "1000"),
                (Side::Height, false) => both("1000", "1080"),
            };
            assert_eq!(held(&m), want, "{text} in {side:?}");
        }
    }
}

/// News comes while somebody types: half a number is not judged yet.
#[test]
fn news_does_not_end_the_typing() {
    for news in [
        Action::Flow(Act::Screens(vec![(2560, 1440)])),
        Action::Flow(Act::Touched),
        Action::Flow(Act::Clock(5000)),
        Action::Pending(Vec::new()),
        Action::Pictures(Default::default()),
    ] {
        let mut m = model();
        type_in(&mut m, Side::Width, "14");
        let what = format!("{news:?}");
        m.apply(news);
        assert_eq!(size(&m).refused, None, "{what}");
        type_in(&mut m, Side::Width, "1440x900");
        m.apply(Action::SizeDone(Side::Width));
        assert_eq!(boxes(&m), both("1440", "900"), "{what}");
    }
}

#[test]
fn zeros_in_front_are_not_kept() {
    for (text, want) in [
        ("000000000001440", both("1440", "1080")),
        ("01440x0900", both("1440", "900")),
        ("01440 0900", both("1440", "900")),
    ] {
        let mut m = model();
        enter(&mut m, Side::Width, text);
        assert_eq!(boxes(&m), want, "{text:?}");
        assert_eq!(size(&m).refused, None, "{text:?}");
    }
    for text in ["0", "000", "1440x0", "0x1080", "00479"] {
        let mut m = model();
        enter(&mut m, Side::Width, "1600");
        enter(&mut m, Side::Width, text);
        assert_eq!(boxes(&m), both("1920", "1080"), "{text:?}");
        assert_eq!(size(&m).refused.as_deref(), REFUSED, "{text:?}");
    }
}

/// With an x in it, a number before it is a width and one behind it a height.
#[test]
fn half_a_size_is_only_taken_by_its_own_box() {
    for (side, text, own) in [
        (Side::Width, "1440x", true),
        (Side::Width, "1440 x ", true),
        (Side::Width, "x900", false),
        (Side::Height, "x900", true),
        (Side::Height, "\u{d7} 900", true),
        (Side::Height, "1440x", false),
    ] {
        let mut m = model();
        enter(&mut m, Side::Width, "1600x1200");
        enter(&mut m, side, text);
        let (want, refused) = match (side, own) {
            (Side::Width, true) => (both("1440", "1200"), None),
            (Side::Height, true) => (both("1600", "900"), None),
            (Side::Width, false) => (both("1920", "1200"), REFUSED),
            (Side::Height, false) => (both("1600", "1080"), REFUSED),
        };
        assert_eq!(boxes(&m), want, "{side:?} {text:?}");
        assert_eq!(size(&m).refused.as_deref(), refused, "{side:?} {text:?}");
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

// ---- a size that no screen of this PC can show ----

fn larger_than(screen: &str) -> Option<String> {
    Some(format!("Larger than your screen, {screen}"))
}

fn screens(model: &mut Model, screens: &[(u32, u32)]) {
    model.apply(Action::Flow(Act::Screens(screens.to_vec())));
}

#[test]
fn the_screens_are_asked_for_once_when_graphics_opens() {
    let setup: Value = serde_json::from_str(include_str!("setups/installed-1080.json")).unwrap();
    let mut m = Model::new();
    let load = m.apply(Action::Load {
        setup: serde_json::from_value(setup).unwrap(),
        picks: None,
    });
    assert!(!load.contains(&Effect::Screens), "never at the start");
    assert!(!m.apply(Action::Toggle(Panel::Map)).contains(&Effect::Screens));
    assert!(
        m.apply(Action::Toggle(Panel::Graphics))
            .contains(&Effect::Screens)
    );
    for _ in 0..2 {
        assert!(
            !m.apply(Action::Toggle(Panel::Graphics))
                .contains(&Effect::Screens)
        );
    }
}

#[test]
fn a_size_no_screen_can_show_is_said_to_be_so() {
    let mut m = model();
    enter(&mut m, Side::Width, "3840x2160");
    assert_eq!(size(&m).larger, None, "the screens are not known");
    screens(&mut m, &[(2560, 1440)]);
    assert_eq!(size(&m).larger, larger_than("2560×1440"));
    assert_eq!(size(&m).refused, None);
    // it is still taken
    assert_eq!(boxes(&m), both("3840", "2160"));
    for fits in ["2560x1440", "1920x1080"] {
        enter(&mut m, Side::Width, fits);
        assert_eq!(size(&m).larger, None, "{fits}");
    }
    // wide enough and not high enough, and the other way round
    enter(&mut m, Side::Width, "2560x1600");
    assert_eq!(size(&m).larger, larger_than("2560×1440"));
    enter(&mut m, Side::Width, "2600x1080");
    assert_eq!(size(&m).larger, larger_than("2560×1440"));
}

#[test]
fn one_screen_of_two_is_enough_and_the_largest_is_named() {
    let mut m = model();
    screens(&mut m, &[(1920, 1080), (3440, 1440), (1600, 2560)]);
    enter(&mut m, Side::Width, "1440x2000");
    assert_eq!(size(&m).larger, None, "the upright one");
    enter(&mut m, Side::Width, "3840x2160");
    assert_eq!(size(&m).larger, larger_than("3440×1440"));
}

#[test]
fn it_is_said_with_the_digit_that_is_one_too_many_and_never_beside_a_refusal() {
    let mut m = model();
    screens(&mut m, &[(2560, 1440)]);
    for text in ["1", "12", "128", "1280"] {
        type_in(&mut m, Side::Width, text);
        assert_eq!(size(&m).larger, None, "{text}");
    }
    type_in(&mut m, Side::Width, "12800");
    assert_eq!(size(&m).larger, larger_than("2560×1440"), "still typing");
    m.apply(Action::SizeDone(Side::Width));
    assert_eq!(size(&m).larger, larger_than("2560×1440"));
    // refused: the height gets the game's back, and the width alone is still too wide
    enter(&mut m, Side::Height, "100");
    assert_eq!(size(&m).refused.as_deref(), REFUSED);
    assert_eq!(size(&m).larger, None);
    // not with a size of the list
    type_in(&mut m, Side::Height, "1080");
    m.apply(Action::SizeDone(Side::Height));
    assert_eq!(size(&m).larger, larger_than("2560×1440"));
    m.apply(Action::Pick {
        id: "res".into(),
        value: Val::text("keep"),
    });
    assert_eq!(size(&m).larger, None);
}

#[test]
fn a_size_outside_the_limits_is_not_called_too_large() {
    let mut m = model();
    screens(&mut m, &[(2560, 1440)]);
    type_in(&mut m, Side::Width, "99999");
    assert_eq!(boxes(&m), both("99999", "1080"), "still typing");
    assert_eq!(size(&m).larger, None);
    // the tab shuts while the box is typed in: the number is refused
    m.apply(Action::Toggle(Panel::Graphics));
    m.apply(Action::Toggle(Panel::Graphics));
    assert_eq!(boxes(&m), both("1920", "1080"));
    assert_eq!(size(&m).larger, None);
}

/// The line at the foot of the choice "keep".
fn keep(model: &Model) -> String {
    let rows = model.view().rows.expect("Graphics is open").rows;
    let found = rows.into_iter().find_map(|r| match r.control {
        Control::Choice(c) if c.size.is_some() => c.options.into_iter().find(|o| o.value.is("keep")),
        _ => None,
    });
    found.expect("keep").hint.line()
}

#[test]
fn keeping_a_size_no_screen_can_show_says_so() {
    let mut setup: Value = serde_json::from_str(include_str!("setups/installed-1080.json")).unwrap();
    setup["choices"]["now"] = json!("14401×1080");
    let mut m = load(setup);
    let plain = keep(&m);
    assert!(plain.starts_with("As you play now, at 144 Hz."), "{plain}");
    screens(&mut m, &[(2560, 1440)]);
    let said = keep(&m);
    assert!(
        said.starts_with("As you play now, at 144 Hz. Larger than your screen, 2560×1440."),
        "{said}"
    );
    screens(&mut m, &[(16384, 1440)]);
    assert_eq!(keep(&m), plain);
}
