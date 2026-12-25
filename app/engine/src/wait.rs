//! Deadlock runs: the wait until it is closed.
use crate::{Engine, caught};

impl Engine {
    pub fn game_running(&self) -> Result<bool, String> {
        caught(|| (self.running)())
    }

    /// Returns when the game is closed: true, or false when [`Engine::stop_waiting`] called wait `turn` off.
    pub fn wait_for_game(&self, turn: u64) -> Result<bool, String> {
        caught(|| self.waits.closed(turn, self.every, &self.running))
    }

    /// Ends wait `turn` and the ones before it, at once.
    pub fn stop_waiting(&self, turn: u64) {
        self.waits.stop(turn);
    }
}
