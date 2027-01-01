//! Drawing the blocks.

use std::rc::Rc;

use dlpack_kit::{
    ACCENT_INK, Fade, INK, Key, Kit, MID, PANEL, PRESSED, Place, Placed, Reader, Switch, Touch, Type,
    WARNING, around, col, dots, mix, ring, spot, stop, tall, text, z,
};
use dlpack_model::flow::{Block, Link};
use gpui::{App, Div, ElementId, IntoElement, RenderOnce, Rgba, Role, Toggled, Window, div, prelude::*};

use crate::answer::answered;
use crate::layout::BODY_LEFT;
use crate::log::{LEFT, follow, log_list, scrolled};
use crate::marks::{self, answers, marked, seen};
use crate::only::switching;
use crate::read::read;
use crate::run::Run;
use crate::{Arrival, Ink, LIST, Laid, Measure, Swapped, SwitchAt, WIDTH, kit_look, lay_out};

/// Measures on the screen the window is on.
pub(crate) struct OnScreen<'a>(pub &'a Kit, pub &'a Window);

impl Measure for OnScreen<'_> {
    fn width(&self, words: &str, ty: Type) -> f32 {
        self.0.width(self.1, words, ty)
    }
}

type OnLink = Rc<dyn Fn(&Link, &mut Window, &mut App)>;

/// The id of the link that does `act`, for setting the keyboard focus on it:
/// `kit.focus_handle(Key::new(&link_id(act)), cx)`.
pub fn link_id(act: Link) -> ElementId {
    ElementId::Name(format!("text-link {act:?}").into())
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
        Ink::Accent => ACCENT_INK,
        Ink::Warning => WARNING,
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
            switch,
            blocks: tops,
        } = lay_out(&OnScreen(&kit, window), &self.blocks);
        let list = self
            .blocks
            .iter()
            .any(|b| matches!(b, Block::Log { .. }))
            .then(|| follow(log.as_ref(), window, cx));
        let at = list
            .as_ref()
            .zip(log.as_ref())
            .map_or(0.0, |(s, log)| scrolled(s, log, cx));
        let seen = Rc::new(seen(&runs, log.as_ref(), at));
        let marks = marks::state(&seen, window, cx);
        let mut marked = marked(&marks, &seen, &kit, window, cx);
        // the list's words stand between those above it and those below it
        let above = log
            .as_ref()
            .map_or(0, |log| runs.partition_point(|r| r.block < log.block));
        let in_list: Vec<_> = marked
            .drain(above..above + log.as_ref().map_or(0, |l| l.runs.len()))
            .collect();

        let mut page = div().relative().flex_none().w(z(WIDTH)).h(z(height));
        if let Some((state, log)) = list.zip(log) {
            let (share, right, down) = self.arrival.at(log.block);
            let top = log.top + down;
            let fade = Fade::new(share, PANEL);
            page = page.child(spot(
                right - LEFT,
                top,
                log_list(log, &in_list, fade, state, window, cx),
            ));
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
        let (glide, come) = switching(&kit, &self.blocks, &tops);
        // drawn before the words: Tab comes to it before the links under it
        if let Some(at) = switch {
            let (share, right, down) = self.arrival.at(at.block);
            let fade = Fade::new(share, PANEL);
            let button = mine_switch(&at, fade, self.on_link.clone(), window, cx);
            page = page.child(spot(at.label_x + right, at.y + down, button));
        }
        let tops: Vec<f32> = runs
            .iter()
            .filter(|r| r.style.link.is_some())
            .map(|r| r.y)
            .collect();
        let mut read = read(&runs).into_iter().peekable();
        for (n, (run, mark)) in runs.into_iter().zip(marked).enumerate() {
            let (mut share, right, mut down) = self.arrival.at(run.block);
            if let Some(piece) = read.next_if(|piece| piece.first == n) {
                page = page.child(piece.place("text-read", right, down + glide[run.block]));
            }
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
            down += glide[run.block];
            if run.x >= BODY_LEFT {
                share *= answered[run.block] * come;
            } else if run.style.link.is_some() {
                // "Take me there" comes with the values; the labels stay
                share *= come;
            }
            let fade = Fade::new(share, PANEL);
            let (x, y) = (run.x + right, run.y + down);
            page = page.child(match run.style.link {
                None => words_at(&run, (x, y), mark, fade.ink(ink)),
                Some(n) => {
                    let act = links[n].act;
                    let at = &links[n];
                    let mut link = dlpack_kit::Link::new(link_id(act), run.words)
                        .look(kit_look(at.look))
                        .ty(run.style.ty)
                        .among(run.y, &tops)
                        .opens(at.expanded)
                        .lit(run.style.ink == Ink::Ink)
                        .fade(fade);
                    if let Some(f) = self.on_link.clone() {
                        link = link.on_click(move |_, window, cx| f(&act, window, cx));
                    }
                    div().absolute().left(z(x)).child(link).at(y)
                }
            });
        }
        answers(page, marks, seen, cx)
    }
}

