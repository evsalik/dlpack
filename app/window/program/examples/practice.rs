//! The app with another internet and another game than the real ones, to see what it does without a connection, with
//! a slow one, and while Deadlock runs. Only with `--sandbox`; the other options are the app's.
//!
//!     cargo run -p dlpack-window --example practice -- --sandbox <folder>
//!
//! `DLP_UPDATE_SERVER` names a server on this PC that is asked instead of GitHub ("http://127.0.0.1:PORT/", see
//! `dlpack_shell::update::Redirect`); without it there is no connection. Deadlock runs while the file named by
//! `DLP_GAME_RUNNING` is there.

use std::path::PathBuf;
use std::sync::Arc;

use dlpack_core::download::HttpDownloader;
use dlpack_engine::Engine;
use dlpack_model::View;
use dlpack_shell::update::Redirect;
use dlpack_window::Args;

fn main() {
    let mut args = Args::read(std::env::args_os().skip(1));
    assert!(args.start.options.sandbox.is_some(), "give a --sandbox");
    // nobody listens there: as without a connection
    let server = std::env::var("DLP_UPDATE_SERVER").unwrap_or_else(|_| "http://127.0.0.1:9/".into());
    let game = std::env::var_os("DLP_GAME_RUNNING").map(PathBuf::from);
    let engine = Engine::new(std::mem::take(&mut args.start))
        .with_net(Redirect {
            inner: HttpDownloader,
            server,
        })
        .with_game(move || game.as_ref().is_some_and(|file| file.exists()));
    dlpack_window::run(args, Some(Arc::new(engine)), View::default());
}
