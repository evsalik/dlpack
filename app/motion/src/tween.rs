use crate::Bez;

/// One number that moves by the rules of a CSS transition.
///
/// A new target starts from the value it has at that moment with the new curve; the speed is
/// not kept. Turning back to where it set out from shortens the time, as browsers do, so a
/// quick second click does not take the full time for a short way.
#[derive(Clone, Copy, Debug)]
pub struct Tween {
    from: f64,
    to: f64,
    t0: f64,
    ms: f64,
    bez: Bez,
    /// CSS "reversing shortening factor".
    k: f64,
    /// CSS "reversing-adjusted start value".
    back_to: f64,
}

impl Tween {
    pub fn at_rest(v: f64) -> Self {
        Self {
            from: v,
            to: v,
            t0: 0.0,
            ms: 0.0,
            bez: Bez::LINEAR,
            k: 1.0,
            back_to: v,
        }
    }

    /// Where it is going.
    pub fn target(&self) -> f64 {
        self.to
    }

    /// How long the running move takes in all, after any shortening.
    pub fn duration(&self) -> f64 {
        self.ms
    }

    fn progress(&self, now: f64) -> f64 {
        if self.ms <= 0.0 {
            1.0
        } else {
            ((now - self.t0) / self.ms).clamp(0.0, 1.0)
        }
    }

    pub fn value(&self, now: f64) -> f64 {
        let p = self.progress(now);
        if p >= 1.0 {
            self.to
        } else {
            self.from + (self.to - self.from) * self.bez.at(p)
        }
    }

    pub fn moving(&self, now: f64) -> bool {
        self.progress(now) < 1.0
    }

    /// There at once: a change made by a key, or the first layout.
    pub fn set(&mut self, v: f64) {
        *self = Self::at_rest(v);
    }

    /// Sets out for `to`, as CSS does when the computed value changes. The same target again
    /// does not start it anew.
    pub fn go(&mut self, now: f64, to: f64, ms: f64, bez: Bez) {
        if to == self.to {
            return;
        }
        let current = self.value(now);
        if self.moving(now) && to == self.back_to {
            let eased = self.bez.at(self.progress(now));
            let k = (eased * self.k + (1.0 - self.k)).abs().clamp(0.0, 1.0);
            let old_end = self.to;
            *self = Self {
                from: current,
                to,
                t0: now,
                ms: ms * k,
                bez,
                k,
                back_to: old_end,
            };
        } else if current == to {
            self.set(to);
        } else {
            *self = Self {
                from: current,
                to,
                t0: now,
                ms,
                bez,
                k: 1.0,
                back_to: current,
            };
        }
    }

    /// [`Tween::go`], or [`Tween::set`] when the change came from a key.
    pub fn go_or_set(&mut self, now: f64, to: f64, ms: f64, bez: Bez, at_once: bool) {
        if at_once {
            self.set(to);
        } else {
            self.go(now, to, ms, bez);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn runs_from_where_it_is_to_the_end() {
        let mut t = Tween::at_rest(0.0);
        assert!(!t.moving(0.0));
        t.go(100.0, 1.0, 150.0, Bez::EASE);
        assert_eq!(t.value(100.0), 0.0);
        assert!(t.moving(249.0));
        assert!((t.value(175.0) - Bez::EASE.at(0.5)).abs() < 1e-12);
        assert_eq!(t.value(250.0), 1.0);
        assert!(!t.moving(250.0));
    }

    #[test]
    fn the_same_target_does_not_start_it_again() {
        let mut t = Tween::at_rest(0.0);
        t.go(0.0, 1.0, 150.0, Bez::EASE);
        let half = t.value(75.0);
        t.go(75.0, 1.0, 150.0, Bez::EASE);
        assert_eq!(t.value(75.0), half);
        assert_eq!(t.value(150.0), 1.0);
    }

    #[test]
    fn turning_back_takes_less_time_and_does_not_jump() {
        let mut t = Tween::at_rest(0.0);
        t.go(0.0, 1.0, 150.0, Bez::LINEAR);
        t.go(50.0, 0.0, 150.0, Bez::LINEAR);
        assert!((t.value(50.0) - 1.0 / 3.0).abs() < 1e-9);
        assert!((t.duration() - 50.0).abs() < 1e-9);
        assert_eq!(t.value(100.0), 0.0);
    }

    #[test]
    fn a_third_place_takes_the_full_time() {
        let mut t = Tween::at_rest(0.0);
        t.go(0.0, 1.0, 150.0, Bez::LINEAR);
        t.go(50.0, 5.0, 150.0, Bez::LINEAR);
        assert_eq!(t.duration(), 150.0);
        assert!(t.moving(199.0));
    }

    #[test]
    fn a_key_puts_it_there_at_once() {
        let mut t = Tween::at_rest(0.0);
        t.go_or_set(0.0, 1.0, 150.0, Bez::EASE, true);
        assert_eq!(t.value(0.0), 1.0);
        assert!(!t.moving(0.0));
    }
}
