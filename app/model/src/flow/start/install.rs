//! Installing, and the wait for Deadlock before it, which an undo and a removal share (the page's `install`,
//! `closed`, `hold`). The heading, the line and the button are set step by step in [`Bar`]; the page's one long
//! `async` function is the answers of the engine here: `Go`, `GameRuns`, `GameClosed`, `Step`, `Installed`.

use super::{Bar, Broke, First, Waits, fetch_mods, first, words};
use crate::action::{Cue, Effect, Focus};
use crate::flow::engine::{Reply, Step};
use crate::flow::{Act, Arrival, Link, Piece, State, Timer, back, full, say, turn_to, update};
use crate::model::Model;
use crate::picks::{Picks, YOURS_MIP};
use crate::setup::Setup;
use crate::val::Val;
use dlpack_words::{t, tf};

/// How long a step's name stays at least, ms.
const STAY: u64 = 600;
/// How long the time left stays without news, ms.
const STILL: u32 = 10_000;
/// How long the bar takes from one step's share to the next, ms.
const EASE: u32 = 300;
/// How long the full bar stands before the finished screen takes its place, ms.
const FULL: u32 = 180;

impl Bar {
    /// The bar goes to `share` within `ms`, the button says it in percent.
    pub(crate) fn paint(&mut self, share: f64, ms: u32) {
        self.share = Some(share);
        self.ms = ms;
        self.label = say::percent(share);
    }

    fn say(&mut self, text: impl Into<String>) {
        self.sub = vec![Piece::text(text)];
    }
}

/// The quiet line while something is written.
pub(crate) fn quiet(model: &Model) -> &'static str {
    if model.pack.practice {
        t("A practice copy. Your game is not touched.")
    } else {
        t("Keep Deadlock closed.")
    }
}

fn time_left(minutes: u32) -> String {
    match minutes {
        0 => t("Less than a minute left.").into(),
        n if n < 90 => tf!("About {n} min left.", n = n),
        n => tf!(
            "About {hours} hours left.",
            hours = say::js_round(f64::from(n) / 60.0)
        ),
    }
}

/// What waits, and the way out of it.
fn then(what: &str) -> Vec<Piece> {
    let out = if what == "install" {
        t("Install later")
    } else {
        t("Cancel")
    };
    let then = match what {
        "install" => t("The install then starts by itself. "),
        "undo" => t("The undo then starts by itself. "),
        _ => t("The removal then starts by itself. "),
    };
    vec![Piece::text(then), Piece::link(Link::Hold, out)]
}

/// From now on something is written to the game. The words of before stay until there are others.
pub(crate) fn installing(model: &mut Model, fx: &mut Vec<Effect>) {
    let before = words(model);
    turn_to(model, State::Installing, None, fx);
    let bar = &mut model.flow.start.bar;
    bar.heading = before.heading;
    bar.sub = before.sub;
    bar.label = before.button.label;
    // from here on the game is no longer what the last install left
    model.flow.start.installed = None;
    model.flow.memory.labels.details = None;
}

/// The big button says "Install", or "Try again" after an install that failed.
pub(crate) fn install(model: &mut Model, fx: &mut Vec<Effect>) {
    let from = model.ui.open;
    installing(model, fx);
    let start = &mut model.flow.start;
    start.from = from;
    if let Some(first) = &start.first {
        // pressed before the mods are all here: it waits for them, then installs
        start.bar.heading = t("Getting the last mods").into();
        start.bar.sub = then("install");
        start.bar.paint(first.share, 0);
        start.waits = Some(Waits::Mods { from });
        fetch_mods(model, fx);
    } else {
        go_on(model, fx);
    }
}

/// The mods are all here: only Deadlock may be in the way now.
pub(super) fn go_on(model: &mut Model, fx: &mut Vec<Effect>) {
    let quiet = quiet(model);
    model.flow.start.bar.say(quiet);
    fx.push(Effect::AwaitGame {
        run: model.flow.run,
        seen: false,
    });
}

