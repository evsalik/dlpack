//! What is due once the window's first picture is on the screen.
use crate::{Engine, VERSION, caught};
use dlpack_shell::{fetch, run, update};

impl Engine {
    /// The window is up. Call it once, away from the window's thread.
    pub fn shown(&self) {
        let _ = caught(|| {
            // first of all: the old version is waiting for it
            let store = self.mods.store.as_ref();
            if let Some(file) = &self.drawn {
                let answer = store.map(|s| s.drawn_answer(file, VERSION));
                update::drawn(file, answer.as_deref().unwrap_or(VERSION));
            }
            // nothing is installing this early, so old sets can go
            if let (Some(store), Ok(_lock)) = (store, run::lock()) {
                fetch::tidy(store, self.mods.in_use().as_deref());
            }
            // the program may have been moved since the last start
            if let Some(menu) = &self.menu {
                let _ = menu.started(|| run::lock().ok());
            }
        });
    }
}
