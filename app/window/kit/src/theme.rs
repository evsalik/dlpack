//! The window's colours, and fading a group of things as one.

use gpui::{Rgba, rgb};

/// Window, title bar, heading, main tabs.
pub const BASE: u32 = 0x1a1a1a;
/// The panel under the main tabs.
pub const PANEL: u32 = 0x232323;
/// The window's edge, a choice's plate, thin lines, a hovered title button.
pub const FILL: u32 = 0x3b3b3b;
/// A switch's track when off, a slider's track, a number box.
pub const WELL: u32 = 0x121212;
/// Main text and the lines under tabs. Off-white, never pure white.
pub const INK: u32 = 0xdedede;
/// Secondary text.
pub const MID: u32 = 0xa0a0a0;
/// The outline of what is in the game now.
pub const LINE: u32 = 0x6a6a6a;
/// The accent, a calm green, for the few things that matter most: Install, the bar while files go into the game, a
/// switch that is on.
pub const ACCENT: u32 = 0x307a4f;
/// Install under the pointer.
pub const ACCENT_UP: u32 = 0x378356;
/// Words on the accent.
pub const ON_ACCENT: u32 = 0xffffff;
/// The accent as words, lines and dots, lighter than the button so that they show on the panel: what is
/// recommended, what is new, the FPS an install added.
pub const ACCENT_INK: u32 = 0x51a371;
/// Orange, only for the word behind a value that is highly not recommended.
pub const WARNING: u32 = 0xcf9b24;
/// A switch's knob when off.
pub const KNOB_OFF: u32 = 0x7c7c7c;
/// A switch's knob when on, a row's name under the pointer.
pub const WHITE: u32 = 0xffffff;
/// A title button held down.
pub const PRESSED: u32 = 0x4a4a4a;
/// The outlines in the key of the marks, a slider's fill.
pub const GREY: u32 = 0x8c8c8c;

/// A plate at rest in a panel, and on [`BASE`] under the heading and in the title bar. Under the pointer it is
/// [`FILL`].
pub const PLATE: u32 = 0x323232;
pub const PLATE_ON_BASE: u32 = 0x2b2b2b;
/// A plate at rest on a lit row.
pub const PLATE_ON_LIGHT: u32 = 0x454545;
/// A plate held down.
pub const PLATE_DOWN: u32 = 0x444444;
/// A plate that cannot be pressed now, and its words.
pub const PLATE_OFF: u32 = 0x292929;
pub const PLATE_OFF_ON_BASE: u32 = 0x1f1f1f;
pub const OFF_INK: u32 = 0x6f6f6f;
/// Words with an arrow behind them, at rest.
pub const ARROW_WORDS: u32 = 0xc4c4c4;
/// The plate that comes up behind words with an arrow: white this strong under the pointer, and held down.
pub const ARROW_HOVER: f32 = 0.08;
pub const ARROW_PRESSED: f32 = 0.12;

/// The light on a row under the pointer, and held down.
pub const LIGHT_HOVER: f32 = 0.043;
pub const LIGHT_PRESSED: f32 = 0.078;

/// A colour of the list above.
pub fn col(hex: u32) -> Rgba {
    rgb(hex)
}

/// A colour of the list above, see-through.
pub fn col_a(hex: u32, alpha: f32) -> Rgba {
    let mut c = rgb(hex);
    c.a = alpha;
    c
}

/// From `a` (0) to `b` (1).
pub fn mix(a: Rgba, b: Rgba, t: f32) -> Rgba {
    let t = t.clamp(0.0, 1.0);
    Rgba {
        r: a.r + (b.r - a.r) * t,
        g: a.g + (b.g - a.g) * t,
        b: a.b + (b.b - a.b) * t,
        a: a.a + (b.a - a.a) * t,
    }
}

/// The same colour, more see-through.
pub fn thinned(mut c: Rgba, share: f32) -> Rgba {
    c.a *= share.clamp(0.0, 1.0);
    c
}

