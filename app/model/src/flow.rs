//! The ten states of the window and what stands above and instead of the rows: heading, the line under it, the big
//! button, the title bar, the panels of text. Everything here is about where an install stands; the rows of
//! settings are in `show.rs`.
//!
//! The page kept all of this in app.js. Its variables are the fields of [`Flow`], by area:
//!
//! | File | What |
//! |---|---|
//! | `flow/start.rs` | the first start, installing, waiting, the heading and the big button in every state |
//! | `flow/full.rs` | "Full list": what Install changes, "New", the FPS total, the finished screen |
//! | `flow/memory.rs` | picks kept and recalled, "Only my changes", "Use everything recommended", "Put mine back", a pasted setup |
//! | `flow/update.rs` | every update sentence, the title bar, the versions panel, "What's new" |
//! | `flow/back.rs` | undo, removal, clean-up: what is possible, the question, what was done |
//! | `flow/say.rs` | small words many of them need: numbers, counts, days |
//! | `flow/text.rs` | the pieces a text is made of |
//! | `flow/engine.rs` | the engine's answers |
//!
//! The model has no clock. The window says what time it is with [`Act::Clock`] before any other action, and
//! what has to happen later comes back as `Effect::After`.

pub mod back;
pub mod clean;
pub mod engine;
pub mod full;
pub mod intro;
pub mod memory;
pub mod risk;
pub mod say;
pub mod start;
pub mod text;
/// The page's recorded runs, for the tests that hold one area against them.
#[cfg(test)]
#[path = "../tests/parity/trace.rs"]
pub(crate) mod trace;
pub mod update;

/// The runs of the page say the changes its own way: one module for the tests of this crate that replay them.
#[cfg(test)]
#[path = "../tests/parity/as_page.rs"]
mod as_page;

use crate::action::{Action, Effect};
use crate::model::Model;
use crate::pack::Pack;
use crate::picks::Picks;
use crate::setup::{Entry, News, Setup};
use crate::view::Panel;
use dlpack_words::{fill, t, tc, tf};
pub use engine::{
    About, Backups, Cleaned, Fetch, Gain, GainRow, GoingBack, Old, Remove, Reply, Step, Undo, Update,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
pub use text::{
    BarView, Block, Chip, GainView, LinkPiece, MineBar, NewsView, Piece, RiskRow, Say, SayKind, SwitchRow,
    TextPanel, Trend,
};

/// Where the window stands.
#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum State {
    /// First start: the mods are being downloaded.
    Getting,
    /// That download failed.
    Nonet,
    #[default]
    Ready,
    /// Deadlock was not found.
    Lost,
    Installing,
    Done,
    Failed,
    /// One question before an undo, a removal or a clean-up.
    Ask,
    /// After an undo or a removal.
    Went,
    /// An undo or a removal failed.
    Nope,
}

/// What is known of the world outside besides the rows and the picks, as it was last read. The page kept these on
/// `P` and in host.js.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct World {
    /// The app itself: its version and changelog, and the version it was updated from.
    pub about: About,
    /// The setup as found in the game (the page's `HOST.read()`). None without a game folder.
    pub found: Option<Picks>,
    /// Picks from the last start that were not installed, as they were kept (the page's `last` in host.js), with
    /// their `files`.
    pub last: Option<Value>,
    /// The pack's changelog, newest first.
    pub changelog: Vec<Entry>,
    /// What the next install brings: each mod that changed since the last install.
    pub whats_new: Vec<News>,
    /// Whether the app is in the Start menu: "in", "out", or None where the app has no say in it.
    pub start_menu: Option<String>,
    /// What the last install gained, for the finished screen.
    pub gain: Option<Gain>,
    /// What the last install wants the player to know.
    pub notes: Vec<String>,
    /// The two setups of the "Start clean" switch. None where there is no switch.
    pub clean: Option<clean::Flip>,
}

/// What the states need to remember: the page's variables, area by area.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Flow {
    pub state: State,
    /// Counts every change of state that ends what was under way (the page's `run`). An answer of the engine that
    /// carries an older number comes too late and is dropped.
    pub run: u64,
    /// The time, ms, as the window last said it.
    pub now: u64,
    pub world: World,
    pub start: start::Start,
    pub full: full::Full,
    pub memory: memory::Memory,
    pub update: update::Up,
    pub back: back::Back,
    /// The question before marked values go in, while it stands.
    pub risk: Option<risk::Question>,
    /// The marked values that were agreed to since the app started.
    pub agreed: Vec<(String, crate::val::Val)>,
    pub taking: Taking,
}

