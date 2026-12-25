use crate::{Bez, Tween};

/// The stretch and settle of the switch knob, the choice plate and both tab lines: a strip from
/// a left to a right edge whose leading edge is faster than the one behind, with a small bounce
/// at the end. Each edge is a [`Tween`] of its own.
#[derive(Clone, Copy, Debug)]
pub struct Elastic {
    left: Tween,
    right: Tween,
    /// Where the left edge was last sent; a move is measured between targets.
    target_left: Option<f64>,
    always_full_give: bool,
}

/// Time and curve of one edge.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Edge {
    pub ms: f64,
    pub bez: Bez,
}

/// The two edges of a move over `d` px between targets: the leading one, then the one behind.
///
/// A long way gives less (a smaller bounce and less stretch) than a short one. The switch
/// always gives fully.
pub fn elastic_edges(d: f64, always_full_give: bool) -> (Edge, Edge) {
    let give = if always_full_give {
        1.0
    } else {
        (40.0 / d.abs().max(40.0)).min(1.0)
    };
    let y = 1.10 + 0.35 * give;
    let front = Edge {
        ms: 240.0,
        bez: Bez::new(0.30, y, 0.5, 1.0),
    };
    let rear = Edge {
        ms: 240.0 + 80.0 * give,
        bez: Bez::new(0.30 + 0.15 * give, y, 0.5, 1.0),
    };
    (front, rear)
}

impl Elastic {
    /// A strip at rest from `left` to `right`. `always_full_give` is for the switch knob.
    pub fn placed(left: f64, right: f64, always_full_give: bool) -> Self {
        Self {
            left: Tween::at_rest(left),
            right: Tween::at_rest(right),
            target_left: Some(left),
            always_full_give,
        }
    }

    /// There at once, without motion.
    pub fn set(&mut self, left: f64, right: f64) {
        self.left.set(left);
        self.right.set(right);
        self.target_left = Some(left);
    }

    /// Sends it to a new place. The same place again changes nothing.
    pub fn travel(&mut self, now: f64, left: f64, right: f64) {
        let d = self.target_left.map_or(0.0, |old| left - old);
        self.target_left = Some(left);
        let (front, rear) = elastic_edges(d, self.always_full_give);
        // going left the left edge leads; no way at all counts as going right
        let (l, r) = if d < 0.0 { (front, rear) } else { (rear, front) };
        self.left.go(now, left, l.ms, l.bez);
        self.right.go(now, right, r.ms, r.bez);
    }

    /// [`Elastic::travel`], or [`Elastic::set`] when the change came from a key.
    pub fn travel_or_set(&mut self, now: f64, left: f64, right: f64, at_once: bool) {
        if at_once {
            self.set(left, right);
        } else {
            self.travel(now, left, right);
        }
    }

    /// The switch held down, or let go without a change: 120 ms to the given shape. `on` says
    /// which edge is the one behind.
    pub fn press(&mut self, now: f64, left: f64, right: f64, on: bool) {
        let (front, rear) = elastic_edges(0.0, true);
        let (l, r) = if on {
            (rear.bez, front.bez)
        } else {
            (front.bez, rear.bez)
        };
        self.left.go(now, left, 120.0, l);
        self.right.go(now, right, 120.0, r);
    }

    /// Left and right edge now.
    pub fn at(&self, now: f64) -> (f64, f64) {
        (self.left.value(now), self.right.value(now))
    }

    /// Where it is going.
    pub fn target(&self) -> (f64, f64) {
        (self.left.target(), self.right.target())
    }

    pub fn moving(&self, now: f64) -> bool {
        self.left.moving(now) || self.right.moving(now)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f64, b: f64) {
        assert!((a - b).abs() < 0.002, "{a} vs {b}");
    }

    fn follows(mut e: Elastic, to: (f64, f64), want: &[(f64, f64, f64)]) {
        e.travel(0.0, to.0, to.1);
        for (t, l, r) in want {
            let (gl, gr) = e.at(*t);
            close(gl, *l);
            close(gr, *r);
        }
    }

