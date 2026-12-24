//! Going back: undo the last install, take everything out, delete old backups. The engine does it and says what is
//! possible; here are the two rows of the versions panel, the one question before anything happens, and what is
//! said afterwards (the page's `waysIn`, `look`, `ASK`, `question`, `stay`, `keepOwn`, `goBack`, `clean`,
//! `wentWords`, `wentPanel`, `steamRow`, `steamCheck`).

use super::engine::{Cleaned, GoingBack, Reply, Undo};
use super::start::{Broke, Words};
use super::{Block, State};
use crate::action::Effect;
use crate::model::Model;
use crate::setup::Setup;
use crate::view::Panel;

/// What a question is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum What {
    Undo,
    Remove,
    Clean,
}

/// What the engine last said is possible (the page's `back`).
#[derive(Debug, Clone, PartialEq, Default)]
pub enum Known {
    /// Not asked yet, or an install has made the answer old.
    #[default]
    Unasked,
    /// It could not be read.
    Unreadable,
    Is(Box<GoingBack>),
}

/// The question on the screen.
#[derive(Debug, Clone, PartialEq)]
pub struct Ask {
    pub what: What,
    /// The panel it was asked from, and the state: Cancel leads back there.
    pub from: Option<Panel>,
    pub at: State,
    /// What a failed install had said, to say it again after Cancel.
    pub said: Broke,
    /// "Keep your own mods".
    pub own: bool,
    /// The old backups are being deleted.
    pub busy: bool,
}

/// What was done, for the screen after it.
#[derive(Debug, Clone, PartialEq)]
pub struct Went {
    pub what: What,
    /// The undo as it was offered.
    pub u: Option<Undo>,
    /// The own mods were kept through a removal.
    pub kept: bool,
    pub notes: Vec<String>,
    /// Steam should check the game's files.
    pub check: bool,
    /// What Steam's check answered, "" before it was started.
    pub steam: String,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Back {
    pub known: Known,
    pub ask: Option<Ask>,
    pub went: Option<Went>,
    /// Counts the looks: an answer to an older one is dropped.
    pub looks: u64,
    /// What the last clean-up freed, said behind the count of backups.
    pub tidied: String,
    /// An undo or a removal is running.
    pub running: bool,
    /// What stands in place of the link "Undo this install" when it turned out impossible.
    pub undone: Option<String>,
    /// A question waits for the engine's answer about what is possible.
    pub asking: Option<What>,
    /// The year, for days in other years ("4 Jan 2025"). The window sets it with the clock.
    pub year: i32,
}

/// Asks what is possible now (the page's `look`).
pub(crate) fn look(_model: &mut Model, _fx: &mut Vec<Effect>) {}

pub(crate) fn looked(_model: &mut Model, _look: u64, _back: Option<GoingBack>, _fx: &mut Vec<Effect>) {}

/// One question before anything happens.
pub(crate) fn question(_model: &mut Model, _what: What, _fx: &mut Vec<Effect>) {}

/// "Cancel".
pub(crate) fn stay(_model: &mut Model, _fx: &mut Vec<Effect>) {}

pub(crate) fn keep_own(_model: &mut Model, _fx: &mut Vec<Effect>) {}

/// The big button under a question: do it.
pub(crate) fn go_back(_model: &mut Model, _fx: &mut Vec<Effect>) {}

pub(crate) fn went_back(
    _model: &mut Model,
    _run: u64,
    _reply: Reply,
    _setup: Option<Box<Setup>>,
    _fx: &mut Vec<Effect>,
) {
}

pub(crate) fn cleaned(_model: &mut Model, _cleaned: Cleaned, _fx: &mut Vec<Effect>) {}

pub(crate) fn steam_checked(_model: &mut Model, _why: String, _fx: &mut Vec<Effect>) {}

/// The heading, the line and the button of a question.
pub(crate) fn ask_words(_model: &Model) -> Words {
    Words::default()
}

/// The same after an undo or a removal.
pub(crate) fn went_words(_model: &Model) -> Words {
    Words::default()
}

/// The two rows "Backups" and "Go back" at the end of the versions panel.
pub(crate) fn ways(_model: &Model) -> Vec<Block> {
    Vec::new()
}

pub(crate) fn ask(_model: &Model) -> Vec<Block> {
    Vec::new()
}

pub(crate) fn went(_model: &Model) -> Vec<Block> {
    Vec::new()
}