/// A pack that is downloaded is read in one go, and never while an install, an undo or a removal runs (host.js
/// `takePack`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Taking {
    /// The engine is at an install, an undo or a removal.
    pub busy: bool,
    /// The pack that came meanwhile.
    pub waiting: Option<Update>,
}

/// A link in a text, by what a press on it does. The names are the page's `data-act`.
#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[serde(rename_all = "lowercase")]
pub enum Link {
    /// "Copy setup".
    Copy,
    /// "Paste setup", "Try again" after a paste that held no setup.
    Paste,
    /// "Use this setup".
    Use,
    /// "Put mine back", after a pasted setup was used.
    Mine,
    /// "Leave it", "Close": away from a pasted setup.
    Leave,
    /// "3 changes from recommended": opens the panel of the player's changes.
    Plan,
    /// "Update failed" in the title bar: opens the versions panel.
    About,
    /// "What's new".
    Changes,
    /// "Close" in the news after an update.
    Shut,
    /// "Earlier versions".
    Older,
    /// "Show it" of "Full list": what stays as it is.
    Rest,
    /// "Try again" in the versions panel: checks for updates.
    Check,
    /// "Restart to update the app", "Restart now".
    Restart,
    /// "Use everything recommended": what is recommended, everywhere.
    Reset,
    /// "Put mine back", after "Use everything recommended".
    Undo,
    /// The switch "Only my changes" of "Full list".
    Only,
    /// "Take me there" under a category of the changes: which category.
    Go(u16),
    /// "Drop them", "Drop last picks".
    Forget,
    /// "Change something", "Pack 6.7.0 is ready" in the title bar: back to the settings.
    Again,
    /// "Install later", "Cancel": calls off what waits.
    Hold,
    /// "Undo the last install", "Undo the removal", "Undo this install", "Undo".
    Back,
    /// "Remove everything".
    Out,
    /// "Clean up".
    Tidy,
    /// "Cancel" under a question.
    Stay,
    /// "Use 6000", "Back to 3500" in the question before an install: which row of it.
    Rec(u16),
    /// The switch "Keep your own mods" in the question before a removal.
    Own,
    /// "Let Steam check the game files".
    Steam,
    /// "Copy details" in the line under the heading.
    Details,
    /// "Copy details" in the versions panel's line about updates.
    UpdateDetails,
    /// "Add it", "Remove": the Start menu entry.
    Menu,
    /// "Open folder", "Open backup".
    Backup,
    /// "Open log".
    Log,
    /// "Change": another game folder.
    Folder,
    /// The switch "Start clean" of the first start.
    Clean,
    /// "Русский", "English" in the versions panel: the other language.
    Language,
}

/// What a link looks like in the window. **A plate does something. Words with an arrow lead somewhere or
/// unfold something.**
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Look {
    /// Words with an arrow to the right: another place in the window.
    Goes,
    /// Words with an arrow down: something unfolds here.
    Unfolds,
    /// A plate that does something, with its sign if the thing is known by one.
    Does(Option<Sign>),
}

/// The signs a plate may carry: only copy, paste, open folder, undo and remove.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sign {
    Copy,
    Paste,
    Folder,
    Undo,
    Bin,
}

impl Link {
    /// What it looks like. [`LinkPiece::look`] knows the one link whose look hangs on its words.
    pub fn look(self) -> Look {
        use Look::{Does, Goes, Unfolds};
        match self {
            Link::Plan | Link::Changes | Link::About | Link::Go(_) => Goes,
            Link::Older | Link::Rest => Unfolds,
            Link::Copy | Link::Details | Link::UpdateDetails => Does(Some(Sign::Copy)),
            Link::Paste => Does(Some(Sign::Paste)),
            Link::Backup => Does(Some(Sign::Folder)),
            Link::Back | Link::Reset | Link::Undo | Link::Mine | Link::Rec(_) => Does(Some(Sign::Undo)),
            Link::Out | Link::Tidy => Does(Some(Sign::Bin)),
            // "Own", "Only" and "Clean" are switches and never drawn as links
            Link::Use
            | Link::Leave
            | Link::Shut
            | Link::Check
            | Link::Restart
            | Link::Forget
            | Link::Again
            | Link::Hold
            | Link::Stay
            | Link::Own
            | Link::Only
            | Link::Clean
            | Link::Steam
            | Link::Menu
            | Link::Log
            | Link::Folder
            | Link::Language => Does(None),
        }
    }
}

/// What was copied for the player.
#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Copied {
    /// "Copy setup".
    Setup,
    /// "Copy details" in the line under the heading.
    Details,
    /// "Copy details" in the versions panel.
    UpdateDetails,
}

