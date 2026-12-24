//! New mods and new versions of the app: the first download, the look for something newer, and taking it into use.
use crate::{Engine, VERSION, caught, same::same};
use dlpack_model::flow::Fetch;
use dlpack_shell::trouble::{self, Places};
use std::time::Duration;

impl Engine {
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
}
