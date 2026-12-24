//! The panels of text: what an install puts into the game, the changes from recommended, a pasted setup, what's
//! new, the news after an update, and the versions.
//!
//! The model writes them ([`TextPanel`]); here they are drawn and answer the pointer. Nothing is decided here.

mod paste;

use std::rc::Rc;

use dlpack_kit::{Column, Kit, PANEL, Type, col, spot, text, words};
use dlpack_model::flow::{Link, TextPanel};
use dlpack_model::view::Panel;
use dlpack_text::{Arrival, TextBlocks};
use gpui::{App, IntoElement, RenderOnce, Window, div, prelude::*};

/// The room above the first block and beside all of them.
const TOP: f32 = 14.0;
const SIDE: f32 = 28.0;

pub use paste::{PasteAnywhere, clipboard_text};

type OnLink = Rc<dyn Fn(&Link, &mut Window, &mut App)>;

/// One of the panels of text, from the line under the tabs to the window's foot. It takes its parent's width and
/// is [`ListPanel::height`] high.
#[derive(IntoElement)]
pub struct ListPanel {
    panel: TextPanel,
    hint: String,
    arrival: Arrival,
    swapped: Option<f64>,
    on_link: Option<OnLink>,
}

impl ListPanel {
    /// `hint`: what `MainView::hint` says, the line under the panel.
    pub fn new(panel: &TextPanel, hint: &str) -> Self {
        ListPanel {
            panel: panel.clone(),
            hint: hint.to_string(),
            arrival: Arrival::There,
            swapped: None,
            on_link: None,
        }
    }

    /// Where its coming in stands.
    pub fn arrival(mut self, arrival: Arrival) -> Self {
        self.arrival = arrival;
        self
    }

    /// Milliseconds since the window was told `Cue::Swapped`, from `Kit::since_change` with a count of them.
    pub fn swapped(mut self, ms: Option<f64>) -> Self {
        self.swapped = ms;
        self
    }

    /// What a press on a link does: send `Action::Flow(Act::Link(link))`.
    pub fn on_link(mut self, f: impl Fn(&Link, &mut Window, &mut App) + 'static) -> Self {
        self.on_link = Some(Rc::new(f));
        self
    }

    /// Its height in px of the design, for the height of the window.
    pub fn height(kit: &Kit, window: &Window, panel: &TextPanel) -> f32 {
        TOP + TextBlocks::height(kit, window, &panel.blocks) + foot(panel.panel)
    }
}

/// The room under the last block. Only the news after an update has a line there.
fn foot(panel: Panel) -> f32 {
    if panel == Panel::News { 32.0 } else { 16.0 }
}

impl RenderOnce for ListPanel {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let kit = Kit::of(cx);
        let high = TextBlocks::height(&kit, window, &self.panel.blocks);
        let mut blocks = TextBlocks::new(&self.panel.blocks)
            .arrival(self.arrival)
            .swapped(self.swapped);
        if let Some(f) = self.on_link {
            blocks = blocks.on_link(move |link, window, cx| f(link, window, cx));
        }
        let hint = text(self.hint.clone(), Type::NOTE, col(dlpack_kit::MID))
            .relative()
            .child(words("list-hint", self.hint).told());
        let hint = spot(SIDE, 2.0, hint);
        div().flex_none().w_full().bg(col(PANEL)).child(
            Column::new()
                .space(TOP)
                .row(high, spot(SIDE, 0.0, blocks))
                .row(foot(self.panel.panel), hint),
        )
    }
}