/// Something that happens by itself a while after an action. The number is the one the model gave it: a timer
/// that was overtaken by a newer one of its kind does nothing.
#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Timer {
    /// A step's name has stood for its 600 ms: the next one may come.
    Title(u64),
    /// No news about the time left for 10 s: the line goes back to its quiet words.
    Still(u64),
    /// The bar of an install that worked has stood full for its 180 ms: the finished screen comes.
    Full(u64),
    /// Good news in the title bar has been read: it fades.
    Bye(u64),
    /// "Copied" becomes "Copy setup" or "Copy details" again.
    Label(Copied, u64),
    /// The rows "Take me there" has led to have been lit for long enough.
    Lit(u64),
}

/// The answer after "Choose folder" or "Change".
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Folder {
    /// Nothing was picked.
    None,
    /// A folder was picked and read. Without `found` in it, it is no game folder after all.
    Read(Box<Setup>),
    /// Why the picked folder is not the game's.
    Wrong(String),
}

/// What happens in a state: the big button, the links, the clock, and the engine's news about an install, an undo
/// or an update.
///
/// Every answer of the engine has the JSON the shell sends today. Where the page read the setup again before it
/// went on (after an install, an undo, a new pack, the first mods), the answer carries that setup.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Act {
    // ---- the player ----
    /// The big button.
    Go,
    /// A link in a text.
    Link(Link),
    /// The round arrow in the title bar.
    Check,
    /// The Escape key.
    Escape,
    /// The clipboard's text: after Ctrl+V anywhere but in a box, and as the answer to `Effect::ReadClipboard`.
    /// None: Windows did not let the app at the clipboard.
    Paste(Option<String>),
    /// Answers `Effect::Screens`: the largest picture of each screen, width and height. Empty: not known.
    Screens(Vec<(u32, u32)>),
    /// Any key or mouse button went down. Until the first one the app may restart by itself into a new version.
    Touched,

    // ---- the clock ----
    /// The time now, ms from any fixed moment. The window sends it before every other action.
    Clock(u64),
    /// The year on this PC's calendar. The window says it at the start: a day in another year is written with its
    /// year ("4 Jan 2025"). Until it is said, every day has its year.
    Year(i32),
    /// A timer the model asked for with `Effect::After` has run out.
    Timer(Timer),

    // ---- the engine: the start ----
    /// The app's own facts. Comes first, before the setup.
    About(About),
    /// The window's first picture is there and nothing could be read: no mods are on this PC yet (the page's
    /// `HOST.empty`). With a setup, `Action::Load` comes instead.
    Empty,
    /// The setup could not be read at all: the window says so and offers the details.
    Unreadable(String),
    /// Whether the app is in the Start menu ("in", "out", None where it has no say), at the start and after the
    /// first install; `refused`: this answers "Add it" or "Remove", and Windows did not allow it.
    StartMenu { state: Option<String>, refused: bool },

    // ---- the engine: the first mods ----
    /// News of the first download. With "view" and "ready" the setup that can be read now; without one although
    /// there should be, the window sends state "failed" with [`engine::UNREADABLE_MODS`].
    Fetched { event: Fetch, setup: Option<Box<Setup>> },

    // ---- the engine: updates ----
    /// News about updates. With "pack" the setup as the new pack reads it; when that failed, the window sends
    /// state "failed" with [`engine::unreadable_pack`] as `why`.
    Update {
        update: Update,
        setup: Option<Box<Setup>>,
    },
    /// A new pack is downloaded (the check's news with state "pack"). The model says when it is taken into use:
    /// `Effect::UsePack`, at once or after the install that runs.
    PackCame(Update),

    // ---- the engine: an install, an undo, a removal ----
    /// Deadlock runs: the window waits for it to be closed. Answers `Effect::AwaitGame`.
    GameRuns { run: u64 },
    /// Deadlock is closed (or never ran): what waited goes on. `closed` false: the wait was called off.
    GameClosed { run: u64, closed: bool },
    /// A step of an install, an undo or a removal.
    Step { run: u64, step: Step },
    /// An install has ended. `setup`: the game as it is now, read again after an install that worked. The model
    /// shows the full bar first and asks for [`Timer::Full`], then the finished screen comes.
    Installed {
        run: u64,
        reply: Box<Reply>,
        setup: Option<Box<Setup>>,
    },
    /// What can be undone, removed and cleaned up. None: it could not be read. Answers `Effect::GoingBack`.
    Back { look: u64, back: Option<Box<GoingBack>> },
    /// An undo or a removal has ended. `setup`: the game as it is now.
    WentBack {
        run: u64,
        reply: Box<Reply>,
        setup: Option<Box<Setup>>,
    },
    /// Old backups were deleted.
    Cleaned(Cleaned),
    /// Steam's own check was started: "" or why it was not.
    SteamChecked(String),
    /// Answers `Effect::ChooseFolder`.
    Folder(Folder),
    /// Whether a text reached the clipboard. Answers `Effect::Copy` and `Effect::Details`.
    Copied { what: Copied, ok: bool },
}

