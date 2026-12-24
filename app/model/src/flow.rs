//! The ten states of the window and what stands above the tabs: heading, the line under it, the big button, the
//! title bar. Everything here is about where an install stands; the rows of settings are in `show.rs`.

use crate::action::{Action, Effect};
use crate::model::Model;
use serde::{Deserialize, Serialize};

/// Where the window stands.
#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum State {
    /// First start: the mods are being downloaded.
    Getting,
    /// That download failed.
    Nonet,
    #[default]
    Ready,
    /// Deadlock was not found.
    Lost,
    Installing,
    Done,
    Failed,
    /// One question before an undo, a removal or a clean-up.
    Ask,
    /// After an undo or a removal.
    Went,
    /// An undo or a removal failed.
    Nope,
}

/// What the states need to remember.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Flow {
    pub state: State,
}

/// What happens in a state: the big button, the links, news from the engine about an install or an update.
#[derive(Debug, Clone, PartialEq)]
pub enum Act {
    /// The big button.
    Go,
}

/// What the window shows above and instead of the rows.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Default)]
pub struct MainView {
    pub state: State,
}

/// Whether the action may happen in this state. While something is written to the game, no tab opens.
pub(crate) fn allows(model: &Model, action: &Action) -> bool {
    !(model.flow.state == State::Installing && matches!(action, Action::Toggle(_)))
}

pub(crate) fn apply(_model: &mut Model, act: Act) -> Vec<Effect> {
    match act {
        Act::Go => Vec::new(),
    }
}

/// Runs after every other action took place.
pub(crate) fn after(_model: &mut Model, _action: &Action, _effects: &mut Vec<Effect>) {}

pub(crate) fn view(model: &Model) -> MainView {
    MainView {
        state: model.flow.state,
    }
}
