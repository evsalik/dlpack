use dlpack_model::action::{Cue, Focus};
use dlpack_model::flow::Copied;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// What only the window itself can do. The desk hands these out with [`super::Desk::asks`], in order.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub enum Ask {
    /// Something comes into view with a movement of its own.
    Cue(Cue),
    /// Where the keyboard focus goes.
    Focus(Focus),
    /// The focus goes to the first choice of this row.
    FocusRow(String),
    /// The cursor goes into the width box, and what is in it is selected.
    FocusSize,
    /// This text goes into the clipboard. Answer: `Act::Copied` with the same `what`.
    Copy { what: Copied, text: String },
    /// Answer: `Act::Paste` with the clipboard's text.
    ReadClipboard,
    /// The player chooses the game's folder in Windows' own window, which opens at this one. Answer:
    /// [`super::Desk::picked`].
    PickFolder(Option<PathBuf>),
    /// The app ends now.
    Close,
}
