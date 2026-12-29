//! Updates: the app and the pack have a version each. Every sentence about them in the title bar and in the
//! versions panel, the news after an update, "What's new", the two changelogs as one list, the Start menu row and
//! the game folder (the page's `update`, `report`, `told`, `status`, `welcome`, `versions`, `byDay`, `since`,
//! `PANELS.about`, `PANELS.news`, `PANELS.changes`, `setMenu`, `ACTS.folder`).
//!
//! The round arrow finishes its turn before an answer to a check is shown, so that a quick one does not flicker.
//! That is the window's: it holds the news back that long and hands over only the last of them.

mod panels;
#[cfg(test)]
mod tests;

use super::engine::{About, Update};
use super::{Folder, Link, Piece, Say, State, Timer, TitleView, say, start};
use crate::action::{Cue, Effect};
use crate::model::Model;
use crate::setup::Setup;
use crate::view::Panel;
use dlpack_words::{Lang, t, tf};
pub(crate) use panels::{about, changes, news};

/// How long good news stands in the title bar before it fades, ms: "You have the latest pack" and a pack that has
/// just come.
const READ: u32 = 3000;
const READ_PACK: u32 = 6000;

#[derive(Debug, Clone, PartialEq)]
pub struct Up {
    /// The last news about updates.
    pub up: Update,
    /// When the pack was last seen to be current, "HH:MM".
    pub seen: String,
    /// Nothing was pressed yet: the app may restart by itself into a new version.
    pub idle: bool,
    /// How many rows and mods the pack had when it was last looked at: a pack that brings more is shown anew.
    pub known: usize,
    /// "Earlier versions" was pressed.
    pub older: bool,
    /// The title bar's line, as it was last said. It is said when news comes and when the state changes, not
    /// in between.
    pub line: Vec<Piece>,
    /// That line has been read and fades.
    pub bye: bool,
    pub bye_timer: u64,
    /// The versions panel's line about updates, as it was last said: when the panel opens and when news comes.
    pub status: Vec<Piece>,
    /// The versions panel's two changelogs, as they were when it opened.
    pub log: Vec<Say>,
    /// There are more versions than the panel lists.
    pub more: bool,
    /// What the Start menu row says instead of its own words ("Windows did not allow that.").
    pub menu_said: Option<String>,
    /// The foot line under a panel of text.
    pub hint: String,
}

impl Default for Up {
    fn default() -> Up {
        Up {
            up: Update::default(),
            seen: String::new(),
            idle: true,
            known: 0,
            older: false,
            line: Vec::new(),
            bye: false,
            bye_timer: 0,
            status: Vec::new(),
            log: Vec::new(),
            more: false,
            menu_said: None,
            hint: String::new(),
        }
    }
}

pub(crate) fn about_known(model: &mut Model, about: About, _fx: &mut Vec<Effect>) {
    model.pack.version = about.version.clone();
    model.flow.world.about = about;
}

/// The round arrow was pressed. On the first start it gets the mods, later it looks for updates, one check at a
/// time.
pub(crate) fn arrow(model: &mut Model, fx: &mut Vec<Effect>) {
    if model.first().is_some() {
        if !model.flow.start.fetching {
            start::fetch_mods(model, fx);
        }
    } else if !matches!(model.flow.update.up.state.as_str(), "checking" | "downloading") {
        fx.push(Effect::Check { asked: true });
    }
}

/// News about updates came in (the page's `report`).
pub(crate) fn report(model: &mut Model, update: Update, setup: Option<Box<Setup>>, fx: &mut Vec<Effect>) {
    let heading = start::words(model).heading;
    let old = std::mem::replace(&mut model.flow.update.up, update.clone());
    // an even newer version may come out during a download: then the words change too (the page kept them)
    let same = old.state == update.state && old.what == update.what && old.version == update.version;
    let pack = update.state == "pack";
    let up = &mut model.flow.update;
    if pack || update.state == "current" && update.stale != Some(true) {
        up.seen = update.at.clone();
    }
    up.bye = false;
    up.bye_timer += 1;
    if pack {
        if let Some(setup) = setup {
            super::read_setup(model, &setup);
        }
        arrived(model, fx);
    }

    let state = model.flow.state;
    // (also with no game found: what a new version mends may be just that)
    let waiting =
        matches!(state, State::Ready | State::Lost) || model.first().is_some() && state != State::Installing;
    let alone = update.state == "restart" && model.flow.update.idle && model.ui.open.is_none() && waiting;
    if alone {
        model.flow.update.line = vec![Piece::text(t("Restarting"))];
    } else if same && update.state == "downloading" && !model.flow.update.line.is_empty() {
        // only the share changes, the words in front of it stay
        let share = say::percent(update.share.unwrap_or(0.0));
        if let [Piece::Text(line)] = model.flow.update.line.as_mut_slice()
            && let Some((words, _)) = line.rsplit_once(' ')
        {
            *line = format!("{words} {share}");
        }
    } else {
        say_now(model);
    }
    let ms = match update.state.as_str() {
        "current" | "closed" => Some(READ),
        "pack" if state == State::Ready => Some(READ_PACK),
        _ => None,
    };
    if let Some(ms) = ms {
        fx.push(Effect::After {
            ms,
            act: Box::new(super::Act::Timer(Timer::Bye(model.flow.update.bye_timer))),
        });
    }
    say_status(model);
    if pack && state == State::Ready && model.newer() {
        fx.push(Effect::Cue(Cue::Arrived));
    } else if start::words(model).heading != heading {
        fx.push(Effect::Cue(Cue::Heading));
    }
    if alone {
        fx.push(Effect::Restart(Box::new(model.s.clone())));
    }
}

