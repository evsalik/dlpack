//! The desk between the window and the engine. The window hands in what the player does ([`Desk::act`]), draws
//! [`Desk::view`], and looks in when it is woken ([`Desk::poll`]). The desk keeps the model, carries out what the
//! model asks for on threads of its own, and hands the engine's answers back to the model. Nothing here blocks.
//!
//! What only a window can do comes out as [`Ask`]s, and what has to happen after a while at the next look after
//! [`Desk::next`].
mod ask;
mod change;
mod keep;
mod later;
mod leave;
mod line;
mod pictures;
mod update;
mod work;

use crate::Engine;
use crate::marks;
use dlpack_core::install::log_time;
use dlpack_model::flow::{Act, Link, Piece};
use dlpack_model::view::Panel;
use dlpack_model::{Action, Effect, Model, View};
use dlpack_words::Lang;
use keep::Unkept;
use later::Later;
use line::Line;
use std::sync::Arc;
use std::sync::atomic::AtomicUsize;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};
use update::Arrow;

pub use ask::Ask;
pub use pictures::PictureReader;

/// What the threads bring back.
enum News {
    Act(Action),
    /// What --open names, pressed as the page pressed a button: only if it is there.
    Press(Action),
    Ask(Ask),
    /// Everything that was asked for before the window was to close is done.
    Kept,
}

/// The way back from the threads to the desk.
#[derive(Clone)]
struct Post {
    to: Sender<News>,
    wake: Arc<dyn Fn() + Send + Sync>,
}

impl Post {
    fn send(&self, news: News) {
        let _ = self.to.send(news);
        (self.wake)();
    }

    fn action(&self, action: Action) {
        self.send(News::Act(action));
    }

    fn act(&self, act: Act) {
        self.action(Action::Flow(act));
    }
}

/// What --open presses. A word of another version of the app presses nothing.
fn press(what: &str) -> Option<Action> {
    Some(match what {
        "install" => Action::Flow(Act::Go),
        "plan" => Action::Flow(Act::Link(Link::Plan)),
        "about" => Action::Flow(Act::Link(Link::About)),
        tab => {
            let tab = serde_json::from_value(tab.into()).ok();
            Action::Toggle(tab.filter(|t| Panel::TABS.contains(t))?)
        }
    })
}

/// The desk's clock: ms from any fixed moment.
type Clock = Box<dyn Fn() -> u64>;

pub struct Desk {
    engine: Arc<Engine>,
    model: Model,
    clock: Clock,
    later: Later<Act>,
    asks: Vec<Ask>,
    unkept: Option<Unkept>,
    /// How many changes to the game are asked for and not done.
    changes: Arc<AtomicUsize>,
    arrow: Arrow,
    /// Where the window stands, in the screen's pixels.
    place: Option<(i32, i32)>,
    /// The window is to close, at this time at the latest.
    leaving: Option<u64>,
    line: Line,
    post: Post,
    inbox: Receiver<News>,
    started: bool,
    painted: bool,
}

impl Desk {
    /// Starts reading this PC at once. `wake` is called from other threads whenever there is something for
    /// [`Desk::poll`].
    pub fn new(engine: Arc<Engine>, wake: impl Fn() + Send + Sync + 'static) -> Desk {
        let start = Instant::now();
        Desk::with_clock(engine, wake, move || start.elapsed().as_millis() as u64)
    }

    /// The same with another clock, for tests and for pictures of a moment.
    pub fn with_clock(
        engine: Arc<Engine>,
        wake: impl Fn() + Send + Sync + 'static,
        clock: impl Fn() -> u64 + 'static,
    ) -> Desk {
        let (to, inbox) = channel();
        let post = Post {
            to,
            wake: Arc::new(wake),
        };
        let mut desk = Desk {
            engine,
            model: Model::new(),
            clock: Box::new(clock),
            later: Later::new(),
            asks: Vec::new(),
            unkept: None,
            changes: Arc::default(),
            arrow: Arrow::default(),
            place: None,
            leaving: None,
            line: Line::new(),
            post,
            inbox,
            started: false,
            painted: false,
        };
        // "2026-12-24 15:25:33"
        let year = log_time().get(..4).and_then(|y| y.parse().ok());
        desk.apply(Action::Flow(Act::Year(year.unwrap_or_default())));
        desk.start();
        desk
    }

    /// What the page did first: the app's own facts, the setup, the Start menu.
    fn start(&self) {
        self.queue(|engine, post| {
            marks::mark("read: begins");
            let about = engine.about();
            marks::mark("read: about");
            let picks = about.picks.clone();
            let setup = engine.setup();
            post.act(Act::About(about));
            match setup {
                Ok(Some(setup)) => post.action(Action::Load {
                    setup: Box::new(setup),
                    picks,
                }),
                Ok(None) => post.act(Act::Empty),
                Err(why) => return post.act(Act::Unreadable(why)),
            }
            post.act(Act::StartMenu {
                state: engine.start_menu().unwrap_or_default(),
                refused: false,
            });
            marks::mark("read: start menu");
            pictures::show(engine, post);
            if let Some(press) = engine.open.as_deref().and_then(press) {
                post.send(News::Press(press));
            }
        });
    }

    /// The first reading of this PC is over. Before that there is nothing to show yet.
    pub fn started(&self) -> bool {
        self.started
    }

