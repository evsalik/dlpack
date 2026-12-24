//! The parts every screen of the Deadlock Pack window is drawn with.
//!
//! `README.md` beside this crate lists them and shows how a screen uses them. In short: call
//! [`Kit::install`] once, make the window's outermost element with [`root`], call
//! [`Kit::frame`] first in its `render`, and write every length with [`z`].

mod scale;
mod theme;

pub use dlpack_motion as motion;
pub use gpui;

pub use scale::{z, zoom};
pub use theme::*;
