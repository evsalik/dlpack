//! The small plate with words that comes when the pointer rests on something.

use gpui::{AnyView, App, Context, Render, SharedString, Window, div, prelude::*};

use crate::scale::z;
use crate::text::{Type, text};
use crate::theme::{FILL, INK, WELL, col};

struct Tip {
    words: SharedString,
}

impl Render for Tip {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let mut plate = div()
            .flex()
            .flex_col()
            .px(z(8.0))
            .py(z(4.0))
            .rounded(z(6.0))
            .bg(col(WELL))
            .border(z(1.0))
            .border_color(col(FILL));
        for line in self.words.split('\n') {
            plate = plate.child(text(line.to_string(), Type::NOTE, col(INK)));
        }
        // clear of the pointer
        div().pl(z(4.0)).pt(z(14.0)).child(plate)
    }
}

/// For an element's `.tooltip(...)`: a small dark plate with these words, one line for each
/// line of `words`. It comes after the pointer has rested for half a second.
pub fn tip(words: impl Into<SharedString>) -> impl Fn(&mut Window, &mut App) -> AnyView + 'static {
    let words = words.into();
    move |_, cx| cx.new(|_| Tip { words: words.clone() }).into()
}
