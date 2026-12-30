//! What the window shows while the pack is fetched, installed, undone and taken out: the head with
//! its big button, and the panels that belong to those states.
//!
//! Everything here is drawn from the model's [`dlpack_model::flow::MainView`] and answers with a
//! [`dlpack_model::Action`]. Nothing here decides anything.

mod bar;
mod button;
mod facts;
mod gain;
mod head;
mod intro;
pub mod lines;
mod panel;
mod para;
mod risk;

pub use bar::slice;
pub use button::{BUTTON_HEIGHT, BUTTON_WIDTH, GO, Go, OnAction};
pub use head::{Cues, Head, focus_key};
pub use intro::IntroPanel;
pub use panel::FlowPanel;
