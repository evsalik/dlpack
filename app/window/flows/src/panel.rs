//! The panels below the head that belong to an install: the finished screen.

use std::rc::Rc;

use dlpack_kit::gpui::{App, IntoElement, RenderOnce, Window, div, prelude::*};
use dlpack_kit::{Column, Key, Kit, PANEL, col, z};
use dlpack_model::Action;
use dlpack_model::flow::{Block, Link, TextPanel};

use crate::button::OnAction;
use crate::facts::Facts;
use crate::gain::Gain;
use crate::head::Cues;
use crate::para::link_id;

/// Above the first block, beside all of them, and below the last one.
const TOP: f32 = 14.0;
const SIDE: f32 = 28.0;
const FOOT: f32 = 16.0;

/// A panel from its top edge to the window's foot, as wide as its parent and [`FlowPanel::height`] high.
#[derive(IntoElement)]
pub struct FlowPanel {
    panel: Rc<TextPanel>,
    cues: Cues,
    on: Option<OnAction>,
}

fn block_height(kit: &Kit, window: &Window, block: &Block) -> f32 {
    match block {
        Block::Gain(gain) => Gain::height(kit, window, gain),
        Block::Facts { parts, end } => Facts::height(kit, window, parts, *end),
        _ => 0.0,
    }
}

impl FlowPanel {
    pub fn new(panel: Rc<TextPanel>) -> Self {
        Self {
            panel,
            cues: Cues::default(),
            on: None,
        }
    }

    pub fn cues(mut self, cues: Cues) -> Self {
        self.cues = cues;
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
        let blocks = panel.blocks.iter().map(|b| block_height(kit, window, b));
        TOP + blocks.sum::<f32>() + FOOT
    }
}

impl RenderOnce for FlowPanel {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let kit = Kit::of(cx);
        let mut rows = Column::new().space(TOP);
        for block in &self.panel.blocks {
            let place = div().absolute().left(z(SIDE)).top(z(0.0));
            let place = match block {
                Block::Gain(gain) => {
                    place.child(Gain::new(Rc::new(gain.clone())).finished(self.cues.finished))
                }
                Block::Facts { parts, end } => {
                    let mut facts = Facts::new(parts, *end);
                    if let Some(on) = &self.on {
                        facts = facts.on(on.clone());
                    }
                    place.child(facts)
                }
                _ => continue,
            };
            rows = rows.row(block_height(&kit, window, block), place);
        }
        div().flex_none().w_full().bg(col(PANEL)).child(rows.space(FOOT))
    }
}
