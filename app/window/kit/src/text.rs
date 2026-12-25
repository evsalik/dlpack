//! The window's text styles. One typeface, Archivo, in fixed files per weight and width.

use std::borrow::Cow;

use gpui::{App, Div, FontFeatureTag, FontFeatures, Pixels, Rgba, SharedString, div, prelude::*};

use crate::boxes::noted;
use crate::scale::{screen, z, zoom};

/// The families of the files in `fonts/`. A weight is a family of its own here.
pub const ARCHIVO_400: &str = "Archivo 400";
pub const ARCHIVO_500: &str = "Archivo 500";
pub const ARCHIVO_600: &str = "Archivo 600";
pub const ARCHIVO_650: &str = "Archivo 650";
pub const ARCHIVO_650_NARROW: &str = "Archivo 650 Figures";

/// One of the window's text styles: family, size and line height in px of the design.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Type {
    pub family: &'static str,
    pub size: f32,
    pub line: f32,
    /// Figures of one width, so that a number does not shake while it changes.
    pub even_figures: bool,
}

impl Type {
    const fn new(family: &'static str, size: f32, line: f32) -> Self {
        Self {
            family,
            size,
            line,
            even_figures: false,
        }
    }

    /// The same style with figures of one width.
    pub const fn even(mut self) -> Self {
        self.even_figures = true;
        self
    }

    /// How far below the top of its line the baseline is, in px of the design: the page's own
    /// rule, with the font's ascent of 0.878 and descent of 0.210 of its size.
    pub fn baseline(&self) -> f32 {
        let ascent = (0.878 * self.size).round();
        let descent = (0.210 * self.size).round();
        ((self.line - (ascent + descent)) / 2.0).floor() + ascent
    }

    /// The baseline under the top of the line in the screen's own pixels, at `scale` (the display's
    /// scaling times the zoom), as the 1.3.x page had it: Chrome rounds the font's ascent and descent at
    /// the size the letters have on the screen. At 1 it is [`Type::baseline`].
    pub fn baseline_on_screen(&self, scale: f32) -> f32 {
        let ascent = (0.878 * self.size * scale).round();
        let descent = (0.210 * self.size * scale).round();
        ((self.line * scale - (ascent + descent)) / 2.0).floor() + ascent
    }

    /// How tall the page's line gets when words of `inner` stand in a line of this type, both on one
    /// baseline, and how far under the line's top that baseline is: both in the screen's own pixels at
    /// `scale`. Chrome puts each font's rounded ascent and descent in the middle of the line height, and
    /// the line reaches from the higher top to the lower foot. 13 px words in a 15 px line of 22 make
    /// it 23 at 100 % and 34 for 33 at 150 %; at 125 % it stays as it is.
    pub fn line_with(&self, inner: Type, scale: f32) -> (f32, f32) {
        let line = self.line * scale;
        let own = self.baseline_on_screen(scale);
        let theirs = Type {
            line: self.line,
            ..inner
        }
        .baseline_on_screen(scale);
        let top = own.max(theirs);
        let foot = (line - own).max(line - theirs);
        (top + foot, top)
    }

    /// Where GPUI puts the baseline by itself: the font's own ascent and descent, unrounded, and the sum
    /// rounded once, a half going down.
    fn baseline_drawn(&self, scale: f32) -> f32 {
        let at = ((self.line - (0.878 + 0.210) * self.size) / 2.0 + 0.878 * self.size) * scale;
        (at - 0.5).ceil()
    }

    /// The line height to give GPUI so that the baseline comes to the row of the screen the page had it
    /// on. None where GPUI puts it there by itself, which is nearly everywhere: at 150 % only the 13 px
    /// text on a line of 16 differs, by one row.
    fn line_for_the_page(&self, zoom: f32, screen: f32) -> Option<f32> {
        let scale = zoom * screen;
        let page = self.baseline_on_screen(scale);
        if page == self.baseline_drawn(scale) {
            return None;
        }
        // a quarter of a pixel under the row, so that no rounding takes it to the next one
        let (ascent, descent) = (0.878 * self.size * zoom, 0.210 * self.size * zoom);
        Some(2.0 * ((page + 0.25) / screen - ascent) + ascent + descent)
    }

    /// The line height to give GPUI for one line in this style: its letters then stand on the row of the
    /// screen the page had them on.
    pub(crate) fn line_to_draw(&self) -> Pixels {
        self.line_for_the_page(zoom(), screen())
            .map_or(z(self.line), gpui::px)
    }

    /// How far under the top of a line of this type a line of `other` begins that stands beside it on the
    /// same baseline, in px of the design, at `scale`: Chrome's baselines are whole pixels of the screen.
    pub fn beside(&self, other: Type, scale: f32) -> f32 {
        (self.baseline_on_screen(scale) - other.baseline_on_screen(scale)) / scale
    }