/// How well words in one colour can be read on the other: WCAG's contrast, 1 to 21.
pub fn contrast(a: Rgba, b: Rgba) -> f32 {
    let light = |c: Rgba| {
        let one = |v: f32| {
            if v <= 0.04045 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * one(c.r) + 0.7152 * one(c.g) + 0.0722 * one(c.b) + 0.05
    };
    let (a, b) = (light(a), light(b));
    a.max(b) / a.min(b)
}

/// Fades a group of things as one, such as a row with its name and its switch.
///
/// GPUI has no opacity for a group: with a see-through knob the accent under it would show. So
/// shapes that lie on one another are painted solid, mixed towards the flat colour behind the
/// group, and only text is made see-through.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fade {
    /// 0 not there, 1 fully there.
    pub share: f32,
    /// The flat colour behind the group.
    pub behind: Rgba,
}

impl Fade {
    /// Fully there, on the panel.
    pub fn none() -> Self {
        Self {
            share: 1.0,
            behind: rgb(PANEL),
        }
    }

    /// `share` there, on something of the colour `behind`.
    pub fn new(share: f32, behind: u32) -> Self {
        Self {
            share: share.clamp(0.0, 1.0),
            behind: rgb(behind),
        }
    }

    /// For a shape that has other shapes of the group on or under it.
    pub fn solid(&self, c: Rgba) -> Rgba {
        if c.a < 1.0 {
            thinned(c, self.share)
        } else {
            mix(self.behind, c, self.share)
        }
    }

    /// For text, and for anything see-through.
    pub fn ink(&self, c: Rgba) -> Rgba {
        thinned(c, self.share)
    }
}

impl Default for Fade {
    fn default() -> Self {
        Self::none()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn contrast_is_wcags() {
        // the second is the lightest grey that passes for words on white, by WebAIM's checker
        for (a, b, is) in [
            (0x000000, WHITE, 21.0),
            (0x767676, WHITE, 4.54),
            (WHITE, 0x767676, 4.54),
        ] {
            let has = contrast(col(a), col(b));
            assert!((has - is).abs() < 0.005, "{a:06x} on {b:06x}: {has}");
        }
    }

    /// WCAG wants 4.5 to 1 for words, and 3 to 1 for marks and for what a control is told by.
    #[test]
    fn the_accent_can_be_read_and_seen() {
        for (what, front, behind, least) in [
            ("an FPS figure, \"New\"", ACCENT_INK, PANEL, 4.5),
            ("the line under a picked choice", ACCENT_INK, FILL, 3.0),
            ("the knob of a switch that is on", WHITE, ACCENT, 3.0),
            ("Install in the window", ACCENT, BASE, 3.0),
        ] {
            let has = contrast(col(front), col(behind));
            assert!(has >= least, "{what}: {has:.2}");
        }
    }

    /// WCAG wants 4.5 to 1 for words.
    #[test]
    fn a_warning_can_be_read() {
        let lit_row = mix(col(PANEL), col(WHITE), LIGHT_PRESSED);
        for (place, behind) in [("a list", col(PANEL)), ("the question", lit_row)] {
            let has = contrast(col(WARNING), behind);
            assert!(has >= 4.5, "in {place}: {has:.2}");
        }
    }

    #[test]
    fn mixing_and_fading() {
        let half = mix(col(0x000000), col(0xffffff), 0.5);
        assert!((half.r - 0.5).abs() < 0.01 && half.a == 1.0);
        assert_eq!(mix(col(BASE), col(INK), 7.0), col(INK));
        let f = Fade::new(0.5, PANEL);
        // a solid shape stays solid, text gets see-through
        assert_eq!(f.solid(col(ACCENT)).a, 1.0);
        assert_eq!(f.ink(col(INK)).a, 0.5);
        assert_eq!(f.solid(col_a(WHITE, 0.2)).a, 0.1);
        // as it is drawn, with 8 bits a colour: the sum itself may be off by a hair
        let drawn = |c: Rgba| u32::from(c);
        assert_eq!(drawn(Fade::none().solid(col(ACCENT))), drawn(col(ACCENT)));
        assert_eq!(drawn(Fade::new(0.0, PANEL).solid(col(ACCENT))), drawn(col(PANEL)));
    }
}
