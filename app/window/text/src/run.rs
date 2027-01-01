//! Words that look alike, and what they are measured with.

use dlpack_kit::Type;

/// Measures one line of text, in px of the design.
pub trait Measure {
    fn width(&self, words: &str, ty: Type) -> f32;
}

/// A colour of the text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ink {
    /// The main text's.
    Ink,
    /// Grey.
    Mid,
    /// Grey, for a value that is not picked any more.
    Past,
    /// The accent: "New".
    Accent,
    /// The word behind a value that is highly not recommended.
    Warning,
}

/// What stands between a run and the one before it when both are copied.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sep {
    None,
    Space,
    Line,
}

/// Words on one line that look alike.
#[derive(Clone, Debug, PartialEq)]
pub struct Run {
    pub x: f32,
    /// The top of its own line box, `style.ty.line` high.
    pub y: f32,
    pub width: f32,
    pub words: String,
    pub style: Style,
    pub sep: Sep,
    /// Which block it belongs to, from 0.
    pub block: usize,
}

/// How a stretch of words looks, and what it is part of.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Style {
    pub ty: Type,
    pub ink: Ink,
    /// The number of the link it is, if it is one.
    pub link: Option<usize>,
    /// What a link takes beside its words: its plate, sign or arrow.
    pub extra: f32,
    /// It is a plate: the lines above and below stand further off.
    pub plate: bool,
    /// Can be selected with the pointer and copied.
    pub selectable: bool,
}
