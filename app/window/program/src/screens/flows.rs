//! The head in every state, and the panels of an install: the finished screen, the question before something is
//! taken back or deleted, and what stands there afterwards. All of it is drawn by `dlpack-flows`.

use std::rc::Rc;

use dlpack_engine::Ask;
use dlpack_flows::{Cues, FlowPanel, IntroPanel, focus_key};
use dlpack_kit::Kit;
use dlpack_kit::gpui::{App, Window, prelude::*};
use dlpack_model::View;
use dlpack_model::action::Focus;
use dlpack_model::flow::{Block, Link, Piece};
use dlpack_text::Arrival;

use crate::screen::{Coming, Drawn, Screen, Send};

/// Whether this link stands in the text.
fn holds(pieces: &[Piece], link: Link) -> bool {
    pieces.iter().any(|piece| match piece {
        Piece::Link(l) => l.act == link,
        Piece::One(l) | Piece::Line(l) => holds(l, link),
        Piece::Chip(c) => holds(&c.pieces, link),
        _ => false,
    })
}

fn block_holds(block: &Block, link: Link) -> bool {
    match block {
        Block::Say(say) => holds(&say.body, link),
        Block::Facts { parts, .. } => parts.iter().any(|part| holds(part, link)),
        Block::Risk(row) => link == Link::Rec(row.n) && !row.plate.is_empty(),
        _ => false,
    }
}

/// The heading, the line under it, the FPS total and the big button.
#[derive(Default)]
pub struct Head {
    cues: Cues,
    /// Asked for before the view is here that has the link: whether it is the head's shows only then.
    focus: Option<Focus>,
}

impl Screen for Head {
    fn draw(&mut self, view: &View, send: &Send, window: &mut Window, cx: &mut App) -> Drawn {
        let kit = Kit::of(cx);
        let main = Rc::new(view.main.clone());
        let ours = self.focus.take().filter(|focus| match focus {
            Focus::Link(link) => holds(&main.sub, *link),
            _ => true,
        });
        if let Some(key) = ours.and_then(focus_key) {
            window.focus(&kit.focus_handle(key, cx), cx);
        }
        let send = send.clone();
        Drawn {
            height: dlpack_flows::Head::height(&kit, window, &main),
            element: dlpack_flows::Head::new(main)
                .cues(self.cues)
                .on(move |action, window, cx| send(action.clone(), window, cx))
                .into_any_element(),
        }
    }

    fn ask(&mut self, ask: &Ask, _window: &mut Window, _cx: &mut App) -> bool {
        match ask {
            Ask::Cue(cue) => self.cues.note(*cue),
            Ask::Focus(focus) => self.focus = Some(*focus),
            _ => {}
        }
        matches!(ask, Ask::Focus(Focus::Go))
    }
}

/// The introduction of the first start.
#[derive(Default)]
pub struct Intro {
    coming: Coming,
}

fn arrival(coming: Coming) -> Arrival {
    match coming {
        Coming::There => Arrival::There,
        Coming::Beside { ms, side } => Arrival::Beside { ms, side },
        Coming::Below { ms } => Arrival::Below { ms },
    }
}

impl Screen for Intro {
    fn coming(&mut self, coming: Coming) {
        self.coming = coming;
    }

    fn draw(&mut self, view: &View, send: &Send, window: &mut Window, cx: &mut App) -> Drawn {
        let kit = Kit::of(cx);
        let intro = Rc::new(view.intro.clone().expect("the open panel is the introduction"));
        let send = send.clone();
        Drawn {
            height: IntroPanel::height(&kit, window, &intro),
            element: IntroPanel::new(intro)
                .arrival(arrival(self.coming))
                .on(move |action, window, cx| send(action.clone(), window, cx))
                .into_any_element(),
        }
    }
}

/// The panels `Done`, `Ask` and `Went`.
#[derive(Default)]
pub struct Panel {
    cues: Cues,
    focus: Option<Link>,
    coming: Coming,
}

impl Screen for Panel {
    fn coming(&mut self, coming: Coming) {
        self.coming = coming;
    }

    fn draw(&mut self, view: &View, send: &Send, window: &mut Window, cx: &mut App) -> Drawn {
        let kit = Kit::of(cx);
        let panel = view.main.panel.clone().expect("the open panel has blocks");
        let focus = self.focus.take();
        let ours = focus.filter(|link| panel.blocks.iter().any(|block| block_holds(block, *link)));
        if let Some(link) = ours {
            window.focus(&kit.focus_handle(FlowPanel::focus_key(link), cx), cx);
        }
        let send = send.clone();
        Drawn {
            height: FlowPanel::height(&kit, window, &panel),
            element: FlowPanel::new(Rc::new(panel))
                .cues(self.cues)
                .arrival(arrival(self.coming))
                .on(move |action, window, cx| send(action.clone(), window, cx))
                .into_any_element(),
        }
    }

    fn ask(&mut self, ask: &Ask, _window: &mut Window, _cx: &mut App) -> bool {
        match ask {
            Ask::Cue(cue) => self.cues.note(*cue),
            Ask::Focus(Focus::Link(link)) => self.focus = Some(*link),
            _ => {}
        }
        false
    }
}
