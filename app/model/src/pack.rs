//! Every choice of the pack in one place: what it is called, its one-line explanation and what the pack recommends.
//! [`Pack::built_in`] is what the window starts from and what it uses where the pack says nothing; `Pack::read`
//! puts the pack's own rows over it.

use crate::setup::{Skin, SolColor};
use crate::val::Val;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// The tab a row is on.
#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[serde(rename_all = "lowercase")]
pub enum Topic {
    Map,
    Graphics,
    Network,
    Sound,
    Mods,
    Yours,
}

impl Topic {
    pub const ALL: [Topic; 6] = [
        Topic::Map,
        Topic::Graphics,
        Topic::Network,
        Topic::Sound,
        Topic::Mods,
        Topic::Yours,
    ];

    /// The name on the tab and in the lists.
    pub fn title(self) -> &'static str {
        match self {
            Topic::Map => "Map",
            Topic::Graphics => "Graphics",
            Topic::Network => "Network",
            Topic::Sound => "Sound and keys",
            Topic::Mods => "Mods",
            Topic::Yours => "Your mods",
        }
    }

    pub fn id(self) -> &'static str {
        match self {
            Topic::Map => "map",
            Topic::Graphics => "graphics",
            Topic::Network => "network",
            Topic::Sound => "sound",
            Topic::Mods => "mods",
            Topic::Yours => "yours",
        }
    }

    pub fn of(id: &str) -> Option<Topic> {
        Topic::ALL.into_iter().find(|t| t.id() == id)
    }
}

/// The kind of mod, a tab of its own on the Mods tab.
#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[serde(rename_all = "lowercase")]
pub enum Group {
    Fps,
    Fix,
    Qol,
    /// What starts off and is for who wants it. Only there when the pack puts something in it.
    Extras,
}

impl Group {
    pub const ALL: [Group; 4] = [Group::Fps, Group::Fix, Group::Qol, Group::Extras];

    pub fn title(self) -> &'static str {
        match self {
            Group::Fps => "More FPS",
            Group::Fix => "Must-have fixes",
            Group::Qol => "Quality of life",
            Group::Extras => "Extras",
        }
    }

    pub fn id(self) -> &'static str {
        match self {
            Group::Fps => "fps",
            Group::Fix => "fix",
            Group::Qol => "qol",
            Group::Extras => "extras",
        }
    }

    /// Anything the window does not know is quality of life, as in the engine.
    pub fn of(id: &str) -> Group {
        match id {
            "fps" => Group::Fps,
            "fix" => Group::Fix,
            "extras" => Group::Extras,
            _ => Group::Qol,
        }
    }
}

/// What the pack recommends in a row.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Default)]
#[serde(rename_all = "lowercase")]
pub enum Rec {
    /// Nothing: no mark, never one of "your changes", and "Use everything recommended" leaves the row as it is.
    #[default]
    None,
    Is(Val),
    /// Anything from the first to the second, both included.
    Range(f64, f64),
}

/// One choice of a row.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct Opt {
    pub id: Val,
    pub label: String,
    /// Shown in the foot line when the choice is pointed at.
    pub tip: String,
    /// The gain or cost, "+2.1%"; "~" in front marks an estimate and is shown as "about".
    pub fps: Option<String>,
    /// The pack's figure for it, percent: what the total counts with. None where the pack says nothing, also behind
    /// a figure of the window's own.
    pub cost: Option<f64>,
    /// That figure was measured.
    pub measured: bool,
    /// Not in the row at rest: it is the slider's right end, and stands in the row only while it is picked.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub end: bool,
}

