//! What the Deadlock Pack window shows and what a click does. No window is in here: [`Model`] holds the state,
//! [`Action`] changes it, [`View`] is what a window draws.
//!
//! ```text
//! engine --Setup--> Model --view()--> View --> window
//!                     ^                          |
//!                     +------- Action -----------+
//! ```

// so that `tests/parity/as_page.rs` reads the same here and in the test programs
#[cfg(test)]
extern crate self as dlpack_model;

mod act;
pub mod action;
pub mod code;
pub mod exact;
pub mod flow;
pub mod model;
pub mod pack;
mod peek;
pub mod picks;
mod range;
mod read;
pub mod risk;
mod rows;
mod rules;
pub mod setup;
mod show;
mod tune;
pub mod val;
pub mod view;

pub use action::{Action, Effect, Pictures, Side};
pub use exact::Exact;
pub use flow::{Flow, State};
pub use model::{Model, Ui};
pub use pack::{Estimate, Group, Mod, Opt, PRESETS, Pack, Rec, Setting, Topic};
pub use peek::{folder_of, picture_folder};
pub use picks::{Picks, YOURS_MIP};
pub use setup::Setup;
pub use val::Val;
pub use view::{GraphicsPart, Panel, View};
