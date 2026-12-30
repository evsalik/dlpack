//! What the engine hands to the window: this PC's setup and the pack's rows. The same JSON the page got from its
//! `setup` command (`Setup` in the shell's setup.rs).

use crate::picks::Picks;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

#[derive(Serialize, Deserialize, Debug, Clone, Default, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Setup {
    /// Deadlock was found. Without it there are no `choices`.
    pub found: bool,
    /// A practice folder is in use.
    pub practice: bool,
    pub path: String,
    pub version: String,
    pub pack: String,
    /// The pack version in the game, "" when that is not known.
    pub pack_in_game: String,
    /// The resolution the game runs at, "W×H".
    pub now: String,
    pub hz: u32,
    pub backup: String,
    /// The player's own FPS limit, when it differs from the pack's.
    pub fps_limit: Option<String>,
    /// VSync is on. An install keeps it.
    pub vsync: bool,
    /// The player's own render scale, when it is below 1.
    pub render_scale: Option<String>,
    /// Whether Project Sol can be picked.
    pub sol: bool,
    /// A Sol map in the game is for an older version of the game's map.
    pub sol_stale: bool,
    pub sol_colors: Vec<SolColor>,
    pub sol_colors_about: String,
    /// The pack never puts Project Sol in without snow on the ground.
    pub sol_snow_stays: bool,
    /// The pack's resolution presets, "WIDTHxHEIGHT".
    pub resolutions: Vec<String>,
    /// The setup as found in the game, None without a game folder.
    pub choices: Option<Picks>,
    /// Row id -> the value in the game, where the pack has no step for it.
    pub yours: BTreeMap<String, String>,
    pub skins: Vec<Skin>,
    /// Pack mods that are behind the installed game.
    pub old: Vec<String>,
    pub mods: Vec<ModInfo>,
    /// The pack's changelog, newest first.
    pub changelog: Vec<Entry>,
    /// The number of the downloaded set in use, 0 without one.
    pub serial: u64,
    /// The pack in use has something the last install made with this app did not put into the game.
    pub newer: bool,
    pub choice_mods: Vec<ChoiceMod>,
    pub map_mods: MapMods,
    /// What the pack hides for FPS and a switch shows again, in the pack's order.
    pub switches: Vec<Switch>,
    /// The rows of choices the pack puts on a tab, in its order.
    pub steps: Vec<Steps>,
    /// The manifest's `rows`: what the pack recommends in the rows that are no mod, or null.
    pub rows: Value,
    /// The manifest's `risky`: the values that are highly not recommended. Left out without any.
    #[serde(skip_serializing_if = "Value::is_null")]
    pub risky: Value,
    /// How much of every further gain of the rows of values in "Detail" counts, 0 to 1. None: none of it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub overlap: Option<f64>,
    /// The manifest's `exact`, as it is: the rows on which a value of one's own can be picked. Null without one.
    #[serde(skip_serializing_if = "Value::is_null")]
    pub exact: Value,
    /// The manifest's FPS estimate of the settings ({base, farz, ext}), or null.
    pub estimate: Value,
    /// Row -> choice -> what it does to the FPS, under the window's names. A 0 is a figure too: measured as nothing.
    pub row_figures: BTreeMap<String, BTreeMap<String, RowFigure>>,
    /// What the settings give by themselves, measured, percent. None: the pack has no such figure.
    pub config: Option<f64>,
    /// The pack's own line on who measured its figures, and on what. None: a pack from before there was one.
    pub measured: Option<String>,
    /// The mods that have a measured figure, [name, percent], in the pack's order.
    pub figures: Vec<(String, f64)>,
    /// The mods whose figure is not of the test that `measured` speaks of.
    pub elsewhere: Vec<String>,
    /// What the game has now against the plain game, as a share, by the pack's figures and not rounded. None: nothing
    /// of the pack is in it.
    pub fps_now: Option<f64>,
    pub whats_new: Vec<News>,
    /// Picks from the last start that were not installed, as the window gave them.
    pub last_picks: Option<Value>,
    /// Mods the pack has renamed (`was` in its manifest), [the name before, the name now]. Picks held from before
    /// may still say the old one.
    pub renamed: Vec<(String, String)>,
    /// The "Start clean" switch of the first start. None: there is none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub clean: Option<CleanStart>,
}

/// The "Start clean" switch: the setup it stands in is as the switch starts, `other` is the same PC with the switch the
/// other way. Which way each is, its `choices` say under "clean".
#[derive(Serialize, Deserialize, Debug, Clone, Default, PartialEq)]
#[serde(default)]
pub struct CleanStart {
    pub on: bool,
    pub other: Box<Setup>,
}

