//! How things move in the Deadlock Pack window.
//!
//! The window toolkit of app 2.0 has no CSS, so the motion that the 1.3.x page got from its
//! style sheet is written here by hand, as plain numbers: no window toolkit in this crate, and
//! every time is in milliseconds on a clock that the caller owns. That makes it testable against
//! the numbers the page really produced in Chrome, and lets a test stop the clock.

mod bez;
mod elastic;
mod gentle;
mod settle;
mod spring;
mod times;
mod tween;

pub use bez::Bez;
pub use elastic::{Edge, Elastic, elastic_edges};
pub use gentle::{Gentle, LINE_AFTER_LINE_MS, RISE, Reveal, SOFT_EDGE, Unroll, reveal};
pub use settle::Settle;
pub use spring::{LONGEST_FRAME_MS, SPRING_OPEN, SPRING_SHUT, Spring, WINDOW_OPEN, WINDOW_SHUT};
pub use times::*;
pub use tween::Tween;
