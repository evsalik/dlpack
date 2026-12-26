//! New mods and new versions of the app: the first download, the look for something newer, and taking it into use.
use crate::{Engine, VERSION, caught, same::same};
use dlpack_model::Picks;
use dlpack_model::flow::{Fetch, Update};
use dlpack_shell::previews;
use dlpack_shell::run;
use dlpack_shell::trouble::{self, Places};
use dlpack_shell::update::{self, SwapError};
use dlpack_words::t;
use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::time::Duration;

impl Engine {
    /// Looks for a new app and new mods, and downloads them. The last news is the result. `asked`: the player pressed
    /// the button. Nothing is said while another look is under way, or with --pack.
    pub fn check(&self, asked: bool, on: &mut dyn FnMut(Update)) -> Result<(), String> {
        let Some(store) = &self.mods.store else {
            return Ok(());
        };
        if self.checking.swap(true, Ordering::SeqCst) {
            return Ok(());
        }
        let done = caught(|| {
            let have = update::Have {
                app: VERSION,
                mods: self.mods.shown_serial(),
                app_updates: self.app_updates,
            };
            let at = Places::downloads(Some(store));
            let mut follow = false;
            update::check_with(store, self.net.as_ref(), &have, asked, &mut |news| {
                follow = previews::may_follow(&news);
                if let Ok(news) = same(&trouble::update(news, &at)) {
                    on(news);
                }
            });
            self.pictures_may_come.store(follow, Ordering::SeqCst);
        });
        self.checking.store(false, Ordering::SeqCst);
        done
    }

    /// Fetches the mods on a PC that has none that work. At "view" and "ready" there is a new setup to read.
    pub fn fetch(&self, on: &mut dyn FnMut(Fetch)) -> Result<(), String> {
        caught(|| {
            let at = Places::downloads(self.mods.store.as_ref());
            let mut tell = |news| {
                if let Ok(news) = same(&trouble::fetch(news, &at)) {
                    on(news);
                }
            };
            self.mods
                .fetch(self.net.as_ref(), VERSION, Duration::ZERO, &mut tell);
        })
    }

    /// Switches to the mods a look has downloaded. The setup is to be read again afterwards.
    pub fn use_pack(&self) -> Result<(), String> {
        caught(|| self.mods.use_newer())?.map_err(|e| trouble::unread(&self.mods, &e))
    }

    fn exe(&self) -> Result<PathBuf, String> {
        let own = || std::env::current_exe().map_err(|e| e.to_string());
        self.program.clone().map_or_else(own, Ok)
    }

    /// Puts the downloaded version in place and starts it. Ok: its window is up, so this app ends now. `picks` are
    /// what is picked right now, for the new version; `at` is where the window stands, in the screen's pixels.
    pub fn restart(&self, picks: &Picks, at: Option<(i32, i32)>) -> Result<(), String> {
        let Some(store) = self.mods.store.as_ref().filter(|_| self.app_updates) else {
            return Err(t("This build does not replace itself.").into());
        };
        // no install may run, or start, while the program is replaced
        if self.changing.swap(true, Ordering::SeqCst) {
            return Err(t("An install is running.").into());
        }
        // in the player's words already
        let _lock = match run::lock() {
            Ok(lock) => lock,
            Err(refused) => {
                self.changing.store(false, Ordering::SeqCst);
                return Err(refused.why);
            }
        };
        let done = caught(|| {
            let exe = self.exe()?;
            let file = store.dir.join("picks.json");
            let _ = serde_json::to_vec(picks).map(|picks| std::fs::write(&file, picks));
            update::start_new(store, &exe, VERSION, at).map_err(|e| {
                let _ = std::fs::remove_file(&file);
                match e {
                    SwapError::Place(why) => why,
                    SwapError::Start(why) => {
                        // the window shows it now, not at the next look
                        let _ = store.change(|m| m.report = None);
                        why
                    }
                }
            })
        })
        .and_then(|done| done);
        // the way out stays shut after one that worked: nothing may begin before the app has ended
        if done.is_err() {
            self.changing.store(false, Ordering::SeqCst);
        }
        done.map_err(|e| trouble::update_text(&e, &Places::default()))
    }

    /// Before there is a window: a version downloaded last time takes over now. True when it did, then this app ends.
    pub fn start_waiting_update(&self) -> bool {
        let Some(store) = self.mods.store.as_ref().filter(|_| self.app_updates) else {
            return false;
        };
        // a new version started by an old one is already the one to run
        if self.drawn.is_some() {
            return false;
        }
        let Ok(exe) = self.exe() else {
            return false;
        };
        update::tidy(store, &exe);
        if store.staged_app(VERSION).is_none() {
            return false;
        }
        let Ok(_lock) = run::lock() else { return false };
        match update::start_new(store, &exe, VERSION, None) {
            Ok(()) => true,
            Err(SwapError::Start(_)) => false, // reported at the next look
            Err(SwapError::Place(why)) => {
                let _ = store.change(|m| m.report = Some(why));
                false
            }
        }
    }
}
