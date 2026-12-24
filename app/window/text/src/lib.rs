//! The model's blocks of text ([`dlpack_model::flow::Block`]) as the window shows them: a label with a list
//! beside it, a small heading, links.
//!
//! [`lay_out`] says where every piece of text stands. It knows no window, so tests hold it against the places
//! measured on the 1.3.x page.

mod arrival;
mod flow;
mod layout;
mod run;

pub use arrival::Arrival;
pub use layout::{LABEL_WIDTH, LEAD, LIST, Laid, LinkAt, WIDTH, lay_out};
pub use run::{Ink, Measure, Run, Sep, Style};
