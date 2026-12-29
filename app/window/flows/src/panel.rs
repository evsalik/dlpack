//! The panels below the head that belong to an install: the finished screen, the question before something is taken
//! back or deleted, and what stands there afterwards.

use std::rc::Rc;

use dlpack_kit::gpui::{App, Div, IntoElement, RenderOnce, Stateful, Window, div, prelude::*};
use dlpack_kit::motion::arrive_wait;
use dlpack_kit::{Column, Key, Kit, Note, PANEL, Place, SwitchRow, col, z};
use dlpack_model::Action;
use dlpack_model::flow::{Act, Block, Link, TextPanel};
use dlpack_text::{Arrival, TextBlocks, link_id};

use crate::button::OnAction;
use crate::facts::Facts;
use crate::gain::Gain;
use crate::head::Cues;
use crate::risk;

/// Above the first block, beside all of them, and below the last one.
const TOP: f32 = 14.0;
const SIDE: f32 = 28.0;
const FOOT: f32 = 16.0;

/// A panel from its top edge to the window's foot, as wide as its parent and [`FlowPanel::height`] high.
#[derive(IntoElement)]
pub struct FlowPanel {
    panel: Rc<TextPanel>,
    cues: Cues,
    arrival: Arrival,
    on: Option<OnAction>,
}

/// Whether the text crate draws it: such blocks that follow one another are drawn as one text.
fn is_text(block: &Block) -> bool {
    !matches!(
        block,
        Block::Gain(_) | Block::Facts { .. } | Block::Switch(_) | Block::Risk(_)
    )
}

/// The blocks as they are drawn: each of ours alone, texts together.
fn runs(blocks: &[Block]) -> impl Iterator<Item = &[Block]> {
    blocks.chunk_by(|a, b| is_text(a) && is_text(b))
}

fn run_height(kit: &Kit, window: &Window, run: &[Block]) -> f32 {
    match run {
        [Block::Gain(gain)] => Gain::height(kit, window, gain),
        [Block::Facts { parts, end }] => Facts::height(kit, window, parts, *end),
        [Block::Switch(_)] => SwitchRow::FULL_HEIGHT,
        [Block::Risk(row)] => risk::height(kit, window, row),
        texts => TextBlocks::height(kit, window, texts),
    }
}

fn press(on: &OnAction, link: Link, window: &mut Window, cx: &mut App) {
    on(&Action::Flow(Act::Link(link)), window, cx);
}

impl FlowPanel {
    pub fn new(panel: Rc<TextPanel>) -> Self {
        Self {
            panel,
            cues: Cues::default(),
            arrival: Arrival::There,
            on: None,
        }
    }

    pub fn cues(mut self, cues: Cues) -> Self {
        self.cues = cues;
        self
    }

    /// How the panel comes in at this picture: its blocks as one piece from the side, or one after another.
    pub fn arrival(mut self, arrival: Arrival) -> Self {
        self.arrival = arrival;
        self
    }

    pub fn on(mut self, on: impl Fn(&Action, &mut Window, &mut App) + 'static) -> Self {
        self.on = Some(Rc::new(on));
        self
    }

    /// The key whose `Kit::focus_handle` gets the focus when `Effect::Focus` names a link that stands in a panel.
    pub fn focus_key(link: Link) -> Key {
        Key::new(&link_id(link))
    }

    /// Its height in px of the design, for the height of the window.
    pub fn height(kit: &Kit, window: &Window, panel: &TextPanel) -> f32 {
        let runs = runs(&panel.blocks).map(|run| run_height(kit, window, run));
        TOP + runs.sum::<f32>() + FOOT
    }
}

impl RenderOnce for FlowPanel {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let kit = Kit::of(cx);
        let mut rows = Column::new().space(TOP);
        let mut before = 0;
        for run in runs(&self.panel.blocks) {
            // a block of ours comes in as one thing: nothing in it lies on something else, so GPUI's own
            // opacity will do. Texts are told, and count their blocks themselves from where they begin.
            let (share, right, down) = self.arrival.at(before);
            let texts_arrive = match self.arrival {
                Arrival::Below { ms } => Arrival::Below {
                    ms: ms - arrive_wait(before),
                },
                other => other,
            };
            before += run.len();
            // the texts of two blocks count from 0 both: their ids stand under this one
            let place = div().id(("flow-part", before)).left(z(SIDE));
            let ours = |what: Stateful<Div>| what.left(z(SIDE + right)).opacity(share).at(down);
            let place = match run {
                [Block::Gain(gain)] => {
                    ours(place.child(Gain::new(Rc::new(gain.clone())).finished(self.cues.finished)))
                }
                [Block::Facts { parts, end }] => {
                    let mut facts = Facts::new(parts, *end);
                    if let Some(on) = &self.on {
                        facts = facts.on(on.clone());
                    }
                    ours(place.child(facts))
                }
                [Block::Risk(row)] => ours(place.child(risk::row(window, cx, row, self.on.clone()))),
                [Block::Switch(row)] => {
                    let mut switch = SwitchRow::new("panel-switch", row.label.clone())
                        .note(Note::plain(row.note.clone()))
                        .on(row.on);
                    if let Some(on) = self.on.clone() {
                        let act = row.act;
                        switch = switch.on_flip(move |_, window, cx| press(&on, act, window, cx));
                    }
                    ours(place.child(switch))
                }
                texts => {
                    let mut blocks = TextBlocks::new(texts).arrival(texts_arrive);
                    if let Some(on) = self.on.clone() {
                        blocks = blocks.on_link(move |link, window, cx| press(&on, *link, window, cx));
                    }
                    place.child(blocks).at(0.0)
                }
            };
            rows = rows.row(run_height(&kit, window, run), place);
        }
        div().flex_none().w_full().bg(col(PANEL)).child(rows.space(FOOT))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use dlpack_model::flow::{Say, SwitchRow as Row};

    #[test]
    fn texts_that_follow_one_another_are_one() {
        let say = || Block::Say(Say::text("Stays", "Your keybinds"));
        let facts = || Block::Facts {
            parts: Vec::new(),
            end: false,
        };
        let switch = Block::Switch(Row {
            label: "Keep your own mods".into(),
            note: "3".into(),
            on: true,
            act: Link::Own,
        });
        let blocks = [say(), say(), switch, facts(), facts(), say()];
        let lengths: Vec<_> = runs(&blocks).map(<[Block]>::len).collect();
        assert_eq!(lengths, [2, 1, 1, 1, 1]);
    }
}
