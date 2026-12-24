//! What the window reads: about the app itself and about this PC.
use crate::{Engine, VERSION, same::same};
use dlpack_model::Picks;
use dlpack_model::flow::About;
use dlpack_shell::update;

impl Engine {
    /// What the window needs about the app itself, once, before it shows anything. The picks from before a restart
    /// are given out only once.
    pub fn about(&self) -> About {
        let store = self.mods.store.as_ref();
        About {
            version: VERSION.into(),
            app_news: same(&update::app_news()).unwrap_or_default(),
            updated_from: store.map(|s| s.updated_from(VERSION)).unwrap_or_default(),
            framed: false,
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
}
