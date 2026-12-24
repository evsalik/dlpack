//! The model's blocks of text ([`dlpack_model::flow::Block`]) as the window shows them: a label with a list
//! beside it, a small heading, links.

mod flow;
mod run;

pub use run::{Ink, Measure, Run, Sep, Style};
