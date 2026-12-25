//! Where the switch "Only my changes" and the lines of the changes stand.

use dlpack_kit::Type;
use dlpack_model::flow::{Block, ChangeRow, Link, LinkPiece, MineBar};
use dlpack_text::{Ink, Laid, Measure, Run, WIDTH, holds_link, lay_out};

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

fn row(past: bool) -> Block {
    Block::Change(ChangeRow {
        name: "Preset".to_string(),
        said: "Quality".to_string(),
        fps: if past { "" } else { "-5% FPS" }.to_string(),
        put: (!past).then(|| link(Link::Put(0), "Put back")),
        past,
    })
}

fn blocks() -> Vec<Block> {
    vec![
        Block::Mine(MineBar {
            text: "Else".to_string(),
            label: "Only my changes".to_string(),
            on: true,
        }),
        row(false),
        Block::Act(link(Link::Reset, "Put everything back")),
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
fn a_change_has_its_name_over_what_is_picked_and_its_way_back_at_the_right() {
    let laid = lay_out(&Sevens, &blocks());
    assert_eq!(laid.blocks[1], (30.0, 60.0));
    assert_eq!((run(&laid, "Preset").x, run(&laid, "Preset").y), (0.0, 40.0));
    assert_eq!((run(&laid, "Quality").x, run(&laid, "Quality").y), (0.0, 62.0));
    let (fps, put) = (run(&laid, "-5% FPS"), run(&laid, "Put back"));
    assert_eq!(put.x + put.width, WIDTH);
    assert_eq!(fps.x + fps.width, put.x - 16.0);
    // between the two lines at the left
    assert_eq!((fps.y, put.y), (51.0, 51.0));
    assert_eq!(put.style.link.map(|n| laid.links[n].act), Some(Link::Put(0)));
}

#[test]
fn the_link_under_the_changes_stands_at_the_left() {
    let laid = lay_out(&Sevens, &blocks());
    let all = run(&laid, "Put everything back");
    assert_eq!((all.x, all.y), (0.0, 103.0));
    assert_eq!(laid.height, 124.0);
}

#[test]
fn an_old_pick_is_dimmed_and_has_nothing_at_the_right() {
    let laid = lay_out(&Sevens, &[row(true)]);
    assert_eq!(laid.runs.len(), 2);
    assert!(laid.runs.iter().all(|r| r.style.ink == Ink::Past));
    assert!(laid.links.is_empty() && laid.switch.is_none());
}

#[test]
fn the_links_of_the_new_blocks_are_found() {
    for act in [Link::Put(0), Link::Reset, Link::Only] {
        assert!(holds_link(&blocks(), act), "{act:?}");
    }
    assert!(!holds_link(&blocks(), Link::Put(1)));
}
