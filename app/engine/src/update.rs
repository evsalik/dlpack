//! New mods and new versions of the app: the first download, the look for something newer, and taking it into use.
use crate::{Engine, VERSION, caught, same::same};
use dlpack_model::flow::{Fetch, Update};
use dlpack_shell::trouble::{self, Places};
use dlpack_shell::update;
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
            update::check_with(store, self.net.as_ref(), &have, asked, &mut |news| {
                if let Ok(news) = same(&trouble::update(news, &at)) {
                    on(news);
                }
            });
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
}