    /// A picture of [`Desk::view`] is on the screen. The window says it after every frame or only after the first
    /// one that shows something; only that one counts. A window that could read nothing never says to the old
    /// version that it is up: then that one stays.
    pub fn painted(&mut self) {
        if self.painted || !self.started || self.model.flow.start.unreadable.is_some() {
            return;
        }
        self.painted = true;
        self.read_names();
        let engine = self.engine.clone();
        std::thread::spawn(move || engine.shown());
    }

    /// What is on the screen now.
    pub fn view(&self) -> View {
        self.model.view()
    }

    pub fn model(&self) -> &Model {
        &self.model
    }

    /// The player did something.
    pub fn act(&mut self, action: Action) {
        self.apply(action);
    }

    /// Takes in what has come from the other threads, and what is due by now. True when there was something: the
    /// window is drawn anew.
    pub fn poll(&mut self) -> bool {
        let mut news = false;
        while let Ok(came) = self.inbox.try_recv() {
            self.take(came);
            news = true;
        }
        while let Some(act) = self.later.take(self.now()) {
            self.apply(Action::Flow(act));
            news = true;
        }
        if let Some((_, update, setup)) = self.arrow.held.take_if(|(at, ..)| *at <= (self.clock)()) {
            self.pass_on(update, setup);
            news = true;
        }
        if self.unkept.as_ref().is_some_and(|k| k.at <= self.now()) {
            self.flush();
        }
        if self.leaving.is_some_and(|at| at <= self.now()) {
            self.leave();
            news = true;
        }
        news
    }

    /// How long until [`Desk::poll`] has something to do by itself. None: not before it is woken.
    pub fn next(&self) -> Option<Duration> {
        let kept = self.unkept.as_ref().map(|k| k.at);
        let held = self.arrow.held.as_ref().map(|(at, ..)| *at);
        let due = [self.later.next(), kept, held, self.leaving];
        let at = due.into_iter().flatten().min()?;
        Some(Duration::from_millis(at.saturating_sub(self.now())))
    }

    /// Where the window stands, whenever it is moved: a new version of the app opens in the same place.
    pub fn moved(&mut self, x: i32, y: i32) {
        self.place = Some((x, y));
    }

    /// What the window itself has to do now, once.
    pub fn asks(&mut self) -> Vec<Ask> {
        std::mem::take(&mut self.asks)
    }

    fn take(&mut self, news: News) {
        match news {
            News::Act(Action::Flow(Act::Update { update, setup })) => self.report(update, setup),
            News::Act(action) => {
                self.started |= matches!(
                    action,
                    Action::Load { .. } | Action::Flow(Act::Empty | Act::Unreadable(_))
                );
                // another game folder, or the mods that have just arrived: their own mods are read, too
                let read = self.painted && matches!(action, Action::Load { .. });
                self.apply(action);
                if read {
                    self.read_names();
                }
            }
            News::Press(action) => {
                if self.offers(&action) {
                    self.apply(action);
                }
            }
            News::Ask(ask) => self.asks.push(ask),
            News::Kept => self.leave(),
        }
    }

    /// Whether the window shows what `action` presses. The line under the heading opens the list of changes
    /// only while something is changed; with everything as recommended it is plain text.
    fn offers(&self, action: &Action) -> bool {
        match action {
            Action::Flow(Act::Link(Link::Plan)) => {
                let plan = |piece: &Piece| matches!(piece, Piece::Link(link) if link.act == Link::Plan);
                self.view().main.sub.iter().any(plan)
            }
            _ => true,
        }
    }

    fn now(&self) -> u64 {
        (self.clock)()
    }

    fn apply(&mut self, action: Action) {
        self.model.apply(Action::Flow(Act::Clock(self.now())));
        for effect in self.model.apply(action) {
            self.carry_out(effect);
        }
    }

    fn carry_out(&mut self, effect: Effect) {
        match effect {
            Effect::After { ms, act } => self.later.add(self.now() + u64::from(ms), *act),
            Effect::Keep(picks) => self.keep(picks),
            Effect::Language(code) => {
                // the app's own folder, also where --pack leaves the engine without one
                let store = dlpack_shell::store(self.engine.mods.options.sandbox.as_deref());
                if let (Some(store), Some(lang)) = (store, Lang::from_code(&code)) {
                    dlpack_shell::language::keep(&store.dir, lang);
                }
                // what the engine says of the player's own mods is said again
                self.read_names();
            }
            Effect::Cue(cue) => self.asks.push(Ask::Cue(cue)),
            Effect::Focus(focus) => self.asks.push(Ask::Focus(focus)),
            Effect::FocusRow(row) => self.asks.push(Ask::FocusRow(row)),
            Effect::FocusSize => self.asks.push(Ask::FocusSize),
            Effect::Copy { what, text } => self.asks.push(Ask::Copy { what, text }),
            Effect::ReadClipboard => self.asks.push(Ask::ReadClipboard),
            Effect::Close => self.close(),
            Effect::ChooseFolder => {
                self.flush();
                self.answer(effect);
            }
            Effect::AwaitGame { .. }
            | Effect::StopWaiting { .. }
            | Effect::Install { .. }
            | Effect::Undo { .. }
            | Effect::Remove { .. } => self.change(effect),
            Effect::Fetch | Effect::Check { .. } | Effect::UsePack(_) | Effect::Restart(_) => {
                self.update(effect);
            }
            other => self.answer(other),
        }
    }
}