    // The numbers of these four tests were read from the 1.3.0 page's own transitions in Chrome.

    #[test]
    fn switch_off_to_on() {
        follows(
            Elastic::placed(4.0, 16.0, true),
            (18.0, 30.0),
            &[
                (0.0, 4.0, 16.0),
                (40.0, 9.371, 25.069),
                (80.0, 13.951, 29.632),
                (120.0, 17.212, 30.898),
                (160.0, 18.733, 30.691),
                (200.0, 18.869, 30.213),
                (240.0, 18.483, 30.0),
                (280.0, 18.130, 30.0),
                (320.0, 18.0, 30.0),
            ],
        );
    }

    #[test]
    fn plate_from_the_third_choice_to_the_first() {
        follows(
            Elastic::placed(151.0, 224.0, false),
            (0.0, 44.0),
            &[
                (40.0, 67.892, 138.109),
                (80.0, 20.818, 79.892),
                (120.0, 2.207, 51.218),
                (160.0, -1.720, 42.550),
                (200.0, -0.837, 42.334),
                (240.0, 0.0, 43.722),
                (280.0, 0.0, 44.0),
            ],
        );
    }

    #[test]
    fn tab_line_to_the_next_tab() {
        follows(
            Elastic::placed(0.0, 67.0, false),
            (89.0, 194.0),
            &[
                (40.0, 40.191, 140.005),
                (80.0, 69.585, 180.048),
                (120.0, 85.502, 194.654),
                (160.0, 90.606, 196.658),
                (200.0, 90.592, 195.012),
                (240.0, 89.466, 194.0),
                (280.0, 89.0, 194.0),
            ],
        );
    }

    // On to off, clicked again after 40, 80 and 160 ms: where each edge starts and how long it takes.
    #[test]
    fn switch_turned_back_half_way() {
        for (after, l_from, l_ms, r_from, r_ms) in [
            (40.0, 8.931, 207.3, 24.629, 92.1),
            (80.0, 4.368, 311.6, 20.049, 170.6),
            (160.0, 3.309, 320.0, 15.267, 240.0),
        ] {
            let mut e = Elastic::placed(18.0, 30.0, true);
            e.travel(0.0, 4.0, 16.0);
            e.travel(after, 18.0, 30.0);
            let (l, r) = e.at(after);
            close(l, l_from);
            close(r, r_from);
            assert!(
                (e.left.duration() - l_ms).abs() < 0.2,
                "{} vs {l_ms}",
                e.left.duration()
            );
            assert!(
                (e.right.duration() - r_ms).abs() < 0.2,
                "{} vs {r_ms}",
                e.right.duration()
            );
        }
    }

    #[test]
    fn a_long_way_gives_less_than_a_short_one() {
        let (front, rear) = elastic_edges(151.0, false);
        assert!((rear.ms - 261.192).abs() < 0.001);
        assert!((front.bez.y1 - 1.19272).abs() < 0.00001);
        let (_, rear) = elastic_edges(12.0, false);
        assert_eq!(rear.ms, 320.0);
        let (_, rear) = elastic_edges(500.0, true);
        assert_eq!(rear.ms, 320.0);
    }

    #[test]
    fn held_down_and_let_go() {
        let mut e = Elastic::placed(4.0, 16.0, true);
        e.press(0.0, 4.0, 19.0, false);
        assert!(e.moving(60.0));
        assert_eq!(e.at(120.0), (4.0, 19.0));
        // let go into "on": from the pressed shape, not from rest
        e.travel(120.0, 18.0, 30.0);
        assert_eq!(e.at(120.0), (4.0, 19.0));
        assert_eq!(e.at(120.0 + 320.0), (18.0, 30.0));
    }

    #[test]
    fn a_key_puts_it_there_at_once() {
        let mut e = Elastic::placed(0.0, 10.0, false);
        e.travel_or_set(0.0, 50.0, 80.0, true);
        assert_eq!(e.at(0.0), (50.0, 80.0));
        assert!(!e.moving(0.0));
        assert_eq!(e.target(), (50.0, 80.0));
    }
}
