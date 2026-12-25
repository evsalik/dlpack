/// CSS `cubic-bezier(x1, y1, x2, y2)`. `y` may leave 0..1: that is the bounce.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bez {
    pub x1: f64,
    pub y1: f64,
    pub x2: f64,
    pub y2: f64,
}

impl Bez {
    pub const fn new(x1: f64, y1: f64, x2: f64, y2: f64) -> Self {
        Self { x1, y1, x2, y2 }
    }

    /// CSS `ease`: every fade of a colour or an opacity.
    pub const EASE: Bez = Bez::new(0.25, 0.1, 0.25, 1.0);
    /// Presses, rows coming in, changed words.
    pub const OUT: Bez = Bez::new(0.22, 1.0, 0.36, 1.0);
    /// A plate's top and bottom, a slider's glide, the arrow's ring.
    pub const SOFT: Bez = Bez::new(0.25, 1.0, 0.5, 1.0);
    pub const LINEAR: Bez = Bez::new(0.0, 0.0, 1.0, 1.0);

    /// One coordinate of the curve through 0, `a`, `b`, 1 at parameter `t`.
    fn axis(t: f64, a: f64, b: f64) -> f64 {
        let c = 3.0 * a;
        let bb = 3.0 * (b - a) - c;
        let aa = 1.0 - c - bb;
        ((aa * t + bb) * t + c) * t
    }

    fn axis_slope(t: f64, a: f64, b: f64) -> f64 {
        let c = 3.0 * a;
        let bb = 3.0 * (b - a) - c;
        let aa = 1.0 - c - bb;
        (3.0 * aa * t + 2.0 * bb) * t + c
    }

    /// The eased value for a progress `x` in 0..1.
    pub fn at(&self, x: f64) -> f64 {
        if x <= 0.0 {
            return 0.0;
        }
        if x >= 1.0 {
            return 1.0;
        }
        // Newton first, as browsers do; halving when the slope gives out
        let mut t = x;
        for _ in 0..8 {
            let err = Self::axis(t, self.x1, self.x2) - x;
            if err.abs() < 1e-9 {
                return Self::axis(t, self.y1, self.y2);
            }
            let slope = Self::axis_slope(t, self.x1, self.x2);
            if slope.abs() < 1e-9 {
                break;
            }
            t -= err / slope;
        }
        let (mut lo, mut hi) = (0.0f64, 1.0f64);
        t = x;
        for _ in 0..60 {
            let v = Self::axis(t, self.x1, self.x2);
            if (v - x).abs() < 1e-10 {
                break;
            }
            if v < x {
                lo = t;
            } else {
                hi = t;
            }
            t = (lo + hi) / 2.0;
        }
        Self::axis(t, self.y1, self.y2)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ends_and_the_straight_line() {
        for b in [Bez::EASE, Bez::OUT, Bez::SOFT, Bez::LINEAR] {
            assert_eq!(b.at(0.0), 0.0);
            assert_eq!(b.at(1.0), 1.0);
            assert_eq!(b.at(-0.5), 0.0);
            assert_eq!(b.at(1.5), 1.0);
        }
        for x in [0.1, 0.25, 0.5, 0.9] {
            assert!((Bez::LINEAR.at(x) - x).abs() < 1e-9);
        }
    }

    // Points of `ease` worked out by hand from the curve's definition, at t = 1/4 and 1/2.
    #[test]
    fn ease_goes_through_its_own_points() {
        for (x, y) in [(0.15625, 0.1984375), (0.3125, 0.5375)] {
            assert!(
                (Bez::EASE.at(x) - y).abs() < 1e-7,
                "{x}: {} vs {y}",
                Bez::EASE.at(x)
            );
        }
    }

    #[test]
    fn a_bounce_goes_past_the_end_and_comes_back() {
        let b = Bez::new(0.3, 1.45, 0.5, 1.0);
        let top = (1..100).map(|i| b.at(i as f64 / 100.0)).fold(0.0, f64::max);
        assert!(top > 1.05 && top < 1.2, "{top}");
    }
}
