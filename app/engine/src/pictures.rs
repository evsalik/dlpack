//! The pictures of the settings: which are here, one to read, and when the missing ones are fetched. Everything about
//! files and lists is in ../shell/src/previews.rs. Nothing here is ever said to the player.
use crate::{Engine, caught};
use dlpack_model::Pictures;
use dlpack_shell::modnames::Outcome;
use std::collections::BTreeMap;
use std::sync::atomic::Ordering;

impl Engine {
    /// The choices whose pictures are on this PC. None with --pack: then nothing is downloaded.
    pub fn pictures(&self) -> Pictures {
        let here = self.previews.as_ref().map(|p| caught(|| p.pictures()));
        let here = here.and_then(Result::ok).unwrap_or_default();
        let choices = |of: std::collections::BTreeSet<String>| of.into_iter().collect();
        Pictures(here.0.into_iter().map(|(row, of)| (row, choices(of))).collect())
    }

    /// The names of the places of the rows that have more than one.
    pub fn picture_places(&self) -> BTreeMap<String, Vec<String>> {
        let here = self.previews.as_ref().map(|p| caught(|| p.places()));
        here.and_then(Result::ok).unwrap_or_default()
    }

    /// Where the line of a picture starts, for the folders that say so.
    pub fn picture_lines(&self) -> BTreeMap<String, u8> {
        let here = self.previews.as_ref().map(|p| caught(|| p.lines()));
        here.and_then(Result::ok).unwrap_or_default()
    }

    /// The WebP of one choice, checked. None: there is none, or it was damaged; then its row is out of
    /// [`Engine::pictures`] until it has been fetched again.
    pub fn picture(&self, row: &str, choice: &str) -> Option<Vec<u8>> {
        let previews = self.previews.as_ref()?;
        caught(|| previews.read(row, choice)).ok().flatten()
    }

    /// Fetches what is missing, if the last look for updates allows it. `on` hears of every row that can be shown
    /// from now on.
    pub fn fetch_pictures(&self, on: &mut dyn FnMut(Pictures)) {
        let Some(previews) = &self.previews else { return };
        if self.pictures_may_come.load(Ordering::SeqCst) {
            let mut tell = |_: &_, _: &[String]| on(self.pictures());
            let _ = caught(|| previews.run(self.net.as_ref(), &self.pictures_wait, &mut tell));
        }
    }

    /// Looks for a newer list of mods' names, on the same terms as the pictures. True: one came, and the own mods
    /// are to be looked up again.
    pub fn fetch_names(&self) -> bool {
        let Some(names) = &self.names else { return false };
        self.pictures_may_come.load(Ordering::SeqCst)
            && caught(|| names.run(self.net.as_ref(), &self.pictures_wait))
                .is_ok_and(|end| end == Outcome::New)
    }

    /// Nothing is fetched while something is written to the game: a pass under way ends. Afterwards the caller lets
    /// it go on with [`Engine::fetch_pictures`].
    pub(crate) fn hold_pictures(&self, hold: bool) {
        self.pictures_wait.store(hold, Ordering::SeqCst);
    }

    /// "Remove everything" takes them away too. They do not come back before the next look for updates.
    pub(crate) fn remove_pictures(&self) {
        self.pictures_may_come.store(false, Ordering::SeqCst);
        if let Some(previews) = &self.previews {
            let _ = caught(|| previews.remove());
        }
        if let Some(names) = &self.names {
            let _ = caught(|| names.remove());
        }
    }
}
