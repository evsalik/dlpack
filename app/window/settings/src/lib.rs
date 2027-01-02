//! The panels with settings: Map, Graphics, Network, Sound and keys, Mods and Your mods.
//!
//! [`panel`] draws one from what the model says ([`RowsPanel`]) and hands every click on as an
//! [`Action`]. What a click means, which row is there and what it says is decided in `app/model`;
//! here is only how it looks. `README.md` beside this crate says how it is built.

mod choice;
mod fit;
mod foot;
mod mods;
mod parts;
mod picture;
mod row;
mod size;
mod switch;
mod tune;
mod words;

#[cfg(test)]
mod whole_names;

use std::rc::Rc;

use dlpack_kit::gpui::{AnyElement, App, Window, div, prelude::*};
use dlpack_kit::{Column, Fade, Key, Kit, PANEL, z};
use dlpack_model::view::{RowKey, RowsPanel};
use dlpack_model::{Action, Effect};

use row::Draw;
/// For the window's tests.
#[doc(hidden)]
pub use tune::LIGHT as DRAWER_LIGHT;

/// Where a click goes.
pub type Send = Rc<dyn Fn(Action, &mut Window, &mut App)>;

/// What a panel gives back: an element 560 px of the design wide and `height` high, from the
/// panel's top edge to the window's foot. The panel's grey is not in it.
pub struct Drawn {
    pub element: AnyElement,
    pub height: f32,
    /// What is to be seen whole, if there is something: an open picture, or the rows that are lit.
    pub peek: Option<Peek>,
}

/// A row whose picture is open or opens now, or the rows that are lit. All heights are those the panel will have
/// once the picture is open and another one that shuts for it is gone, in px of the design from the panel's top
/// edge: a window too low for the whole panel can move it to where both will be seen while the picture opens.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Peek {
    /// Which picture.
    pub key: Key,
    /// From the top of the row to the foot of the picture under it.
    pub top: f32,
    pub foot: f32,
    /// The height of the whole panel.
    pub whole: f32,
    /// How far it has opened, 0 to 1.
    pub share: f32,
}

/// The width of the rows, and what is free beside and above them, in px of the design.
const ROW: f32 = 504.0;
const PAD: f32 = 28.0;
const TOP: f32 = 14.0;

/// Where the nth thing of a panel is while the panel comes in, counted from 0 over what is shown: how far it
/// has come, 0 to 1, and how far to the right and down of its place it is, in px of the design. The window
/// knows it (`Coming::at` in the program).
pub type Arrive<'a> = &'a dyn Fn(usize) -> (f32, f32, f32);

/// The panel `view` describes.
pub fn panel(view: &RowsPanel, send: Send, window: &mut Window, cx: &mut App) -> Drawn {
    panel_coming(view, send, &|_| (1.0, 0.0, 0.0), window, cx)
}

/// The panel `view` describes, while it comes in as `at` says. The line at the foot does not come in.
pub fn panel_coming(view: &RowsPanel, send: Send, at: Arrive, window: &mut Window, cx: &mut App) -> Drawn {
    let kit = Kit::of(cx);
    let mut draw = Draw::new(send.clone(), Fade::new(1.0, PANEL), window, cx);
    let mut head = Column::new();
    let mut rows = Column::new();
    let mut slide = 0.0;
    picture::one_for_another(&view.rows, &kit, draw.window, draw.cx);
    tune::one_for_another(&view.rows, &kit, draw.window, draw.cx);
    let bar = match (&view.groups, &view.parts) {
        (Some(groups), _) => Some(mods::bar(groups, &send, &kit, draw.window)),
        (None, Some(parts)) => Some(parts::bar(parts, &send)),
        (None, None) => None,
    };
    if let Some(bar) = bar {
        // the thin line of tabs is the first thing of the panel; nothing in it lies on something else, so
        // GPUI's own opacity fades it as one
        let (share, right, down) = at(0);
        let bar = div().size_full().opacity(share).child(bar);
        head = head.row(
            mods::BAR,
            row::beside(bar.into_any_element(), right, down, mods::BAR),
        );
    }
    if let Some(groups) = &view.groups {
        (rows, slide) = draw.mods(groups, &view.rows, at);
    } else if let Some(parts) = &view.parts {
        (rows, slide) = draw.part(parts, &view.rows, at);
    } else {
        head = head.space(TOP);
        let mut nth = 0;
        for row in &view.rows {
            let (share, right, down) = at(nth);
            let whole = draw.fade;
            draw.fade.share *= share;
            let drawn = draw.row(row);
            draw.fade = whole;
            if let Some((height, element)) = drawn {
                nth += 1;
                draw.ended(height, row.lit);
                rows = rows.row(height, row::beside(element, right, down, height));
            }
            if let Some((height, element)) = draw.picture(row) {
                rows = rows.row(height, element);
            }
        }
    }
    let (fade, cut, ends) = (draw.fade, draw.cut, draw.ends);
    let foot = foot::room(&view.foot, &cut, window, cx);
    let height = head.height() + rows.height() + foot;
    let peek = ends.peek(head.height(), foot);
    let within = |left: f32| div().absolute().left(z(left)).top(z(0.0)).w(z(ROW));
    let all = Column::new()
        .row(head.height(), head)
        .row(rows.height(), within(PAD + slide).child(rows))
        .row(foot, within(PAD).child(foot::line(&view.foot, foot).fade(fade)));
    let element = div()
        .id("settings")
        .relative()
        .flex_none()
        .w(z(ROW + 2.0 * PAD))
        .h(z(height))
        .on_hover(move |on: &bool, window, _| {
            if !*on {
                // beside the rows the foot line says what the marks mean
                kit.clear_hint();
                window.refresh();
            }
        })
        .child(all)
        .into_any_element();
    Drawn {
        element,
        height,
        peek,
    }
}

/// Escape was pressed: shuts the open picture, if there is one, and puts the keyboard on its eye.
/// False if there is none, then Escape is free for something else. Call it before anything in the
/// window hears the key.
pub fn escape(view: &RowsPanel, send: &Send, window: &mut Window, cx: &mut App) -> bool {
    // a name box drops what was typed
    if view.rows.iter().any(|row| row.rename == Some(true)) {
        send(Action::RenameLeft, window, cx);
        return true;
    }
    picture::escape(&view.rows, send, window, cx)
}

/// Puts the keyboard where the model asks for it: on the choices of a row, or into the box for the
/// width. Call it after the click that asked and before the next picture; true if it was one of
/// these two.
pub fn focus(effect: &Effect, window: &mut Window, cx: &mut App) -> bool {
    let kit = Kit::of(cx);
    let id = match effect {
        Effect::FocusRow(row) => choice::plates_id(&RowKey::Setting(row.clone())),
        // who goes over the choices by arrow keys stays on them
        Effect::FocusSize if kit.keys() => return true,
        Effect::FocusSize => size::width_id(&RowKey::Setting("res".into())),
        _ => return false,
    };
    kit.focus_handle(Key::new(&id), cx).focus(window, cx);
    true
}
