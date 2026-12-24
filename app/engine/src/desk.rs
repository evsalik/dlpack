//! The desk between the window and the engine. The window hands in what the player does ([`Desk::act`]), draws
//! [`Desk::view`], and looks in when it is woken ([`Desk::poll`]). The desk keeps the model, carries out what the
//! model asks for on threads of its own, and hands the engine's answers back to the model. Nothing here blocks.
mod line;

use crate::Engine;
use dlpack_core::install::log_time;
use dlpack_model::flow::Act;
use dlpack_model::{Action, Effect, Model, View};
use line::Line;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};

/// The way back from the threads to the desk.
#[derive(Clone)]
struct Post {
    to: Sender<Action>,
    wake: Arc<dyn Fn() + Send + Sync>,
}

impl Post {
    fn action(&self, action: Action) {
        let _ = self.to.send(action);
        (self.wake)();
    }

    fn act(&self, act: Act) {
        self.action(Action::Flow(act));
    }
}

pub struct Desk {
    engine: Arc<Engine>,
    model: Model,
    line: Line,
    post: Post,
    inbox: Receiver<Action>,
    started: bool,
}

impl Desk {
    /// Starts reading this PC at once. `wake` is called from other threads whenever there is something for
    /// [`Desk::poll`].
    pub fn new(engine: Arc<Engine>, wake: impl Fn() + Send + Sync + 'static) -> Desk {
        let (to, inbox) = channel();
        let post = Post {
            to,
            wake: Arc::new(wake),
        };
        let mut desk = Desk {
            engine,
            model: Model::new(),
            line: Line::new(),
            post,
            inbox,
            started: false,
        };
        // "2026-12-24 15:25:33"
        let year = log_time().get(..4).and_then(|y| y.parse().ok());
        desk.apply(Action::Flow(Act::Year(year.unwrap_or_default())));
        desk.start();
        desk
    }

    /// What the page did first: the app's own facts, the setup, the Start menu.
    fn start(&self) {
        let (engine, post) = (self.engine.clone(), self.post.clone());
        self.line.push(move || {
            let about = engine.about();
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
        });
    }

    /// The first reading of this PC is over. Before that there is nothing to show yet.
    pub fn started(&self) -> bool {
        self.started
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

    /// Takes in what has come from the other threads. True when there was something: the window is drawn anew.
    pub fn poll(&mut self) -> bool {
        let mut news = false;
        while let Ok(action) = self.inbox.try_recv() {
            self.started |= matches!(
                action,
                Action::Load { .. } | Action::Flow(Act::Empty | Act::Unreadable(_))
            );
            self.apply(action);
            news = true;
        }
        news
    }

    fn apply(&mut self, action: Action) {
        for effect in self.model.apply(action) {
            self.carry_out(effect);
        }
    }

    fn carry_out(&mut self, effect: Effect) {
        let _ = effect;
    }
}
