/// How fast the spring pulls, per second: opening and shutting.
pub const SPRING_OPEN: f64 = 21.0;
pub const SPRING_SHUT: f64 = 29.0;
/// The same two for the height of the window, 1.5 times as fast.
pub const WINDOW_OPEN: f64 = 31.5;
pub const WINDOW_SHUT: f64 = 43.5;
/// A frame that took longer counts as this long, so that a hitch does not make it leap.
pub const LONGEST_FRAME_MS: f64 = 34.0;

/// A critically damped spring between 0 (shut) and 1 (open): what unrolls the explanations of
/// "What they do" and opens a panel gently.
///
/// Unlike a [`crate::Tween`] it keeps its speed when it is turned round half way, and it has to
/// be stepped once a frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spring {
    p: f64,
    v: f64,
    to: f64,
    /// A new target that takes effect at this time: lines start one after another.
    next: Option<(f64, f64)>,
    opening: bool,
    last: f64,
}

impl Spring {
    pub fn at_rest(p: f64) -> Self {
        Self {
            p,
            v: 0.0,
            to: p,
            next: None,
            opening: p >= 0.5,
            last: 0.0,
        }
    }

    /// Sends it to `to` (0 or 1), `delay_ms` from `now`. Until then it goes on to its old
    /// target, but already with the pull of the new direction.
    pub fn aim(&mut self, now: f64, delay_ms: f64, to: f64) {
        if !self.moving() {
            self.last = now;
        }
        self.opening = to >= 0.5;
        self.next = Some((now + delay_ms, to));
    }

    /// Shuts it with the gentler pull of opening: what it gives up another one that opens at the
    /// same moment takes, to the pixel.
    pub fn yield_to_opening(&mut self, now: f64) {
        self.aim(now, 0.0, 0.0);
        self.opening = true;
    }

    /// There at once: a change made by a key, or another set of rows.
    pub fn jump(&mut self, to: f64) {
        *self = Self::at_rest(to);
    }

    /// One frame: moves it on to `now`.
    pub fn step(&mut self, now: f64) {
        let dt_ms = (now - self.last).clamp(0.0, LONGEST_FRAME_MS);
        self.last = now;
        if !self.moving() {
            return;
        }
        if let Some((at, to)) = self.next
            && now >= at
        {
            self.to = to;
            self.next = None;
        }
        let w = if self.opening { SPRING_OPEN } else { SPRING_SHUT };
        let dt = dt_ms / 1000.0;
        let e = self.p - self.to;
        let c = self.v + w * e;
        let k = (-w * dt).exp();
        self.p = (self.to + (e + c * dt) * k).clamp(0.0, 1.0);
        self.v = (self.v - w * c * dt) * k;
        if self.next.is_none() && (self.p - self.to).abs() <= 0.002 {
            self.p = self.to;
            self.v = 0.0;
        }
    }

    /// Where it is: 0 shut, 1 open.
    pub fn p(&self) -> f64 {
        self.p
    }

    /// Its speed, per second.
    pub fn speed(&self) -> f64 {
        self.v
    }

    /// Where it will come to rest.
    pub fn target(&self) -> f64 {
        self.next.map_or(self.to, |(_, to)| to)
    }

    pub fn moving(&self) -> bool {
        self.next.is_some() || self.p != self.to
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Runs it in frames of 4 ms, as the page was measured, up to `until`.
    fn run(s: &mut Spring, from: f64, until: f64) {
        let mut now = from;
        while now < until - 1e-9 {
            now += 4.0;
            s.step(now);
        }
    }

    #[test]
    fn opens_from_rest_as_the_formula_says() {
        // p(t) = 1 - (1 + 21t) e^(-21t)
        let mut s = Spring::at_rest(0.0);
        s.aim(0.0, 0.0, 1.0);
        let mut now = 0.0;
        for (t, want) in [
            (40.0, 0.206),
            (80.0, 0.501),
            (120.0, 0.717),
            (160.0, 0.849),
            (240.0, 0.961),
        ] {
            run(&mut s, now, t);
            now = t;
            assert!((s.p() - want).abs() < 0.001, "{t}: {} vs {want}", s.p());
        }
    }

    #[test]
    fn shuts_from_rest_as_the_formula_says() {
        // p(t) = (1 + 29t) e^(-29t)
        let mut s = Spring::at_rest(1.0);
        s.aim(0.0, 0.0, 0.0);
        run(&mut s, 0.0, 80.0);
        let t = 0.080f64;
        let want = (1.0 + 29.0 * t) * (-29.0 * t).exp();
        assert!((s.p() - want).abs() < 1e-9, "{} vs {want}", s.p());
    }

    #[test]
    fn comes_to_rest_and_stays() {
        let mut s = Spring::at_rest(0.0);
        s.aim(0.0, 0.0, 1.0);
        run(&mut s, 0.0, 1000.0);
        assert_eq!(s.p(), 1.0);
        assert_eq!(s.speed(), 0.0);
        assert!(!s.moving());
    }

    #[test]
    fn turned_round_it_keeps_its_speed() {
        let mut s = Spring::at_rest(0.0);
        s.aim(0.0, 0.0, 1.0);
        run(&mut s, 0.0, 60.0);
        let (p, v) = (s.p(), s.speed());
        assert!(v > 0.0);
        s.aim(60.0, 0.0, 0.0);
        s.step(64.0);
        // still rising for a moment, then it comes back
        assert!(s.p() > p, "{} after {p}", s.p());
        assert!(s.speed() < v);
        run(&mut s, 64.0, 1000.0);
        assert_eq!(s.p(), 0.0);
    }

    #[test]
    fn a_late_start_waits_but_counts_as_moving() {
        let mut s = Spring::at_rest(0.0);
        s.aim(0.0, 16.0, 1.0);
        assert!(s.moving());
        assert_eq!(s.target(), 1.0);
        run(&mut s, 0.0, 12.0);
        assert_eq!(s.p(), 0.0);
        run(&mut s, 12.0, 16.0);
        assert!(s.p() > 0.0);
    }

    #[test]
    fn a_hitch_does_not_make_it_leap() {
        let mut a = Spring::at_rest(0.0);
        a.aim(0.0, 0.0, 1.0);
        a.step(500.0);
        let mut b = Spring::at_rest(0.0);
        b.aim(0.0, 0.0, 1.0);
        b.step(LONGEST_FRAME_MS);
        assert_eq!(a.p(), b.p());
    }

    #[test]
    fn a_key_puts_it_there_at_once() {
        let mut s = Spring::at_rest(0.0);
        s.aim(0.0, 0.0, 1.0);
        s.jump(1.0);
        assert_eq!(s.p(), 1.0);
        assert!(!s.moving());
    }
}
