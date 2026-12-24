//! A panel too high for the screen: the window shows as much of it as there is room for and the rest scrolls,
//! as on the 1.3.x page. The rules are those of the list of versions (`dlpack_text::scroll`). No window is
//! needed for this.

use dlpack_text::scroll::Scroll;

/// So much of a panel is always seen, however low the screen.
const LEAST_ROOM: f32 = 48.0;

/// How much is seen of a panel `whole` px high that begins `top` px under the window's upper edge, where the
/// window can be `tallest` px high. `None` when all of it is seen.
pub fn room(tallest: f32, top: f32, whole: f32) -> Option<f32> {
    let room = (tallest - top).max(LEAST_ROOM);
    (whole > room + 0.5).then_some(room)
}

/// What the last picture had of a panel that is not seen whole.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Cut {
    shown: f32,
    whole: f32,
}

impl Cut {
    fn most(&self) -> f32 {
        (self.whole - self.shown).max(0.0)
    }
}

/// How far the open panel is scrolled.
#[derive(Debug, Default)]
pub struct Scrolled {
    scroll: Scroll,
    cut: Option<Cut>,
}

impl Scrolled {
    /// Another panel begins at its top.
    pub fn reset(&mut self) {
        *self = Scrolled::default();
    }

    /// To be called in every picture with a panel: `shown` px are seen of its `whole`, or all of it. Says how
    /// far the panel is scrolled in this picture.
    pub fn place(&mut self, shown: Option<f32>, whole: f32, now: f64) -> f32 {
        self.cut = shown.map(|shown| Cut { shown, whole });
        let Some(cut) = self.cut else {
            self.scroll = Scroll::default();
            return 0.0;
        };
        if self.scroll.at(now) > cut.most() {
            // the panel got shorter, or the screen higher
            self.scroll.jump(cut.most(), cut.most());
        }
        self.scroll.at(now).clamp(0.0, cut.most())
    }

    pub fn moving(&self, now: f64) -> bool {
        self.scroll.moving(now)
    }

    /// One step of the wheel, `by` px down.
    pub fn wheel(&mut self, by: f32, now: f64) {
        if let Some(cut) = self.cut {
            self.scroll.wheel(by, cut.most(), now);
        }
    }

    /// At once, `by` px down: a touchpad.
    pub fn shift(&mut self, by: f32, now: f64) {
        if let Some(cut) = self.cut {
            self.scroll.jump(self.scroll.at(now) + by, cut.most());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_panel_is_cut_only_where_the_screen_is_too_low() {
        assert_eq!(room(1040.0, 144.0, 420.0), None);
        assert_eq!(room(564.0, 144.0, 420.0), None);
        assert_eq!(room(563.0, 144.0, 420.0), Some(419.0));
        assert_eq!(room(300.0, 144.0, 420.0), Some(156.0));
        // a screen lower than the window's head
        assert_eq!(room(120.0, 144.0, 420.0), Some(LEAST_ROOM));
        // a height that is not a whole number of the screen's pixels is no reason to scroll
        assert_eq!(room(564.0, 144.0, 420.4), None);
    }

    #[test]
    fn the_wheel_goes_no_further_than_the_end() {
        let mut s = Scrolled::default();
        assert_eq!(s.place(Some(156.0), 420.0, 0.0), 0.0);
        s.wheel(100.0, 0.0);
        assert_eq!(s.place(Some(156.0), 420.0, 120.0), 100.0);
        for _ in 0..5 {
            s.wheel(100.0, 120.0);
        }
        assert_eq!(s.place(Some(156.0), 420.0, 240.0), 264.0);
        s.shift(-1000.0, 240.0);
        assert_eq!(s.place(Some(156.0), 420.0, 240.0), 0.0);
    }

    #[test]
    fn a_panel_that_gets_shorter_stays_in_sight() {
        let mut s = Scrolled::default();
        s.place(Some(156.0), 420.0, 0.0);
        s.shift(264.0, 0.0);
        assert_eq!(s.place(Some(156.0), 300.0, 0.0), 144.0);
        // all of it is seen again: it stands at its top, and stays there when it is cut once more
        assert_eq!(s.place(None, 150.0, 0.0), 0.0);
        s.wheel(100.0, 0.0);
        assert_eq!(s.place(Some(156.0), 420.0, 500.0), 0.0);
    }

    #[test]
    fn another_panel_begins_at_its_top() {
        let mut s = Scrolled::default();
        s.place(Some(156.0), 420.0, 0.0);
        s.shift(200.0, 0.0);
        s.reset();
        assert_eq!(s.place(Some(156.0), 420.0, 0.0), 0.0);
    }
}
