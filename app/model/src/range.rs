//! The FPS of a number of one's own: nothing is guessed, the row says what its two neighbours say.

use crate::read::percent;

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
        return first.map(|x| format!("{} FPS", minus(&x)));
    }
    let word = |x: Option<String>| x.map_or_else(|| "0".to_string(), |x| minus(&x));
    Some(format!("{} to {} FPS", word(first), word(second)))
}

fn minus(figure: &str) -> String {
    figure.replace('-', "\u{2212}")
}
