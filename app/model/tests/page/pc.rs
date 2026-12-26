//! The made-up PC every check runs on, as the engine would describe it: the same rows, texts, figures, own mods and
//! setups that sample-host.js gave the page. pc.json was written from that file and read back through the page's own
//! host.js, which made exactly the page's rows and picks of it.
//!
//! One thing is not the page's: its two mods that are recommended neither way ("No music, quieter guns" and "Kill
//! sounds") start switched on here. Every mod is on for most players of these checks, and a mod that is marked
//! neither way and left out of a first install now counts as a change (tests/changes.rs).

use dlpack_model::{Picks, Setup};
use serde_json::{Value, json};

/// Whose setup is in the game.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Who {
    /// Uses the pack: Project Sol, no snow, voices at 50 %, a field of view of 1.8, every mod on. Their pack did not
    /// have the Hideout fix and "No air move indicator" yet.
    Yours,
    /// Never installed it. Plays at 1920×1080 with an FPS limit of their own.
    First,
    /// As `Yours` with full voices. "Vindicta scope" is new, too: something new in two tabs and two kinds of mod.
    Mine,
    /// Has exactly what is recommended, and every mod on.
    Same,
}

impl Who {
    pub fn id(self) -> &'static str {
        match self {
            Who::Yours => "yours",
            Who::First => "first",
            Who::Mine => "mine",
            Who::Same => "same",
        }
    }
}

fn all() -> Value {
    serde_json::from_str(include_str!("pc.json")).expect("pc.json is JSON")
}

/// The engine's JSON for this player, to change before it is loaded: `setup["solStale"] = json!(true)`.
pub fn setup(who: Who) -> Value {
    let all = all();
    let mut setup = all["setup"].clone();
    setup["choices"] = all["picks"][who.id()].clone();
    if who == Who::First {
        setup["packInGame"] = json!("");
        setup["now"] = json!("1920×1080");
        setup["hz"] = json!(144);
    }
    setup
}

/// `setup` with some of its fields replaced: `with(setup(Who::Mine), json!({"pack": "6.6.0"}))`.
pub fn with(mut setup: Value, fields: Value) -> Value {
    for (key, value) in fields.as_object().expect("fields are an object") {
        assert!(setup.get(key).is_some(), "the engine sends no {key:?}");
        setup[key] = value.clone();
    }
    setup
}

pub fn typed(setup: &Value) -> Setup {
    serde_json::from_value(setup.clone()).expect("the engine's setup")
}

/// The picks this player has in the game.
pub fn picks(who: Who) -> Picks {
    serde_json::from_value(all()["picks"][who.id()].clone()).expect("picks")
}

/// The news of three changed mods, as sample-host.js has them: a mod with a short name, two with long ones.
pub fn changed() -> Value {
    json!([
        {"name": "HUD++", "version": "4", "lines": ["Works with the newest Deadlock update.", "The unit frames are right again at 4:3."]},
        {"name": "Particle Pruning", "version": "3", "lines": ["Works with the newest Deadlock update."]},
        {"name": "Smooth soul orb glow", "version": "2", "lines": ["Uses fewer particles."]},
    ])
}

/// The pack's changelog from this version on back.
pub fn changelog(from: &str) -> Value {
    let list = [
        ("6.5.0-beta.10", "Smoother frames on the new map.", "22 Dec, beta"),
        (
            "6.5.0-beta.9",
            "HUD++ no longer stops the newest Deadlock at the start.",
            "22 Dec, beta",
        ),
        ("6.5.0-beta.8", "Outline width: 1x, 1.5x or 2x.", "21 Dec, beta"),
        ("6.5.0-beta.7", "Hideout fix: on or off.", "20 Dec, beta"),
    ];
    let at = list
        .iter()
        .position(|e| e.0 == from)
        .expect("a version of the list");
    list[at..]
        .iter()
        .map(|(v, line, day)| json!([v, [line], day]))
        .collect()
}

/// The same PC after a newer pack was downloaded that is not in the game yet. `news`: how many of [`changed`].
pub fn newer(setup: Value, pack: &str, news: std::ops::Range<usize>) -> Value {
    let changed: Vec<Value> = changed().as_array().unwrap()[news].to_vec();
    with(
        setup,
        json!({"pack": pack, "newer": true, "whatsNew": changed, "changelog": changelog(pack)}),
    )
}
