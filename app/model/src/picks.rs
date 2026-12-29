//! The setup as picked: every choice of one player. The page called it `s`.

use crate::val::Val;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// The mip bias the pack has no step for stands as this number in the window; the engine calls it "yours".
pub const YOURS_MIP: f64 = -1.0;

/// One setup. As JSON it is what the engine reads and writes: `Setup.choices`, the argument of an install,
/// picks.json and last-picks.json.
///
/// A key that is missing in a setup read from the game is something that player's pack did not have yet: it starts
/// as on a first install and its row is marked "New". [`Picks::values`] therefore says nothing about a key it does
/// not hold.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Default)]
#[serde(default)]
pub struct Picks {
    /// The pack was never installed here: there is nothing of its own to compare with.
    pub fresh: bool,
    /// The picture size the game runs at now, "W×H".
    pub now: String,
    /// Its refresh rate, 0 when unknown.
    pub hz: u32,
    /// "gameinfo" or "mods": the game loads none of the pack. See keep.rs.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dropped: Option<String>,
    /// Mod name -> switched on.
    pub mods: BTreeMap<String, bool>,
    /// Switch id -> "off", "on" or "yours": what the pack hides and can show again. And the id of a row the pack
    /// puts on a tab -> its choice or "yours".
    pub see: BTreeMap<String, String>,
    /// Mod name -> the picked choice, for the mods the pack gives choices of their own.
    pub options: BTreeMap<String, String>,
    /// The player's own mods, by the name shown -> kept.
    pub skins: BTreeMap<String, bool>,
    /// "fps": keep the player's own frame limit. "scale": keep their render scale.
    pub own: BTreeMap<String, bool>,
    /// The mods that go with the picture's shape and were switched by hand.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub touched: BTreeMap<String, bool>,
    /// Every other key, by the id of its row: flash, thick, light, solv, solc, low, snow, hide, res, fov, textures,
    /// filter, shader, cpu, farz, voice, bind, and the custom size cw and ch.
    #[serde(flatten)]
    pub values: BTreeMap<String, Val>,
}

impl Picks {
    pub fn get(&self, id: &str) -> Option<&Val> {
        self.values.get(id)
    }

    /// The word under `id`, "" for none or a number.
    pub fn word(&self, id: &str) -> &str {
        self.values.get(id).and_then(Val::as_str).unwrap_or("")
    }

    pub fn set(&mut self, id: &str, value: impl Into<Val>) {
        self.values.insert(id.to_string(), value.into());
    }

    pub fn is(&self, id: &str, word: &str) -> bool {
        self.values.get(id).is_some_and(|v| v.is(word))
    }

    /// Whether the mod is switched on. A mod the setup does not name is off.
    pub fn has(&self, name: &str) -> bool {
        self.mods.get(name).copied().unwrap_or(false)
    }

    /// "gameinfo" or "mods" while the game loads none of the pack. The engine writes "" for "it does".
    pub fn dropped(&self) -> Option<&str> {
        self.dropped.as_deref().filter(|d| !d.is_empty())
    }

    /// Whether the setup says anything under this name, a row's id or one of its own keys.
    pub fn knows(&self, key: &str) -> bool {
        const OWN: [&str; 9] = [
            "fresh", "now", "hz", "mods", "see", "options", "skins", "own", "dropped",
        ];
        self.values.contains_key(key)
            || (OWN.contains(&key) && (key != "dropped" || self.dropped.is_some()))
            || (key == "touched" && !self.touched.is_empty())
    }

    pub fn fov(&self) -> f64 {
        self.values.get("fov").and_then(Val::num).unwrap_or(f64::NAN)
    }

    /// Puts what is picked under a mod's old name under its new one. `names`: (before, now), as a pack that
    /// renames a mod gives them. The player's own mods have names of their own and stay.
    pub fn rename(&mut self, names: &[(String, String)]) {
        fn moved<T>(map: &mut BTreeMap<String, T>, names: &[(String, String)]) {
            *map = std::mem::take(map)
                .into_iter()
                .map(|(key, v)| {
                    let now = names.iter().find(|n| n.0 == key).map(|n| n.1.clone());
                    (now.unwrap_or(key), v)
                })
                .collect();
        }
        if !names.is_empty() {
            moved(&mut self.mods, names);
            moved(&mut self.options, names);
            moved(&mut self.touched, names);
        }
    }

    /// The choices as the engine takes them for an install (host.js `choices`): without what a setup says besides
    /// the picks, and a mip bias of the player's own under the engine's word for it, "yours".
    pub fn for_engine(&self) -> serde_json::Value {
        let mut json = serde_json::to_value(self).unwrap_or_default();
        if let Some(map) = json.as_object_mut() {
            for key in ["fresh", "now", "hz", "dropped", "touched"] {
                map.shift_remove(key);
            }
            if self.values.get("textures").and_then(Val::num) == Some(YOURS_MIP) {
                map.insert("textures".to_string(), "yours".into());
            }
        }
        json
    }
}