/// The big button.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Default)]
pub struct ButtonView {
    /// "Install", "Install again", "Try again", "42%", "Waiting", "Close".
    pub label: String,
    /// While it is the progress bar: how far, 0 to 1.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub share: Option<f64>,
    /// How long the bar takes to get to `share`, ms, 0: at once.
    pub ms: u32,
    /// Not to be pressed right now ("Checking", "Deleting").
    pub inert: bool,
    /// Greyed out: the last install has put all that is picked into the game. `inert` with it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub spent: bool,
    /// "Install again": grey, as there is nothing to do, and to be pressed all the same.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub again: bool,
    /// Under a question, and in the accent all the same: what it does goes into the game.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub installs: bool,
    /// Not there at all: the setup could not be read.
    pub hidden: bool,
}

/// The title bar.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Default)]
pub struct TitleView {
    /// Behind "Deadlock Pack": the app's version.
    pub version: String,
    /// The versions panel or the news is open.
    pub open: bool,
    /// What is said about updates, "" for nothing.
    pub line: Vec<Piece>,
    /// The state of the round arrow (`Update::state`): "checking" turns it, "downloading" makes it a ring.
    pub up: String,
    /// How full the ring is, 0 to 1.
    pub share: f64,
    /// The line has been read and fades away.
    pub bye: bool,
    /// The line and the arrow are not shown: nothing may restart the app during an install.
    pub hidden: bool,
}

/// What the window shows above and instead of the rows.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Default)]
pub struct MainView {
    pub state: State,
    /// Something waits (for Deadlock to be closed, for the last mods): the bar is grey and a link calls it off.
    pub waits: bool,
    /// An undo or a removal is running.
    pub back: bool,
    pub heading: String,
    /// The line under the heading.
    pub sub: Vec<Piece>,
    /// At the right end of that line: what Install would change for the FPS ("about +18% FPS"). Empty for none.
    pub total: Vec<Piece>,
    /// What shows when the pointer rests on it: what it counts from, and the FPS against the plain game.
    #[serde(default)]
    pub total_tip: String,
    pub button: ButtonView,
    pub title: TitleView,
    /// The tabs are there.
    pub tabs: bool,
    /// The open panel when it is one of text. None while no panel or one with rows is open.
    pub panel: Option<TextPanel>,
    /// What the foot line says under a panel of text, "" for nothing ("To read this again, click Deadlock Pack at
    /// the top.").
    pub hint: String,
}

/// Whether the action may happen in this state. While something is written to the game, no tab opens.
pub(crate) fn allows(model: &Model, action: &Action) -> bool {
    if model.flow.start.unreadable.is_some() {
        // there are no rows and no picks: only the details can be copied
        return matches!(
            action,
            Action::Load { .. }
                | Action::Flow(
                    Act::Clock(_)
                        | Act::Year(_)
                        | Act::Timer(_)
                        | Act::Link(Link::Details)
                        | Act::Copied { .. }
                )
        );
    }
    !(model.flow.state == State::Installing && matches!(action, Action::Toggle(_)))
}