/// An install has put the pack into the game. One that had been downloaded is no news any more: nothing newer
/// is known since it came (the page went on saying that it was downloaded).
pub(crate) fn installed(model: &mut Model) {
    let up = &mut model.flow.update;
    if up.up.state == "pack" {
        up.up = Update {
            state: "current".into(),
            at: std::mem::take(&mut up.up.at),
            ..Update::default()
        };
        // it has been read
        up.bye = true;
        up.bye_timer += 1;
    }
}

/// A new pack's rows are there. The picks stay; what the pack adds starts as on a first install and is marked
/// "New".
fn arrived(model: &mut Model, fx: &mut Vec<Effect>) {
    // a switch the player moved is put there first, then the picks
    let wanted = model.s.word(super::clean::KEY).to_string();
    super::clean::stand_on(model, &wanted);
    let mut s = model.full(&super::memory::seeing(model, &model.s));
    super::clean::settle(model, &mut s);
    model.s = s;
    model.read = super::memory::seeing(model, &model.read);
    model.was = model.was.as_ref().map(|was| super::memory::seeing(model, was));
    let n = model.pack.settings.len() + model.pack.mods.len();
    if n != model.flow.update.known {
        model.flow.update.known = n;
        // the Mods tab opens at the kind of mod where something is new, once per pack
        model.ui.led = false;
        if let Some(open) = model.ui.open.filter(|p| *p != Panel::News) {
            super::build(model, Some(open), fx);
        }
    }
}

/// Says the title bar's line anew (the page's `bar(told())`).
pub(crate) fn say_now(model: &mut Model) {
    model.flow.update.line = told(model);
}

/// What the title bar says about updates, in as few words as possible. Downloaded and installed are never mixed
/// up.
fn told(model: &Model) -> Vec<Piece> {
    let Up { up, seen, .. } = &model.flow.update;
    let (pack, in_game) = (&model.pack.pack, &model.pack.pack_in_game);
    let state = model.flow.state;
    let line = match up.state.as_str() {
        "checking" => t("Checking").to_string(),
        "current" if state == State::Installing => String::new(),
        "current" if up.stale == Some(true) => {
            if seen.is_empty() {
                t("Try again in 5 minutes").to_string()
            } else {
                tf!("Last checked at {seen}", seen = seen)
            }
        }
        "current" if !model.newer() && model.dropped().is_none() => {
            tf!("You have the latest pack, {pack}", pack = pack)
        }
        "current" if model.dropped().is_some() || pack != in_game => {
            tf!("Pack {pack} is the latest", pack = pack)
        }
        "current" => t("The latest mods are downloaded").to_string(),
        "downloading" => {
            let what = match (up.what.as_deref(), &up.version) {
                (Some("app"), _) => t("New app version").to_string(),
                (Some("mods"), _) => t("Mods").to_string(),
                (_, Some(v)) if !v.is_empty() && v != pack => tf!("Pack {v}", v = v),
                _ => t("New mods").to_string(),
            };
            format!("{what} {}", say::percent(up.share.unwrap_or(0.0)))
        }
        "restart" => return vec![Piece::link(Link::Restart, t("Restart to update the app"))],
        "pack" if state == State::Ready => model.arrives().downloaded(),
        "pack" if model.newer() => {
            return vec![Piece::link(Link::Again, model.arrives().ready())];
        }
        "offline" => t("No connection").to_string(),
        "failed" => return vec![Piece::link(Link::About, t("Update failed"))],
        "closed" => t("Updates are off").to_string(),
        _ => String::new(),
    };
    if line.is_empty() {
        Vec::new()
    } else {
        vec![Piece::Text(line)]
    }
}

