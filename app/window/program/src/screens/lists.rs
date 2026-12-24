//! The panels of text: the Full list, the changes from recommended, a pasted setup, What's new, the news after an
//! update and the versions. They are drawn by `dlpack-lists`; this file hands them the view and the desk's asks.

use std::cell::RefCell;
use std::rc::Rc;

use dlpack_engine::Ask;
use dlpack_kit::gpui::{App, Window, div, prelude::*};
use dlpack_kit::{Key, Kit};
use dlpack_lists::ListPanel;
use dlpack_model::action::{Cue, Focus};
use dlpack_model::flow::{Act, Link};
use dlpack_model::{Action, View};
use dlpack_text::{Arrival, holds_link, link_id};

use crate::screen::{Coming, Drawn, Screen, Send};

/// One for all of its panels: clone it for each line in `screens.rs`.
#[derive(Clone, Default)]
pub struct Lists(Rc<RefCell<Asked>>);

#[derive(Default)]
struct Asked {
    /// Changes whenever a link took another's place.
    swapped: u64,
    /// The link that is to get the focus, if it stands in the panel of the next picture.
    focus: Option<Link>,
    /// How the panel comes in at the next picture.
    coming: Coming,
}

impl Screen for Lists {
    fn coming(&mut self, coming: Coming) {
        self.0.borrow_mut().coming = coming;
    }

    fn draw(&mut self, view: &View, send: &Send, window: &mut Window, cx: &mut App) -> Drawn {
        let kit = Kit::of(cx);
        let main = &view.main;
        let Some(panel) = &main.panel else {
            return Drawn {
                height: 0.0,
                element: div().into_any_element(),
            };
        };
        let mut asked = self.0.borrow_mut();
        if let Some(link) = asked.focus.take()
            && holds_link(&panel.blocks, link)
        {
            kit.focus_handle(Key::new(&link_id(link)), cx).focus(window, cx);
        }
        let send = send.clone();
        let element = ListPanel::new(panel, &main.hint)
            .swapped(kit.since_change(Key::from("lists-swapped"), asked.swapped))
            .arrival(match asked.coming {
                Coming::There => Arrival::There,
                Coming::Beside { ms, side } => Arrival::Beside { ms, side },
                Coming::Below { ms } => Arrival::Below { ms },
            })
            .on_link(move |link, window, cx| send(Action::Flow(Act::Link(*link)), window, cx));
        Drawn {
            height: ListPanel::height(&kit, window, panel),
            element: element.into_any_element(),
        }
    }

    fn ask(&mut self, ask: &Ask, window: &mut Window, _cx: &mut App) -> bool {
        match ask {
            Ask::Cue(Cue::Swapped) => {
                self.0.borrow_mut().swapped += 1;
                true
            }
            Ask::Focus(Focus::Link(link)) => {
                self.0.borrow_mut().focus = Some(*link);
                // it may stand in another screen: then it is not kept for a later picture
                let asked = self.0.clone();
                window.on_next_frame(move |_, _| asked.borrow_mut().focus = None);
                false
            }
            _ => false,
        }
    }
}
