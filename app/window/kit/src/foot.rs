//! The foot line under the rows, and the marks it explains.

use gpui::{App, Div, IntoElement, RenderOnce, SharedString, Window, div, prelude::*};

use crate::paint::painted;
use crate::reader::words;
use crate::scale::{Place, screen, spot, z, zoom};
use crate::state::Kit;
use crate::text::{Type, text};
use crate::theme::{ACCENT_INK, Fade, GREY, MID, col};

/// The small signs on choices and sliders that the foot line explains.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mark {
    /// The line in the accent along the foot of the recommended choice.
    Bar,
    /// The dot in the accent at the recommended place of a slider.
    Dot,
    /// The outline around the choice that is in the game now.
    Box,
    /// The ring at the place of a slider that is in the game now.
    Ball,
}

impl Mark {
    /// Width and height in px of the design.
    pub fn size(self) -> (f32, f32) {
        match self {
            Mark::Bar => (16.0, 2.0),
            Mark::Dot => (8.0, 8.0),
            Mark::Box => (16.0, 12.0),
            Mark::Ball => (12.0, 12.0),
        }
    }
}

/// The mark as an element of its own size, for a key of the marks or beside a word.
pub fn mark(mark: Mark, fade: Fade) -> Div {
    let (w, h) = mark.size();
    let accent = fade.solid(col(ACCENT_INK));
    let grey = fade.ink(col(GREY));
    div()
        .relative()
        .flex_none()
        .w(z(w))
        .h(z(h))
        .child(painted(move |b| match mark {
            Mark::Bar => b.rounded(0.0, 0.0, w, h, 1.0, accent),
            Mark::Dot => b.rounded(0.0, 0.0, w, h, 4.0, accent),
            Mark::Box => b.outline([0.0, 0.0, w, h], 4.0, 1.0, grey),
            Mark::Ball => b.outline([0.0, 0.0, w, h], 6.0, 1.0, grey),
        }))
}

/// How far under the top of the foot line a mark `h` high begins, in px of the design, at `scale` (the
/// display's scaling times the zoom). It hangs on the baseline of the words, as on the page, and that is a
/// whole pixel of the screen: at 150 % the mark stands a pixel lower than by the design's own sizes.
fn mark_top(h: f32, scale: f32) -> f32 {
    2.0 + Type::NOTE.baseline_on_screen(scale) / scale - 4.42 - h / 2.0
}

/// The line under the rows of a panel. It says what the thing under the pointer or the focus
/// does ([`Kit::hint`]); with nothing pointed at it is the key of the marks that are on screen.
///
/// Its height never changes while the pointer moves: give it the room of the longest text it
/// can get, from [`FootLine::room`].
#[derive(IntoElement)]
pub struct FootLine {
    width: f32,
    room: f32,
    key: Vec<(Vec<Mark>, SharedString)>,
    fade: Fade,
}

impl FootLine {
    pub fn new(room: f32) -> Self {
        Self {
            width: 504.0,
            room,
            key: Vec::new(),
            fade: Fade::none(),
        }
    }
    pub fn width(mut self, width: f32) -> Self {
        self.width = width;
        self
    }
    /// One entry of the key: `.key(Mark::Bar, "Recommended")`. Only for marks that show.
    pub fn key(self, mark: Mark, words: impl Into<SharedString>) -> Self {
        self.keys([mark], words)
    }
    /// Several marks that mean the same, before one word: a line under a choice and a dot on a
    /// slider are both "Recommended".
    pub fn keys(mut self, marks: impl IntoIterator<Item = Mark>, words: impl Into<SharedString>) -> Self {
        self.key.push((marks.into_iter().collect(), words.into()));
        self
    }
    pub fn fade(mut self, fade: Fade) -> Self {
        self.fade = fade;
        self
    }

    /// The height a foot line needs so that the longest of `texts` fits at `width`: its lines
    /// (one at least) and 14 px of space.
    pub fn room<'a>(kit: &Kit, window: &Window, texts: impl IntoIterator<Item = &'a str>, width: f32) -> f32 {
        let lines = texts
            .into_iter()
            .map(|t| kit.wrap(window, t, Type::NOTE, width).len())
            .max()
            .unwrap_or(1);
        Type::NOTE.line * lines.max(1) as f32 + 14.0
    }
}

impl RenderOnce for FootLine {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let kit = Kit::of(cx);
        let fade = self.fade;
        let colour = fade.ink(col(MID));
        let mut foot = div().relative().flex_none().w(z(self.width)).h(z(self.room));
        if let Some(hint) = kit.hint() {
            // at once, without a fade: it follows the pointer
            let lines = kit.wrap(window, &hint, Type::NOTE, self.width);
            let lines = lines.iter().enumerate().map(|(n, line)| {
                let top = 2.0 + n as f32 * Type::NOTE.line;
                spot(0.0, top, text(line.clone(), Type::NOTE, colour))
            });
            // read out as it changes, as on the page
            return foot
                .children(lines)
                .child(words("foot-line", hint.clone()).told());
        }
        let mut x = 0.0;
        for (marks, meant) in self.key {
            for m in marks {
                let (w, h) = m.size();
                let top = mark_top(h, zoom() * screen());
                foot = foot.child(mark(m, fade).absolute().left(z(x)).at(top));
                x += w + 8.0;
            }
            foot = foot.child(
                text(meant.clone(), Type::NOTE, colour)
                    .absolute()
                    .left(z(x))
                    .at(2.0),
            );
            x += kit.width(window, &meant, Type::NOTE) + 18.0;
        }
        foot
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // The page measured in Chrome: how many pixels of the screen under the line's top the bar began.
    #[test]
    fn a_mark_begins_where_the_page_had_it() {
        let page = [
            (1.0, 9.58),
            (1.25, 11.72),
            (1.5, 14.87),
            (1.75, 17.02),
            (1.875, 17.59),
            (2.0, 20.16),
            (2.5, 24.45),
        ];
        for (scale, top) in page {
            let ours = mark_top(Mark::Bar.size().1, scale) * scale;
            assert!((ours - top).abs() < 0.02, "at {scale}: {ours}");
        }
    }
}
