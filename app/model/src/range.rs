//! The FPS of a number of one's own: nothing is guessed, the row says what its two neighbours say.

use crate::pack::{Pack, Setting};
use crate::picks::Picks;
use crate::read::percent;
use dlpack_words::tf;

/// Two percent figures as one text, "0 to +4% FPS", the smaller effect first. One where they read the same, None
/// where that one is nothing.
pub(crate) fn span(a: f64, b: f64) -> Option<String> {
    let (a, b) = if (b.abs(), b) < (a.abs(), a) {
        (b, a)
    } else {
        (a, b)
    };
    let (first, second) = (percent(a), percent(b));
    if first == second {
        return first.map(|x| tf!("{figure} FPS", figure = minus(&x)));
    }
    let word = |x: Option<String>| x.map_or_else(|| "0".to_string(), |x| minus(&x));
    Some(tf!("{from} to {to} FPS", from = word(first), to = word(second)))
}

fn minus(figure: &str) -> String {
    figure.replace('-', "\u{2212}")
}

impl Pack {
    /// What stands behind a number of one's own in its row. None where the pack has no figure for either side.
    pub(crate) fn own_gain(&self, s: &Picks, d: &Setting) -> Option<String> {
        let (low, high) = self.neighbours(s, d);
        let (low, high) = (low?, high?);
        if !low.figure && !high.figure {
            return None;
        }
        span(100.0 * (low.factor - 1.0), 100.0 * (high.factor - 1.0))
    }
}
