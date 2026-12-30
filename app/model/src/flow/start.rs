//! The first start, installing and waiting, and the words of the heading, the line under it and the big button in
//! every state (the page's `begin`, `words`, `subs`, `fetchMods`, `fetched`, `install`, `closed`, `hold`).

mod first;
mod install;
mod words;

pub(crate) use first::{fetch_mods, fetched};
pub(crate) use install::{
    full_due, game_closed, game_runs, hold, install, installed, step, still, title_due,
};
pub(crate) use words::{changes, words};

use super::engine::Reply;
use super::{ButtonView, Piece, State, back, clean, memory, update};
use crate::action::Effect;
use crate::model::Model;
use crate::pack::Pack;
use crate::picks::Picks;
use crate::setup::Setup;
use crate::view::Panel;

/// What went wrong with the first download, as the heading says it.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Problem {
    pub title: String,
    pub text: String,
    /// Something is broken, not only in the way: "Copy details" is offered.
    pub fault: bool,
}

/// The first start, until the mods are on this PC (the page's `first`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct First {
    /// The setup can be read already.
    pub view: bool,
    /// How much of the download is here, 0 to 1.
    pub share: f64,
    /// The mods that are still coming.
    pub pending: Vec<String>,
    /// The size of the download, bytes.
    pub size: u64,
    pub problem: Option<Problem>,
}

/// What went wrong with an install, an undo or a removal, and what helps (the page's `broke`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Broke {
    pub title: String,
    pub why: String,
    pub nolog: bool,
    pub fault: bool,
    pub mixed: bool,
    pub undo: bool,
}

/// What waits, and where "Install later" or "Cancel" leads back to (the page's `waits`).
#[derive(Debug, Clone, PartialEq)]
pub enum Waits {
    /// Install was pressed before the mods were all here.
    Mods { from: Option<Panel> },
    /// Deadlock runs: "install", "undo" or "removal" waits until it is closed.
    Game { what: &'static str, from: Option<Panel> },
}

/// The heading, the line and the button while something is written to the game: they are set step by step, not
/// made from the state.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Bar {
    pub heading: String,
    pub sub: Vec<Piece>,
    /// What the button says ("42%", "Waiting").
    pub label: String,
    /// How far, 0 to 1. None before anything is known of it.
    pub share: Option<f64>,
    /// How long the bar takes to get there, ms.
    pub ms: u32,
    /// When a step last gave the heading its name (None: none has yet, so the first one is named at once), and
    /// the name that waits for its turn.
    pub since: Option<u64>,
    pub wanted: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Start {
    pub first: Option<First>,
    /// When "Try again" was pressed, and how often in a row.
    pub trying: Option<u64>,
    pub tries: u32,
    pub fetching: bool,
    pub waits: Option<Waits>,
    /// The setup as it stood when the first view could be read, to tell the player's picks since from it.
    pub seen_view: Option<Picks>,
    /// A check for updates is owed once the install that waited for the mods is over.
    pub later: bool,
    pub broke: Broke,
    /// What the last install put in the game, for the finished screen's line.
    pub brought: String,
    /// The pack that install left in the game. A newer one that arrives on the finished screen does not change
    /// what was installed (on the page it did).
    pub has: String,
    /// What the last install made in this window has put into the game ([`Model::in_install`]).
    pub installed: Option<Vec<String>>,
    /// Why the folder that was just picked is not the game's.
    pub wrong: String,
    /// The setup could not be read at all.
    pub unreadable: Option<String>,
    /// The panel that was open when Install was pressed.
    pub from: Option<Panel>,
    pub bar: Bar,
    /// An install that worked, while its full bar stands: the engine's answer and the game as it is now.
    pub done: Option<(Reply, Option<Box<Setup>>)>,
    /// "Close" takes no press before this time, see [`CLOSE_QUIET`].
    pub close_from: u64,
    /// The numbers of the newest timers: one that was overtaken does nothing. They go on counting from one
    /// install to the next, so that a timer of the last one is never taken for one of this.
    pub title_timer: u64,
    pub still_timer: u64,
}

/// The heading, the line under it and the big button.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Words {
    pub heading: String,
    pub sub: Vec<Piece>,
    pub button: ButtonView,
}

