//! "Start clean", the switch of the first start: what the player already has in the game is taken out by the first
//! install, or stays. The engine sends the setup both ways; the switch changes which of the two the window stands on.
//! It is no row of settings: not counted as a change, not in a setup code, not moved by "Use everything recommended".

use super::{State, memory};
use crate::action::Effect;
use crate::model::Model;
use crate::pack::Pack;
use crate::picks::Picks;
use crate::setup::Setup;

/// The key of a setup that says which way the switch is, "on" or "off".
pub(crate) const KEY: &str = "clean";

#[derive(Debug, Clone, PartialEq)]
pub struct Flip {
    /// The setup the window stands on, and the one the other way.
    here: Box<Setup>,
    other: Box<Setup>,
    /// Where the switch starts.
    starts: &'static str,
}

impl Flip {
    pub(crate) fn of(setup: &Setup) -> Option<Flip> {
        let clean = setup.clean.as_ref()?;
        let mut here = setup.clone();
        here.clean = None;
        Some(Flip {
            here: Box::new(here),
            other: clean.other.clone(),
            starts: if clean.on { "on" } else { "off" },
        })
    }

    /// Which way `picks` have the switch, when that is not where it starts.
    pub(crate) fn moved<'a>(&self, picks: &'a Picks) -> Option<&'a str> {
        Some(picks.word(KEY)).filter(|w| !w.is_empty() && *w != self.starts)
    }

    pub(crate) fn starts(&self) -> &'static str {
        self.starts
    }
}

/// Stands on the setup where the switch is at `word`, "on" or "off": the pack's rows and what is found in the game.
/// The picks are the caller's. False: it stands there already, or there is no switch.
pub(crate) fn stand_on(model: &mut Model, word: &str) -> bool {
    let there = model.flow.world.found.as_ref().map(|f| f.word(KEY));
    if !matches!(word, "on" | "off") || there == Some(word) {
        return false;
    }
    let Some(mut flip) = model.flow.world.clean.take() else {
        return false;
    };
    std::mem::swap(&mut flip.here, &mut flip.other);
    let (pack, found) = Pack::read(&flip.here, &model.flow.world.about.version);
    model.pack = pack;
    model.flow.world.found = found;
    model.flow.world.clean = Some(flip);
    true
}

/// After picks were put on a setup: where there is no switch they say nothing of it, and where there is one they say
/// which way it is.
pub(crate) fn settle(model: &Model, picks: &mut Picks) {
    let found = model.flow.world.found.as_ref().map(|f| f.word(KEY));
    match (&model.flow.world.clean, found) {
        (Some(_), Some(found)) => {
            if picks.word(KEY).is_empty() {
                picks.set(KEY, found);
            }
        }
        _ => {
            picks.values.remove(KEY);
        }
    }
}

/// A press on the switch. What the player picked since stays, everything else comes from the other setup.
pub(crate) fn flip(model: &mut Model, _fx: &mut Vec<Effect>) {
    if model.flow.state != State::Ready || !model.s.fresh {
        return;
    }
    let Some(found) = &model.flow.world.found else {
        return;
    };
    let to = if found.word(KEY) == "on" { "off" } else { "on" };
    let before = model.full(&model.read);
    let mine = model.s.clone();
    let last = model.last;
    if !stand_on(model, to) {
        return;
    }
    let base = model
        .flow
        .world
        .found
        .clone()
        .unwrap_or_else(|| model.pack.empty());
    model.take(base.clone());
    model.s = memory::merge(model, &mine, &before, &base);
    model.pack.follow(&mut model.s);
    model.last = last;
    // mods that are still coming are laid on what the window stands on now
    if model.flow.start.first.is_some() {
        model.flow.start.seen_view = Some(model.full(&base));
    }
    model.flow.update.known = model.pack.settings.len() + model.pack.mods.len();
}