/// Deadlock runs: an install, an undo and a removal wait until it is closed.
pub(crate) fn game_runs(model: &mut Model, run: u64, fx: &mut Vec<Effect>) {
    if run != model.flow.run || model.flow.state != State::Installing {
        return;
    }
    let what = match model.flow.back.ask.as_ref().filter(|_| model.flow.back.running) {
        None => "install",
        Some(ask) if ask.what == back::What::Undo => "undo",
        Some(_) => "removal",
    };
    let start = &mut model.flow.start;
    let from = start.from.filter(|_| what == "install");
    start.waits = Some(Waits::Game { what, from });
    // nothing goes on writing into the heading
    start.bar.wanted = None;
    start.still_timer += 1;
    start.bar.heading = t("Close Deadlock first").into();
    start.bar.sub = then(what);
    // nobody knows how long: no share
    start.bar.paint(0.0, 0);
    start.bar.label = t("Waiting").into();
    fx.push(Effect::Cue(Cue::Heading));
}

/// Deadlock is closed. A wait that was called off has ended this `run`, so its answer comes too late and nothing
/// has to be asked of `closed`: in the same run the engine looks for the game once more itself.
pub(crate) fn game_closed(model: &mut Model, run: u64, closed: bool, fx: &mut Vec<Effect>) {
    if back::closed(model, run, closed, fx) {
        return;
    }
    if run != model.flow.run || model.flow.state != State::Installing {
        return;
    }
    let brought = brought(model);
    let quiet = quiet(model);
    model.flow.world.gain = None;
    let start = &mut model.flow.start;
    start.waits = None;
    start.brought = brought;
    start.bar.paint(0.0, 0);
    start.bar.say(quiet);
    fx.push(Effect::Install {
        run,
        picks: Box::new(choices(&model.s)),
    });
}

/// The picks as the engine takes them (host.js `choices`): a mip bias the pack has no step for is "yours" there.
/// `fresh`, `now`, `hz`, `dropped` and `touched` are the window's own and the engine does not read them.
fn choices(s: &Picks) -> Picks {
    let mut x = s.clone();
    if x.get("textures").is_some_and(|v| v.same(&Val::from(YOURS_MIP))) {
        x.set("textures", "yours");
    }
    x
}

/// What this install puts in the game, for the finished screen's line. "": the pack, by its version.
fn brought(model: &Model) -> String {
    if !model.newer() || model.pack.pack != model.pack.pack_in_game {
        return String::new();
    }
    let coming = model.arrives();
    let counted = match coming {
        Arrival::Update | Arrival::OneMod | Arrival::Mods(_) => true,
        // a mod whose name begins like a count was taken for one, too
        Arrival::Mod(name, _) => name.starts_with(|c: char| c.is_ascii_digit()) || name.starts_with("An "),
        Arrival::Pack(_) => false,
    };
    if counted {
        t("the latest mods").into()
    } else {
        coming.name()
    }
}

/// The engine has begun another part of an install.
pub(crate) fn step(model: &mut Model, run: u64, step: Step, fx: &mut Vec<Effect>) {
    if back::step(model, run, step.clone(), fx) {
        return;
    }
    let busy = model.flow.state == State::Installing && model.flow.start.waits.is_none();
    if run != model.flow.run || !busy {
        return;
    }
    title(model, step.name, fx);
    ahead(model, step.left, fx);
    let bar = &mut model.flow.start.bar;
    // the bar never goes back
    bar.paint(bar.share.unwrap_or(0.0).max(step.share), EASE);
}

/// The heading names the step and moves only when another one begins. A step that is over before it can be read is
/// left out.
fn title(model: &mut Model, name: String, fx: &mut Vec<Effect>) {
    let now = model.flow.now;
    let start = &mut model.flow.start;
    start.bar.wanted = None;
    if start.bar.heading == name {
        return;
    }
    let left = start.bar.since.map_or(0, |t| (t + STAY).saturating_sub(now));
    if left > 0 {
        start.title_timer += 1;
        start.bar.wanted = Some(name);
        fx.push(Effect::After {
            ms: left as u32,
            act: Box::new(Act::Timer(Timer::Title(start.title_timer))),
        });
    } else {
        start.bar.since = Some(now);
        start.bar.heading = name;
        fx.push(Effect::Cue(Cue::Heading));
    }
}

/// The step's name before has stood long enough.
pub(crate) fn title_due(model: &mut Model, serial: u64, fx: &mut Vec<Effect>) {
    if serial == model.flow.start.title_timer
        && let Some(name) = model.flow.start.bar.wanted.take()
    {
        title(model, name, fx);
    }
}

