//! What the window asks of the installer, as plain Rust calls. The page asked for the same through Tauri commands
//! (../shell/src/desktop.rs); there is no window, no page and no Tauri in here.
//!
//! Every call blocks: it reads files, waits for the network or for the game. The window makes them away from its own
//! thread. Answers have the types of the window's model (`dlpack_model`).
//!
//! [`Desk`] does that for it: it holds the model, makes the calls on threads of its own and brings back the answers.

mod change;
mod desk;
mod keep;
pub mod marks;
mod pictures;
mod read;
mod same;
mod shown;
mod update;
mod wait;

use dlpack_core::download::{Downloader, HttpDownloader};
use dlpack_shell::Mods;
use dlpack_shell::modnames::ModNames;
use dlpack_shell::previews::Previews;
use dlpack_shell::run;
use dlpack_shell::setup::Options;
use dlpack_shell::shortcut::{self, StartMenu};
use dlpack_shell::wait::{EVERY, Waits, game_running};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::time::Duration;

pub use change::OnStep;
pub use desk::{Ask, Desk, PictureReader};
pub use dlpack_shell::VERSION;

/// The command line, as far as the installer needs it.
#[derive(Default)]
pub struct Start {
    pub options: Options,
    /// --pack: that folder is the pack, and nothing is looked for or downloaded.
    pub pack: Option<PathBuf>,
    /// --drawn: the old version, which started this one, waits for this file.
    pub drawn: Option<PathBuf>,
    /// --open: what is pressed as soon as the window is up, "install", "plan", "about" or a tab.
    pub open: Option<String>,
    /// --news, for tests only: a changelog of the app that stands instead of its own, the first entry's
    /// version as the version shown. A screen walk compares pictures, and these words change with every release.
    pub news: Option<PathBuf>,
}

pub struct Engine {
    mods: Mods,
    drawn: Option<PathBuf>,
    open: Option<String>,
    /// The version and changelog shown, where they are not the program's own.
    shown: Option<(String, Vec<dlpack_shell::pack::Entry>)>,
    /// None where this start of the app leaves the Start menu alone.
    menu: Option<StartMenu>,
    /// Is Deadlock running?
    running: Box<dyn Fn() -> bool + Send + Sync>,
    /// Between two looks at that.
    every: Duration,
    waits: Waits,
    /// Something is written to the game, or the program is replaced.
    changing: AtomicBool,
    checking: AtomicBool,
    net: Box<dyn Downloader + Send + Sync>,
    /// False for the builds for review: they never replace themselves, what is downloaded would not be one of them.
    app_updates: bool,
    /// The program an update replaces. None: the running one.
    program: Option<PathBuf>,
    /// The pictures of the settings. None with --pack.
    previews: Option<Previews>,
    /// The names GameBanana gives mods. None with --pack.
    names: Option<ModNames>,
    /// The last look for updates ended so that pictures may be fetched.
    pictures_may_come: AtomicBool,
    /// No picture is fetched right now.
    pictures_wait: AtomicBool,
}

impl Engine {
    pub fn new(start: Start) -> Engine {
        let mods = Mods::new(start.options, start.pack);
        let menu = shortcut::of_this_start(mods.store.as_ref(), mods.options.sandbox.is_some(), false);
        let previews = mods.store.as_ref().map(Previews::new);
        let names = mods.store.as_ref().map(ModNames::new);
        Engine {
            mods,
            drawn: start.drawn,
            open: start.open,
            shown: start.news.and_then(|file| {
                let text = std::fs::read_to_string(file).ok()?;
                let news = dlpack_shell::pack::parse_changelog(&text);
                Some((news.first()?.0.clone(), news))
            }),
            menu,
            running: Box::new(game_running),
            every: EVERY,
            waits: Waits::default(),
            changing: AtomicBool::new(false),
            checking: AtomicBool::new(false),
            net: Box::new(HttpDownloader),
            app_updates: !run::PRACTICE_ONLY,
            program: None,
            previews,
            names,
            pictures_may_come: AtomicBool::new(false),
            pictures_wait: AtomicBool::new(false),
        }
    }

    /// Reads this PC on a thread of its own, so that [`Desk`] has it sooner. The program asks for it before it
    /// starts the window system, which takes a while. It only reads.
    pub fn read_ahead(self: &Arc<Self>) {
        let engine = self.clone();
        std::thread::spawn(move || {
            // whoever needs the answer asks again and hears of a crash there
            let _ = caught(|| engine.mods.read_ahead());
            marks::mark("read ahead: done");
        });
    }

    /// The same engine with another way to GitHub: a server on this PC, for tests. Such an app also replaces itself.
    pub fn with_net(self, net: impl Downloader + Send + Sync + 'static) -> Engine {
        Engine {
            net: Box::new(net),
            app_updates: true,
            ..self
        }
    }

    /// The same engine for another program than the running one, for tests: an update replaces that one.
    pub fn with_program(self, exe: PathBuf) -> Engine {
        Engine {
            program: Some(exe),
            ..self
        }
    }

    /// The same engine with another answer to whether Deadlock runs, for tests. It is asked for more often.
    pub fn with_game(self, running: impl Fn() -> bool + Send + Sync + 'static) -> Engine {
        Engine {
            running: Box::new(running),
            every: Duration::from_millis(20),
            ..self
        }
    }

    /// The same engine with another Start menu, for tests.
    pub fn with_menu(self, menu: StartMenu) -> Engine {
        Engine {
            menu: Some(menu),
            ..self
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