pub(crate) fn apply(model: &mut Model, act: Act) -> Vec<Effect> {
    let mut fx = Vec::new();
    let ended = matches!(act, Act::Installed { .. } | Act::WentBack { .. });
    match act {
        Act::Clock(now) => model.flow.now = now,
        Act::Year(year) => model.flow.back.year = year,
        Act::Touched => model.flow.update.idle = false,
        Act::Screens(screens) => model.ui.screens = screens,
        // while old backups are deleted the button waits, whatever is on the screen
        Act::Go if model.flow.back.cleaning => {}
        Act::Go => start::go(model, &mut fx),
        Act::Link(link) => self::link(model, link, &mut fx),
        Act::Check => update::arrow(model, &mut fx),
        Act::Escape => escape(model, &mut fx),
        Act::Paste(text) => memory::pasted(model, text, &mut fx),
        Act::Timer(Timer::Title(n)) => start::title_due(model, n, &mut fx),
        Act::Timer(Timer::Still(n)) => start::still(model, n, &mut fx),
        Act::Timer(Timer::Full(run)) => start::full_due(model, run, &mut fx),
        Act::Timer(Timer::Bye(n)) => update::bye(model, n, &mut fx),
        Act::Timer(Timer::Label(what, n)) => say::label_due(model, what, n, &mut fx),
        Act::Timer(Timer::Lit(n)) => {
            // unless it has led somewhere else since
            if n == model.ui.led_there {
                model.ui.lit.clear();
            }
        }
        Act::About(about) => update::about_known(model, about, &mut fx),
        Act::Empty => start::empty(model, &mut fx),
        Act::Unreadable(why) => start::unreadable(model, why, &mut fx),
        Act::StartMenu { state, refused } => update::start_menu(model, state, refused, &mut fx),
        Act::Fetched { event, setup } => {
            let share = event.state == "getting";
            start::fetched(model, event, setup, &mut fx);
            if share && model.flow.start.waits.is_none() {
                update::say_status(model);
            }
        }
        Act::Update { update, setup } => update::report(model, update, setup, &mut fx),
        Act::PackCame(update) => {
            if model.flow.taking.busy {
                model.flow.taking.waiting = Some(update);
            } else {
                fx.push(Effect::UsePack(Box::new(update)));
            }
        }
        Act::GameRuns { run } => start::game_runs(model, run, &mut fx),
        Act::GameClosed { run, closed } => start::game_closed(model, run, closed, &mut fx),
        Act::Step { run, step } => start::step(model, run, step, &mut fx),
        Act::Installed { run, reply, setup } => start::installed(model, run, *reply, setup, &mut fx),
        Act::Back { look, back } => back::looked(model, look, back.map(|b| *b), &mut fx),
        Act::WentBack { run, reply, setup } => back::went_back(model, run, *reply, setup, &mut fx),
        Act::Cleaned(cleaned) => back::cleaned(model, cleaned, &mut fx),
        Act::SteamChecked(why) => back::steam_checked(model, why, &mut fx),
        Act::Folder(answer) => update::folder(model, answer, &mut fx),
        Act::Copied { what, ok } => say::copied(model, what, ok, &mut fx),
    }
    let taking = &mut model.flow.taking;
    if ended {
        taking.busy = false;
        // a pack that arrived meanwhile is reported after the finished screen is there
        if let Some(update) = taking.waiting.take() {
            let act = Box::new(Act::PackCame(update));
            fx.push(Effect::After { ms: 900, act });
        }
    }
    let begins = |e: &Effect| {
        matches!(
            e,
            Effect::Install { .. } | Effect::Undo { .. } | Effect::Remove { .. }
        )
    };
    if fx.iter().any(begins) {
        taking.busy = true;
    }
    fx
}

/// A press on a link (the page's `ACTS`).
fn link(model: &mut Model, link: Link, fx: &mut Vec<Effect>) {
    match link {
        Link::Copy => memory::copy_setup(model, fx),
        Link::Paste => fx.push(Effect::ReadClipboard),
        Link::Use => memory::use_setup(model, fx),
        Link::Mine => memory::mine_back(model, fx),
        Link::Leave => memory::leave(model, fx),
        Link::Plan => toggle(model, Panel::Plan, fx),
        Link::About => toggle(model, Panel::About, fx),
        Link::Changes => toggle(model, Panel::Changes, fx),
        Link::Shut => {
            if let Some(open) = model.ui.open {
                toggle(model, open, fx);
            }
        }
        Link::Older => update::older(model, fx),
        Link::Rest => full::show(model),
        Link::Check => fx.push(Effect::Check { asked: true }),
        Link::Restart => update::restart(model, fx),
        Link::Reset => memory::use_recommended(model, fx),
        Link::Undo => memory::put_back(model, fx),
        Link::Only => only(model, fx),
        Link::Go(n) => go(model, n, fx),
        Link::Forget => memory::forget(model, fx),
        Link::Again => turn_to(model, State::Ready, None, fx),
        Link::Hold => start::hold(model, fx),
        Link::Back => back::question(model, back::What::Undo, fx),
        Link::Out => back::question(model, back::What::Remove, fx),
        Link::Tidy => back::question(model, back::What::Clean, fx),
        Link::Stay if model.flow.risk.is_some() => risk::stay(model, fx),
        Link::Stay => back::stay(model, fx),
        Link::Rec(n) => risk::flip(model, n, fx),
        Link::Own => back::keep_own(model, fx),
        Link::Steam => back::steam_check(model, fx),
        Link::Details => say::details(model, Copied::Details, fx),
        Link::UpdateDetails => say::details(model, Copied::UpdateDetails, fx),
        Link::Menu => update::set_menu(model, fx),
        Link::Backup => fx.push(Effect::Open(crate::action::Place::Backup)),
        Link::Log => fx.push(Effect::Open(crate::action::Place::Log)),
        Link::Folder => fx.push(Effect::ChooseFolder),
        Link::Clean => clean::flip(model, fx),
        Link::Language => update::language(model, fx),
    }
}

