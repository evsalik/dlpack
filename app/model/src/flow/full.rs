//! "Full list": everything an install puts into the game, first what it changes in there, then what stays. With
//! it the FPS of what is picked, and the finished screen (the page's `turns`, `installs`, `PANELS.full`, `total`,
//! `tally`, `gained`, `PANELS.done`, `finish`).

use super::{Block, Piece};
use crate::action::Effect;
use crate::model::Model;

/// What Install changes in the game, against what is in there now (the page's `turns`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Turns {
    /// Settings with other values: name, from, to, the row's id.
    pub from: Vec<(String, String, String, String)>,
    pub on: Vec<String>,
    pub off: Vec<String>,
    /// What the game does not have yet.
    pub fresh: Vec<String>,
    /// Own mods that go to the backup.
    pub gone: Vec<String>,
    /// Every row and mod that is named in here.
    pub ids: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Full {
    /// What the last install changed, for the finished screen.
    pub turned: Option<Turns>,
}

impl Model {
    /// Something this player's pack did not have when it was last installed: its row says "New". `id` is a row's
    /// id or a mod's name.
    pub fn is_new(&self, _id: &str) -> bool {
        false
    }

    /// What Install changes. None on a first install: there everything is new.
    pub fn turns(&self) -> Option<Turns> {
        None
    }

    /// The FPS of what is picked right now against the plain game, as a fraction. None when nothing that is picked
    /// has a figure.
    pub fn total(&self) -> Option<f64> {
        None
    }

    /// Whether the line under the heading has room for that number.
    pub fn counts(&self) -> bool {
        false
    }
}

/// The number at the right end of the line under the heading (the page's `tally`).
pub(crate) fn tally(_model: &Model) -> Vec<Piece> {
    Vec::new()
}

pub(crate) fn full(_model: &Model) -> Vec<Block> {
    Vec::new()
}

/// The finished screen.
pub(crate) fn done(_model: &Model) -> Vec<Block> {
    Vec::new()
}

/// An install worked: what is picked is in the game now (the page's `finish`).
pub(crate) fn finish(_model: &mut Model, _fx: &mut Vec<Effect>) {}
