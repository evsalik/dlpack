//! The first start, installing and waiting, and the words of the heading, the line under it and the big button in
//! every state (the page's `begin`, `words`, `subs`, `fetchMods`, `fetched`, `install`, `closed`, `hold`).

use super::engine::{Fetch, Reply, Step};
use super::{ButtonView, Piece};
use crate::action::Effect;
use crate::model::Model;
use crate::picks::Picks;
use crate::setup::Setup;
use crate::view::Panel;

/// What went wrong with the first download, as the heading says it.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Problem {
    pub title: String,
    pub text: String,
    /// Something is broken, not only in the way: "Copy details" is offered.
    pub fault: bool,
}

/// The first start, until the mods are on this PC (the page's `first`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct First {
    /// The setup can be read already.
    pub view: bool,
    /// How much of the download is here, 0 to 1.
    pub share: f64,
    /// The mods that are still coming.
    pub pending: Vec<String>,
    /// The size of the download, bytes.
    pub size: u64,
    pub problem: Option<Problem>,
}

/// What went wrong with an install, an undo or a removal, and what helps (the page's `broke`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Broke {
    pub title: String,
    pub why: String,
    pub nolog: bool,
    pub fault: bool,
    pub mixed: bool,
    pub undo: bool,
}

/// What waits, and where "Install later" or "Cancel" leads back to (the page's `waits`).
#[derive(Debug, Clone, PartialEq)]
pub enum Waits {
    /// Install was pressed before the mods were all here.
    Mods { from: Option<Panel> },
    /// Deadlock runs: "install", "undo" or "removal" waits until it is closed.
    Game { what: &'static str, from: Option<Panel> },
}

/// The heading, the line and the button while something is written to the game: they are set step by step, not
/// made from the state.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Bar {
    pub heading: String,
    pub sub: Vec<Piece>,
    /// What the button says ("42%", "Waiting").
    pub label: String,
    pub share: f64,
    /// How long the bar takes to get there, ms.
    pub ms: u32,
    /// When the heading last changed, and the step's name that waits for its turn.
    pub since: u64,
    pub wanted: Option<String>,
    /// Number the timers by: one that was overtaken does nothing.
    pub title_timer: u64,
    pub still_timer: u64,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Start {
    pub first: Option<First>,
    /// When "Try again" was pressed, and how often in a row.
    pub trying: Option<u64>,
    pub tries: u32,
    pub fetching: bool,
    pub waits: Option<Waits>,
    /// The setup as it stood when the first view could be read, to tell the player's picks since from it.
    pub seen_view: Option<Picks>,
    /// A check for updates is owed once the install that waited for the mods is over.
    pub later: bool,
    pub broke: Broke,
    /// What the last install put in the game, for the finished screen's line.
    pub brought: String,
    /// Why the folder that was just picked is not the game's.
    pub wrong: String,
    /// The setup could not be read at all.
    pub unreadable: Option<String>,
    /// The panel that was open when Install was pressed.
    pub from: Option<Panel>,
    /// The game was found running by the install itself.
    pub seen_running: bool,
    pub bar: Bar,
}

/// The heading, the line under it and the big button.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Words {
    pub heading: String,
    pub sub: Vec<Piece>,
    pub button: ButtonView,
}

/// The setup was read at the start (the page's `begin`, `welcome` and the first check for updates). `picks`: what
/// was picked before the app restarted into this version.
pub(crate) fn begin(_model: &mut Model, _setup: &Setup, _picks: Option<&Picks>, _fx: &mut Vec<Effect>) {}

/// No mods are on this PC yet: the first start.
pub(crate) fn empty(_model: &mut Model, _fx: &mut Vec<Effect>) {}

pub(crate) fn unreadable(_model: &mut Model, _why: String, _fx: &mut Vec<Effect>) {}

/// The big button, state by state.
pub(crate) fn go(_model: &mut Model, _fx: &mut Vec<Effect>) {}

pub(crate) fn fetched(_model: &mut Model, _event: Fetch, _setup: Option<Box<Setup>>, _fx: &mut Vec<Effect>) {}

pub(crate) fn game_runs(_model: &mut Model, _run: u64, _fx: &mut Vec<Effect>) {}

pub(crate) fn game_closed(_model: &mut Model, _run: u64, _closed: bool, _fx: &mut Vec<Effect>) {}

pub(crate) fn step(_model: &mut Model, _run: u64, _step: Step, _fx: &mut Vec<Effect>) {}

pub(crate) fn installed(
    _model: &mut Model,
    _run: u64,
    _reply: Reply,
    _setup: Option<Box<Setup>>,
    _fx: &mut Vec<Effect>,
) {
}

/// "Install later", "Cancel".
pub(crate) fn hold(_model: &mut Model, _fx: &mut Vec<Effect>) {}

pub(crate) fn title_due(_model: &mut Model, _serial: u64, _fx: &mut Vec<Effect>) {}

pub(crate) fn still(_model: &mut Model, _serial: u64, _fx: &mut Vec<Effect>) {}

/// The page's `words`.
pub(crate) fn words(_model: &Model) -> Words {
    Words::default()
}
