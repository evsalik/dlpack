//! The fixed times and distances of the window's small movements.

use crate::Bez;

/// What the pointer is on lights up in this time, and goes out in [`FADE_MS`]. With [`Bez::EASE`].
pub const LIGHT_MS: f64 = 80.0;
/// Every other fade of a colour or an opacity: a switch's gold, a link, one picture over another. With
/// [`Bez::EASE`].
pub const FADE_MS: f64 = 150.0;
/// A button pressed down to [`PRESSED_SCALE`] and let go. With [`Bez::OUT`].
pub const PRESS_MS: f64 = 120.0;
pub const PRESSED_SCALE: f64 = 0.97;
/// A panel that was closed goes. Linear.
pub const LEAVE_PANEL_MS: f64 = PRESS_MS;
/// Rows and panels coming in. With [`Bez::OUT`].
pub const ARRIVE_MS: f64 = 200.0;
/// One row after another, for the first five; the rest come with the fifth.
pub const ARRIVE_STEP_MS: f64 = 20.0;
/// From how far to the side a panel or a group's rows come, in px.
pub const ARRIVE_SLIDE: f64 = 10.0;
/// From how far above rows come when no panel was open, in px.
pub const ARRIVE_DROP: f64 = 4.0;
/// A changed word or number coming in. With [`Bez::OUT`].
pub const WORD_MS: f64 = 200.0;
/// From how far below (the number went up) or above (it went down), in px.
pub const WORD_RISE: f64 = 6.0;
/// The dot on a main tab, and the slower one on a group of mods. With [`Bez::EASE`].
pub const DOT_MS: f64 = 150.0;
pub const GROUP_DOT_MS: f64 = 300.0;
/// A dot grows from this share of its size while it fades in.
pub const DOT_SMALL: f64 = 0.6;

/// How far something that comes in has come: 0 not there yet, 1 in its place.
///
/// `since_ms` is the time since the change, `wait_ms` its own delay, `ms` how long it takes.
/// Draw it with this as its opacity and `(1 - arrived) * distance` off its place. Unlike a
/// [`crate::Tween`], a change half way starts it again from the first frame.
pub fn arrived(since_ms: f64, wait_ms: f64, ms: f64) -> f64 {
    if ms <= 0.0 {
        return 1.0;
    }
    Bez::OUT.at((since_ms - wait_ms) / ms)
}

/// The delay of the `nth` row (from 0) when rows come in one after another.
pub fn arrive_wait(nth: usize) -> f64 {
    nth.min(5) as f64 * ARRIVE_STEP_MS
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rows_come_one_after_another_and_all_arrive() {
        assert_eq!(arrive_wait(0), 0.0);
        assert_eq!(arrive_wait(3), 60.0);
        assert_eq!(arrive_wait(5), 100.0);
        assert_eq!(arrive_wait(40), 100.0);
        // the third row has not started when the first is half way
        assert_eq!(arrived(30.0, arrive_wait(2), ARRIVE_MS), 0.0);
        assert!(arrived(30.0, arrive_wait(0), ARRIVE_MS) > 0.5);
        assert_eq!(arrived(300.0, arrive_wait(5), ARRIVE_MS), 1.0);
    }

    #[test]
    fn it_starts_fast_and_ends_softly() {
        let quarter = arrived(50.0, 0.0, ARRIVE_MS);
        let last = arrived(200.0, 0.0, ARRIVE_MS) - arrived(150.0, 0.0, ARRIVE_MS);
        assert!(quarter > 0.6, "{quarter}");
        assert!(last < 0.05, "{last}");
        assert_eq!(arrived(10.0, 0.0, 0.0), 1.0);
    }
}