    /// The same style `share` of the way pressed down to 97 %. In three steps, so that the
    /// text system keeps only a few sizes of the letters.
    pub fn pressed(mut self, share: f32) -> Self {
        let step = (share.clamp(0.0, 1.0) * 3.0).round() / 3.0;
        self.size *= 1.0 - 0.03 * step;
        self
    }

    /// The heading, "Your setup is ready".
    pub const HEADING: Type = Type::new(ARCHIVO_600, 26.0, 32.0);
    /// Plain text: the line under the heading, a choice, a group of mods.
    pub const BODY: Type = Type::new(ARCHIVO_400, 15.0, 22.0);
    /// A main tab and the name of a row.
    pub const NAME: Type = Type::new(ARCHIVO_500, 15.0, 22.0);
    /// The word on the main button.
    pub const BUTTON: Type = Type::new(ARCHIVO_650, 15.0, 22.0).even();
    /// Small text on a full line: the title bar, a link, a gain behind a row.
    pub const SMALL: Type = Type::new(ARCHIVO_400, 13.0, 22.0);
    /// Small text that runs over several lines: an explanation, the foot line, a note.
    pub const NOTE: Type = Type::new(ARCHIVO_400, 13.0, 18.0);
    /// "New" in a row.
    pub const NOTE_STRONG: Type = Type::new(ARCHIVO_500, 13.0, 18.0);
    /// A note under the name in a half row, and the FPS total.
    pub const NOTE_TIGHT: Type = Type::new(ARCHIVO_400, 13.0, 16.0);
    pub const NOTE_TIGHT_STRONG: Type = Type::new(ARCHIVO_500, 13.0, 16.0);
    /// The big figure on the finished screen. Its letters stand 0.6 px closer than the font
    /// has them: see [`figure`].
    pub const FIGURE: Type = Type::new(ARCHIVO_650_NARROW, 60.0, 58.0).even();
}

/// One line of text in a style and a colour. It never wraps. Its baseline is on the row of the screen
/// that the 1.3.x page had it on, at every scaling.
pub fn text(s: impl Into<SharedString>, ty: Type, colour: Rgba) -> Div {
    let words = s.into();
    noted(line(words.clone(), ty, colour), &words, false)
}

/// [`text`] without the note for the screen walk.
fn line(words: SharedString, ty: Type, colour: Rgba) -> Div {
    let d = div()
        .font_family(ty.family)
        .text_size(z(ty.size))
        .text_color(colour)
        .whitespace_nowrap()
        .child(words);
    let d = match ty.line_for_the_page(zoom(), screen()) {
        None => d.line_height(z(ty.line)),
        // the letters move, the room the line takes stays
        Some(line) => d.line_height(gpui::px(line)).h(z(ty.line)),
    };
    if ty.even_figures {
        d.font_features(even_figures())
    } else {
        d
    }
}

/// Text that wraps inside the width its parent gives it.
pub fn wrapped(s: impl Into<SharedString>, ty: Type, colour: Rgba) -> Div {
    let words: SharedString = s.into();
    let d = div()
        .font_family(ty.family)
        .text_size(z(ty.size))
        .line_height(z(ty.line))
        .text_color(colour)
        .child(words.clone());
    let d = if ty.even_figures {
        d.font_features(even_figures())
    } else {
        d
    };
    noted(d, &words, true)
}

/// The big figure: GPUI has no letter spacing, so every character is an element of its own,
/// `spacing` px (of the design) apart from the next beyond what the font says.
pub fn figure(s: &str, ty: Type, colour: Rgba, spacing: f32) -> Div {
    let mut row = div().flex().flex_row().flex_none();
    for (i, ch) in s.chars().enumerate() {
        let mut one = line(ch.to_string().into(), ty, colour).flex_none();
        if i > 0 {
            one = one.ml(z(spacing));
        }
        row = row.child(one);
    }
    // as one piece: the figure's letters stand closer than their boxes, which is not an overlap
    noted(
        row.font_family(ty.family)
            .text_size(z(ty.size))
            .line_height(z(ty.line))
            .text_color(colour),
        &SharedString::from(s.to_string()),
        false,
    )
}

pub(crate) fn even_figures() -> FontFeatures {
    FontFeatures::new([(FontFeatureTag::expect_valid(*b"tnum"), 1)])
}

/// Gives the text system the window's fonts. [`crate::Kit::install`] calls it.
pub(crate) fn add_fonts(cx: &App) -> gpui::Result<()> {
    cx.text_system().add_fonts(vec![
        Cow::Borrowed(include_bytes!("../fonts/archivo-400.ttf").as_slice()),
        Cow::Borrowed(include_bytes!("../fonts/archivo-500.ttf").as_slice()),
        Cow::Borrowed(include_bytes!("../fonts/archivo-600.ttf").as_slice()),
        Cow::Borrowed(include_bytes!("../fonts/archivo-650.ttf").as_slice()),
        Cow::Borrowed(include_bytes!("../fonts/archivo-650-figures.ttf").as_slice()),
    ])
}