/// Says the versions panel's line about updates anew, when that panel is open.
pub(crate) fn say_status(model: &mut Model) {
    if model.ui.open == Some(Panel::About) {
        model.flow.update.status = panels::status(model);
        model.flow.memory.labels.update_details = None;
    }
}

/// A panel was opened: the versions are read once, a pack that comes meanwhile does not move them.
pub(crate) fn built(model: &mut Model) {
    model.flow.update.menu_said = None;
    if model.ui.open == Some(Panel::About) {
        say_status(model);
        list(model);
    }
}

/// The other language, at once: what the versions panel holds is said again.
pub(crate) fn language(model: &mut Model, fx: &mut Vec<Effect>) {
    let to = match dlpack_words::lang() {
        Lang::En => Lang::Ru,
        Lang::Ru => Lang::En,
    };
    dlpack_words::set(to);
    say_now(model);
    built(model);
    fx.push(Effect::Language(to.code().to_string()));
}

fn list(model: &mut Model) {
    let (rows, more) = panels::versions(model);
    model.flow.update.log = rows;
    model.flow.update.more = more;
}

pub(crate) fn bye(model: &mut Model, serial: u64, _fx: &mut Vec<Effect>) {
    if serial == model.flow.update.bye_timer {
        model.flow.update.bye = true;
    }
}

/// The first start of a new version: its changelog is open, this one time (the page's `welcome`).
pub(crate) fn welcome(model: &mut Model, fx: &mut Vec<Effect>) {
    if model.flow.world.about.updated_from.is_empty() || model.flow.state != State::Ready {
        return;
    }
    super::build(model, Some(Panel::News), fx);
    model.flow.update.hint = t("To read this again, click Deadlock Pack at the top.").to_string();
    fx.push(Effect::Seen);
    fx.push(Effect::Cue(Cue::Version));
}

/// "Earlier versions": all of them in a list that scrolls. How high it is and where it stands is the window's.
pub(crate) fn older(model: &mut Model, _fx: &mut Vec<Effect>) {
    if model.ui.open == Some(Panel::About) {
        model.flow.update.older = true;
        list(model);
    }
}

/// "Restart to update the app". Never while something is written to the game.
pub(crate) fn restart(model: &mut Model, fx: &mut Vec<Effect>) {
    if model.flow.state != State::Installing {
        fx.push(Effect::Restart(Box::new(model.s.clone())));
    }
}

/// Whether the app is in the Start menu, at the start or after a press. A refusal leaves it as it was, and the
/// row says so as long as the panel stays open.
pub(crate) fn start_menu(model: &mut Model, state: Option<String>, refused: bool, _fx: &mut Vec<Effect>) {
    if !refused {
        model.flow.world.start_menu = state;
    }
    let refused = refused && model.ui.open == Some(Panel::About);
    model.flow.update.menu_said = refused.then(|| t("Windows did not allow that.").to_string());
}

/// "Add it" / "Remove".
pub(crate) fn set_menu(model: &mut Model, fx: &mut Vec<Effect>) {
    fx.push(Effect::SetStartMenu(
        model.flow.world.start_menu.as_deref() != Some("in"),
    ));
}

/// Another game folder was picked, or none.
pub(crate) fn folder(model: &mut Model, answer: Folder, fx: &mut Vec<Effect>) {
    match answer {
        Folder::None => {}
        Folder::Read(setup) => {
            super::read_setup(model, &setup);
            // without a game in it nothing on the screen moves
            let Some(found) = model.flow.world.found.clone() else {
                return;
            };
            model.ui.met.clear();
            // another game, which the last install did not go into
            model.flow.start.installed = None;
            model.take(found);
            model.flow.memory.aside = None;
            model.flow.memory.swap = None;
            super::memory::recall(model);
            super::turn_to(model, State::Ready, None, fx);
        }
        Folder::Wrong(why) => {
            model.flow.start.wrong = why;
            if model.ui.open == Some(Panel::About) {
                // the panel is drawn anew, with the ways back as they are possible now
                model.flow.back.early = model.first().is_some();
                built(model);
            }
            fx.push(Effect::Cue(Cue::Sub));
        }
    }
}

pub(crate) fn title(model: &Model) -> TitleView {
    let update = &model.flow.update;
    TitleView {
        version: model.pack.version.clone(),
        open: matches!(model.ui.open, Some(Panel::About | Panel::News)),
        line: update.line.clone(),
        up: update.up.state.clone(),
        share: update.up.share.unwrap_or(0.0),
        bye: update.bye,
        hidden: matches!(
            model.flow.state,
            State::Installing | State::Getting | State::Nonet
        ),
    }
}
