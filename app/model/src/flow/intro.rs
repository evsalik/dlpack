//! The introduction of the first start: what the pack does, how to go on, and the switch "Start clean". It stands
//! below the heading while the player has no panel open, only on a PC the pack was never on.

use super::{State, start};
use crate::model::Model;
use dlpack_words::{t, tf};
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct IntroView {
    pub title: String,
    /// What the pack is, and how much of it is picked already.
    pub what: String,
    /// The three short lines: a name and what it stands for.
    pub parts: Vec<(String, String)>,
    /// How to go on. None while the mods are fetched and nothing can be picked yet.
    pub how: Option<String>,
    /// The switch. None where it would make no difference, and while the mods are fetched.
    pub clean: Option<CleanView>,
    /// That everything can be taken back.
    pub safe: String,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct CleanView {
    pub name: String,
    pub text: String,
    pub on: bool,
}

const PARTS: [(&str, &str); 3] = [
    ("Faster", "Lighter HUD, effects, sound and map"),
    ("Clearer", "Flat health bars, no camera shake, no menu blur"),
    (
        "Fixed",
        "Vindicta\u{2019}s scope, teleporter wall, Hideout lighting",
    ),
];

pub(crate) fn view(model: &Model) -> Option<IntroView> {
    let flow = &model.flow;
    if flow.start.unreadable.is_some() || model.ui.open.is_some() {
        return None;
    }
    let whole = match flow.state {
        State::Getting => false,
        State::Ready if model.s.fresh && model.first().is_none_or(|f| f.problem.is_none()) => true,
        _ => return None,
    };
    let picked = !whole || start::changes(model) == 0;
    let (said, how) = if picked {
        (
            "The recommended setup is already picked.",
            "Press Install to use the recommended values, or go through the tabs above and change what you like first.",
        )
    } else {
        (
            "Some values are still your own.",
            "Press Install to use what is picked now, or go through the tabs above and change what you like first.",
        )
    };
    let clean = flow.world.clean.as_ref().filter(|_| whole).map(|_| {
        // where the switch starts off, they have mods of their own, also ones the pack has too (not in the list)
        let own = flow.world.clean.as_ref().is_some_and(|c| c.starts() == "off");
        let (name, kept) = if own {
            (
                t("Start clean"),
                t("Takes out the config and commands you had from before. Your mods, resolution and in-game keybinds stay."),
            )
        } else {
            (
                t("Start clean (recommended)"),
                t("Takes out the config and commands you had from before. Your in-game keybinds and resolution stay."),
            )
        };
        CleanView {
            name: name.to_string(),
            text: kept.to_string(),
            on: model.s.is(super::clean::KEY, "on"),
        }
    });
    Some(IntroView {
        title: t("More FPS and a clearer picture in Deadlock").to_string(),
        what: tf!(
            "This pack puts tested mods and settings into your game. {said}",
            said = t(said)
        ),
        parts: PARTS.map(|(a, b)| (t(a).to_string(), t(b).to_string())).to_vec(),
        how: whole.then(|| t(how).to_string()),
        clean,
        safe: t("Your files are backed up before anything changes, and you can undo it later.").to_string(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::flow::engine::{UNREADABLE, UNREADABLE_MODS};

    /// The lines that are looked up by a value: the test of the tables sees only what is written at the look-up.
    #[test]
    fn lines_behind_a_value_have_russian_ones() {
        let table: std::collections::HashSet<String> = dlpack_words::lines().map(|(en, _)| en).collect();
        let parts = PARTS.iter().flat_map(|(a, b)| [*a, *b]);
        let others = [
            "The recommended setup is already picked.",
            "Some values are still your own.",
            "Press Install to use the recommended values, or go through the tabs above and change what you like first.",
            "Press Install to use what is picked now, or go through the tabs above and change what you like first.",
            "The pack's mods are gone",
            "Install adds them.",
            "The pack is switched off",
            "Install puts it back.",
            "Install",
            "Checking",
            "Try again",
            "Close",
            "Choose folder",
            "Pack",
            "App",
            "Still no connection",
            "No connection",
            "The first start needs one to get the mods.",
            "Some mods are still missing.",
            "One mod is still missing.",
            "A new app is needed",
            "The download failed",
            "Nothing was changed",
            UNREADABLE,
            UNREADABLE_MODS,
        ];
        let missing: Vec<&str> = parts
            .chain(others)
            .filter(|line| !table.contains(*line))
            .collect();
        assert!(missing.is_empty(), "no Russian line for {missing:?}");
    }
}
