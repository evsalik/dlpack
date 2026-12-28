//! The first start: the mods are downloaded while the window is already there (the page's `fetchMods`, `fetched`,
//! `adopt`, `onTheWay`, `online`, `missing`).

use super::{Broke, Problem, Waits, install, rows};
use crate::action::{Cue, Effect};
use crate::flow::engine::{Fetch, UNREADABLE_MODS, Update};
use crate::flow::{Act, State, build, clean, memory, turn_to, update};
use crate::model::Model;
use crate::setup::Setup;
use crate::view::Panel;

/// "Checking" stands at least this long after "Try again", ms: an answer that comes at once would only flicker.
const CHECKING: u64 = 700;

impl Model {
    /// A mod that is still being downloaded: its row carries a small ring. None does while nothing is coming.
    pub fn coming(&self, name: &str) -> bool {
        self.first()
            .is_some_and(|f| f.view && f.problem.is_none() && f.pending.iter().any(|n| n == name))
    }
}

/// Gets the first mods, or tries it again.
pub(crate) fn fetch_mods(model: &mut Model, fx: &mut Vec<Effect>) {
    let now = model.flow.now;
    let start = &mut model.flow.start;
    let Some(first) = &mut start.first else { return };
    if first.problem.is_some() && start.waits.is_none() {
        // the message stays until something comes in
        if start.trying.is_some() {
            return;
        }
        start.trying = Some(now);
        start.tries += 1;
    } else {
        first.problem = None;
    }
    if start.fetching {
        return;
    }
    start.fetching = true;
    fx.push(Effect::Fetch);
}

/// News of the first download.
pub(crate) fn fetched(model: &mut Model, mut event: Fetch, setup: Option<Box<Setup>>, fx: &mut Vec<Effect>) {
    let readable = matches!(event.state.as_str(), "view" | "ready");
    if readable && setup.is_none() {
        event = Fetch {
            state: "failed".into(),
            why: UNREADABLE_MODS.into(),
            ..Fetch::default()
        };
    }
    let Some(first) = model.first() else { return };
    if setup.is_some() && readable || event.share > first.share {
        online(model);
    }
    match (event.state.as_str(), setup) {
        ("getting", _) => getting(model, event, fx),
        ("view" | "ready", Some(setup)) => arrived(model, event.state == "ready", &setup, fx),
        _ => failed(model, event, fx),
    }
}

/// Something came in: the message goes.
fn online(model: &mut Model) {
    let start = &mut model.flow.start;
    if let Some(first) = &mut start.first {
        first.problem = None;
    }
    start.trying = None;
    start.tries = 0;
    if model.flow.state == State::Nonet {
        model.flow.state = State::Getting;
    }
}

fn getting(model: &mut Model, event: Fetch, fx: &mut Vec<Effect>) {
    let start = &mut model.flow.start;
    let Some(first) = &mut start.first else { return };
    first.share = first.share.max(event.share);
    first.pending = event.pending;
    if event.size > 0 {
        first.size = event.size;
    }
    if start.waits.is_some() {
        start.bar.paint(first.share, 0);
        return;
    }
    on_the_way(model, fx);
}

/// The mods can be read: some of them ("view") or all.
fn arrived(model: &mut Model, ready: bool, setup: &Setup, fx: &mut Vec<Effect>) {
    let shown = model.first().is_some_and(|f| f.view);
    crate::flow::read_setup(model, setup);
    let found = adopt(model);
    let start = &mut model.flow.start;
    if ready {
        start.first = None;
        start.fetching = false;
    } else if let Some(first) = &mut start.first {
        first.view = true;
    }
    if start.waits.is_some() {
        if ready {
            start.waits = None;
            start.later = true;
            on_the_way(model, fx);
            install::go_on(model, fx);
        }
        return;
    }
    // an open panel is already there when the last mods arrive: only its marks go
    if model.flow.state != State::Installing {
        if model.flow.state != State::Done {
            model.flow.state = if found { State::Ready } else { State::Lost };
        }
        if !shown {
            build(model, model.ui.open.filter(|p| *p != Panel::Done), fx);
        }
        model.pack.follow(&mut model.s);
        if !ready {
            on_the_way(model, fx);
        }
    }
    if ready {
        on_the_way(model, fx);
        if model.flow.state == State::Ready && model.newer() {
            fx.push(Effect::Cue(Cue::Arrived));
        }
        if model.ui.open.is_none() {
            update::welcome(model, fx);
        }
        fx.push(Effect::Check { asked: false });
    }
}