/// How far around it "Only my changes" is pressed.
const OVER_SWITCH: f32 = 8.0;

/// "Only my changes" with its switch: one button from the words' first letter to the switch's end.
fn mine_switch(at: &SwitchAt, fade: Fade, on_link: Option<OnLink>, window: &mut Window, cx: &mut App) -> Div {
    let kit = Kit::of(cx);
    let id = link_id(Link::Only);
    let key = Key::new(&id);
    let focus = stop(key, window, cx);
    let width = at.x + Switch::WIDTH - at.label_x;
    // pressed a little around its line, as a row is
    let reach = around(OVER_SWITCH);
    let button = div()
        .id(id)
        .role(Role::Switch)
        .aria_label(at.label.clone())
        .aria_toggled(Toggled::from(at.on))
        .absolute()
        .left(-dots(reach))
        .top(-dots(reach))
        .w(z(width) + dots(2.0 * reach))
        .h(z(LIST.line) + dots(2.0 * reach));
    let mut drawn = div()
        .relative()
        .flex_none()
        .w(z(width))
        .h(z(LIST.line))
        .child(
            text(at.label.clone(), LIST, fade.ink(col(INK)))
                .absolute()
                .left(z(0.0))
                .at(0.0),
        )
        .child(
            div()
                .absolute()
                .left(z(at.x - at.label_x))
                .child(Switch::new(key).on(at.on).held(kit.pressed(key)).fade(fade))
                .at(0.0),
        );
    if focus.ring {
        drawn = drawn.child(
            div()
                .absolute()
                .left(z(0.0))
                .top(z(0.0))
                .w(z(width))
                .h(z(LIST.line))
                .child(ring(6.0, 3.0)),
        );
    }
    let by_reader = on_link.clone();
    let button = button
        .track_focus(&focus.handle)
        .reached(&focus.handle)
        .pressed_by_reader(move |window, cx| {
            if let Some(f) = &by_reader {
                f(&Link::Only, window, cx);
            }
        })
        .cursor_pointer()
        .touch(key, cx)
        .on_click(move |_, window, cx| {
            if let Some(f) = &on_link {
                f(&Link::Only, window, cx);
            }
        });
    drawn.child(button)
}

/// Words at their place, with what is marked of them behind them.
pub(crate) fn words_at(run: &Run, (x, y): (f32, f32), mark: Option<(f32, f32)>, ink: Rgba) -> Placed {
    let mut place = div().left(z(x));
    if run.style.selectable {
        place = place.cursor_text();
    }
    if let Some((left, width)) = mark {
        let behind = div().left(z(left));
        place = place.child(
            behind
                .w(z(width))
                .h(tall(run.style.ty.line))
                .bg(col(PRESSED))
                .at(0.0),
        );
    }
    place.child(text(run.words.clone(), run.style.ty, ink)).at(y)
}
