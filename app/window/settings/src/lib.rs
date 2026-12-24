//! The panels with settings: Map, Graphics, Sound and keys, Mods and Your mods.
//!
//! [`panel`] draws one from what the model says ([`RowsPanel`]) and hands every click on as an
//! [`Action`]. What a click means, which row is there and what it says is decided in `app/model`;
//! here is only how it looks. `README.md` beside this crate says how it is built.

mod choice;
mod fit;
mod foot;
mod mods;
mod picture;
mod row;
mod size;
mod slide;
mod switch;
mod words;

use std::rc::Rc;

use dlpack_kit::gpui::{AnyElement, App, Window, div, prelude::*};
use dlpack_kit::{Column, Fade, Key, Kit, PANEL, z};
use dlpack_model::view::{RowKey, RowsPanel};
use dlpack_model::{Action, Effect};

use row::Draw;

/// Where a click goes.
pub type Send = Rc<dyn Fn(Action, &mut Window, &mut App)>;

/// What a panel gives back: an element 560 px of the design wide and `height` high, from the
/// panel's top edge to the window's foot. The panel's grey is not in it.
pub struct Drawn {
    pub element: AnyElement,
    pub height: f32,
}

/// The width of the rows, and what is free beside and above them, in px of the design.
const ROW: f32 = 504.0;
const PAD: f32 = 28.0;
const TOP: f32 = 14.0;

/// The panel `view` describes.
pub fn panel(view: &RowsPanel, send: Send, window: &mut Window, cx: &mut App) -> Drawn {
    let kit = Kit::of(cx);
    let mut draw = Draw::new(send.clone(), Fade::new(1.0, PANEL), window, cx);
    let mut head = Column::new();
    let mut rows = Column::new();
    let mut slide = 0.0;
    picture::one_for_another(&view.rows, &kit, draw.window, draw.cx);
    if let Some(groups) = &view.groups {
        head = head.row(mods::BAR, mods::bar(groups, &send, &kit, draw.window));
        (rows, slide) = draw.mods(groups, &view.rows);
    } else {
        head = head.space(TOP);
        for row in &view.rows {
            if let Some((height, element)) = draw.row(row) {
                rows = rows.row(height, element);
            }
            if let Some((height, element)) = draw.picture(row) {
                rows = rows.row(height, element);
            }
        }
    }
    let (fade, cut) = (draw.fade, draw.cut);
    let foot = foot::room(&view.foot, &cut, window, cx);
    let height = head.height() + rows.height() + foot;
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
    Drawn { element, height }
}

/// Escape was pressed: shuts the open picture, if there is one, and puts the keyboard on its eye.
/// False if there is none, then Escape is free for something else. Call it before anything in the
/// window hears the key.
pub fn escape(view: &RowsPanel, send: &Send, window: &mut Window, cx: &mut App) -> bool {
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