/// One version in a changelog: [version, lines, day].
#[derive(Serialize, Deserialize, Debug, Clone, Default, PartialEq)]
pub struct Entry(pub String, pub Vec<String>, #[serde(default)] pub String);

#[derive(Serialize, Deserialize, Debug, Clone, Default, PartialEq)]
#[serde(default)]
pub struct SolColor {
    pub id: String,
    pub name: String,
    pub tip: String,
}

/// A mod of the player's own.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
#[serde(default)]
pub struct Skin {
    pub name: String,
    pub file: String,
    pub note: String,
    /// Whether it is recommended to keep it on. A setup that does not say means yes.
    pub recommended: bool,
    /// Why it is recommended off, "" when it is not.
    pub why: String,
    /// The name shown, "" in a setup that has none: then `name`, which the picks know the mod by.
    pub title: String,
    /// The line under the name.
    pub about: String,
    /// "typed", "list", "inside" or "none".
    pub source: String,
    /// It changes the HUD.
    pub hud: bool,
}

impl Skin {
    /// What the player reads.
    pub fn shown(&self) -> &str {
        if self.title.is_empty() {
            &self.name
        } else {
            &self.title
        }
    }
}

/// How one of the player's own mods is shown, as the engine has it now.
#[derive(Serialize, Deserialize, Debug, Clone, Default, PartialEq)]
#[serde(default)]
pub struct OwnName {
    /// `Skin::name`.
    pub key: String,
    pub title: String,
    pub about: String,
    pub source: String,
}

impl Default for Skin {
    fn default() -> Self {
        Skin {
            name: String::new(),
            file: String::new(),
            note: String::new(),
            recommended: true,
            why: String::new(),
            title: String::new(),
            about: String::new(),
            source: String::new(),
            hud: false,
        }
    }
}

#[derive(Serialize, Deserialize, Debug, Clone, Default, PartialEq)]
#[serde(default)]
pub struct ModInfo {
    pub name: String,
    /// "fps", "fix", "qol" or "extras".
    pub group: String,
    pub tip: String,
    /// The gain as a row shows it: "" for none, "0" for one that was measured as nothing, "~" in front of an estimate.
    pub fps: String,
    /// The tab the row is on: "mods", "map", "graphics" or "sound". None from a pack that does not say: then the
    /// window's own group and text for that name count.
    pub tab: Option<String>,
    /// What it does in two to four sentences, "" when the pack has only the short text.
    pub about: String,
    /// Whether a first install starts with it.
    pub start: bool,
    /// Whether the pack recommends it on or off. None: neither.
    pub recommended: Option<bool>,
    /// The shapes of the picture ("4:3") it is recommended at, everywhere when empty.
    pub at: Vec<String>,
}

/// A mod that is a row of choices.
#[derive(Serialize, Deserialize, Debug, Clone, Default, PartialEq)]
#[serde(default)]
pub struct ChoiceMod {
    #[serde(rename = "mod")]
    pub mod_name: String,
    /// "flash", "thick", "voice" or "opt:<mod name>".
    pub id: String,
    pub name: String,
    pub about: String,
    pub tab: String,
    pub group: String,
    pub more: String,
    /// What a first install starts with.
    pub rec: Value,
    /// Whether the pack also recommends `rec`.
    pub recommended: bool,
    pub base: Value,
    pub off: bool,
    /// {id, label, tip, fps?}, "off" first.
    pub options: Vec<Value>,
}

#[derive(Serialize, Deserialize, Debug, Clone, Default, PartialEq)]
#[serde(default)]
pub struct MapMod {
    pub name: String,
    /// As a mod's own. None: the pack has none, then the window's own figure stands.
    pub fps: Option<String>,
    pub about: String,
    pub recommended: Option<bool>,
}

#[derive(Serialize, Deserialize, Debug, Clone, Default, PartialEq)]
#[serde(default)]
pub struct MapMods {
    pub low: MapMod,
    pub light: MapMod,
}

#[derive(Serialize, Deserialize, Debug, Clone, Default, PartialEq)]
#[serde(default)]
pub struct Switch {
    pub id: String,
    pub name: String,
    pub tip: String,
    pub off: String,
    pub on: String,
    /// What "on" does to the FPS, percent. None: nobody has measured it.
    pub fps: Option<f64>,
    /// More than "off" and "on": the row shows these, the pack's own first. Empty for an ordinary switch.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub choices: Vec<SwitchChoice>,
}

#[derive(Serialize, Deserialize, Debug, Clone, Default, PartialEq)]
#[serde(default)]
pub struct SwitchChoice {
    pub id: String,
    pub label: String,
    pub tip: String,
}

/// A row of choices the pack puts on a tab.
#[derive(Serialize, Deserialize, Debug, Clone, Default, PartialEq)]
#[serde(default)]
pub struct Steps {
    pub id: String,
    pub name: String,
    pub tip: String,
    /// The tab the row is on: "network".
    pub tab: String,
    /// What a first install starts with, and what is recommended.
    pub start: String,
    pub positions: Vec<Step>,
}

#[derive(Serialize, Deserialize, Debug, Clone, Default, PartialEq)]
#[serde(default)]
pub struct Step {
    pub id: String,
    pub label: String,
    pub tip: String,
    /// Not in the row at rest, only the slider's right end.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub end: bool,
}

/// What a choice does to the FPS, percent.
#[derive(Serialize, Deserialize, Debug, Clone, Default, PartialEq)]
#[serde(default)]
pub struct RowFigure {
    pub fps: f64,
    /// False for an estimate.
    pub measured: bool,
}

/// A mod that is new or changed since the last install made with this app.
#[derive(Serialize, Deserialize, Debug, Clone, Default, PartialEq)]
#[serde(default)]
pub struct News {
    pub name: String,
    pub version: String,
    pub lines: Vec<String>,
}
