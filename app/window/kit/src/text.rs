//! The window's text styles. One typeface, Archivo, in fixed files per weight and width.

use std::borrow::Cow;

use gpui::{App, Div, FontFeatureTag, FontFeatures, Rgba, SharedString, div, prelude::*};

use crate::scale::z;

/// The families of the files in `fonts/`. A weight is a family of its own here.
pub const ARCHIVO_400: &str = "Archivo 400";
pub const ARCHIVO_500: &str = "Archivo 500";
pub const ARCHIVO_600: &str = "Archivo 600";
pub const ARCHIVO_650: &str = "Archivo 650";
pub const ARCHIVO_650_NARROW: &str = "Archivo 650 Narrow";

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

/// One line of text in a style and a colour. It never wraps.
pub fn text(s: impl Into<SharedString>, ty: Type, colour: Rgba) -> Div {
    let d = div()
        .font_family(ty.family)
        .text_size(z(ty.size))
        .line_height(z(ty.line))
        .text_color(colour)
        .whitespace_nowrap()
        .child(s.into());
    if ty.even_figures {
        d.font_features(even_figures())
    } else {
        d
    }
}

/// Text that wraps inside the width its parent gives it.
pub fn wrapped(s: impl Into<SharedString>, ty: Type, colour: Rgba) -> Div {
    let d = div()
        .font_family(ty.family)
        .text_size(z(ty.size))
        .line_height(z(ty.line))
        .text_color(colour)
        .child(s.into());
    if ty.even_figures {
        d.font_features(even_figures())
    } else {
        d
    }
}

/// The big figure: GPUI has no letter spacing, so every character is an element of its own,
/// `spacing` px (of the design) apart from the next beyond what the font says.
pub fn figure(s: &str, ty: Type, colour: Rgba, spacing: f32) -> Div {
    let mut row = div().flex().flex_row().flex_none();
    for (i, ch) in s.chars().enumerate() {
        let mut one = text(ch.to_string(), ty, colour).flex_none();
        if i > 0 {
            one = one.ml(z(spacing));
        }
        row = row.child(one);
    }
    row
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
        Cow::Borrowed(include_bytes!("../fonts/archivo-650-narrow.ttf").as_slice()),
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
