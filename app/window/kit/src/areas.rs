//! Where a part answers the pointer beyond what is drawn of it. What is drawn keeps its place: what answers is a
//! box of its own beside it, which nobody sees. No pixel of the screen belongs to two parts.

use crate::scale::{screen, zoom};

/// From where to where each part of a line answers, in whole pixels of the screen ([`crate::dots`]): `most` px of
/// the design beside it, and between two parts to the middle. `parts` holds the left edge and the width of each.
pub(crate) fn shared(parts: &[(f32, f32)], most: f32) -> Vec<(f32, f32)> {
    at_scale(parts, most, zoom() * screen())
}

fn at_scale(parts: &[(f32, f32)], most: f32, scale: f32) -> Vec<(f32, f32)> {
    let right = |n: usize| parts[n].0 + parts[n].1;
    let between = |n: usize| (right(n) + parts[n + 1].0) / 2.0;
    let whole = |at: f32| (at * scale).round();
    (0..parts.len())
        .map(|n| {
            let (mut from, mut to) = (parts[n].0 - most, right(n) + most);
            if n > 0 {
                from = from.max(between(n - 1));
            }
            if n + 1 < parts.len() {
                to = to.min(between(n));
            }
            (whole(from), whole(to))
        })
        .collect()
}

/// `reach` px of the design around a part that is placed by itself, in whole pixels of the screen and half a one
/// less: two that each take half of what is between them never share one, however their places are rounded.
pub fn around(reach: f32) -> f32 {
    (reach * zoom() * screen() - 0.5).floor().max(0.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_parts_meet_in_the_middle_and_share_no_pixel() {
        // names as wide as they come, 26 apart, and one that stands by itself
        let parts = [(0.0, 30.3), (56.3, 61.7), (144.0, 57.2), (456.1, 47.9)];
        for scale in [1.0, 1.25, 1.5, 1.75, 2.0, 2.25] {
            let areas = at_scale(&parts, 16.0, scale);
            for (n, (from, to)) in areas.iter().enumerate() {
                assert_eq!((from.fract(), to.fract()), (0.0, 0.0), "{scale}");
                // all of what is drawn is in it
                assert!(*from <= parts[n].0 * scale && *to >= (parts[n].0 + parts[n].1) * scale);
            }
            assert_eq!(areas[0].1, areas[1].0, "{scale}");
            assert_eq!(areas[1].1, areas[2].0, "{scale}");
            assert!(areas[2].1 < areas[3].0, "{scale}");
            assert_eq!(areas[0].0, (-16.0 * scale).round());
        }
    }
}
