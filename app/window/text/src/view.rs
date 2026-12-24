//! Drawing the blocks.

use std::rc::Rc;

use dlpack_kit::{Fade, GOLD, INK, Key, Kit, MID, PANEL, Type, col, mix, text, z};
use dlpack_model::flow::{Block, Link};
use gpui::{App, ElementId, IntoElement, RenderOnce, Rgba, Window, div, prelude::*};

use crate::answer::answered;
use crate::layout::BODY_LEFT;
use crate::log::{LEFT, follow, log_list};
use crate::{Arrival, Ink, Laid, Measure, Swapped, WIDTH, lay_out};

/// Measures on the screen the window is on.
struct OnScreen<'a>(&'a Kit, &'a Window);

impl Measure for OnScreen<'_> {
    fn width(&self, words: &str, ty: Type) -> f32 {
        self.0.width(self.1, words, ty)
    }
}

type OnLink = Rc<dyn Fn(&Link, &mut Window, &mut App)>;

/// The id of the link that does `act`, for setting the keyboard focus on it:
/// `kit.focus_handle(Key::new(&link_id(act)), cx)`.
pub fn link_id(act: Link) -> ElementId {
    ElementId::from(("text-link", act as usize))
}

/// The blocks of a panel under one another, [`WIDTH`] wide and [`TextBlocks::height`] high.
#[derive(IntoElement)]
pub struct TextBlocks {
    blocks: Vec<Block>,
    arrival: Arrival,
    swapped: Swapped,
    on_link: Option<OnLink>,
}

impl TextBlocks {
    pub fn new(blocks: &[Block]) -> Self {
        TextBlocks {
            blocks: blocks.to_vec(),
            arrival: Arrival::There,
            swapped: Swapped::default(),
            on_link: None,
        }
    }

    /// Where the panel's coming in stands.
    pub fn arrival(mut self, arrival: Arrival) -> Self {
        self.arrival = arrival;
        self
    }

    /// Milliseconds since the window was told `Cue::Swapped`: the link got other words and rises to its place.
    pub fn swapped(mut self, ms: Option<f64>) -> Self {
        self.swapped = Swapped(ms);
        self
    }

    /// What a press on a link does: send `Action::Flow(Act::Link(link))`.
    pub fn on_link(mut self, f: impl Fn(&Link, &mut Window, &mut App) + 'static) -> Self {
        self.on_link = Some(Rc::new(f));
        self
    }

    /// How high the blocks are, in px of the design.
    pub fn height(kit: &Kit, window: &Window, blocks: &[Block]) -> f32 {
        lay_out(&OnScreen(kit, window), blocks).height
    }
}

pub(crate) fn colour(ink: Ink) -> Rgba {
    col(match ink {
        Ink::Ink => INK,
        Ink::Mid | Ink::Past => MID,
        Ink::Gold => GOLD,
    })
}

impl RenderOnce for TextBlocks {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let kit = Kit::of(cx);
        let Laid {
            height,
            runs,
            links,
            log,
            ..
        } = lay_out(&OnScreen(&kit, window), &self.blocks);
        let mut page = div().relative().flex_none().w(z(WIDTH)).h(z(height));
        if self.blocks.iter().any(|b| matches!(b, Block::Log { .. })) {
            let state = follow(log.as_ref(), window, cx);
            if let Some(log) = log {
                let (share, right, down) = self.arrival.at(log.block);
                let place = div().absolute().left(z(right - LEFT)).top(z(log.top + down));
                page = page.child(place.child(log_list(log, Fade::new(share, PANEL), state, window, cx)));
            }
        }
        // the link that took another's place, and the list it stands in
        let swap = runs.iter().find_map(|r| {
            let act = links[r.style.link?].act;
            Swapped::link(act).then_some((act, r.block))
        });
        let answered: Vec<f32> = self
            .blocks
            .iter()
            .enumerate()
            .map(|(n, block)| answered(&kit, n, block))
            .collect();
        for run in runs {
            let (mut share, right, mut down) = self.arrival.at(run.block);
            let mut ink = colour(run.style.ink);
            if let Some((act, block)) = swap
                && run.block == block
            {
                if run.style.link.is_some_and(|n| links[n].act == act) {
                    let (up, under) = self.swapped.rise();
                    share *= up;
                    down += under;
                } else if let Some((from, way)) = self.swapped.value(act, run.style.ink) {
                    ink = mix(colour(from), ink, way);
                }
            }
            if run.x >= BODY_LEFT {
                share *= answered[run.block];
            }
            let fade = Fade::new(share, PANEL);
            let place = div().absolute().left(z(run.x + right)).top(z(run.y + down));
            page = page.child(match run.style.link {
                None => place.child(text(run.words, run.style.ty, fade.ink(ink))),
                Some(n) => {
                    let act = links[n].act;
                    let mut link = dlpack_kit::Link::new(link_id(act), run.words)
                        .ty(run.style.ty)
                        .fade(fade);
                    if run.style.ink == Ink::Ink {
                        link = link.lit(true);
                        // its line lights up with the pointer on it, as under a grey link
                        if !kit.hovered(Key::new(&link_id(act))) {
                            link = link.quiet_line();
                        }
                    }
                    if let Some(f) = self.on_link.clone() {
                        link = link.on_click(move |_, window, cx| f(&act, window, cx));
                    }
                    place.child(link)
                }
            });
        }
        page
    }
}
