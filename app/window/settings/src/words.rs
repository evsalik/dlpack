//! The rows that are only words.

use dlpack_kit::gpui::{AnyElement, div, prelude::*};
use dlpack_kit::{MID, Type, col, text};

use crate::ROW;
use crate::row::Draw;

/// What is free under a note.
const ASIDE_FOOT: f32 = 9.0;

impl Draw<'_> {
    pub fn aside(&mut self, words: &str) -> (f32, AnyElement) {
        let lines = self.kit.wrap(self.window, words, Type::NOTE, ROW);
        let colour = self.fade.ink(col(MID));
        let height = Type::NOTE.line * lines.len() as f32 + ASIDE_FOOT;
        let words = lines.iter().fold(div().flex().flex_col(), |all, line| {
            all.child(text(line.clone(), Type::NOTE, colour))
        });
        (height, words.into_any_element())
    }
}
