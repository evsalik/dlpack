//! "Full list" with what stays folded away: "Share" stands right under a heading.

use dlpack_kit::Type;
use dlpack_model::flow::{Block, Link, LinkPiece, Piece, Say, SayKind};
use dlpack_text::{Laid, Measure, lay_out};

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

fn heading(link: Option<LinkPiece>) -> Block {
    Block::Lead {
        text: "The rest stays as it is".to_string(),
        link,
    }
}

fn share() -> Block {
    let copy = Piece::Link(link(Link::Copy, "Copy setup"));
    Block::Say(Say::new("Share", vec![copy]).kind(SayKind::Pair))
}

/// From the heading's words to the word "Share".
fn gap(laid: &Laid) -> f32 {
    let y = |words: &str| laid.runs.iter().find(|r| r.words == words).expect("a run").y;
    y("Share") - y("The rest stays as it is")
}

#[test]
fn share_under_a_shut_heading_has_the_room_of_a_new_block() {
    let show = link(Link::Rest, "Show it");
    let shut = lay_out(&Sevens, &[heading(Some(show)), share()]);
    let open = lay_out(&Sevens, &[heading(None), share()]);
    assert_eq!(gap(&shut), gap(&open) + 10.0);
}
