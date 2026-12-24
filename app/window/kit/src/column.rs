//! Rows under one another that do not drift at 125 % or 187.5 %.

use gpui::{AnyElement, App, IntoElement, RenderOnce, Window, div, prelude::*};

use crate::scale::z;

/// Rows under one another, each placed by the true sum of the heights above it.
///
/// GPUI rounds every height to whole screen pixels before it lays things out, so rows that are
/// simply stacked each lose or gain a part of a pixel: at 125 % eight rows of 42 px end 4 screen
/// pixels short of where the page had them, and of the height a screen works out for its
/// window. Here every row stands at the rounded sum instead, so nothing adds up.
#[derive(IntoElement, Default)]
pub struct Column {
    rows: Vec<(f32, AnyElement)>,
}

impl Column {
    pub fn new() -> Self {
        Self::default()
    }

    /// The next row, `height` px of the design high. It gets the column's whole width.
    pub fn row(mut self, height: f32, element: impl IntoElement) -> Self {
        self.rows.push((height, element.into_any_element()));
        self
    }

    /// Room without anything in it.
    pub fn space(self, height: f32) -> Self {
        self.row(height, div())
    }

    /// The height of all rows so far, in px of the design.
    pub fn height(&self) -> f32 {
        self.rows.iter().map(|(h, _)| h).sum()
    }
}

impl RenderOnce for Column {
    fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
        let mut column = div().relative().flex_none().w_full().h(z(self.height()));
        let mut top = 0.0;
        for (height, element) in self.rows {
            column = column.child(
                div()
                    .absolute()
                    .left(z(0.0))
                    .top(z(top))
                    .w_full()
                    .h(z(height))
                    .child(element),
            );
            top += height;
        }
        column
    }
}
