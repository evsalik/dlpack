//! "Use everything recommended" and its way back: the list stays, only the link under it gets other words, and
//! the values change their colour.

use dlpack_kit::motion::{WORD_MS, arrived};
use dlpack_model::flow::Link;

use crate::Ink;

/// How far under its place the link starts.
const RISE: f64 = 6.0;

/// Milliseconds since the links changed places. `None`: long ago.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Swapped(pub Option<f64>);

impl Swapped {
    /// Whether this link is one of a pair that take each other's place.
    pub fn link(act: Link) -> bool {
        matches!(act, Link::Reset | Link::Undo | Link::Use | Link::Mine)
    }

    /// How far the link has come, 0 to 1, and how far under its place it is.
    pub fn rise(self) -> (f32, f32) {
        let share = self.0.map_or(1.0, |ms| arrived(ms, 0.0, WORD_MS));
        (share as f32, ((1.0 - share) * RISE) as f32)
    }

    /// The colour a value in the link's list comes from, and how far it is on its way to its own.
    pub fn value(self, act: Link, ink: Ink) -> Option<(Ink, f32)> {
        let ms = self.0.filter(|ms| *ms < WORD_MS)?;
        let from = match (act, ink) {
            (Link::Undo, Ink::Past) => Ink::Ink,
            (Link::Reset, Ink::Ink) => Ink::Mid,
            _ => return None,
        };
        Some((from, (ms / WORD_MS) as f32))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_link_rises_and_only_the_picks_change_colour() {
        assert_eq!(Swapped(None).rise(), (1.0, 0.0));
        assert_eq!(Swapped(Some(0.0)).rise(), (0.0, 6.0));
        assert_eq!(Swapped(Some(200.0)).rise(), (1.0, 0.0));
        let half = Swapped(Some(100.0));
        assert_eq!(half.value(Link::Undo, Ink::Past), Some((Ink::Ink, 0.5)));
        assert_eq!(half.value(Link::Reset, Ink::Ink), Some((Ink::Mid, 0.5)));
        assert_eq!(half.value(Link::Reset, Ink::Mid), None);
        assert_eq!(half.value(Link::Mine, Ink::Ink), None);
        assert_eq!(Swapped(Some(200.0)).value(Link::Undo, Ink::Past), None);
    }
}
