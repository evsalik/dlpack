//! What the engine answers, field for field as the shell sends it today (run.rs, back.rs, fetch.rs, update.rs,
//! gain.rs, `About`). The window hands each answer to the model inside a [`super::Act`].

use crate::picks::Picks;
use crate::setup::Entry;
use dlpack_words::{t, tf};
use serde::{Deserialize, Serialize};

/// What the app knows about itself, once, before anything is drawn.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct About {
    pub version: String,
    /// The app's changelog, newest first.
    pub app_news: Vec<Entry>,
    /// The version the player updated from, when this is the first start of a newer one.
    pub updated_from: String,
    /// Windows draws the window's edge.
    pub framed: bool,
    /// The versions panel offers the choice of language.
    pub language: bool,
    /// What was picked before the app restarted into this version. With a setup it comes in `Action::Load`; this is
    /// for a first start, which has none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub picks: Option<Box<Picks>>,
}

/// News about updates (the page's `APP.update`). `state` is one of: "" (nothing to say), checking, current,
/// downloading, restart, pack, offline, failed, closed.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Default)]
#[serde(default)]
pub struct Update {
    pub state: String,
    /// With "downloading": "app", "pack" or "mods".
    #[serde(skip_serializing_if = "Option::is_none")]
    pub what: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub share: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub why: Option<String>,
    /// With "current": the player asked, but only a copy that may be some minutes old could be read.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stale: Option<bool>,
    /// The time on this PC when it was said, "HH:MM". The window adds it (the page's `clock()`).
    pub at: String,
}

/// What comes in while the mods are first fetched. `state` is one of: getting, view, ready, offline, failed,
/// needsApp.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Default)]
#[serde(default)]
pub struct Fetch {
    pub state: String,
    pub share: f64,
    pub size: u64,
    pub pending: Vec<String>,
    pub view: bool,
    pub why: String,
}

/// A step of an install, an undo or a removal. `share` is 0 to 1 over the whole of it.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Default)]
#[serde(default)]
pub struct Step {
    pub name: String,
    pub share: f64,
    /// Minutes until a long download is here, 0 for less than one. None: there is none, or it can't be told.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub left: Option<u32>,
}

/// How an install, an undo or a removal ended.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Default)]
#[serde(default)]
pub struct Reply {
    pub ok: bool,
    /// The headline when it did not work.
    pub title: String,
    pub why: String,
    /// Things the player should know after one that worked.
    pub notes: Vec<String>,
    /// After a removal: Steam should check the game's files.
    pub check: bool,
    /// What the game gains now and what this install changed.
    pub gain: Option<Gain>,
    /// The saved mods were damaged: they are fetched again.
    pub refetch: bool,
    /// Deadlock runs, so nothing was changed: the window waits until it is closed and asks again.
    pub running: bool,
    /// Something went wrong, not only in the way: "Copy details" is offered.
    pub fault: bool,
    /// Files in the game are changed now: the backup folder is offered.
    pub mixed: bool,
    /// There is no log to open.
    pub nolog: bool,
    /// An install that failed and left files changed can be undone.
    pub undo: bool,
    /// After an install that failed: no mods are on this PC any more (the page's own `setup` call said so, or
    /// `refetch`). The window sets it.
    pub lost: bool,
}

/// What the finished screen reads, all as fractions (gain.rs).
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Gain {
    /// Nothing of the pack was in the game before.
    pub first: bool,
    /// From before the install to now. Below 0 is a loss.
    pub change: f64,
    /// What is in the game now against the plain game.
    pub total: f64,
    pub change_low: Option<f64>,
    pub total_low: Option<f64>,
    /// What is different from before, the largest first, those without a figure last.
    pub rows: Vec<GainRow>,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Default)]
#[serde(default)]
pub struct GainRow {
    pub name: String,
    /// "on", "off", "updated" or "settings".
    pub how: String,
    /// This one's own part of the change. None: the pack has no figure for it.
    pub avg: Option<f64>,
}

/// What can be undone, taken out and cleaned up right now (back.rs).
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Default)]
#[serde(default)]
pub struct GoingBack {
    pub undo: Option<Undo>,
    pub remove: Option<Remove>,
    pub backups: Backups,
}

/// What "Undo the last install" would do now.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Default)]
#[serde(default)]
pub struct Undo {
    /// "install" or "removal".
    pub what: String,
    /// "2026-12-24_03-12-05"
    pub when: String,
    /// The pack that install put in, "" for a removal.
    pub pack: String,
    /// The pack that comes back, "" when nobody noted it.
    pub to: String,
    /// The game had no pack before.
    pub first: bool,
    pub changed: Vec<String>,
    pub stays: Vec<String>,
    /// Why it can't be undone, "" when it can.
    pub blocked: String,
}

/// What "Remove everything" would do now.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Remove {
    pub mods: usize,
    pub own: usize,
    /// Own mods that an install switched off and that come back if the own mods are kept.
    #[serde(skip_serializing_if = "is_zero")]
    pub back: usize,
    pub sol: u64,
    pub sol_back: bool,
    pub size: u64,
    /// The autoexec.cfg from before the pack comes back whole.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub autoexec_back: bool,
}

fn is_zero(n: &usize) -> bool {
    *n == 0
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Default)]
#[serde(default)]
pub struct Old {
    pub count: usize,
    pub bytes: u64,
    pub names: Vec<String>,
    pub first: String,
    pub last: String,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Default)]
#[serde(default)]
pub struct Backups {
    pub count: usize,
    pub bytes: u64,
    pub dir: String,
    pub old: Option<Old>,
}

/// How deleting old backups went.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Default)]
#[serde(default)]
pub struct Cleaned {
    pub removed: usize,
    pub freed: u64,
    pub left: usize,
    pub why: String,
}

/// What the window says for the engine when it cannot answer in its own words. The page had these sentences in
/// host.js.
pub const UNREADABLE_MODS: &str = "The downloaded mods could not be read.";
/// The heading when the setup could not be read at the start.
pub const UNREADABLE: &str = "The pack could not be read";

const UNREADABLE_PACK: &str = "The new pack could not be read. ";

/// `why` of an update that came but could not be read. `e` is the engine's reason.
pub fn unreadable_pack(e: &str) -> String {
    format!("{UNREADABLE_PACK}{e}")
}

/// A `why` as the window shows it. It is kept in English: "Copy details" takes it as it is.
pub(crate) fn why_shown(why: &str) -> String {
    match why.strip_prefix(UNREADABLE_PACK) {
        Some(e) => tf!("The new pack could not be read. {e}", e = t(e)),
        None => t(why).to_string(),
    }
}

impl Reply {
    /// An install, an undo or a removal that ended with an error of the engine itself instead of an answer.
    pub fn threw(e: &str) -> Reply {
        Reply {
            title: "Nothing was changed".into(),
            why: e.into(),
            fault: true,
            ..Reply::default()
        }
    }
}
