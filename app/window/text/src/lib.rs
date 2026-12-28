//! The model's blocks of text ([`dlpack_model::flow::Block`]) as the window shows them: a label with a list
//! beside it, a small heading, links.
//!
//! ```ignore
//! let height = TextBlocks::height(&kit, window, &panel.blocks);
//! TextBlocks::new(&panel.blocks).on_link(cx.listener(|this, link: &Link, _, cx| this.press(*link, cx)))
//! ```
//!
//! [`lay_out`] says where every piece of text stands. It knows no window, so tests hold it against the places
//! measured on the 1.3.x page. A block of a kind that is not drawn here takes no room.

mod answer;
mod arrival;
mod flow;
mod keys;
mod layout;
mod log;
mod look;
mod marks;
mod only;
mod read;
mod run;
pub mod scroll;
mod select;
mod swapped;
mod view;

pub use arrival::Arrival;
pub use keys::Command;
pub use layout::{LABEL_WIDTH, LEAD, LIST, Laid, LinkAt, LogAt, SwitchAt, WIDTH, holds_link, lay_out};
pub use log::{BAR_EDGE, BAR_WIDTH, THUMB, THUMB_HOVER, WHEEL_LINE, log_id};
pub use look::kit_look;
pub use run::{Ink, Measure, Run, Sep, Style};
pub use swapped::Swapped;
pub use view::{TextBlocks, link_id};
