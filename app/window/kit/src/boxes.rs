//! Where every line of text and every part that answers the pointer was drawn, for a test that walks the screens
//! and looks for words that are cut, overlap or are hard to read, and for one that clicks everywhere. Off unless
//! [`watch_text`] was called: a player's window has nothing of it.

use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};

use gpui::{App, Bounds, Div, Pixels, SharedString, Stateful, Styled, TextAlign, Window, canvas, prelude::*};
use serde::Serialize;

use crate::state::{Key, Kit};

static WATCHED: AtomicBool = AtomicBool::new(false);

/// From now on every picture notes its text.
pub fn watch_text() {
    WATCHED.store(true, Ordering::Relaxed);
}

/// One piece of text of the last picture. Places are in the window, in GPUI's px.
#[derive(Clone, Debug, Serialize)]
pub struct TextBox {
    pub words: String,
    /// The room the layout gave it: left, top, width, height.
    pub room: [f32; 4],
    /// What the words take, placed in the room as they are aligned: left, top, width, height.
    pub ink: [f32; 4],
    /// Outside of this nothing is drawn: left, top, width, height.
    pub clip: [f32; 4],
    pub size: f32,
    /// Red, green, blue, alpha, 0 to 1.
    pub colour: [f32; 4],
    /// True where the words may go on in further lines.
    pub wraps: bool,
}

/// One part of the last picture that answers the pointer.
#[derive(Clone, Debug, Serialize)]
pub struct Spot {
    /// The id the screen gave it.
    pub name: String,
    /// Left, top, width, height.
    pub room: [f32; 4],
    /// Outside of this it is neither drawn nor pressed.
    pub clip: [f32; 4],
}

thread_local! {
    /// The ids behind the keys: a key by itself says nothing to a reader.
    static NAMES: RefCell<HashMap<Key, String>> = RefCell::default();
}

/// Remembers what `key` stands for, if anything is watched.
pub(crate) fn name_key(key: Key, name: impl FnOnce() -> String) {
    if WATCHED.load(Ordering::Relaxed) && !NAMES.with_borrow(|names| names.contains_key(&key)) {
        // made first: it may ask for the name of another key
        let name = name();
        NAMES.with_borrow_mut(|names| names.insert(key, name));
    }
}

pub(crate) fn name_of(key: Key) -> String {
    NAMES.with_borrow(|names| names.get(&key).cloned().unwrap_or_default())
}

/// Notes where `element` is drawn, if anything is watched.
pub(crate) fn spotted(element: Stateful<Div>, key: Key) -> Stateful<Div> {
    if !WATCHED.load(Ordering::Relaxed) {
        return element;
    }
    element.child(
        canvas(
            move |room, window, cx| {
                Kit::of(cx).note_spot(Spot {
                    name: name_of(key),
                    room: four(room),
                    clip: four(window.content_mask().bounds),
                });
            },
            |_, _, _, _| {},
        )
        .absolute()
        .top_0()
        .left_0()
        .size_full(),
    )
}

fn four(b: Bounds<Pixels>) -> [f32; 4] {
    [
        b.origin.x.into(),
        b.origin.y.into(),
        b.size.width.into(),
        b.size.height.into(),
    ]
}

/// Notes `words`, which stand in `element`, if text is watched. The element must give its text style to what
/// is in it, as a `Div` does.
pub(crate) fn noted(element: Div, words: &SharedString, wraps: bool) -> Div {
    if !WATCHED.load(Ordering::Relaxed) {
        return element;
    }
    let words = words.clone();
    element.child(
        canvas(
            move |room, window, cx| note(words, wraps, room, window, cx),
            |_, _, _, _| {},
        )
        .absolute()
        .top_0()
        .left_0()
        .size_full(),
    )
}

fn note(words: SharedString, wraps: bool, room: Bounds<Pixels>, window: &mut Window, cx: &mut App) {
    if words.is_empty() {
        return;
    }
    let style = window.text_style();
    let rem = window.rem_size();
    let size = style.font_size.to_pixels(rem);
    let line = style.line_height.to_pixels(size.into(), rem);
    let run = style.to_run(words.len());
    let wrap = wraps.then_some(room.size.width);
    let Ok(lines) = window
        .text_system()
        .shape_text(words.clone(), size, &[run], wrap, None)
    else {
        return;
    };
    let (mut wide, mut tall) = (0.0f32, 0.0f32);
    for shaped in &lines {
        let taken = shaped.size(line);
        wide = wide.max(taken.width.into());
        tall += f32::from(taken.height);
    }
    let [left, top, room_wide, room_tall] = four(room);
    let shift = match style.text_align {
        TextAlign::Left => 0.0,
        TextAlign::Center => (room_wide - wide) / 2.0,
        TextAlign::Right => room_wide - wide,
    };
    let colour = style.color.to_rgb();
    Kit::of(cx).note_text(TextBox {
        words: words.to_string(),
        room: [left, top, room_wide, room_tall],
        ink: [left + shift, top, wide, tall],
        clip: four(window.content_mask().bounds),
        size: size.into(),
        colour: [colour.r, colour.g, colour.b, colour.a],
        wraps,
    });
}