/// The setup was read at the start (the page's `begin`, `welcome` and the first check for updates). `picks`: what
/// was picked before the app restarted into this version.
pub(crate) fn begin(model: &mut Model, setup: &Setup, picks: Option<&Picks>, fx: &mut Vec<Effect>) {
    super::known(model, setup);
    // the setup has been taken by now, with what the window writes for a value the pack has no step for
    let found = setup.found && setup.choices.is_some();
    model.flow.world.found = found.then(|| model.read.clone());
    model.flow.start = Start::default();
    begin_with(model, picks.cloned());
    model.flow.state = if found { State::Ready } else { State::Lost };
    update::welcome(model, fx);
    fx.push(Effect::Check { asked: false });
}

/// No mods are on this PC yet: the first start.
pub(crate) fn empty(model: &mut Model, fx: &mut Vec<Effect>) {
    model.pack.version = model.flow.world.about.version.clone();
    model.flow.start = Start {
        first: Some(First::default()),
        ..Start::default()
    };
    model.take(model.pack.empty());
    let picks = model.flow.world.about.picks.take();
    begin_with(model, picks.map(|p| *p));
    model.flow.state = State::Getting;
    fetch_mods(model, fx);
}

/// The picks a start begins with: those from before a restart, else those of the last start.
fn begin_with(model: &mut Model, kept: Option<Picks>) {
    if let Some(kept) = &kept {
        if clean::stand_on(model, kept.word(clean::KEY)) {
            let found = model
                .flow
                .world
                .found
                .clone()
                .unwrap_or_else(|| model.pack.empty());
            model.take(found);
        }
        model.s = model.full(&memory::seeing(model, kept));
        let mut s = std::mem::take(&mut model.s);
        clean::settle(model, &mut s);
        model.s = s;
    } else if model.flow.world.found.is_some() {
        memory::recall(model);
    }
    model.flow.memory.kept = kept;
    model.flow.update.known = rows(&model.pack);
    model.pack.follow(&mut model.s);
}

/// The setup could not be read at all. The window says so and offers the details, there is nothing else to do.
pub(crate) fn unreadable(model: &mut Model, why: String, _fx: &mut Vec<Effect>) {
    model.flow.start.unreadable = Some(why);
}

/// How many rows and mods the pack has: one that brings more is shown anew.
fn rows(pack: &Pack) -> usize {
    pack.settings.len() + pack.mods.len()
}

/// "Close" comes where "Install", "Undo" or "Remove" was, and someone who clicks on and on would close the app before seeing what
/// became of it. So it takes a press only once it has been left alone this long, ms: since it appeared, and since
/// the last press that it did not take.
pub(crate) const CLOSE_QUIET: u64 = 1000;

/// The big button, state by state.
pub(crate) fn go(model: &mut Model, fx: &mut Vec<Effect>) {
    let start = &model.flow.start;
    if start.trying.is_some() || start.unreadable.is_some() || model.spent() {
        return;
    }
    let problem = start.first.as_ref().is_some_and(|f| f.problem.is_some());
    match model.flow.state {
        State::Ready if problem => fetch_mods(model, fx),
        State::Ready | State::Failed => {
            if !super::risk::ask(model, fx) {
                install::install(model, fx);
            }
        }
        State::Nonet => fetch_mods(model, fx),
        State::Lost => fx.push(Effect::ChooseFolder),
        State::Done | State::Went if model.flow.now < model.flow.start.close_from => {
            model.flow.start.close_from = model.flow.now + CLOSE_QUIET;
        }
        State::Done | State::Went => fx.push(Effect::Close),
        State::Ask if model.flow.risk.is_some() => super::risk::go(model, fx),
        State::Ask => back::go_back(model, fx),
        State::Nope => {
            if let Some(what) = model.flow.back.ask.as_ref().map(|a| a.what) {
                back::question(model, what, fx);
            }
        }
        State::Getting | State::Installing => {}
    }
}