#[cfg(test)]
mod tests {
    use super::*;

    // The page measured in Chrome: baselines of its five text styles at 100 %.
    #[test]
    fn baselines_as_the_page_had_them() {
        assert_eq!(Type::BODY.baseline(), 16.0);
        assert_eq!(Type::SMALL.baseline(), 15.0);
        assert_eq!(Type::NOTE.baseline(), 13.0);
        assert_eq!(Type::NOTE_TIGHT.baseline(), 12.0);
        assert_eq!(Type::HEADING.baseline(), 25.0);
    }

    // Rows of the page at 150 %, measured in pictures of app 1.3.0 on Windows.
    #[test]
    fn baselines_as_the_page_had_them_at_150() {
        // "17 mods, recommended settings" and "about +52% FPS" stand on one baseline, 6 px apart at the top
        assert_eq!(Type::BODY.baseline_on_screen(1.5), 24.0);
        assert_eq!(Type::NOTE_TIGHT.baseline_on_screen(1.5), 18.0);
        // a link's line is 6 px under the baseline of its 13 px text: 29 under the top of the line
        assert_eq!(Type::SMALL.baseline_on_screen(1.5), 23.0);
        for ty in [
            Type::BODY,
            Type::SMALL,
            Type::NOTE,
            Type::NOTE_TIGHT,
            Type::HEADING,
        ] {
            assert_eq!(ty.baseline_on_screen(1.0), ty.baseline());
        }
    }

    #[test]
    fn only_a_baseline_gpui_puts_elsewhere_is_moved() {
        let all = [
            Type::HEADING,
            Type::BODY,
            Type::NAME,
            Type::BUTTON,
            Type::SMALL,
            Type::NOTE,
            Type::NOTE_TIGHT,
        ];
        for ty in all {
            assert_eq!(ty.line_for_the_page(1.0, 1.0), None, "{ty:?}");
        }
        for ty in [
            Type::HEADING,
            Type::BODY,
            Type::NAME,
            Type::BUTTON,
            Type::SMALL,
            Type::NOTE,
        ] {
            assert_eq!(ty.line_for_the_page(1.0, 1.5), None, "{ty:?}");
        }
        // 13 px on a line of 16: GPUI's 18.51 goes to row 19, the page had 18
        assert_eq!(Type::NOTE_TIGHT.baseline_drawn(1.5), 19.0);
        let line = Type::NOTE_TIGHT.line_for_the_page(1.0, 1.5).unwrap();
        let at = ((line - 1.088 * 13.0) / 2.0 + 0.878 * 13.0) * 1.5;
        assert!((at - 18.25).abs() < 0.001, "{at}");
        // with a zoom the same row comes of zoom times scaling
        let line = Type::NOTE_TIGHT.line_for_the_page(1.5, 1.0).unwrap();
        let at = (line - 1.088 * 19.5) / 2.0 + 0.878 * 19.5;
        assert!((at - 18.25).abs() < 0.001, "{at}");
    }

    // The FPS total beside the line under the heading, on the page: rows from the one line's top to the
    // other's.
    #[test]
    fn a_line_beside_another_stands_on_its_baseline() {
        for (scale, down) in [(1.0, 4.0), (1.25, 4.0), (1.5, 6.0), (1.75, 6.0)] {
            let beside = Type::BODY.beside(Type::NOTE_TIGHT, scale);
            assert_eq!((beside * scale).round(), down, "at {scale}");
        }
    }

    // Chrome with the page's own style sheet: a choice of 15 px with a gain of 13 px behind it, less
    // its 5 px above and below, at five scalings.
    #[test]
    fn a_line_with_smaller_words_is_as_tall_as_the_page_had_it() {
        let page = [
            (1.0, 23.0, 16.0),
            (1.25, 27.5, 19.0),
            (1.5, 34.0, 24.0),
            (1.75, 39.5, 27.0),
            (2.0, 45.0, 32.0),
        ];
        for (scale, tall, baseline) in page {
            assert_eq!(
                Type::BODY.line_with(Type::SMALL, scale),
                (tall, baseline),
                "at {scale}"
            );
        }
        // words of its own size change nothing
        assert_eq!(Type::BODY.line_with(Type::NAME, 1.5), (33.0, 24.0));
    }

    #[test]
    fn pressed_text_has_four_sizes_at_most() {
        let sizes: std::collections::BTreeSet<u32> = (0..=100)
            .map(|i| Type::BUTTON.pressed(i as f32 / 100.0).size.to_bits())
            .collect();
        assert_eq!(sizes.len(), 4);
        assert_eq!(Type::BUTTON.pressed(0.0).size, 15.0);
        assert!((Type::BUTTON.pressed(1.0).size - 14.55).abs() < 1e-4);
    }
}