/// There is something to read now: takes it, and keeps what the player has picked meanwhile. False without a game
/// folder.
fn adopt(model: &mut Model) -> bool {
    // the switch first, where the player has it
    let wanted = match (&model.flow.start.seen_view, &model.flow.memory.kept) {
        (Some(_), _) => model.s.word(clean::KEY).to_string(),
        (None, kept) => kept.as_ref().map_or("", |k| k.word(clean::KEY)).to_string(),
    };
    clean::stand_on(model, &wanted);
    let found = model.flow.world.found.clone();
    let there = found.is_some();
    let base = found.unwrap_or_else(|| model.pack.empty());
    let picked = match (&model.flow.start.seen_view, &model.flow.memory.kept) {
        (Some(before), _) => Some(memory::merge(model, &model.s, before, &base)),
        (None, Some(kept)) => Some(model.full(&memory::seeing(model, kept))),
        (None, None) => None,
    };
    // what "Use everything recommended" or a pasted setup has set aside stays there
    model.take(base);
    model.flow.start.seen_view = Some(model.s.clone());
    if let Some(mut picked) = picked {
        clean::settle(model, &mut picked);
        model.s = picked;
    } else if there {
        memory::recall(model);
    }
    model.flow.memory.kept = None;
    model.flow.update.known = rows(&model.pack);
    there
}

/// The download ended without all the mods.
fn failed(model: &mut Model, event: Fetch, fx: &mut Vec<Effect>) {
    let now = model.flow.now;
    let start = &mut model.flow.start;
    if let Some(left) = start.trying.and_then(|t| (t + CHECKING).checked_sub(now))
        && left > 0
    {
        fx.push(Effect::After {
            ms: left as u32,
            act: Box::new(Act::Fetched { event, setup: None }),
        });
        return;
    }
    let Some(first) = &mut start.first else { return };
    let (title, text) = match event.state.as_str() {
        "offline" => (
            if start.tries > 0 {
                "Still no connection"
            } else {
                "No connection"
            },
            if first.view {
                missing(first.pending.len())
            } else {
                "The first start needs one to get the mods.".into()
            },
        ),
        "needsApp" => ("A new app is needed", event.why),
        _ => ("The download failed", event.why),
    };
    let problem = Problem {
        title: title.into(),
        text,
        fault: event.state == "failed",
    };
    first.problem = Some(problem.clone());
    start.fetching = false;
    let again = start.trying.take().is_some();
    if !again {
        start.tries = 0;
    }
    model.flow.memory.labels.details = None;
    on_the_way(model, fx);
    if event.state == "needsApp" {
        fx.push(Effect::Check { asked: false });
    }
    if let Some(Waits::Mods { .. }) = model.flow.start.waits {
        // nothing was installed: there is no log
        model.flow.start.waits = None;
        model.flow.start.broke = Broke {
            title: problem.title,
            why: format!("{} Your game was not changed.", problem.text),
            nolog: true,
            fault: problem.fault,
            ..Broke::default()
        };
        turn_to(model, State::Failed, None, fx);
        return;
    }
    if model.flow.state == State::Getting {
        model.flow.state = State::Nonet;
    }
    if again {
        fx.push(Effect::Cue(Cue::Heading));
    }
}

fn missing(n: usize) -> String {
    match n {
        0 => "Some mods are still missing.".into(),
        1 => "One mod is still missing.".into(),
        n => format!("{n} mods are still missing."),
    }
}

/// Says in the title bar how far the rest of the mods is, once the settings can be used.
pub(super) fn on_the_way(model: &mut Model, fx: &mut Vec<Effect>) {
    let share = model
        .first()
        .filter(|f| f.view && f.problem.is_none())
        .map(|f| f.share)
        .filter(|_| model.flow.start.fetching && model.flow.state != State::Getting);
    let what = Some("mods".to_string());
    if share.is_some() {
        let news = Update {
            state: "downloading".into(),
            what,
            share,
            ..Update::default()
        };
        update::report(model, news, None, fx);
    } else if model.flow.update.up.what == what {
        update::report(model, Update::default(), None, fx);
    }
}
