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
