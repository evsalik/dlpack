//! Lengths of the design in the window's own pixels.
//!
//! Every size in this kit is written as the 1.3.x page had it, in CSS px. The system's display
//! scaling is GPUI's business; on top of it the app can be asked to draw everything bigger or
//! smaller (`--scale`), and that factor is applied here.

use std::sync::atomic::{AtomicU32, Ordering};

use gpui::{Pixels, px};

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

pub(crate) fn half_up(v: f32) -> f32 {
    (v + 0.5).floor()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_half_goes_up_as_in_chrome() {
        // the text of a main tab stands 13 px under its top: 19.5 at 150 %
        assert_eq!(half_up(13.0 * 1.5), 20.0);
        assert_eq!(half_up(13.0), 13.0);
        assert_eq!(half_up(13.0 * 1.25), 16.0);
        assert_eq!(half_up(8.0 * 1.5), 12.0);
    }
}
