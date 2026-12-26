//! The way out: the app closes once the picks are kept, and never while something is written to the game.
use super::{Ask, Desk, News};
use dlpack_model::Action;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

/// So long the picks may take to be written, ms. A drive that sleeps does not keep the window open.
const PATIENCE: u64 = 1000;

/// Something that changes the game is asked for or under way, as long as this is there.
pub(super) struct Busy(Arc<AtomicUsize>);

impl Busy {
    pub fn new(count: &Arc<AtomicUsize>) -> Busy {
        count.fetch_add(1, Ordering::SeqCst);
        Busy(count.clone())
    }
}

impl Drop for Busy {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

impl Desk {
    /// False while something is written to the game, or about to be: closing would leave it half written.
    pub fn may_close(&self) -> bool {
        self.changes.load(Ordering::SeqCst) == 0 && !self.engine.changing()
    }

    /// The player wants to close the window. [`Ask::Close`] comes when it may, a second later at most, or nothing
    /// at all if it may not.
    pub fn close(&mut self) {
        if self.leaving.is_some() || !self.may_close() {
            return;
        }
        // a name that is still in its box
        self.act(Action::KeepTyped);
        self.flush();
        self.leaving = Some(self.now() + PATIENCE);
        self.queue(|_, post| post.send(News::Kept));
    }

    pub(super) fn leave(&mut self) {
        if self.leaving.take().is_some() && self.may_close() {
            self.asks.push(Ask::Close);
        }
    }
}
