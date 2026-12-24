//! Lengths of the design in the window's own pixels.
//!
//! Every size in this kit is written as the 1.3.x page had it, in CSS px. The system's display
//! scaling is GPUI's business; on top of it the app can be asked to draw everything bigger or
//! smaller (`--scale`), and that factor is applied here.

use std::sync::atomic::{AtomicU32, Ordering};

use gpui::{
    App, DefiniteLength, Div, IntoElement, Pixels, RenderOnce, Styled, Window, div, prelude::*, px, relative,
};

static ZOOM: AtomicU32 = AtomicU32::new(0x3f80_0000); // 1.0

/// The factor everything is drawn by, beside the display's own scaling. 1 unless asked for.
pub fn zoom() -> f32 {
    f32::from_bits(ZOOM.load(Ordering::Relaxed))
}

pub(crate) fn set_zoom(zoom: f32) {
    ZOOM.store(zoom.clamp(0.5, 3.0).to_bits(), Ordering::Relaxed);
}

/// A length of the design in the window's pixels. Use it for every size and place.
pub fn z(v: f32) -> Pixels {
    px(v * zoom())
}

static SCREEN: AtomicU32 = AtomicU32::new(0x3f80_0000); // 1.0

/// The display's own scaling of the window that is being drawn: 1.5 at 150 %. [`crate::Kit::frame`]
/// keeps it.
pub fn screen() -> f32 {
    f32::from_bits(SCREEN.load(Ordering::Relaxed))
}

pub(crate) fn set_screen(scale: f32) {
    if scale.is_finite() && scale > 0.0 {
        SCREEN.store(scale.to_bits(), Ordering::Relaxed);
    }
}

/// So many of the screen's own pixels, whatever the scaling.
pub fn dots(n: f32) -> Pixels {
    px(n / screen())
}

/// A place of the design on the pixel of the screen that the 1.3.x page had it on: a half goes up, as
/// in Chrome. With [`z`] GPUI lets a half go down, which at 150 % is 1 px higher for every odd place.
/// For a single thing that stands on such a place, the text of a tab; not for what is stacked.
pub fn z_up(v: f32) -> Pixels {
    dots(half_up(v * zoom() * screen()))
}

/// How much lower than its true place the whole window is drawn, in the screen's own pixels: too little
/// to see, and enough that a place exactly between two pixels goes to the lower one, as in Chrome.
const TIP: f32 = 1.0 / 64.0;

/// Something at its true place, ready to be put into what it stands in. It takes no children and no style
/// any more: they would go to the frame around it, which begins somewhere else.
#[derive(IntoElement)]
pub struct Placed(Div);

impl RenderOnce for Placed {
    fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
        self.0
    }
}

/// What can stand at its true place: every styled element.
pub trait Place: IntoElement + Styled + Sized {
    /// This at its true place, `top` px of the design under the top of what it is put into, with the
    /// fraction of a screen pixel that the place has. Call it last.
    ///
    /// GPUI rounds every length to whole pixels of the screen before it lays things out, so what stands
    /// in a row, in a panel, in the window loses a part of a pixel at each of them: up to 2 px at 125 %.
    /// What is a share of something else it does not round, and it adds such places up exactly and
    /// rounds only their sum, as Chrome does. So the element is put into a frame one screen pixel high,
    /// and its top is a share of that. The frame is as wide as what it is put into, and nothing of it is
    /// seen or touched.
    ///
    /// What is inside counts on from the true place. A `z(..)` in there still rounds by itself, which
    /// is right for 0 and for what only takes room; the height of what has an edge or a colour is
    /// given with [`tall`].
    fn at(self, top: f32) -> Placed {
        let frame = div()
            .absolute()
            .left_0()
            .top_0()
            .w_full()
            .h(dots(1.0))
            .child(self.absolute().top(tall(top)));
        Placed(frame)
    }

    /// The window's content from its corner, `up` whole pixels of the screen above it: what all the
    /// true places inside are counted from.
    fn at_corner(self, up: f32) -> Placed {
        self.at((TIP - up) / (zoom() * screen()))
    }
}

impl<E: IntoElement + Styled> Place for E {}

/// `what` with its corner `x`, `y` px of the design from the corner of what it is put into, at its true
/// place: see [`Place::at`].
pub fn spot(x: f32, y: f32, what: impl IntoElement) -> Placed {
    div().left(z(x)).child(what).at(y)
}

/// A height of the design with its fraction, for what is then put [`Place::at`] its place and for nothing else: it is a
/// share of that frame's one screen pixel.
pub fn tall(height: f32) -> DefiniteLength {
    relative(height * zoom() * screen())
}

pub(crate) fn half_up(v: f32) -> f32 {
    (v + 0.5).floor()
}

#[cfg(test)]
mod tests {
    use super::*;

    // Where GPUI puts what stands in one `at` after the other: it adds the shares up and rounds the sum
    // once, a half toward zero.
    fn landed(places: &[f32], scale: f32) -> f32 {
        let sum = places.iter().fold(TIP, |sum, place| sum + place * scale);
        (sum - 0.5).ceil()
    }

    // The switches of the first four rows of the Mods panel, measured in Chrome with the page of 1.3.2 at
    // four scalings: what is above the panel, the panel's bar, the rows above, the switch in its row.
    #[test]
    fn places_in_one_another_are_rounded_once_as_in_chrome() {
        let page = [
            (1.0, [231.0, 273.0, 315.0, 357.0]),
            (1.25, [289.0, 341.0, 394.0, 446.0]),
            (1.5, [347.0, 410.0, 473.0, 536.0]),
            (1.75, [404.0, 478.0, 551.0, 625.0]),
        ];
        for (scale, rows) in page {
            for (n, row) in rows.into_iter().enumerate() {
                let places = [168.0, 52.0, n as f32 * 42.0, 5.0, 6.0];
                assert_eq!(landed(&places, scale), row, "row {n} at {scale}");
            }
        }
    }

    #[test]
    fn a_half_goes_up_as_in_chrome() {
        // the text of a main tab stands 13 px under its top: 19.5 at 150 %
        assert_eq!(half_up(13.0 * 1.5), 20.0);
        assert_eq!(half_up(13.0), 13.0);
        assert_eq!(half_up(13.0 * 1.25), 16.0);
        assert_eq!(half_up(8.0 * 1.5), 12.0);
    }
}