/// A row with choices, a switch or a slider.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct Setting {
    pub id: String,
    pub topic: Topic,
    /// For a row on the Mods tab: the kind of mod it is listed with.
    pub group: Option<Group>,
    /// The mod this row stands for. Its first choice then means "not installed".
    pub mod_name: Option<String>,
    pub name: String,
    /// The line shown for the whole row.
    pub about: String,
    /// The pack's longer text, shown instead of `about` when it has one.
    pub more: Option<String>,
    /// What a first install starts with.
    pub start: Val,
    pub rec: Rec,
    /// The choice that is Deadlock's own value, where that is known and its label does not say so already.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stock: Option<Val>,
    pub opts: Vec<Opt>,
    /// Only shown while the row named first is set to the second ("light", "sol").
    pub only: Option<(String, String)>,
    /// Only usable while that switch is on ("low"). The row keeps its place and is dimmed.
    pub needs: Option<String>,
    /// Drawn as a switch: its choices are "on" and "off".
    pub toggle: bool,
    /// Its files are behind the installed game.
    pub old: bool,
    /// One of the rows the preset goes with, in the part "Detail" of Graphics.
    pub fine: bool,
    /// Its explanation always stands under the row.
    pub explained: bool,
    /// A row the pack added ("opt:<mod name>"): its pick is kept in `Picks::options`, under its mod's name.
    pub generic: bool,
    /// A row that only the pack knows: its id there, the pick is in `Picks::see`. On Graphics it is a switch for
    /// something the pack hides, on another tab a row of choices.
    pub see: Option<String>,
    /// What switching it on does to the FPS, percent.
    pub cost: f64,
    /// The gain of a switch, as a row shows it. "0": measured as nothing.
    pub fps: Option<String>,
    /// A row of values in "Detail" of Graphics that only the pack knows.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub detail: bool,
    /// The stretch of numbers the pack has proven for the row: a value of one's own can be picked on it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exact: Option<crate::exact::Exact>,
}

impl Setting {
    /// A switch for something the pack hides, in the part "Show more" of Graphics.
    pub fn hides(&self) -> bool {
        self.see.is_some() && self.topic == Topic::Graphics && !self.detail
    }
}

/// A mod that is a switch.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct Mod {
    pub name: String,
    pub group: Group,
    /// One line on what it does.
    pub tip: String,
    /// "0": measured as nothing.
    pub fps: String,
    pub old: bool,
    pub tab: Topic,
    /// The pack's longer text, "" for none.
    pub about: String,
    pub start: bool,
    /// Recommended on or off; None: neither.
    pub rec: Option<bool>,
    /// The shapes of the picture ("4:3") both are for. At any other one it starts off and nothing is recommended.
    pub at: Vec<String>,
}

/// The pack's figures for its settings, percent: so much, and so much for the draw distance (two lines in the game).
#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq)]
pub struct Estimate {
    pub base: f64,
    pub farz: f64,
    pub ext: f64,
}

/// The three steps of the preset, and what each sets.
pub const PRESETS: [(&str, f64, &str, &str); 3] = [
    ("comp", 4.0, "bi", "low"),
    ("bal", 2.0, "a4", "low"),
    ("qual", 0.0, "a16", "high"),
];

/// The rows and mods as the window lists them, and what is known about this PC besides the picks. The page
/// called it `P`.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct Pack {
    /// In the order of the tabs' rows.
    pub settings: Vec<Setting>,
    pub mods: Vec<Mod>,
    pub estimate: Estimate,
    /// How much of every further gain of the rows of values in "Detail" counts, 0 to 1.
    #[serde(default)]
    pub overlap: f64,
    /// The values that are highly not recommended, from the pack.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub risky: Vec<crate::risk::Risk>,
    /// The mods that have a measured figure, [name, percent].
    pub figures: Vec<(String, f64)>,
    /// The mods whose figure is not of the test that `source` speaks of: with one of them listed, no line.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub elsewhere: Vec<String>,
    /// Who measured the figures, and on what: the line under a total.
    pub source: String,
    /// The pack was measured. Only then can the window say that a setup makes no difference.
    pub measured: bool,
    /// The player's own mods.
    pub skins: Vec<Skin>,
    /// The mod behind the rows that are no mod's choice: low, light, voice.
    pub row_mod: BTreeMap<String, String>,
    /// Mods the pack has renamed, (the name before, the name now).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub renamed: Vec<(String, String)>,
    /// The Sol colour choices as the pack names them.
    pub sol_colors: Vec<SolColor>,
    /// A Sol map in the game is for an older version of the game's map.
    pub sol_stale: bool,
    pub sol_snow_stays: bool,
    /// The player's own FPS limit, when it differs from the pack's.
    pub fps_limit: Option<String>,
    /// VSync is on in the game.
    pub vsync: bool,
    /// The player's own render scale as a whole percentage, when it is below 100.
    pub render_scale: Option<u32>,
    /// The app's version as the title bar shows it.
    pub version: String,
    /// The pack version in use, and the one in the game ("" when not known).
    pub pack: String,
    pub pack_in_game: String,
    /// What the game has now against the plain game, as a share. None: nothing of the pack is in it.
    pub fps_now: Option<f64>,
    pub newer: bool,
    pub practice: bool,
    pub path: String,
    pub backup: String,
}
