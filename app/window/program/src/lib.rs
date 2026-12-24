//! The Deadlock Pack window. It opens the window, owns the desk between the window and the installer
//! (`dlpack-engine`) and draws the model's view with the kit; `screens.rs` lists the screens it is made of.

pub mod args;
pub mod screen;
pub mod screens;

pub use args::Args;

/// The window is this wide, always, in px of the design.
pub const WIDTH: f32 = 560.0;