/// "Only my changes": "Full list" shows the changes alone, or all of it again. The tab stays open.
fn only(model: &mut Model, fx: &mut Vec<Effect>) {
    let to = match model.ui.open {
        Some(Panel::Plan) => Panel::Full,
        _ => Panel::Plan,
    };
    before_build(model);
    build(model, Some(to), fx);
}

/// How long the rows "Take me there" has led to are lit, in ms: long enough to find them, and gone before they are
/// in the way.
const LIT_MS: u32 = 1200;

/// "Take me there": the tab of the nth category, with the mods group and the row of its first change. All that is
/// changed there is lit for a moment.
fn go(model: &mut Model, n: u16, fx: &mut Vec<Effect>) {
    let Some(there) = memory::there(model, n) else {
        return;
    };
    before_build(model);
    build(model, Some(there.panel), fx);
    if let Some(group) = there.group {
        model.ui.group = group;
    }
    if let Some(part) = there.part {
        model.ui.part = part;
    }
    model.ui.lit = there.changed;
    model.ui.led_there += 1;
    fx.push(Effect::Cue(crate::action::Cue::Led));
    fx.push(Effect::After {
        ms: LIT_MS,
        act: Box::new(Act::Timer(Timer::Lit(model.ui.led_there))),
    });
    // the link goes away with its list: the keyboard goes to the tab, or on to the row's own choices
    fx.push(Effect::Focus(crate::action::Focus::Tab(there.panel)));
    fx.extend(there.row.map(Effect::FocusRow));
}

/// The Escape key (the page's keydown handler, in its order).
fn escape(model: &mut Model, fx: &mut Vec<Effect>) {
    let state = model.flow.state;
    match model.ui.open {
        Some(Panel::Paste) => memory::leave(model, fx),
        Some(open) if matches!(state, State::Ready | State::Lost | State::Getting | State::Nonet) => {
            toggle(model, open, fx);
            // the changes alone are "Full list" with its switch on
            let tab = if open == Panel::Plan { Panel::Full } else { open };
            fx.push(Effect::Focus(crate::action::Focus::Tab(tab)));
        }
        _ if state == State::Ask && model.flow.risk.is_some() => risk::stay(model, fx),
        _ if state == State::Ask => back::stay(model, fx),
        _ => {}
    }
}

/// A click on a tab or on a link that opens a panel (the page's `toggle`): opens it, or shuts it when it is open.
/// The title opens the versions at any time, but never interrupts an install.
pub(crate) fn toggle(model: &mut Model, t: Panel, fx: &mut Vec<Effect>) {
    if model.flow.state == State::Installing {
        return;
    }
    before_build(model);
    let to = if model.ui.open == Some(t) { None } else { Some(t) };
    build(model, to, fx);
}

/// What `toggle` does before the panel changes: the versions list is short again, and every state that only shows
/// a result gives way to the settings.
fn before_build(model: &mut Model) {
    model.flow.update.older = false;
    model.flow.full.shown = false;
    model.flow.risk = None;
    if !matches!(model.flow.state, State::Lost | State::Getting | State::Nonet) {
        model.flow.state = State::Ready;
    }
}

/// Another state (the page's `become`). `to`: the panel that is open in it.
pub(crate) fn turn_to(model: &mut Model, state: State, to: Option<Panel>, fx: &mut Vec<Effect>) {
    model.flow.state = state;
    model.flow.full.shown = false;
    model.flow.risk = None;
    if state == State::Installing {
        // a look that is still under way saw the files from before
        model.flow.back.known = back::Known::Unasked;
        model.flow.back.looks += 1;
    }
    if matches!(state, State::Done | State::Went) {
        model.flow.start.close_from = model.flow.now + start::CLOSE_QUIET;
    }
    update::say_now(model);
    model.flow.run += 1;
    model.flow.start.bar = start::Bar::default();
    build(model, to, fx);
}

/// Opens a panel or none (the page's `build`). What of it belongs to the rows is `Model::open`.
pub(crate) fn build(model: &mut Model, to: Option<Panel>, fx: &mut Vec<Effect>) {
    model.open(to);
    built(model, fx);
}

/// What a panel that was just opened or shut means for the states.
fn built(model: &mut Model, fx: &mut Vec<Effect>) {
    let to = model.ui.open;
    if model.flow.state != State::Lost {
        model.flow.start.wrong.clear();
    }
    model.flow.update.hint.clear();
    if to == Some(Panel::Done) {
        full::built(model);
    }
    update::built(model);
    back::built(model);
    if to == Some(Panel::About) {
        back::look(model, fx);
    } else {
        model.flow.back.tidied.clear();
    }
}

