//! Where the switch "Only my changes" and "Take me there" under a category stand.

use dlpack_kit::Type;
use dlpack_model::flow::{Block, Link, LinkPiece, MineBar, Piece, Say};
use dlpack_text::{Ink, LABEL_WIDTH, Laid, Measure, Run, WIDTH, holds_link, lay_out};

/// Every letter 7 px wide.
struct Sevens;

impl Measure for Sevens {
    fn width(&self, words: &str, _: Type) -> f32 {
        words.chars().count() as f32 * 7.0
    }
}

fn link(act: Link, label: &str) -> LinkPiece {
    LinkPiece {
        label: label.to_string(),
        act,
        expanded: None,
    }
}

fn category(go: bool) -> Block {
    let value = Piece::chip(vec![
        Piece::text("Preset "),
        Piece::strong("Quality"),
        Piece::Soft("-5% FPS".to_string()),
    ]);
    let say = Say::new("Graphics", vec![value]);
    Block::Say(if go {
        say.go(link(Link::Go(4), "Take me there"))
    } else {
        say
    })
}

fn blocks() -> Vec<Block> {
    let back = Piece::Link(link(Link::Reset, "Put everything back"));
    vec![
        Block::Mine(MineBar {
            text: "Else".to_string(),
            label: "Only my changes".to_string(),
            on: true,
        }),
        category(true),
        Block::Say(Say::new("", vec![back])),
    ]
}

fn run<'a>(laid: &'a Laid, words: &str) -> &'a Run {
    let found = laid.runs.iter().find(|r| r.words == words);
    found.unwrap_or_else(|| panic!("no {words:?} in {:?}", laid.runs))
}

#[test]
fn the_switch_stands_at_the_right_end_of_the_first_line() {
    let laid = lay_out(&Sevens, &blocks());
    let switch = laid.switch.as_ref().expect("a switch");
    assert!(switch.on);
    assert_eq!(switch.x + 34.0, WIDTH);
    // its words stand 10 px before it
    assert_eq!(switch.label_x + switch.label_width, switch.x - 10.0);
    assert_eq!((run(&laid, "Else").x, run(&laid, "Else").y), (0.0, 0.0));
    assert_eq!(laid.blocks[0], (0.0, 30.0));
}

#[test]
fn take_me_there_stands_under_the_name_of_its_category() {
    let laid = lay_out(&Sevens, &blocks());
    let (name, go) = (run(&laid, "Graphics"), run(&laid, "Take me there"));
    assert_eq!(go.x, name.x);
    assert_eq!(go.y, name.y + 20.0);
    assert!(go.width <= LABEL_WIDTH);
    assert_eq!(go.style.link.map(|n| laid.links[n].act), Some(Link::Go(4)));
}

/// The switch leaves a row as it was: the same name and value at the same places.
#[test]
fn a_category_keeps_its_places_with_and_without_the_way() {
    let with = lay_out(&Sevens, &[category(true)]);
    let without = lay_out(&Sevens, &[category(false)]);
    for words in ["Graphics", "Preset", "Quality"] {
        let (a, b) = (run(&with, words), run(&without, words));
        assert_eq!((a.x, a.y), (b.x, b.y), "{words}");
    }
    assert!(with.height > without.height);
}

#[test]
fn the_cost_stands_beside_the_value_and_is_grey() {
    let laid = lay_out(&Sevens, &blocks());
    let (value, cost) = (run(&laid, "Quality"), run(&laid, "-5% FPS"));
    assert_eq!(cost.y, value.y);
    assert_eq!(cost.x, value.x + value.width + 8.0);
    assert_eq!(cost.style.ink, Ink::Mid);
}

#[test]
fn the_links_are_found() {
    for act in [Link::Go(4), Link::Reset, Link::Only] {
        assert!(holds_link(&blocks(), act), "{act:?}");
    }
    assert!(!holds_link(&blocks(), Link::Go(0)));
}
