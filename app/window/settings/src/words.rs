//! The row that is only words: a note.

use dlpack_kit::gpui::{AnyElement, ElementId, div, prelude::*};
use dlpack_kit::{MID, Type, col, spot, text, words as read};

use crate::ROW;
use crate::row::Draw;

/// What is free under a note.
const ASIDE_FOOT: f32 = 9.0;

impl Draw<'_> {
    pub fn aside(&mut self, words: &str) -> (f32, AnyElement) {
        let lines = self.kit.wrap(self.window, words, Type::NOTE, ROW);
        let colour = self.fade.ink(col(MID));
        let height = Type::NOTE.line * lines.len() as f32 + ASIDE_FOOT;
        let drawn = lines.iter().enumerate().map(|(n, line)| {
            let line = text(line.clone(), Type::NOTE, colour);
            spot(0.0, n as f32 * Type::NOTE.line, line)
        });
        let id = ElementId::Name(format!("settings-aside-{words}").into());
        let drawn = div().relative().size_full().children(drawn);
        (
            height,
            drawn.child(read(id, words.to_string())).into_any_element(),
        )
    }
}
