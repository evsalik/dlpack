//! The big button as a progress bar: the part of a rounded box between two edges.

use dlpack_kit::gpui::{Path, PathBuilder, point, px};

/// Points on each round corner. The corner is 9 px, so a straight piece is about 1 px long.
const STEPS: usize = 12;

/// How far the top edge of a box `w` wide with corners of `r` lies below its highest point, `x`
/// from the left.
fn dip(x: f32, w: f32, r: f32) -> f32 {
    let in_corner = r - x.min(w - x);
    if in_corner <= 0.0 {
        0.0
    } else {
        r - (r * r - in_corner * in_corner).max(0.0).sqrt()
    }
}

/// Where the outline of that part has its points: `x0`, `x1`, and those on the corners between.
fn stops(w: f32, r: f32, x0: f32, x1: f32) -> Vec<f32> {
    let mut out = vec![x0];
    let arc = |i: usize| r * (1.0 - (i as f32 / STEPS as f32 * std::f32::consts::FRAC_PI_2).cos());
    let left = (0..=STEPS).map(arc);
    let right = (0..=STEPS).rev().map(|i| w - arc(i));
    out.extend(left.chain(right).filter(|x| *x > x0 && *x < x1));
    out.push(x1);
    out
}

/// The part from `x0` to `x1` of a rounded box: what a clip that cuts a button off at its share
/// leaves of it. All in window pixels, `x0` and `x1` from the box's left edge. None without any area.
pub fn slice(at: (f32, f32), size: (f32, f32), radius: f32, x0: f32, x1: f32) -> Option<Path> {
    let (w, h) = size;
    let r = radius.min(w / 2.0).min(h / 2.0).max(0.0);
    let (x0, x1) = (x0.max(0.0), x1.min(w));
    if x1 - x0 <= 0.01 || h <= 0.01 {
        return None;
    }
    let p = |x: f32, y: f32| point(px(at.0 + x), px(at.1 + y));
    let xs = stops(w, r, x0, x1);
    let mut b = PathBuilder::fill();
    b.move_to(p(xs[0], dip(xs[0], w, r)));
    for x in &xs[1..] {
        b.line_to(p(*x, dip(*x, w, r)));
    }
    for x in xs.iter().rev() {
        b.line_to(p(*x, h - dip(*x, w, r)));
    }
    b.close();
    b.build().ok()
}

/// The light that runs over the bar, as the page had it: a band whose middle is brightest, running
/// from one width left of the button to one width right of it. Gives its left end, middle and right
/// end in shares of the button's width, `ms` after it began.
pub(crate) fn sheen(ms: f64) -> (f32, f32, f32) {
    let k = (ms / SHEEN_MS).rem_euclid(1.0) as f32;
    let from = -1.0 + 2.0 * k;
    (from + 0.25, from + 0.5, from + 0.75)
}

const SHEEN_MS: f64 = 2200.0;
/// How strong the white of its middle is on the grey bar.
pub(crate) const SHEEN: f32 = 0.141;
/// On the bar in the accent: weaker, so that the word on it can be read at every moment.
pub(crate) const SHEEN_ACCENT: f32 = 0.07;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_corners_are_round_and_the_rest_is_straight() {
        assert_eq!(dip(0.0, 128.0, 9.0), 9.0);
        assert_eq!(dip(9.0, 128.0, 9.0), 0.0);
        assert_eq!(dip(64.0, 128.0, 9.0), 0.0);
        assert_eq!(dip(128.0, 128.0, 9.0), 9.0);
        // on the circle: 3 px in, the edge is 9 - sqrt(81 - 36) down
        assert!((dip(3.0, 128.0, 9.0) - (9.0 - 45f32.sqrt())).abs() < 1e-5);
    }

    #[test]
    fn a_part_begins_and_ends_where_it_is_cut() {
        let xs = stops(128.0, 9.0, 0.0, 4.0);
        assert_eq!((xs[0], *xs.last().unwrap()), (0.0, 4.0));
        assert!(xs.windows(2).all(|p| p[0] < p[1]), "{xs:?}");
        // without a corner in it, two points are enough
        assert_eq!(stops(128.0, 9.0, 20.0, 60.0), [20.0, 60.0]);
        let xs = stops(128.0, 9.0, 0.0, 128.0);
        assert!(xs.windows(2).all(|p| p[0] < p[1]), "{xs:?}");
    }

    #[test]
    fn nothing_is_drawn_for_nothing() {
        let part = |x0, x1| slice((0.0, 0.0), (128.0, 44.0), 9.0, x0, x1);
        assert!(part(0.0, 0.0).is_none());
        assert!(part(60.0, 40.0).is_none());
        assert!(part(-20.0, 0.0).is_none());
        assert!(part(0.0, 1.0).is_some());
        assert!(part(0.0, 400.0).is_some());
    }

    #[test]
    fn the_light_comes_in_from_the_left_and_starts_again() {
        let (left, middle, right) = sheen(0.0);
        assert_eq!((left, middle, right), (-0.75, -0.5, -0.25));
        assert_eq!(sheen(1100.0), (0.25, 0.5, 0.75));
        assert_eq!(sheen(2200.0), sheen(0.0));
    }
}