/// How long a long download still takes, behind the quiet line, so nothing in front of it moves.
fn ahead(model: &mut Model, left: Option<u32>, fx: &mut Vec<Effect>) {
    let quiet = quiet(model);
    let practice = model.pack.practice;
    let start = &mut model.flow.start;
    start.still_timer += 1;
    let Some(left) = left else {
        start.bar.say(quiet);
        return;
    };
    let quiet = if practice { t("A practice copy.") } else { quiet };
    start.bar.say(format!("{quiet} {}", time_left(left)));
    fx.push(Effect::After {
        ms: STILL,
        act: Box::new(Act::Timer(Timer::Still(start.still_timer))),
    });
}

/// The line has stood still for a while: the time left goes.
pub(crate) fn still(model: &mut Model, serial: u64, fx: &mut Vec<Effect>) {
    let waits = model.flow.start.waits.is_some();
    if serial == model.flow.start.still_timer && model.flow.state == State::Installing && !waits {
        ahead(model, None, fx);
    }
}

/// An install has ended.
pub(crate) fn installed(
    model: &mut Model,
    run: u64,
    reply: Reply,
    setup: Option<Box<Setup>>,
    fx: &mut Vec<Effect>,
) {
    if run != model.flow.run || model.flow.state != State::Installing {
        return;
    }
    if reply.running {
        // started meanwhile: nothing was changed, and this waits again
        fx.push(Effect::AwaitGame { run, seen: true });
        return;
    }
    if std::mem::take(&mut model.flow.start.later) {
        fx.push(Effect::Check { asked: false });
    }
    if !reply.ok {
        let start = &mut model.flow.start;
        if (reply.lost || reply.refetch) && start.first.is_none() {
            start.first = Some(First::default());
        }
        start.broke = Broke::of(reply);
        turn_to(model, State::Failed, None, fx);
        return;
    }
    let start = &mut model.flow.start;
    start.bar.paint(1.0, 0);
    start.done = Some((reply, setup));
    fx.push(Effect::After {
        ms: FULL,
        act: Box::new(Act::Timer(Timer::Full(run))),
    });
}

/// The full bar has been seen: the finished screen.
pub(crate) fn full_due(model: &mut Model, run: u64, fx: &mut Vec<Effect>) {
    if run != model.flow.run {
        return;
    }
    let Some((reply, setup)) = model.flow.start.done.take() else {
        return;
    };
    // the own mods that were switched off went to the backup, and the setup that is read now no longer has them
    let gone = model.skins_off(&model.s);
    if let Some(setup) = setup {
        crate::flow::read_setup(model, &setup);
        // the own mods that are left may be named differently than before
        model.s.skins = setup.skins.iter().map(|k| (k.name.clone(), true)).collect();
    }
    model.flow.world.gain = reply.gain;
    model.flow.world.notes = reply.notes;
    model.flow.start.has = model.pack.pack.clone();
    update::installed(model);
    full::finish(model, gone, fx);
}

impl Broke {
    /// What went wrong, as the engine says it.
    pub(crate) fn of(reply: Reply) -> Broke {
        Broke {
            title: reply.title,
            why: reply.why,
            nolog: reply.nolog,
            fault: reply.fault,
            mixed: reply.mixed,
            undo: reply.undo,
        }
    }
}

/// "Install later", "Cancel": back to the settings, to the tab that was open. A download goes on, and the title bar
/// says how far it is.
pub(crate) fn hold(model: &mut Model, fx: &mut Vec<Effect>) {
    let Some(waits) = model.flow.start.waits.take() else {
        return;
    };
    let run = model.flow.run;
    match waits {
        Waits::Mods { from }
        | Waits::Game {
            what: "install",
            from,
        } => {
            turn_to(model, State::Ready, from, fx);
            fx.push(Effect::Cue(Cue::Heading));
            fx.push(Effect::Focus(Focus::Go));
        }
        Waits::Game { .. } => back::leave(model, fx),
    }
    first::on_the_way(model, fx);
    if let Waits::Game { .. } = waits {
        fx.push(Effect::StopWaiting { run });
    }
    if std::mem::take(&mut model.flow.start.later) {
        // the player pressed for something, so this check reads the newest lists, as after the round arrow
        fx.push(Effect::Check { asked: true });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_time_left_in_words() {
        assert_eq!(time_left(0), "Less than a minute left.");
        assert_eq!(time_left(1), "About 1 min left.");
        assert_eq!(time_left(89), "About 89 min left.");
        assert_eq!(time_left(90), "About 2 hours left.");
        assert_eq!(time_left(149), "About 2 hours left.");
        assert_eq!(time_left(150), "About 3 hours left.");
    }
}
