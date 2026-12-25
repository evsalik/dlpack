//! A panel too high for the screen: the window shows as much of it as there is room for and the rest scrolls,
//! as on the 1.3.x page. The rules are those of the list of versions (`dlpack_text::scroll`). No window is
//! needed for this.

use dlpack_text::scroll::{Scroll, dragged, key, thumb};

/// So much of a panel is always seen, however low the screen.
const LEAST_ROOM: f32 = 48.0;
/// So much stays free around what has the focus when the panel moves for it.
const AIR: f32 = 6.0;

/// How much is seen of a panel `whole` px high that begins `top` px under the window's upper edge, where the
/// window can be `tallest` px high. `None` when all of it is seen.
pub fn room(tallest: f32, top: f32, whole: f32) -> Option<f32> {
    let room = (tallest - top).max(LEAST_ROOM);
    (whole > room + 0.5).then_some(room)
}

/// What the last picture had of a panel that is not seen whole.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Cut {
    /// Where the panel begins under the window's upper edge.
    top: f32,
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
    /// How far the panel was scrolled in the last picture.
    drawn: f32,
    /// The bar's handle is held: where the pointer took it, and how far the panel was scrolled then.
    held: Option<(f32, f32)>,
}

impl Scrolled {
    /// Another panel begins at its top.
    pub fn reset(&mut self) {
        *self = Scrolled::default();
    }

