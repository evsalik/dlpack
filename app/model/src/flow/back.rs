//! Going back: undo the last install, take everything out, delete old backups. The engine does it and says what is
//! possible; here are the two rows of the versions panel, the one question before anything happens, and what is
//! said afterwards (the page's `waysIn`, `look`, `ASK`, `question`, `stay`, `keepOwn`, `goBack`, `clean`,
//! `wentWords`, `wentPanel`, `steamRow`, `steamCheck`).

mod words;

pub(crate) use words::{ask, ask_words, ways, went, went_words};

use super::engine::{Cleaned, GoingBack, Reply, Step, Undo};
use super::say::{percent, room};
use super::start::{Bar, Broke};
use super::{Link, Piece, State, turn_to};
use crate::action::{Cue, Effect, Focus};
use crate::model::Model;
use crate::setup::Setup;
use crate::view::Panel;
use dlpack_words::{t, tf};

/// What a question is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum What {
    Undo,
    Remove,
    Clean,
}

/// What the engine last said is possible (the page's `back`).
#[derive(Debug, Clone, PartialEq, Default)]
pub enum Known {
    /// Not asked yet, or an install has made the answer old.
    #[default]
    Unasked,
    /// It could not be read.
    Unreadable,
    Is(Box<GoingBack>),
}

/// The question on the screen.
#[derive(Debug, Clone, PartialEq)]
pub struct Ask {
    pub what: What,
    /// The panel it was asked from, and the state: Cancel leads back there.
    pub from: Option<Panel>,
    pub at: State,
    /// What a failed install had said, to say it again after Cancel.
    pub said: Broke,
    /// What was possible when it was asked: the question names this, and this is what is done.
    pub back: Box<GoingBack>,
    /// "Keep your own mods".
    pub own: bool,
    /// The old backups are being deleted: no way back from here.
    pub busy: bool,
}

/// A question that waits for the engine to say what is possible: what was asked, the panel it leads back to, and
/// the state it was asked in.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Asking {
    pub what: What,
    pub from: Option<Panel>,
    pub at: State,
}