/// Reads a setup that came later than the start (host.js `load`): the pack's rows and what is in the game. What is
/// picked stays as it is, that is for the caller.
pub(crate) fn read_setup(model: &mut Model, setup: &Setup) {
    let (pack, found) = Pack::read(setup, &model.flow.world.about.version);
    model.pack = pack;
    model.flow.world.found = found;
    follow_renames(model);
    known(model, setup);
    settle_own(model);
}

/// Every setup the window holds on to.
fn held<'a>(
    s: &'a mut Picks,
    read: &'a mut Picks,
    was: &'a mut Option<Picks>,
    flow: &'a mut Flow,
) -> Vec<&'a mut Picks> {
    let mut held = vec![s, read];
    held.extend(was.as_mut());
    held.extend(flow.start.seen_view.as_mut());
    held.extend(flow.memory.kept.as_mut());
    if let Some(aside) = &mut flow.memory.aside {
        held.extend([&mut aside.mine, &mut aside.after]);
    }
    if let Some(swap) = &mut flow.memory.swap {
        held.push(&mut swap.mine);
        if let Some(aside) = &mut swap.aside {
            held.extend([&mut aside.mine, &mut aside.after]);
        }
    }
    held
}

/// A pack that renames mods has taken the place of another: everything the window holds by a mod's name moves to
/// the new one, or the mod would count as a new one and be off. Picks that are handed in from outside (from
/// before a restart) get the same where they are read (`seeing`), and the engine does it to its own notes.
fn follow_renames(model: &mut Model) {
    let names = model.pack.renamed.clone();
    if names.is_empty() {
        return;
    }
    let flow = &mut model.flow;
    let held = held(&mut model.s, &mut model.read, &mut model.was, flow);
    held.into_iter().for_each(|x| x.rename(&names));
    for (was, now) in &names {
        // a list names a mod, or the row of a mod with choices
        let (row, new_row) = (format!("opt:{was}"), format!("opt:{now}"));
        for id in flow.memory.swap.iter_mut().flat_map(|s| &mut s.ids) {
            if id == was {
                id.clone_from(now);
            } else if *id == row {
                id.clone_from(&new_row);
            }
        }
        if model.ui.met.remove(was) {
            model.ui.met.insert(now.clone());
        }
    }
}

/// The new pack's stretches over everything the window holds: see [`Pack::settle_own`].
fn settle_own(model: &mut Model) {
    let found = model.flow.world.found.clone();
    for x in held(&mut model.s, &mut model.read, &mut model.was, &mut model.flow) {
        model.pack.settle_own(x, found.as_ref());
    }
}

/// What a setup says besides its rows and the picks in the game.
pub(crate) fn known(model: &mut Model, setup: &Setup) {
    let world = &mut model.flow.world;
    world.clean = clean::Flip::of(setup);
    world.last = setup.last_picks.clone().filter(|_| setup.found);
    world.changelog = setup.changelog.clone();
    world.whats_new = setup.whats_new.clone();
    // they belong to the install before
    world.notes.clear();
}

/// Runs after every other action took place.
pub(crate) fn after(model: &mut Model, action: &Action, effects: &mut Vec<Effect>) {
    match action {
        Action::Load { setup, picks } => start::begin(model, setup, picks.as_deref(), effects),
        Action::Toggle(_) => {
            // act.rs opened or shut the panel
            before_build(model);
            built(model, effects);
        }
        _ => {}
    }
    // with nothing changed there is no switch: taking the last change back on its tab leaves the whole list
    if model.ui.open == Some(Panel::Plan) && memory::nothing_changed(model) {
        model.ui.open = Some(Panel::Full);
    }
    memory::keep(model, effects);
}

pub(crate) fn view(model: &Model) -> MainView {
    let flow = &model.flow;
    let mut words = start::words(model);
    words.button.inert |= flow.back.cleaning;
    if flow.start.unreadable.is_some() {
        return MainView {
            heading: words.heading,
            sub: words.sub,
            button: words.button,
            ..MainView::default()
        };
    }
    MainView {
        state: flow.state,
        waits: flow.start.waits.is_some(),
        back: flow.back.running,
        heading: words.heading,
        sub: words.sub,
        total: full::tally(model),
        total_tip: full::tally_tip(model),
        button: words.button,
        title: update::title(model),
        tabs: !matches!(
            flow.state,
            State::Installing
                | State::Getting
                | State::Nonet
                | State::Lost
                | State::Done
                | State::Ask
                | State::Went
        ),
        panel: panel(model),
        hint: flow.update.hint.clone(),
    }
}

