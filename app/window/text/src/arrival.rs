//! How a panel's blocks come in when it opens.

use dlpack_kit::motion::{ARRIVE_DROP, ARRIVE_MS, ARRIVE_SLIDE, arrive_wait, arrived};

/// A panel that comes in: `ms` after it was opened.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Arrival {
    /// It is there.
    There,
    /// Another panel was open: this one slides in from the side its tab lies on, 1 from the right, -1 from the
    /// left, as one piece.
    Beside { ms: f64, side: f32 },
    /// No panel was open: its blocks drop in one after another.
    Below { ms: f64 },
}

impl Arrival {
    /// How far the nth block has come, 0 to 1, and how far to the right and down of its place it is.
    pub fn at(self, nth: usize) -> (f32, f32, f32) {
        let far = |share: f64, way: f64| ((1.0 - share) * way) as f32;
        match self {
            Arrival::There => (1.0, 0.0, 0.0),
            Arrival::Beside { ms, side } => {
                let share = arrived(ms, 0.0, ARRIVE_MS);
                (share as f32, side * far(share, ARRIVE_SLIDE), 0.0)
            }
            Arrival::Below { ms } => {
                let share = arrived(ms, arrive_wait(nth), ARRIVE_MS);
                (share as f32, 0.0, -far(share, ARRIVE_DROP))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_panel_comes_from_its_side_or_block_by_block() {
        assert_eq!(Arrival::There.at(3), (1.0, 0.0, 0.0));
        assert_eq!(Arrival::Beside { ms: 0.0, side: 1.0 }.at(4), (0.0, 10.0, 0.0));
        assert_eq!(Arrival::Beside { ms: 0.0, side: -1.0 }.at(4), (0.0, -10.0, 0.0));
        let below = Arrival::Below { ms: 40.0 };
        assert!(below.at(0).0 > below.at(1).0 && below.at(1).0 > 0.0);
        assert_eq!(below.at(2), (0.0, 0.0, -4.0));
        assert_eq!(Arrival::Below { ms: 400.0 }.at(40), (1.0, 0.0, 0.0));
    }
}
