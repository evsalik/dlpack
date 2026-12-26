//! A height that jumps, shown as one that glides.

use crate::{LONGEST_FRAME_MS, WINDOW_OPEN, WINDOW_SHUT};

/// At rest: nearer than this, in px of the design, and slower than [`STILL`] per second.
const NEAR: f64 = 0.4;
const STILL: f64 = 20.0;

/// Holds only the distance that is left to a height, so that what moves by itself (a picture that opens) is
/// followed exactly and without lag. Add [`Settle::off`] to the true height to get the one to draw.
///
/// Critically damped towards 0, by [`WINDOW_OPEN`] while it grows and [`WINDOW_SHUT`] while it shrinks. A new
/// jump half way keeps the speed, so that nothing leaps.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Settle {
    off: f64,
    v: f64,
    last: f64,
    opening: bool,
}

impl Settle {
    /// The true height changed: `by` is the true height before minus the new one, so that what is shown,
    /// the true height and [`Settle::off`], does not move in this moment.
    pub fn jump(&mut self, now: f64, by: f64) {
        // from rest the time counts from here, or the first step would leap
        if !self.moving() {
            self.last = now;
        }
        self.off += by;
        self.opening = self.off < 0.0;
    }

    /// One frame: moves it on to `now`.
    pub fn step(&mut self, now: f64) {
        let dt = (now - self.last).clamp(0.0, LONGEST_FRAME_MS) / 1000.0;
        self.last = now;
        if !self.moving() {
            return;
        }
        let w = if self.opening { WINDOW_OPEN } else { WINDOW_SHUT };
        let c = self.v + w * self.off;
        let k = (-w * dt).exp();
        self.off = (self.off + c * dt) * k;
        self.v = (self.v - w * c * dt) * k;
        if self.off.abs() < NEAR && self.v.abs() < STILL {
            self.stop();
        }
    }

    /// There at once: a change made by a key, or another screen.
    pub fn stop(&mut self) {
        self.off = 0.0;
        self.v = 0.0;
    }

    /// What to add to the true height.
    pub fn off(&self) -> f64 {
        self.off
    }

    pub fn moving(&self) -> bool {
        self.off != 0.0 || self.v != 0.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Runs it in frames of `step` ms up to `until`.
    fn run(s: &mut Settle, from: f64, until: f64, step: f64) {
        let mut now = from;
        while now < until - 1e-9 {
            now = (now + step).min(until);
            s.step(now);
        }
    }

    /// The time at which only `share` of a jump of 243 px is left.
    fn there(opening: bool, share: f64) -> f64 {
        let by = if opening { -243.0 } else { 243.0 };
        let mut s = Settle::default();
        s.jump(0.0, by);
        let mut now = 0.0;
        while s.off().abs() > 243.0 * share {
            now += 1.0;
            s.step(now);
        }
        now
    }

    #[test]
    fn opening_and_shutting_take_their_times() {
        for (opening, share, want) in [
            (true, 0.1, 124.0),
            (true, 0.02, 186.0),
            (false, 0.1, 90.0),
            (false, 0.02, 135.0),
        ] {
            let got = there(opening, share);
            assert!((got - want).abs() <= 5.0, "{opening} {share}: {got}");
        }
    }

    #[test]
    fn from_rest_it_never_goes_past_the_end() {
        for by in [-243.0, 243.0] {
            let mut s = Settle::default();
            s.jump(0.0, by);
            for ms in 1..600 {
                s.step(f64::from(ms));
                assert!(s.off() * by >= 0.0, "{ms}: {}", s.off());
            }
            assert!(!s.moving());
        }
    }

    #[test]
    fn the_length_of_the_frames_does_not_matter() {
        let at = |step: f64| {
            let mut s = Settle::default();
            s.jump(0.0, -243.0);
            run(&mut s, 0.0, 100.0, step);
            s.off()
        };
        assert!((at(2.0) - at(4.0)).abs() < 0.5);
        assert!((at(2.0) - at(16.7)).abs() < 0.5);
    }

    #[test]
    fn a_second_jump_half_way_keeps_the_speed_and_nothing_leaps() {
        let mut s = Settle::default();
        s.jump(0.0, -243.0);
        run(&mut s, 0.0, 60.0, 4.0);
        // the window is at 243 + off, the height it goes to is 243
        let (shown, v) = (243.0 + s.off(), s.v);
        // back to the height it came from: what was shown, minus that
        s.jump(60.0, 243.0 - 0.0);
        assert_eq!(s.v, v);
        assert!((s.off() - shown).abs() < 1e-9);
        s.step(64.0);
        assert!((s.off() - shown).abs() < 8.0, "{} against {shown}", s.off());
    }

    #[test]
    fn a_hitch_counts_as_one_long_frame() {
        let mut a = Settle::default();
        a.jump(0.0, -243.0);
        a.step(500.0);
        let mut b = Settle::default();
        b.jump(0.0, -243.0);
        b.step(LONGEST_FRAME_MS);
        assert_eq!(a.off(), b.off());
    }
}
