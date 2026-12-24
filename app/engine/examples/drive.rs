//! The desk without a window, for tests from outside: what a window would hand in comes as JSON lines, and after
//! everything that changes something a line says what a window would show.
//!
//!     cargo run -p dlpack-engine --example drive --features dlpack-shell/test-server -- --sandbox <folder>
//!
//! In: `{"act": <an Action>}`, `{"picked": "<folder>"}` (null for none), `"painted"`, `"close"`.
//! Out: `{"main": .., "open": .., "picks": .., "asks": [..]}`, see `MainView`, `Picks` and `Ask`.
//!
//! The options are those of the app: --sandbox, --pack, --game, --drawn, --open. As in the shell's headless.rs,
//! DLP_UPDATE_SERVER names a server on this PC to ask instead of GitHub (without it there is no connection), the game
//! runs while the file named by DLP_GAME_RUNNING is there, and DLP_START_MENU is a folder that plays the Start menu.
use dlpack_core::download::{Downloader, HttpDownloader, Response};
use dlpack_engine::{Desk, Engine, Start};
use dlpack_model::Action;
use dlpack_shell::shortcut::{Menu, StartMenu};
use dlpack_shell::update::{Redirect, Store};
use serde::Deserialize;
use serde_json::json;
use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{RecvTimeoutError, channel};
use std::time::Duration;

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum In {
    Act(Box<Action>),
    Picked(Option<PathBuf>),
    Painted,
    Close,
}

enum Woken {
    Line(String),
    News,
    /// Nobody writes any more.
    End,
}

/// Without a server to ask, every request fails as it does without a connection.
struct Nowhere;

impl Downloader for Nowhere {
    fn get(&self, _: &str, _: u64) -> Result<Response<'_>, String> {
        Err("no server".into())
    }

    fn pause(&self, _: Duration) {}
}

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

fn start() -> Start {
    let mut start = Start::default();
    let mut args = std::env::args_os().skip(1);
    while let Some(arg) = args.next() {
        let value = args.next().map(PathBuf::from);
        match arg.to_string_lossy().as_ref() {
            "--sandbox" => start.options.sandbox = value,
            "--pack" => start.pack = value,
            "--game" => start.options.game = value,
            "--drawn" => start.drawn = value,
            "--open" => start.open = value.map(|v| v.display().to_string()),
            other => panic!("unknown option {other}"),
        }
    }
    start
}

fn engine() -> Engine {
    let start = start();
    let store = start.options.sandbox.clone().map(Store::new);
    let mut engine = Engine::new(start);
    engine = match std::env::var("DLP_UPDATE_SERVER") {
        Ok(server) => engine.with_net(Redirect {
            inner: HttpDownloader,
            server,
        }),
        Err(_) => engine.with_net(Nowhere),
    };
    if let (Some(dir), Some(store), Ok(exe)) =
        (std::env::var_os("DLP_START_MENU"), store, std::env::current_exe())
    {
        let entry = Pretend(PathBuf::from(dir).join("Deadlock Pack.txt"));
        engine = engine.with_menu(StartMenu::new(Box::new(entry), exe, store));
    }
    engine
}

fn main() {
    let (to, woken) = channel();
    let news = to.clone();
    std::thread::spawn(move || {
        for line in std::io::stdin().lock().lines().map_while(Result::ok) {
            let _ = to.send(Woken::Line(line));
        }
        let _ = to.send(Woken::End);
    });
    let mut desk = Desk::new(Arc::new(engine()), move || {
        let _ = news.send(Woken::News);
    });
    loop {
        let changed = match woken.recv_timeout(desk.next().unwrap_or(Duration::from_secs(3600))) {
            Ok(Woken::Line(line)) => {
                match serde_json::from_str(&line) {
                    Ok(In::Act(action)) => desk.act(*action),
                    Ok(In::Picked(folder)) => desk.picked(folder),
                    Ok(In::Painted) => desk.painted(),
                    Ok(In::Close) => desk.close(),
                    Err(e) => panic!("{line}: {e}"),
                }
                true
            }
            Ok(Woken::News) | Err(RecvTimeoutError::Timeout) => desk.poll(),
            Ok(Woken::End) | Err(RecvTimeoutError::Disconnected) => return,
        };
        if !changed || !desk.started() {
            continue;
        }
        let model = desk.model();
        let mut line = json!({"main": desk.view().main, "open": model.ui.open, "picks": model.s});
        line["asks"] = json!(desk.asks());
        let mut out = std::io::stdout().lock();
        if writeln!(out, "{line}").and_then(|()| out.flush()).is_err() {
            return;
        }
    }
}