/// What was done, for the screen after it.
#[derive(Debug, Clone, PartialEq)]
pub struct Went {
    pub what: What,
    /// The undo as it was offered.
    pub u: Option<Undo>,
    /// The own mods were kept through a removal.
    pub kept: bool,
    pub notes: Vec<String>,
    /// Steam should check the game's files.
    pub check: bool,
    /// Steam was asked to check them.
    pub asked: bool,
    /// What came of it, "" before there is an answer.
    pub steam: String,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Back {
    pub known: Known,
    pub ask: Option<Ask>,
    pub went: Option<Went>,
    /// Counts the looks: an answer to an older one is dropped.
    pub looks: u64,
    /// What the last clean-up freed, said behind the count of backups.
    pub tidied: String,
    /// They are being deleted. The big button waits for that, also when another panel was opened meanwhile.
    pub cleaning: bool,
    /// An undo or a removal is running.
    pub running: bool,
    /// What stands in place of the link "Undo this install" when it turned out impossible.
    pub undone: Option<String>,
    /// A question waits for the engine's answer about what is possible.
    pub asking: Option<Asking>,
    /// What was possible before the undo or the removal that is running: "Cancel" while it waits brings it back.
    pub had: Option<Known>,
    /// The versions panel was opened before the mods were on this PC, and says so until it is opened again.
    pub early: bool,
    /// The year, for days in other years ("4 Jan 2025"): `Act::Year`.
    pub year: i32,
}

/// A panel is opened or shut: what belongs to the one before it is over.
pub(crate) fn built(model: &mut Model) {
    let early = model.first().is_some();
    let back = &mut model.flow.back;
    back.undone = None;
    back.early = early;
}

/// Asks what is possible now (the page's `look`). A question that waited for an older answer is dropped.
pub(crate) fn look(model: &mut Model, fx: &mut Vec<Effect>) {
    if model.first().is_some() {
        return;
    }
    let back = &mut model.flow.back;
    back.looks += 1;
    back.asking = None;
    fx.push(Effect::GoingBack { look: back.looks });
}

pub(crate) fn looked(model: &mut Model, look: u64, answer: Option<GoingBack>, fx: &mut Vec<Effect>) {
    let state = model.flow.state;
    let back = &mut model.flow.back;
    if look != back.looks {
        return;
    }
    back.known = answer.map_or(Known::Unreadable, |x| Known::Is(Box::new(x)));
    if let Some(q) = back.asking.take()
        && q.at == state
    {
        put(model, q, fx);
    }
}

/// One question before anything happens. It may first have to ask the engine what is possible.
pub(crate) fn question(model: &mut Model, what: What, fx: &mut Vec<Effect>) {
    let at = model.flow.state;
    let from = match &model.flow.back.ask {
        Some(q) if at == State::Nope => q.from,
        _ => model.ui.open,
    };
    let q = Asking { what, from, at };
    let known = matches!(model.flow.back.known, Known::Is(_));
    if from == Some(Panel::About) && at != State::Nope && known {
        return put(model, q, fx);
    }
    if model.first().is_none() {
        look(model, fx);
        model.flow.back.asking = Some(q);
    }
}

/// Puts the question, or says why it can't be done.
fn put(model: &mut Model, Asking { what, from, at }: Asking, fx: &mut Vec<Effect>) {
    let found = match &model.flow.back.known {
        Known::Is(found) => Some(found.clone()),
        _ => None,
    };
    let can = |b: &GoingBack| match what {
        What::Undo => b.undo.as_ref().is_some_and(|u| u.blocked.is_empty()),
        What::Remove => b.remove.is_some(),
        What::Clean => b.backups.old.is_some(),
    };
    let blocked = found
        .as_ref()
        .and_then(|b| b.undo.as_ref())
        .map(|u| u.blocked.clone())
        .filter(|why| !why.is_empty());
    let Some(back) = found.filter(|b| can(b)) else {
        match at {
            State::Nope => turn_to(model, State::Ready, Some(Panel::About), fx),
            State::Failed => {
                let why = blocked.unwrap_or_else(|| "This install can't be undone.".to_string());
                let broke = &mut model.flow.start.broke;
                broke.undo = false;
                broke.why = tf!(
                    "{why} Follow HOW TO RESTORE.txt in the backup folder.",
                    why = t(&why)
                );
            }
            _ if matches!(model.ui.open, Some(Panel::Done | Panel::Went)) => {
                let why = blocked.unwrap_or_else(|| "This can't be undone.".to_string());
                model.flow.back.undone = Some(why);
            }
            _ => {}
        }
        return;
    };
    // asked again after it failed: Cancel still leads to where it was asked first
    let (at, said) = match model.flow.back.ask.take() {
        Some(before) if at == State::Nope => (before.at, before.said),
        _ => (at, model.flow.start.broke.clone()),
    };
    model.flow.back.ask = Some(Ask {
        what,
        from,
        at,
        said,
        back,
        own: true,
        busy: false,
    });
    turn_to(model, State::Ask, Some(Panel::Ask), fx);
    fx.push(Effect::Cue(Cue::Heading));
    fx.push(Effect::Focus(Focus::Link(Link::Stay)));
}

/// "Cancel" and Escape: back to where it was asked.
pub(crate) fn stay(model: &mut Model, fx: &mut Vec<Effect>) {
    let Some(q) = &model.flow.back.ask else {
        return;
    };
    if q.busy {
        return;
    }
    let (what, from, at) = (q.what, q.from, q.at);
    if at == State::Failed {
        model.flow.start.broke = q.said.clone();
    }
    let to = if from == Some(Panel::About) {
        State::Ready
    } else {
        at
    };
    turn_to(model, to, from, fx);
    fx.push(Effect::Cue(Cue::Heading));
    fx.push(Effect::Focus(Focus::Link(match what {
        What::Undo => Link::Back,
        What::Remove => Link::Out,
        What::Clean => Link::Tidy,
    })));
}

/// The switch "Keep your own mods".
pub(crate) fn keep_own(model: &mut Model, _fx: &mut Vec<Effect>) {
    if let Some(q) = &mut model.flow.back.ask {
        q.own = !q.own;
    }
}

/// The big button under a question: do it.
pub(crate) fn go_back(model: &mut Model, fx: &mut Vec<Effect>) {
    let Some(q) = &mut model.flow.back.ask else {
        return;
    };
    if q.busy {
        return;
    }
    if q.what == What::Clean {
        q.busy = true;
        let names = q.back.backups.old.as_ref().map(|o| o.names.clone());
        model.flow.back.cleaning = true;
        fx.push(Effect::Clean(names.unwrap_or_default()));
        return;
    }
    // the game will not be what the last install left
    model.flow.start.installed = None;
    // until it is known whether Deadlock runs, the question's heading and button stand
    let words = ask_words(model);
    let had = std::mem::take(&mut model.flow.back.known);
    turn_to(model, State::Installing, None, fx);
    model.flow.back.had = Some(had);
    model.flow.back.running = true;
    model.flow.start.bar = Bar {
        heading: words.heading,
        sub: quiet(model),
        label: words.button.label,
        ..Bar::default()
    };
    fx.push(Effect::AwaitGame {
        run: model.flow.run,
        seen: false,
    });
}

/// The line while something is written to the game.
fn quiet(model: &Model) -> Vec<Piece> {
    vec![Piece::text(if model.pack.practice {
        t("A practice copy. Your game is not touched.")
    } else {
        t("Keep Deadlock closed.")
    })]
}

/// Deadlock is closed, and an undo or a removal waited for that: it goes on. False: something else waited.
pub(crate) fn closed(model: &mut Model, run: u64, closed: bool, fx: &mut Vec<Effect>) -> bool {
    if !model.flow.back.running {
        return false;
    }
    if run != model.flow.run {
        return true;
    }
    model.flow.start.waits = None;
    let Some((what, own)) = model.flow.back.ask.as_ref().map(|q| (q.what, q.own)) else {
        return true;
    };
    if !closed {
        leave(model, fx);
        return true;
    }
    let (heading, effect) = match what {
        What::Remove => (t("Removing the pack"), Effect::Remove { run, own }),
        _ => (t("Undoing"), Effect::Undo { run }),
    };
    model.flow.start.bar = Bar {
        heading: heading.to_string(),
        sub: quiet(model),
        label: percent(0.0),
        share: Some(0.0),
        ..Bar::default()
    };
    fx.push(effect);
    true
}

/// A step of an undo or a removal: its name stands at once. False: it was a step of something else.
pub(crate) fn step(model: &mut Model, run: u64, step: Step, fx: &mut Vec<Effect>) -> bool {
    if !model.flow.back.running {
        return false;
    }
    if run != model.flow.run || model.flow.start.waits.is_some() {
        return true;
    }
    let bar = &mut model.flow.start.bar;
    let name = t(&step.name);
    if bar.heading != name {
        bar.heading = name.to_string();
        fx.push(Effect::Cue(Cue::Heading));
    }
    // the bar never goes back
    let share = bar.share.unwrap_or(0.0).max(step.share);
    bar.share = Some(share);
    bar.label = percent(share);
    bar.ms = 300;
    true
}

/// "Cancel" while an undo or a removal waits for Deadlock to be closed: back to where it was asked.
pub(crate) fn leave(model: &mut Model, fx: &mut Vec<Effect>) {
    let back = &mut model.flow.back;
    back.running = false;
    if let Some(had) = back.had.take() {
        back.known = had;
    }
    stay(model, fx);
}

/// An undo or a removal has ended.
pub(crate) fn went_back(
    model: &mut Model,
    run: u64,
    reply: Reply,
    setup: Option<Box<Setup>>,
    fx: &mut Vec<Effect>,
) {
    if run != model.flow.run || !model.flow.back.running {
        return;
    }
    if reply.running {
        // Deadlock was started meanwhile, and nothing was changed: it waits again
        fx.push(Effect::AwaitGame { run, seen: true });
        return;
    }
    let back = &mut model.flow.back;
    back.running = false;
    back.had = None;
    if !reply.ok {
        model.flow.start.broke = Broke {
            title: reply.title,
            why: reply.why,
            nolog: reply.nolog,
            fault: reply.fault,
            mixed: reply.mixed,
            undo: reply.undo,
        };
        return turn_to(model, State::Nope, None, fx);
    }
    if let Some(q) = &back.ask {
        let own = q.back.remove.as_ref().map_or(0, |r| r.own + r.back);
        back.went = Some(Went {
            what: q.what,
            u: q.back.undo.clone(),
            kept: q.what == What::Remove && q.own && own > 0,
            notes: reply.notes,
            check: reply.check,
            asked: false,
            steam: String::new(),
        });
    }
    model.ui.met.clear();
    model.flow.start.brought.clear();
    model.flow.world.gain = None;
    if let Some(setup) = setup {
        super::read_setup(model, &setup);
    }
    let found = model.flow.world.found.clone();
    let x = found.unwrap_or_else(|| model.pack.empty());
    model.take(x);
    model.flow.memory.aside = None;
    model.flow.memory.swap = None;
    model.flow.update.known = model.pack.settings.len() + model.pack.mods.len();
    turn_to(model, State::Went, Some(Panel::Went), fx);
    fx.push(Effect::Cue(Cue::Heading));
}

/// Old backups were deleted: back to the versions, which say what that freed until another panel opens.
pub(crate) fn cleaned(model: &mut Model, cleaned: Cleaned, fx: &mut Vec<Effect>) {
    let back = &mut model.flow.back;
    back.cleaning = false;
    back.known = Known::Unasked;
    let mut said = if cleaned.freed > 0 {
        tf!("{room} freed", room = room(cleaned.freed))
    } else {
        // a sentence of its own behind the count of backups (the page wrote it small)
        t("Nothing freed").to_string()
    };
    if !cleaned.why.is_empty() {
        said.push_str(". ");
        said.push_str(t(&cleaned.why));
    }
    turn_to(model, State::Ready, Some(Panel::About), fx);
    model.flow.back.tidied = said;
}

/// "Let Steam check the game files": the only thing that ever starts Steam's own check.
pub(crate) fn steam_check(model: &mut Model, fx: &mut Vec<Effect>) {
    if let Some(went) = &mut model.flow.back.went {
        went.asked = true;
        fx.push(Effect::SteamCheck);
    }
}

pub(crate) fn steam_checked(model: &mut Model, why: String, _fx: &mut Vec<Effect>) {
    // an answer that belongs to a removal before this one is dropped
    if let Some(went) = model.flow.back.went.as_mut().filter(|w| w.asked) {
        went.steam = if why.is_empty() {
            "Steam is checking now. You can close this app.".to_string()
        } else {
            why
        };
    }
}

#[cfg(test)]
mod tests;
