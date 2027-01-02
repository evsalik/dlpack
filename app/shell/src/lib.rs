//! The program around the installer: the mods it fetches, updates, the PC it reads and what the player is told.
//! The window (`app/window`) asks for all of it through `app/engine`.

pub mod back;
#[allow(dead_code)]
mod changelog;
pub mod details;
pub mod fetch;
pub mod gain;
pub mod keep;
pub mod language;
pub mod modnames;
pub mod own;
pub mod own_words;
pub mod pack;
#[allow(dead_code)]
mod pc;
pub mod previews;
pub mod run;
pub mod screens;
pub mod setup;
pub mod shortcut;
pub mod trouble;
pub mod update;
pub mod wait;
pub mod window;

use crate::fetch::Fetch;
use crate::setup::{Options, Session};
use dlpack_core::download::Downloader;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard};
use std::time::Duration;

/// The app's version. Whatever draws the window says this one, not a number of its own.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// The folder for what the app downloads: the practice folder, else %LOCALAPPDATA%\DeadlockPack.
pub fn store(sandbox: Option<&Path>) -> Option<update::Store> {
    let dir = match sandbox {
        Some(dir) => std::path::absolute(dir).ok()?,
        None => {
            PathBuf::from(std::env::var_os("LOCALAPPDATA").filter(|v| !v.is_empty())?).join("DeadlockPack")
        }
    };
    Some(update::Store::new(dir))
}

/// The pack to start with: the downloaded set in use. None on a PC that has fetched nothing yet. A development build
/// also takes a folder next to the program; the program that is shipped must not (an old pack folder lying there
/// would keep it from fetching).
pub fn pack_dir(store: Option<&update::Store>) -> Option<PathBuf> {
    store
        .and_then(fetch::current)
        .map(|(_, set)| set.join("pack"))
        .or_else(|| cfg!(debug_assertions).then(pack::Pack::find).flatten())
}

/// What the window has of the mods, for both kinds of front end: the session once there is a pack to read, and the
/// fetching until then.
pub struct Mods {
    pub options: Options,
    /// --pack: that folder is the pack, and nothing is fetched.
    pub pack: Option<PathBuf>,
    pub store: Option<update::Store>,
    held: Mutex<Held>,
    fetching: AtomicBool,
}

#[derive(Default)]
struct Held {
    session: Option<Session>,
    /// The stand-in of a set that is being fetched.
    view: Option<PathBuf>,
}

impl Mods {
    pub fn new(options: Options, pack: Option<PathBuf>) -> Mods {
        let store = match &pack {
            Some(_) => None,
            None => store(options.sandbox.as_deref()),
        };
        Mods {
            options,
            pack,
            store,
            held: Mutex::default(),
            fetching: AtomicBool::new(false),
        }
    }

    fn held(&self) -> MutexGuard<'_, Held> {
        self.held.lock().unwrap_or_else(|p| p.into_inner())
    }

    /// The pack on this PC, without the one being fetched.
    fn saved(&self) -> Option<PathBuf> {
        self.pack.clone().or_else(|| pack_dir(self.store.as_ref()))
    }

    /// True on a PC that has no pack to read yet.
    pub fn nothing_to_read(&self) -> bool {
        self.saved().is_none() && self.held().view.is_none()
    }

    /// Runs `work` on the session, which is made on the first call. Ok(None): there is nothing to read yet.
    pub fn with<T>(&self, work: impl FnOnce(&mut Session) -> T) -> Result<Option<T>, String> {
        let mut held = self.held();
        if held.session.is_none() {
            let Some(dir) = self.saved().or_else(|| held.view.clone()) else {
                return Ok(None);
            };
            held.session = Some(Session::new(self.options.clone(), dir)?);
        }
        Ok(held.session.as_mut().map(work))
    }

    /// Makes the session before it is asked for, so that a program can read this PC while its window is being made.
    /// It only reads: after a change that was cut off nothing is done here, because the first call of
    /// [`Mods::with`] finishes that one. What goes wrong is met and told there, too.
    pub fn read_ahead(&self) {
        let backups = setup::backup_root(&self.options);
        if backups.is_some_and(|root| !dlpack_core::install::back::unfinished_in(&root)) {
            let _ = self.with(|_| ());
        }
    }

    /// Fetches the set for a PC that has none that works. Every step is passed to `on`; the session is switched
    /// before the page hears of the view or the finished set. A second call while one runs does nothing.
    pub fn fetch(
        &self,
        net: &(dyn Downloader + Sync),
        app: &str,
        delay: Duration,
        on: &mut dyn FnMut(Fetch),
    ) {
        let Some(store) = &self.store else {
            return on(Fetch::Ready);
        };
        if self.fetching.swap(true, Ordering::SeqCst) {
            return;
        }
        fetch::run(store, net, app, delay, &mut |event, dir| {
            let switched = match (&event, dir) {
                (Fetch::View, dir) => {
                    let mut held = self.held();
                    held.view = dir.clone();
                    // a second try: the session still reads the first try's stand-in
                    match (held.session.as_mut(), dir) {
                        (Some(s), Some(dir)) => s.use_pack(&dir),
                        _ => Ok(()),
                    }
                }
                (Fetch::Ready, Some(dir)) => {
                    let mut held = self.held();
                    held.view = None;
                    held.session.as_mut().map_or(Ok(()), |s| s.use_pack(&dir))
                }
                _ => Ok(()),
            };
            match switched {
                Ok(()) => on(event),
                Err(why) => on(Fetch::Failed { why }),
            }
        });
        self.fetching.store(false, Ordering::SeqCst);
    }

    /// The serial a check compares with. None while the mods are being fetched, or before there are any.
    pub fn shown_serial(&self) -> Option<u64> {
        if self.fetching.load(Ordering::SeqCst) {
            return None;
        }
        self.with(|s| s.pack.serial).ok().flatten()
    }

    /// Switches to a set that a check downloaded.
    pub fn use_newer(&self) -> Result<(), String> {
        let Some((index, set)) = self.store.as_ref().and_then(fetch::current) else {
            return Ok(());
        };
        let mut held = self.held();
        match held.session.as_mut() {
            Some(s) if index.serial > s.pack.serial => s.use_pack(&set.join("pack")),
            _ => Ok(()),
        }
    }

    /// The pack folder the window is reading, for tidying round it.
    pub fn in_use(&self) -> Option<PathBuf> {
        let shown = self.held().session.as_ref().map(|s| s.pack.dir.clone());
        shown.or_else(|| self.saved())
    }
}
