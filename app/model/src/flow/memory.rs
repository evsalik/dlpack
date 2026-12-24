//! Picks that are not in the game yet: kept for the next start and recalled there, set aside by "Use everything
//! recommended" and put back, and a setup that was pasted (the page's `unsaved`, `keep`, `recall`, `forget`,
//! `merge`, `adopt`, `seeing`, `changesOf`, `useRecommended`, `putBack`, `pasted`, `offered`, `between`, `differs`,
//! `leftOut`, `useSetup`, `mineBack`, `copySetup`).

use super::Block;
use super::say::Labels;
use crate::action::Effect;
use crate::model::Model;
use crate::picks::Picks;
use crate::view::Panel;

/// What "Use everything recommended" has set aside: the picks as they were, and the setup right after it.
#[derive(Debug, Clone, PartialEq)]
pub struct Aside {
    pub mine: Picks,
    pub after: Picks,
}

/// A setup that was pasted, as far as it could be read (setup-code.js `read`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Given {
    /// "none", "broken", "newer" or "shut": why there is nothing to use.
    pub problem: Option<String>,
    /// What using it has changed, as it was listed then.
    pub used: Option<Vec<Block>>,
    /// The text itself, for the code's own reader.
    pub text: String,
}

/// What a used setup took the place of.
#[derive(Debug, Clone, PartialEq)]
pub struct Swap {
    pub mine: Picks,
    pub ids: Vec<String>,
    pub aside: Option<Aside>,
    pub given: Given,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Memory {
    pub aside: Option<Aside>,
    /// The setup that was pasted last, and what it took the place of.
    pub given: Option<Given>,
    pub swap: Option<Swap>,
    /// What was picked before the app restarted into this version.
    pub kept: Option<Picks>,
    /// The picks last handed to the engine to keep, as JSON, so the same ones are not sent twice.
    pub sent: String,
    /// The tab the paste panel was opened from.
    pub came_from: Option<Panel>,
    pub labels: Labels,
}

impl Model {
    /// The picks that are not in the game: what differs from the setup as it was read. None: nothing.
    pub fn unsaved(&self) -> Option<serde_json::Value> {
        None
    }

    /// "Use everything recommended" has set picks aside that can come back.
    pub fn was_picked(&self) -> bool {
        false
    }
}

/// After every action: hands the unsaved picks to the engine when they changed (the page's `keep`).
pub(crate) fn keep(_model: &mut Model, _fx: &mut Vec<Effect>) {}

/// Brings the picks of the last start back, as far as they can still be picked.
pub(crate) fn recall(_model: &mut Model) {}

/// "Drop them": the setup as it was read.
pub(crate) fn forget(_model: &mut Model, _fx: &mut Vec<Effect>) {}

pub(crate) fn use_recommended(_model: &mut Model, _fx: &mut Vec<Effect>) {}

pub(crate) fn put_back(_model: &mut Model, _fx: &mut Vec<Effect>) {}

pub(crate) fn copy_setup(_model: &mut Model, _fx: &mut Vec<Effect>) {}

pub(crate) fn pasted(_model: &mut Model, _text: Option<String>, _fx: &mut Vec<Effect>) {}

pub(crate) fn use_setup(_model: &mut Model, _fx: &mut Vec<Effect>) {}

pub(crate) fn mine_back(_model: &mut Model, _fx: &mut Vec<Effect>) {}

pub(crate) fn leave(_model: &mut Model, _fx: &mut Vec<Effect>) {}

/// Only what differs from the recommended setup, and the way back to it.
pub(crate) fn plan(_model: &Model) -> Vec<Block> {
    Vec::new()
}

/// What a pasted setup would change.
pub(crate) fn offered(_model: &Model) -> Vec<Block> {
    Vec::new()
}
