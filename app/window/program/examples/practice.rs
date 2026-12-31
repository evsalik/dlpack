//! The app with another internet and another game than the real ones, to see what it does without a connection, with
//! a slow one, and while Deadlock runs. Only with `--sandbox`; the other options are the app's.
//!
//!     cargo run -p dlpack-window --example practice -- --sandbox <folder>
//!
//! `DLP_UPDATE_SERVER` names a server on this PC that is asked instead of GitHub ("http://127.0.0.1:PORT/", see
//! `dlpack_shell::update::Redirect`); without it there is no connection. Deadlock runs while the file named by
//! `DLP_GAME_RUNNING` is there. `DLP_START_MENU` names a folder that plays the Start menu.
//!
//! `walk/fuzz.py` presses, drags and types in this program.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use dlpack_core::download::HttpDownloader;
use dlpack_engine::Engine;
use dlpack_model::View;
use dlpack_shell::language;
use dlpack_shell::shortcut::{Menu, StartMenu};
use dlpack_shell::update::{Redirect, Store};
use dlpack_window::Args;
use dlpack_words::Lang;

/// A text file with the program's path in it, in place of a shortcut.
struct Pretend(PathBuf);

impl Menu for Pretend {
    fn target(&self) -> Result<Option<PathBuf>, String> {
        Ok(std::fs::read_to_string(&self.0).ok().map(PathBuf::from))
    }

    fn write(&self, exe: &Path) -> Result<(), String> {
        std::fs::write(&self.0, exe.to_string_lossy().as_bytes()).map_err(|e| e.to_string())
    }

    fn delete(&self) -> Result<(), String> {
        std::fs::remove_file(&self.0).map_err(|e| e.to_string())
    }
}

fn main() {
    let mut args = Args::read(std::env::args_os().skip(1));
    let sandbox = args.start.options.sandbox.clone().expect("a --sandbox");
    // as the app: the language asked for on this start, else the one chosen before
    let store = dlpack_shell::store(Some(&sandbox));
    let lang = args.lang.as_deref().and_then(Lang::from_code);
    dlpack_words::set(lang.unwrap_or_else(|| language::at_start(store.as_ref().map(|s| s.dir.as_path()))));
    // nobody listens there: as without a connection
    let server = std::env::var("DLP_UPDATE_SERVER").unwrap_or_else(|_| "http://127.0.0.1:9/".into());
    let game = std::env::var_os("DLP_GAME_RUNNING").map(PathBuf::from);
    let mut engine = Engine::new(std::mem::take(&mut args.start))
        .with_net(Redirect {
            inner: HttpDownloader,
            server,
        })
        .with_game(move || game.as_ref().is_some_and(|file| file.exists()));
    if let (Some(menu), Ok(exe)) = (std::env::var_os("DLP_START_MENU"), std::env::current_exe()) {
        let entry = Pretend(PathBuf::from(menu).join("Deadlock Pack.txt"));
        engine = engine.with_menu(StartMenu::new(Box::new(entry), exe, Store::new(sandbox)));
    }
    let engine = Arc::new(engine);
    // as the app: a version downloaded last time takes over before there is a window
    if engine.start_waiting_update() {
        return;
    }
    engine.read_ahead();
    dlpack_window::run(args, Some(engine), View::default());
}
