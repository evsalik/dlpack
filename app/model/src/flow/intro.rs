//! The introduction of the first start: what the pack does, how to go on, and the switch "Start clean". It stands
//! below the heading while the player has no panel open, only on a PC the pack was never on.

use super::{State, start};
use crate::model::Model;
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct IntroView {
    pub title: String,
    /// What the pack is, and how much of it is picked already.
    pub what: String,
    /// The four short lines: a name and what it stands for.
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

const PARTS: [(&str, &str); 4] = [
    ("Faster", "Lighter HUD, effects, sound and map"),
    ("Clearer", "Flat health bars, no camera shake, no menu blur"),
    (
        "Fixed",
        "Vindicta\u{2019}s scope, teleporter wall, Hideout lighting",
    ),
    ("Plainer", "Softer textures, less smoke and glow, simpler map"),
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
            ("Start clean", "Your mods, resolution and in-game keybinds stay.")
        } else {
            (
                "Start clean (recommended)",
                "Your in-game keybinds and resolution stay.",
            )
        };
        CleanView {
            name: name.to_string(),
            text: format!("Takes out settings files and commands from guides or other packs. {kept}"),
            on: model.s.is(super::clean::KEY, "on"),
        }
    });
    Some(IntroView {
        title: "More FPS and clearer fights in Deadlock".to_string(),
        what: format!("This pack puts tested mods and settings into your game. {said}"),
        parts: PARTS.map(|(a, b)| (a.to_string(), b.to_string())).to_vec(),
        how: whole.then(|| how.to_string()),
        clean,
        safe: safe(model),
    })
}

/// What an install replaces, what stays, and the way back. Own mods stay only if every one of them is switched on.
fn safe(model: &Model) -> String {
    let kept = !model.pack.skins.is_empty() && model.s.skins.values().all(|on| *on);
    format!(
        "{}Resolution and keybinds stay, your other graphics settings are replaced. All of it is backed up first: to go back, press Deadlock Pack at the top.",
        if kept { "Your own mods stay. " } else { "" }
    )
}
