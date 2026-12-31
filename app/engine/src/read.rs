//! What the window reads: about the app itself and about this PC.
use crate::{Engine, VERSION, caught, marks, same::same};
use dlpack_model::flow::{About, GoingBack};
use dlpack_model::{Picks, Setup};
use dlpack_shell::setup::Session;
use dlpack_shell::{back, details, trouble, update};

impl Engine {
    /// What the window needs about the app itself, once, before it shows anything. The picks from before a restart
    /// are given out only once.
    pub fn about(&self) -> About {
        let store = self.mods.store.as_ref();
        let (version, news) = match &self.shown {
            Some((version, news)) => (version.clone(), news.clone()),
            None => (VERSION.into(), update::app_news()),
        };
        About {
            version,
            app_news: same(&news).unwrap_or_default(),
            updated_from: store.map(|s| s.updated_from(VERSION)).unwrap_or_default(),
            framed: false,
            language: true,
            picks: self.picks_of_before().map(Box::new),
        }
    }

    /// What was picked when the app restarted into this version. Only the version that was restarted into gets it.
    fn picks_of_before(&self) -> Option<Picks> {
        let file = self.mods.store.as_ref()?.dir.join("picks.json");
        let picks = std::fs::read(&file).ok();
        let _ = std::fs::remove_file(&file);
        self.drawn.as_ref()?;
        serde_json::from_slice(&picks?).ok()
    }

    /// The news of this version has been on the screen.
    pub fn seen(&self) {
        if let Some(store) = &self.mods.store {
            store.seen(VERSION);
        }
    }

    /// Runs `work` on what is known of this PC. None: there is no pack to read yet.
    pub(crate) fn session<T>(&self, work: impl FnOnce(&mut Session) -> T) -> Result<Option<T>, String> {
        caught(|| self.mods.with(work))?
    }

    /// This PC's setup and the pack's rows. None on a PC that has nothing to read yet: the mods are still to be
    /// fetched. The error is written for the player.
    pub fn setup(&self) -> Result<Option<Setup>, String> {
        let read = self.session(|s| {
            // the first call reads the pack and this PC, later ones have it
            marks::mark("read: session made");
            s.setup(VERSION)
        });
        let read = match read {
            Ok(None) => Ok(None),
            Ok(Some(setup)) => same(&setup).map(Some),
            Err(e) => Err(trouble::unread(&self.mods, &e)),
        };
        marks::mark("read: setup");
        read
    }

    /// What somebody who helps needs to know, for the clipboard. `said` is what the window says.
    pub fn details(&self, said: &str) -> Result<String, String> {
        caught(|| details::text(&self.mods, said))
    }

    /// What can be undone, taken out and cleaned up. It compares files, which can take a second.
    pub fn going_back(&self) -> Result<Option<GoingBack>, String> {
        let ways = self.session(back::going_back)?;
        ways.map(|ways| same(&ways)).transpose()
    }
}
