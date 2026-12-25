//! How far the list of versions is scrolled. No window is needed for it. The program scrolls a panel that is
//! too high for the screen by the same rules.

/// "Earlier versions" moves the list up in this time.
const OPEN_MS: f64 = 320.0;
/// One step of the wheel.
const WHEEL_MS: f64 = 120.0;
/// The least height of the bar's handle, with the 4 px above and below that belong to it.
const LEAST_THUMB: f32 = 36.0;

#[derive(Clone, Copy, Debug, PartialEq)]
struct Glide {
    from: f32,
    to: f32,
    start: f64,
    ms: f64,
}

/// Where the list stands, in px of the design from its top.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Scroll {
    at: f32,
    glide: Option<Glide>,
}

impl Scroll {
    pub fn at(&self, now: f64) -> f32 {
        let Some(g) = self.glide else { return self.at };
        let left = 1.0 - ((now - g.start) / g.ms).clamp(0.0, 1.0);
        g.from + (g.to - g.from) * (1.0 - left * left * left) as f32
    }

    pub fn moving(&self, now: f64) -> bool {
        self.glide.is_some_and(|g| now - g.start < g.ms)
    }

    /// At once: a key, the bar, a touchpad.
    pub fn jump(&mut self, to: f32, most: f32) {
        *self = Scroll {
            at: to.clamp(0.0, most.max(0.0)),
            glide: None,
        };
    }

    /// The list shows by itself what there is to see.
    pub fn open(&mut self, to: f32, now: f64) {
        self.glide(to, now, OPEN_MS);
    }

    /// The wheel: further from where the last step was going to. It stops the opening where that is.
    pub fn wheel(&mut self, by: f32, most: f32, now: f64) {
        let from = match self.glide {
            Some(g) if g.ms == WHEEL_MS && self.moving(now) => g.to,
            _ => self.at(now),
        };
        self.glide((from + by).clamp(0.0, most.max(0.0)), now, WHEEL_MS);
    }

    fn glide(&mut self, to: f32, now: f64, ms: f64) {
        let from = self.at(now);
        *self = Scroll {
            at: to,
            glide: Some(Glide {
                from,
                to,
                start: now,
                ms,
            }),
        };
    }

    /// A press beside the list or on it: it stays where it is.
    pub fn hold(&mut self, now: f64) {
        self.at = self.at(now);
        self.glide = None;
    }
}

/// Top and height of the bar's handle in a list of this height, with the 4 px around what is seen of it. `None`
/// when there is nothing to scroll.
pub fn thumb(height: f32, full: f32, at: f32) -> Option<(f32, f32)> {
    if full <= height {
        return None;
    }
    let high = (height * height / full).max(LEAST_THUMB).min(height);
    Some(((height - high) * at / (full - height), high))
}

/// How far the list goes when the handle is dragged by `by`.
pub fn dragged(height: f32, full: f32, by: f32) -> f32 {
    match thumb(height, full, 0.0) {
        Some((_, high)) if high < height => by * (full - height) / (height - high),
        _ => 0.0,
    }
}

/// Where a key takes the list; `None` for a key that is not its own.
pub fn key(name: &str, shift: bool, at: f32, height: f32, full: f32) -> Option<f32> {
    let page = height * 0.875;
    Some(match name {
        "up" => at - 40.0,
        "down" => at + 40.0,
        "pageup" => at - page,
        "pagedown" => at + page,
        "space" if shift => at - page,
        "space" => at + page,
        "home" => 0.0,
        "end" => full,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_opens_as_the_page_did() {
        let mut s = Scroll::default();
        s.open(98.0, 1000.0);
        assert_eq!(s.at(1000.0), 0.0);
        assert_eq!(s.at(1160.0), 98.0 * 0.875);
        assert!(s.moving(1300.0) && !s.moving(1320.0));
        assert_eq!(s.at(1320.0), 98.0);
    }

    #[test]
    fn the_wheel_stops_the_opening_and_its_own_steps_add_up() {
        let mut s = Scroll::default();
        s.open(80.0, 0.0);
        s.wheel(100.0, 350.0, 160.0);
        assert_eq!(s.at(160.0), 70.0);
        s.wheel(100.0, 350.0, 200.0);
        assert_eq!(s.at(400.0), 270.0);
        s.wheel(100.0, 350.0, 400.0);
        assert_eq!(s.at(600.0), 350.0);
        s.wheel(-1000.0, 350.0, 600.0);
        s.hold(600.0);
        assert_eq!(s.at(900.0), 350.0);
    }

    #[test]
    fn the_handle_goes_from_end_to_end() {
        assert_eq!(thumb(170.0, 170.0, 0.0), None);
        let (top, high) = thumb(170.0, 520.0, 350.0).expect("a handle");
        assert!((top + high - 170.0).abs() < 0.01);
        assert!((high - 55.58).abs() < 0.01);
        assert_eq!(thumb(140.0, 5000.0, 0.0), Some((0.0, 36.0)));
        assert!((dragged(170.0, 520.0, 170.0 - high) - 350.0).abs() < 0.01);
    }

    #[test]
    fn keys_of_the_list() {
        assert_eq!(key("down", false, 10.0, 160.0, 500.0), Some(50.0));
        assert_eq!(key("space", true, 150.0, 160.0, 500.0), Some(10.0));
        assert_eq!(key("end", false, 0.0, 160.0, 500.0), Some(500.0));
        assert_eq!(key("tab", false, 0.0, 160.0, 500.0), None);
    }
}
