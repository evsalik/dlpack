//! What is due once the window's first picture is on the screen, or once it is clear that there will be none.
use crate::{Engine, VERSION, caught};
use dlpack_shell::{fetch, run, update};
use std::fs::{remove_dir_all, rename};
use std::path::Path;

impl Engine {
    /// The window is up. Call it once, away from the window's thread.
    pub fn shown(&self) {
        let _ = caught(|| {
            // first of all: the old version is waiting for it
            let store = self.mods.store.as_ref();
            if let Some(file) = &self.drawn {
                let answer = store.map(|s| s.drawn_answer(file, VERSION));
                update::drawn(file, answer.as_deref().unwrap_or(VERSION));
                crate::marks::mark("the old version is told");
            }
            // nothing is installing this early, so old sets can go
            if let (Some(store), Ok(_lock)) = (store, run::lock()) {
                fetch::tidy(store, self.mods.in_use().as_deref());
            }
            // not on an update's start: until the next one the old version may still have it open, or come back
            if let (Some(store), None) = (store, &self.drawn) {
                delete_browser_folder(&store.dir);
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

/// The window up to 1.3.x was a web page, and Windows' browser kept a profile for it in the app's own folder, tens of
/// MB. Where an old version still runs, it is in use, and half a profile would break that window. So it gets another
/// name first, which Windows refuses while anything in it is open, and is deleted under that one. What a deletion that
/// was cut off has left goes at the next start. A file or a link of such a name is not the browser's and stays.
fn delete_browser_folder(dir: &Path) {
    let (folder, old) = (dir.join("webview"), dir.join("webview.old"));
    let is_folder = |path: &Path| path.symlink_metadata().is_ok_and(|m| m.is_dir());
    if is_folder(&old) {
        let _ = remove_dir_all(&old);
    }
    let free = old.symlink_metadata().is_err();
    if free && is_folder(&folder) && rename(&folder, &old).is_ok() {
        let _ = remove_dir_all(&old);
    }
}
