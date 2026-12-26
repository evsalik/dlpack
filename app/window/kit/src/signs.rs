//! The signs of the buttons: copy, paste, folder, undo and bin, 14 x 14, and the arrows behind words that
//! lead somewhere or unfold something.

use gpui::{Pixels, Point, Rgba, point, px};

use crate::paint::{Brush, stroke};

/// How thick the signs and arrows are drawn, px of the design.
const THICK: f32 = 1.4;
/// How far a corner's handles stand in from the corner, for a quarter circle.
const K: f32 = 0.447_715_25;

/// What a plate's sign shows. A sign stands only where the thing is known by it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sign {
    Copy,
    Paste,
    Folder,
    Undo,
    Bin,
}

/// One stroke of a drawing: points in px of the design from the drawing's own corner.
#[derive(Clone, Copy)]
pub(crate) enum Step {
    Move(f32, f32),
    Line(f32, f32),
    /// The end, and the two handles.
    Curve((f32, f32), (f32, f32), (f32, f32)),
    Close,
}

use Step::{Close, Curve, Line, Move};

/// A box with round corners of radius `r`, as steps.
fn round_box(x0: f32, y0: f32, x1: f32, y1: f32, r: f32) -> [Step; 10] {
    let k = r * K;
    [
        Move(x0 + r, y0),
        Line(x1 - r, y0),
        Curve((x1, y0 + r), (x1 - k, y0), (x1, y0 + k)),
        Line(x1, y1 - r),
        Curve((x1 - r, y1), (x1, y1 - k), (x1 - k, y1)),
        Line(x0 + r, y1),
        Curve((x0, y1 - r), (x0 + k, y1), (x0, y1 - k)),
        Line(x0, y0 + r),
        Curve((x0 + r, y0), (x0, y0 + k), (x0 + k, y0)),
        Close,
    ]
}

impl Sign {
    pub(crate) fn steps(self) -> Vec<Step> {
        match self {
            // a sheet, and the corner of the one behind it
            Sign::Copy => {
                let mut s = round_box(4.7, 4.7, 12.3, 12.3, 1.6).to_vec();
                s.extend([
                    Move(9.3, 2.6),
                    Curve((8.0, 1.7), (9.1, 2.05), (8.6, 1.7)),
                    Line(3.2, 1.7),
                    Curve((1.7, 3.2), (2.4, 1.7), (1.7, 2.4)),
                    Line(1.7, 8.0),
                    Curve((2.6, 9.3), (1.7, 8.6), (2.1, 9.1)),
                ]);
                s
            }
            // a board with its clip
            Sign::Paste => {
                let mut s = round_box(2.6, 2.6, 11.4, 12.5, 1.5).to_vec();
                s.extend([
                    Move(5.0, 3.9),
                    Line(5.0, 1.6),
                    Line(9.0, 1.6),
                    Line(9.0, 3.9),
                    Close,
                ]);
                s
            }
            Sign::Folder => vec![
                Move(1.7, 11.0),
                Line(1.7, 3.2),
                Line(5.3, 3.2),
                Line(6.7, 4.8),
                Line(12.3, 4.8),
                Line(12.3, 11.0),
                Close,
            ],
            // an arrow turning back: the head, and half a circle of radius 3.5
            Sign::Undo => vec![
                Move(5.0, 2.0),
                Line(2.0, 5.0),
                Line(5.0, 8.0),
                Move(2.0, 5.0),
                Line(8.5, 5.0),
                Curve((12.0, 8.5), (10.43, 5.0), (12.0, 6.57)),
                Curve((8.5, 12.0), (12.0, 10.43), (10.43, 12.0)),
                Line(5.0, 12.0),
            ],
            Sign::Bin => vec![
                Move(2.0, 3.8),
                Line(12.0, 3.8),
                Move(5.2, 3.6),
                Line(5.2, 2.2),
                Line(8.8, 2.2),
                Line(8.8, 3.6),
                Move(3.3, 3.8),
                Line(3.9, 11.8),
                Line(10.1, 11.8),
                Line(10.7, 3.8),
            ],
        }
    }
}

/// An arrow to the right, in a box of 6 x 10.
pub(crate) fn goes() -> [Step; 3] {
    [Move(0.5, 1.0), Line(5.5, 5.0), Line(0.5, 9.0)]
}

/// An arrow in a box of 10 x 6: down at `rise` 1, up at -1, between them while it turns.
pub(crate) fn unfolds(rise: f32) -> [Step; 3] {
    let half = 2.0 * rise;
    [
        Move(1.0, 3.0 - half),
        Line(5.0, 3.0 + half),
        Line(9.0, 3.0 - half),
    ]
}

/// Draws `steps` with their corner at `x`, `y` of the element, each point put where `place` puts it (px of the
/// design from the element's corner): a press draws everything a little smaller.
pub(crate) fn draw(
    b: &mut Brush,
    steps: &[Step],
    (x, y): (f32, f32),
    place: impl Fn(f32, f32) -> (f32, f32),
    colour: Rgba,
) {
    let at = |p: (f32, f32)| -> Point<Pixels> {
        let (px_, py) = place(x + p.0, y + p.1);
        point(px(b.x + px_ * b.s), px(b.y + py * b.s))
    };
    let mut line = stroke(THICK * b.s);
    for step in steps {
        match *step {
            Move(x, y) => line.move_to(at((x, y))),
            Line(x, y) => line.line_to(at((x, y))),
            Curve(to, a, c) => line.cubic_bezier_to(at(to), at(a), at(c)),
            Close => line.close(),
        }
    }
    if let Ok(path) = line.build() {
        b.window.paint_path(path, colour);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn points(steps: &[Step]) -> Vec<(f32, f32)> {
        steps
            .iter()
            .flat_map(|s| match *s {
                Move(x, y) | Line(x, y) => vec![(x, y)],
                Curve(to, a, b) => vec![to, a, b],
                Close => vec![],
            })
            .collect()
    }

    #[test]
    fn every_sign_stays_inside_its_box() {
        let signs = [Sign::Copy, Sign::Paste, Sign::Folder, Sign::Undo, Sign::Bin];
        for sign in signs {
            for (x, y) in points(&sign.steps()) {
                assert!((1.0..=13.0).contains(&x), "{sign:?} {x}");
                assert!((1.0..=13.0).contains(&y), "{sign:?} {y}");
            }
        }
    }

    #[test]
    fn the_unfolding_arrow_turns() {
        let tip = |rise| points(&unfolds(rise))[1].1;
        assert_eq!(tip(1.0), 5.0);
        assert_eq!(tip(-1.0), 1.0);
        assert_eq!(tip(0.0), 3.0);
    }
}