    /// To be called in every picture with a panel, which begins `top` px under the window's upper edge:
    /// `shown` px are seen of its `whole`, or all of it. Says how far the panel is scrolled in this picture.
    pub fn place(&mut self, top: f32, shown: Option<f32>, whole: f32, now: f64) -> f32 {
        self.cut = shown.map(|shown| Cut { top, shown, whole });
        let Some(cut) = self.cut else {
            self.reset();
            return 0.0;
        };
        if self.scroll.at(now) > cut.most() {
            // the panel got shorter, or the screen higher
            self.scroll.jump(cut.most(), cut.most());
        }
        self.drawn = self.scroll.at(now).clamp(0.0, cut.most());
        self.drawn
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

    /// What has got the focus lay from `top` to `foot` px under the window's upper edge in the last picture.
    /// The panel moves just as far as it takes to see all of it, as a browser does, and not at all when it
    /// is seen. Of something higher than there is room for, the top is seen.
    pub fn show(&mut self, top: f32, foot: f32, now: f64) {
        let Some(cut) = self.cut else { return };
        // where it is in the panel
        let top = top - cut.top + self.drawn - AIR;
        let foot = foot - cut.top + self.drawn + AIR;
        let at = self.scroll.at(now);
        let to = if top < at {
            top
        } else if foot > at + cut.shown {
            top.min(foot - cut.shown)
        } else {
            return;
        };
        self.scroll.jump(to, cut.most());
    }

    /// A key that nothing in the window took: the arrows, Page Up and Down, Home and End move the panel.
    /// True when it was one of them.
    pub fn key(&mut self, name: &str, now: f64) -> bool {
        let Some(cut) = self.cut else { return false };
        // Space is for what has the focus
        let to = match name {
            "space" => None,
            _ => key(name, false, self.scroll.at(now), cut.shown, cut.whole),
        };
        if let Some(to) = to {
            self.scroll.jump(to, cut.most());
        }
        to.is_some()
    }

    /// Where the bar's handle begins under the panel's top and how long it is, with the 4 px around what is
    /// seen of it. `None` when the panel is seen whole.
    pub fn handle(&self, now: f64) -> Option<(f32, f32)> {
        let cut = self.cut?;
        thumb(cut.shown, cut.whole, self.scroll.at(now).clamp(0.0, cut.most()))
    }

    pub fn held(&self) -> bool {
        self.held.is_some()
    }

    /// A press on the bar, `y` px under the window's upper edge: the handle is taken, a press beside it goes
    /// on by a page.
    pub fn press(&mut self, y: f32, now: f64) {
        let (Some(cut), Some((top, long))) = (self.cut, self.handle(now)) else {
            return;
        };
        let (at, y, page) = (self.scroll.at(now), y - cut.top, cut.shown * 0.875);
        let to = if y < top {
            at - page
        } else if y > top + long {
            at + page
        } else {
            self.held = Some((y, at));
            at
        };
        self.scroll.jump(to, cut.most());
    }

    /// The pointer moved, wherever it is. True when that moved the panel or let the handle go.
    pub fn pointer(&mut self, y: f32, released: bool) -> bool {
        let (Some(cut), Some((from, at))) = (self.cut, self.held) else {
            return false;
        };
        if released {
            self.held = None;
        } else {
            let by = y - cut.top - from;
            self.scroll
                .jump(at + dragged(cut.shown, cut.whole, by), cut.most());
        }
        true
    }

    /// The button is up. True when the handle was held.
    pub fn release(&mut self) -> bool {
        self.held.take().is_some()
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
        assert_eq!(s.place(144.0, Some(156.0), 420.0, 0.0), 0.0);
        s.wheel(100.0, 0.0);
        assert_eq!(s.place(144.0, Some(156.0), 420.0, 120.0), 100.0);
        for _ in 0..5 {
            s.wheel(100.0, 120.0);
        }
        assert_eq!(s.place(144.0, Some(156.0), 420.0, 240.0), 264.0);
        s.shift(-1000.0, 240.0);
        assert_eq!(s.place(144.0, Some(156.0), 420.0, 240.0), 0.0);
    }

    #[test]
    fn a_panel_that_gets_shorter_stays_in_sight() {
        let mut s = Scrolled::default();
        s.place(144.0, Some(156.0), 420.0, 0.0);
        s.shift(264.0, 0.0);
        assert_eq!(s.place(144.0, Some(156.0), 300.0, 0.0), 144.0);
        // all of it is seen again: it stands at its top, and stays there when it is cut once more
        assert_eq!(s.place(144.0, None, 150.0, 0.0), 0.0);
        s.wheel(100.0, 0.0);
        assert_eq!(s.place(144.0, Some(156.0), 420.0, 500.0), 0.0);
    }

    #[test]
    fn the_handle_is_dragged_and_a_press_beside_it_goes_on_by_a_page() {
        let mut s = Scrolled::default();
        assert_eq!(s.handle(0.0), None);
        s.place(144.0, Some(160.0), 480.0, 0.0);
        // a third is seen, so the handle is a third of the bar
        let (top, long) = s.handle(0.0).unwrap();
        assert_eq!(top, 0.0);
        assert!((long - 160.0 / 3.0).abs() < 0.01);
        // under the handle: a page on
        s.press(144.0 + 150.0, 0.0);
        assert!(!s.held());
        assert_eq!(s.place(144.0, Some(160.0), 480.0, 0.0), 140.0);
        // on the handle, then down by as much as the bar has left: the end
        let (top, long) = s.handle(0.0).unwrap();
        s.press(144.0 + top + 5.0, 0.0);
        assert!(s.held());
        assert!(s.pointer(144.0 + top + 5.0 + (160.0 - long - top), false));
        assert_eq!(s.place(144.0, Some(160.0), 480.0, 0.0), 320.0);
        // far above the window: the top, and the handle is still held
        assert!(s.pointer(-500.0, false));
        assert_eq!(s.place(144.0, Some(160.0), 480.0, 0.0), 0.0);
        // the button came up outside the window
        assert!(s.pointer(-500.0, true));
        assert!(!s.held() && !s.pointer(10.0, false) && !s.release());
    }

    #[test]
    fn keys_move_a_panel_that_is_cut() {
        let mut s = Scrolled::default();
        s.place(144.0, None, 150.0, 0.0);
        assert!(!s.key("pagedown", 0.0));
        s.place(144.0, Some(160.0), 480.0, 0.0);
        assert!(s.key("pagedown", 0.0));
        assert_eq!(s.place(144.0, Some(160.0), 480.0, 0.0), 140.0);
        assert!(s.key("down", 0.0) && s.key("end", 0.0));
        assert_eq!(s.place(144.0, Some(160.0), 480.0, 0.0), 320.0);
        assert!(s.key("home", 0.0));
        assert_eq!(s.place(144.0, Some(160.0), 480.0, 0.0), 0.0);
        assert!(!s.key("space", 0.0) && !s.key("a", 0.0) && !s.key("tab", 0.0));
    }

    #[test]
    fn what_gets_the_focus_comes_into_sight() {
        let mut s = Scrolled::default();
        let at = |s: &mut Scrolled| s.place(144.0, Some(160.0), 480.0, 0.0);
        // a panel that is seen whole does not move
        s.place(144.0, None, 150.0, 0.0);
        s.show(400.0, 430.0, 0.0);
        assert_eq!(s.place(144.0, None, 150.0, 0.0), 0.0);
        // seen already: it stays
        at(&mut s);
        s.show(144.0 + 50.0, 144.0 + 80.0, 0.0);
        assert_eq!(at(&mut s), 0.0);
        // under the foot, 200 to 230 px down the panel: it comes to the foot, with some air
        s.show(144.0 + 200.0, 144.0 + 230.0, 0.0);
        assert_eq!(at(&mut s), 230.0 + AIR - 160.0);
        // above the top now, 20 to 50 px down the panel
        s.show(144.0 + 20.0 - 76.0, 144.0 + 50.0 - 76.0, 0.0);
        assert_eq!(at(&mut s), 20.0 - AIR);
        // the last thing of the panel: its end, no further
        s.show(144.0 + 450.0 - 14.0, 144.0 + 478.0 - 14.0, 0.0);
        assert_eq!(at(&mut s), 320.0);
        // higher than there is room for: its top
        s.show(144.0 + 100.0 - 320.0, 144.0 + 400.0 - 320.0, 0.0);
        assert_eq!(at(&mut s), 100.0 - AIR);
        // the first thing: the very top
        s.show(144.0 + 2.0 - 94.0, 144.0 + 30.0 - 94.0, 0.0);
        assert_eq!(at(&mut s), 0.0);
    }

    #[test]
    fn another_panel_begins_at_its_top() {
        let mut s = Scrolled::default();
        s.place(144.0, Some(156.0), 420.0, 0.0);
        s.shift(200.0, 0.0);
        s.reset();
        assert_eq!(s.place(144.0, Some(156.0), 420.0, 0.0), 0.0);
    }
}
