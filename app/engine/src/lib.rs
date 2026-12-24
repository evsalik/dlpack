//! What the window asks of the installer, as plain Rust calls. The page asked for the same through Tauri commands
//! (../shell/src/desktop.rs); there is no window, no page and no Tauri in here.
//!
//! Every call blocks: it reads files, waits for the network or for the game. The window makes them away from its own
//! thread. Answers have the types of the window's model (`dlpack_model`).

mod read;
mod same;

use dlpack_shell::Mods;
use dlpack_shell::setup::Options;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::PathBuf;

pub use dlpack_shell::VERSION;

/// The command line, as far as the installer needs it.
#[derive(Default)]
pub struct Start {
    pub options: Options,
    /// --pack: that folder is the pack, and nothing is looked for or downloaded.
    pub pack: Option<PathBuf>,
    /// --drawn: the old version, which started this one, waits for this file.
    pub drawn: Option<PathBuf>,
}

pub struct Engine {
    mods: Mods,
    drawn: Option<PathBuf>,
}

impl Engine {
    pub fn new(start: Start) -> Engine {
        Engine {
            mods: Mods::new(start.options, start.pack),
            drawn: start.drawn,
        }
    }
}

/// Runs `work`. A crash in it ends the call and not the app: what it said is the error.
fn caught<T>(work: impl FnOnce() -> T) -> Result<T, String> {
    catch_unwind(AssertUnwindSafe(work)).map_err(|cause| {
        let text = cause.downcast_ref::<String>().map(String::as_str);
        let text = text.or_else(|| cause.downcast_ref::<&str>().copied());
        format!("The app crashed: {}", text.unwrap_or("no reason given"))
    })
}
