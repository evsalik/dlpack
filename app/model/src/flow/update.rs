//! Updates: the app and the pack have a version each. Every sentence about them in the title bar and in the
//! versions panel, the news after an update, "What's new", the two changelogs as one list, the Start menu row and
//! the game folder (the page's `update`, `report`, `told`, `status`, `welcome`, `versions`, `byDay`, `since`,
//! `PANELS.about`, `PANELS.news`, `PANELS.changes`, `setMenu`, `ACTS.folder`).

use super::engine::{About, Update};
use super::{Block, Folder, Piece, TitleView};
use crate::action::Effect;
use crate::model::Model;
use crate::setup::Setup;

#[derive(Debug, Clone, PartialEq)]
pub struct Up {
    /// The last news about updates.
    pub up: Update,
    /// When the pack was last seen to be current, "HH:MM".
    pub seen: String,
    /// Nothing was pressed yet: the app may restart by itself into a new version.
    pub idle: bool,
    /// How many rows and mods the pack had when it was last looked at: a pack that brings more is shown anew.
    pub known: usize,
    /// "Earlier versions" was pressed.
    pub older: bool,
    /// The title bar's line, as it was last said. It is said when news comes and when the state changes, not
    /// in between.
    pub line: Vec<Piece>,
    /// That line has been read and fades.
    pub bye: bool,
    pub bye_timer: u64,
    /// The app restarts by itself right now.
    pub restarting: bool,
    /// What the Start menu row says instead of its own words ("Windows did not allow that.").
    pub menu_said: Option<String>,
    /// The foot line under a panel of text.
    pub hint: String,
}

impl Default for Up {
    fn default() -> Up {
        Up {
            up: Update::default(),
            seen: String::new(),
            idle: true,
            known: 0,
            older: false,
            line: Vec::new(),
            bye: false,
            bye_timer: 0,
            restarting: false,
            menu_said: None,
            hint: String::new(),
        }
    }
}

pub(crate) fn about_known(_model: &mut Model, _about: About, _fx: &mut Vec<Effect>) {}

/// The round arrow was pressed.
pub(crate) fn arrow(_model: &mut Model, _fx: &mut Vec<Effect>) {}

/// News about updates came in (the page's `report`).
pub(crate) fn report(_model: &mut Model, _update: Update, _setup: Option<Box<Setup>>, _fx: &mut Vec<Effect>) {
}

/// Says the title bar's line anew (the page's `bar(told())`).
pub(crate) fn say_now(_model: &mut Model) {}

pub(crate) fn bye(_model: &mut Model, _serial: u64, _fx: &mut Vec<Effect>) {}

/// The first start of a new version: its changelog is open, this one time (the page's `welcome`).
pub(crate) fn welcome(_model: &mut Model, _fx: &mut Vec<Effect>) {}

/// "Earlier versions".
pub(crate) fn older(_model: &mut Model, _fx: &mut Vec<Effect>) {}

/// "Restart to update the app".
pub(crate) fn restart(_model: &mut Model, _fx: &mut Vec<Effect>) {}

pub(crate) fn start_menu(_model: &mut Model, _state: Option<String>, _refused: bool, _fx: &mut Vec<Effect>) {}

/// "Add it" / "Remove".
pub(crate) fn set_menu(_model: &mut Model, _fx: &mut Vec<Effect>) {}

pub(crate) fn folder(_model: &mut Model, _answer: Folder, _fx: &mut Vec<Effect>) {}

pub(crate) fn title(_model: &Model) -> TitleView {
    TitleView::default()
}

/// "What's new": only what the next install brings.
pub(crate) fn changes(_model: &Model) -> Vec<Block> {
    Vec::new()
}

/// The versions panel.
pub(crate) fn about(_model: &Model) -> Vec<Block> {
    Vec::new()
}

/// Once, on the first start after the app has updated itself: everything new since the version it came from.
pub(crate) fn news(_model: &Model) -> Vec<Block> {
    Vec::new()
}
