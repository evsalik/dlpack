//! The version behind the app's name. On the first start of a new version the old number stands there for a
//! moment, then the new one rises into its place in the accent and cools down.

use dlpack_kit::gpui::{App, Rgba, Window};
use dlpack_kit::motion::Bez;
use dlpack_kit::{ACCENT_INK, Key, Kit, col, mix, thinned};

/// How long the old number stands, and how long the new one takes, ms.
const OLD_MS: f64 = 600.0;
const NEW_MS: f64 = 1000.0;
/// The page's one curve over all of the new number's way.
const WAY: Bez = Bez::new(0.0, 0.0, 0.58, 1.0);
/// By these shares of the way it is in its place, and begins to cool down.
const THERE: f32 = 0.25;
const COOLS: f32 = 0.6;
/// How far below its place it sets out.
const RISE: f32 = 6.0;
/// The number is a little fainter than the name in front of it.
const FAINT: f32 = 0.75;

/// The version before this one, and how often it was told of: once.
#[derive(Default)]
pub struct Before {
    version: String,
    times: u64,
}

/// The number at one moment.
#[derive(Debug, PartialEq)]
pub struct Number {
    /// The old one still stands there.
    pub old: bool,
    accent: f32,
    strength: f32,
    /// How far below its place.
    pub down: f32,
}

/// `since`: ms since the window showed itself with news of an update. None: no update.
fn number(since: Option<f64>) -> Number {
    let rest = Number {
        old: false,
        accent: 0.0,
        strength: FAINT,
        down: 0.0,
    };
    let Some(since) = since.filter(|since| *since < OLD_MS + NEW_MS) else {
        return rest;
    };
    if since < OLD_MS {
        return Number { old: true, ..rest };
    }
    let way = WAY.at((since - OLD_MS) / NEW_MS) as f32;
    let there = (way / THERE).min(1.0);
    // it comes up to its full strength and gets fainter from there on
    let settled = ((way - THERE) / (1.0 - THERE)).max(0.0);
    Number {
        old: false,
        accent: 1.0 - ((way - COOLS) / (1.0 - COOLS)).max(0.0),
        strength: there * (1.0 - (1.0 - FAINT) * settled),
        down: (1.0 - there) * RISE,
    }
}

impl Before {
    pub fn told(&mut self, version: &str) {
        self.version = version.to_string();
        self.times += 1;
    }

    /// What stands there now. The old number begins with the window's first picture, and a key does not stop it.
    pub fn now(&self, window: &Window, cx: &App) -> Number {
        let since = Kit::of(cx).since_turn(Key::from("title-version"), self.times);
        if since.is_some_and(|since| since < OLD_MS + NEW_MS) {
            window.request_animation_frame();
        }
        number(since)
    }

    pub fn version(&self) -> &str {
        &self.version
    }
}

impl Number {
    /// `name`: the colour of the name in front of it.
    pub fn colour(&self, name: Rgba) -> Rgba {
        thinned(mix(name, col(ACCENT_INK), self.accent), self.strength)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Measured on the page of 1.3.x: ms after the number changed, how far below its place, how strong.
    const PAGE: [(f64, f32, f32); 8] = [
        (0.0, 6.0, 0.0),
        (50.0, 4.03, 0.329),
        (100.0, 2.15, 0.642),
        (150.0, 0.34, 0.943),
        (200.0, 0.0, 0.981),
        (300.0, 0.0, 0.935),
        (500.0, 0.0, 0.855),
        (850.0, 0.0, 0.762),
    ];

    #[test]
    fn the_new_number_comes_as_it_did_on_the_page() {
        for (ms, down, strength) in PAGE {
            let now = number(Some(OLD_MS + ms));
            assert!(
                (now.down - down).abs() < 0.03 && (now.strength - strength).abs() < 0.004,
                "{ms}: {now:?}"
            );
        }
        // in the accent at first; half way grey, as the page's 198,160,71 at 500 ms
        assert_eq!(number(Some(OLD_MS + 300.0)).accent, 1.0);
        let accent = number(Some(OLD_MS + 500.0)).accent;
        assert!(
            (accent - (222.0 - 198.0) / (222.0 - 192.0)).abs() < 0.03,
            "{accent}"
        );
    }

    #[test]
    fn the_old_number_stands_first_and_without_an_update_nothing_moves() {
        let old = number(Some(599.0));
        assert!(old.old && old.accent == 0.0 && old.down == 0.0 && old.strength == FAINT);
        let rest = number(None);
        assert!(!rest.old && rest.strength == FAINT);
        assert_eq!(number(Some(1600.0)), rest);
    }
}
