//! The pictures of the settings, between the engine, the model and whoever draws them.
use super::{Desk, Post};
use crate::Engine;
use dlpack_model::{Action, Pictures};
use std::sync::Arc;

/// Reads pictures without the desk, on any thread: reading one takes some milliseconds.
#[derive(Clone)]
pub struct PictureReader {
    engine: Arc<Engine>,
    post: Post,
}

impl PictureReader {
    /// The WebP of one choice. None: it is gone or damaged. The model hears of it, and the row loses its eye.
    pub fn read(&self, row: &str, choice: &str) -> Option<Vec<u8>> {
        let picture = self.engine.picture(row, choice);
        if picture.is_none() {
            show(&self.engine, &self.post);
        }
        picture
    }
}

impl Desk {
    pub fn pictures(&self) -> PictureReader {
        PictureReader {
            engine: self.engine.clone(),
            post: self.post.clone(),
        }
    }
}

/// Tells the model which pictures are here.
pub(super) fn show(engine: &Engine, post: &Post) {
    tell(engine, post, engine.pictures());
}

/// The names and the starts of the line first: a row that is open must not show its pictures without them.
fn tell(engine: &Engine, post: &Post, here: Pictures) {
    post.action(Action::PlaceNames(engine.picture_places()));
    post.action(Action::LineStarts(engine.picture_lines()));
    post.action(Action::Pictures(here));
}

/// Fetches the missing ones, on this thread, and after them the list of mods' names.
pub(super) fn fetch(engine: &Engine, post: &Post) {
    engine.fetch_pictures(&mut |here| tell(engine, post, here));
    if engine.fetch_names() {
        super::work::read_own_names(engine, post);
    }
}
