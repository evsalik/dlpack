//! Why a typed number was not taken.

use dlpack_kit::gpui::{AnyElement, SharedString, div, prelude::*};
use dlpack_kit::motion::{WORD_MS, arrived};
use dlpack_kit::{Fade, INK, Key, Type, col, text, z};

use crate::row::Draw;

impl Draw<'_> {
    /// "480 to 16384 only", with its width. It comes in from the left when a number was refused.
    /// Ask for it in every picture, also without words.
    pub fn refusal(&mut self, key: Key, words: Option<&str>) -> Option<(AnyElement, f32)> {
        let since = self.kit.since_change(key, words.is_some() as u64);
        let words: SharedString = words?.to_string().into();
        let come = since.map_or(1.0, |ms| arrived(ms, 0.0, WORD_MS)) as f32;
        let fade = Fade {
            share: self.fade.share * come,
            ..self.fade
        };
        let width = self.kit.width(self.window, &words, Type::SMALL);
        let left = (1.0 - come) * -4.0;
        let words = text(words, Type::SMALL, fade.ink(col(INK)));
        let place = div()
            .relative()
            .w(z(width))
            .h(z(Type::SMALL.line))
            .child(words.absolute().left(z(left)).top(z(0.0)));
        Some((place.into_any_element(), width))
    }
}
