//! What is due once the window's first picture is on the screen, or once it is clear that there will be none.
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
            // The window up to 1.3.x was a web page and kept a browser's profile here, tens of MB. It goes at the
            // first start that is not an update's: until then the old version may still have it open, or come back
            if let (Some(store), None) = (store, &self.drawn) {
                let _ = std::fs::remove_dir_all(store.dir.join("webview"));
            }
            // the program may have been moved since the last start
            if let Some(menu) = &self.menu {
                let _ = menu.started(|| run::lock().ok());
            }
        });
    }

    /// No window opened and none will: `why` goes to the log of the installs, a line each. True: it is there.
    pub fn no_window(&self, why: &[String]) -> bool {
        caught(|| run::note_no_window(&self.mods.options, why)).unwrap_or(false)
    }

    /// An older version started this one and waits for its window. When this one ends without, that one goes back to
    /// its place and says so in its own window.
    pub fn old_version_waits(&self) -> bool {
        self.drawn.is_some()
    }
}
