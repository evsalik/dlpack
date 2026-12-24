//! The pack's rows over the window's own, and the setup as it is found in the game.

use crate::pack::Pack;
use crate::picks::Picks;
use crate::setup::Setup;

impl Pack {
    /// The rows as the pack describes them, and the setup found in the game (None without a game folder).
    /// `version` is the app's own, for the title bar.
    pub fn read(setup: &Setup, version: &str) -> (Pack, Option<Picks>) {
        let mut pack = Pack::built_in();
        pack.version = if setup.practice {
            format!("{version} · Practice")
        } else {
            version.to_string()
        };
        (pack, setup.choices.clone().filter(|_| setup.found))
    }
}