/// The open panel, when it is one of text (the page's `PANELS`).
fn panel(model: &Model) -> Option<TextPanel> {
    let panel = model.ui.open?;
    let blocks = match panel {
        Panel::Full => full::full(model),
        Panel::Done => full::done(model),
        Panel::Plan => memory::plan(model),
        Panel::Paste => memory::offered(model),
        Panel::Changes => update::changes(model),
        Panel::About => update::about(model),
        Panel::News => update::news(model),
        Panel::Ask if model.flow.risk.is_some() => risk::blocks(model),
        Panel::Ask => back::ask(model),
        Panel::Went => back::went(model),
        Panel::Map
        | Panel::Graphics
        | Panel::Network
        | Panel::Sound
        | Panel::Mods
        | Panel::Yours
        | Panel::Intro => {
            return None;
        }
    };
    Some(TextPanel { panel, blocks })
}

// ---------- what several areas ask ----------

impl Model {
    /// A newer pack is on this PC than in the game. Its version may be the same: one mod changed.
    pub fn newer(&self) -> bool {
        !self.s.fresh && self.dropped().is_none() && self.pack.newer
    }

    /// What the game lost since the last install: "gameinfo", "mods" or "newer". The engine writes "" for nothing.
    pub fn dropped(&self) -> Option<&str> {
        self.s.dropped()
    }

    /// The first start is still under way: not every mod is on this PC yet (the page's `first`).
    pub fn first(&self) -> Option<&start::First> {
        self.flow.start.first.as_ref()
    }

    /// What is waiting for Install. The version of the pack stays the same when only mods changed; a name that is
    /// too long for one line is counted instead.
    pub(crate) fn arrives(&self) -> Arrival<'_> {
        let l = &self.flow.world.whats_new;
        if self.pack.pack != self.pack.pack_in_game {
            return Arrival::Pack(&self.pack.pack);
        }
        if let [one] = l.as_slice()
            && say::length(&format!("{} v{}", t(&one.name), one.version)) < 21
        {
            return Arrival::Mod(&one.name, &one.version);
        }
        match l.len() {
            0 => Arrival::Update,
            1 => Arrival::OneMod,
            n => Arrival::Mods(n),
        }
    }

    /// [`Model::arrives`] by name, and "is" or "are" for the sentence around it.
    pub fn arrival(&self) -> (String, &'static str) {
        let coming = self.arrives();
        let is = if matches!(coming, Arrival::Mods(_)) {
            "are"
        } else {
            "is"
        };
        (coming.name(), is)
    }
}

/// What is waiting for Install. Every sentence about it is a whole one for each kind, for a language in which the
/// words around a name change with it.
pub(crate) enum Arrival<'a> {
    /// A pack of this version.
    Pack(&'a str),
    /// One mod, by name and version.
    Mod(&'a str, &'a str),
    /// Nothing is listed.
    Update,
    OneMod,
    Mods(usize),
}

impl Arrival<'_> {
    pub(crate) fn name(&self) -> String {
        match *self {
            Arrival::Pack(v) => tf!("Pack {v}", v = v),
            Arrival::Mod(name, version) => format!("{} v{version}", t(name)),
            Arrival::Update => t("An update").to_string(),
            Arrival::OneMod => t("1 mod update").to_string(),
            Arrival::Mods(n) => tf!("{n} mod updates", n = n),
        }
    }

    /// "Pack 6.7.0 downloaded".
    pub(crate) fn downloaded(&self) -> String {
        match *self {
            Arrival::Pack(v) => tf!("Pack {v} downloaded", v = v),
            Arrival::Mod(..) => tf!("{name} downloaded", name = self.name()),
            Arrival::Update => t("An update downloaded").to_string(),
            Arrival::OneMod => t("1 mod update downloaded").to_string(),
            Arrival::Mods(n) => tf!("{n} mod updates downloaded", n = n),
        }
    }

    /// "Pack 6.7.0 is ready".
    pub(crate) fn ready(&self) -> String {
        match *self {
            Arrival::Pack(v) => tf!("Pack {v} is ready", v = v),
            Arrival::Mod(..) => tf!("{name} is ready", name = self.name()),
            Arrival::Update => t("An update is ready").to_string(),
            Arrival::OneMod => t("1 mod update is ready").to_string(),
            Arrival::Mods(n) => tf!("{n} mod updates are ready", n = n),
        }
    }

    /// What stands behind the name in "Pack 6.7.0 downloaded at 12:00.", where the name is a piece of its own.
    pub(crate) fn downloaded_at(&self, at: &str) -> String {
        let tail = match self {
            Arrival::Pack(_) => tc("pack", " downloaded at {at}."),
            Arrival::Mod(..) => tc("mod", " downloaded at {at}."),
            Arrival::Update | Arrival::OneMod => tc("update", " downloaded at {at}."),
            Arrival::Mods(_) => tc("mods", " downloaded at {at}."),
        };
        fill(tail, &[("at", at.to_string())])
    }
}
