//! News over the network: the first mods, the look for something newer, a new pack taken into use, and the restart
//! into a new version of the app. Each on a thread of its own, everything else goes on meanwhile.
use super::pictures;
use super::{Ask, Desk, News, Post};
use crate::Engine;
use dlpack_core::install::log_time;
use dlpack_model::flow::engine::{UNREADABLE_MODS, unreadable_pack};
use dlpack_model::flow::{Act, Fetch, Update};
use dlpack_model::{Action, Effect, Picks};
use dlpack_shell::trouble;

/// One turn of the round arrow in the title bar, ms.
const TURN: u64 = 900;

/// The round arrow always finishes its turn, so a quick answer doesn't flicker.
#[derive(Default)]
pub(super) struct Arrow {
    /// Since when it has been turning.
    since: u64,
    /// News that waits for the end of the turn, and when that is.
    pub held: Option<(u64, Update, Setup)>,
}

type Setup = Option<Box<dlpack_model::Setup>>;

/// The news with the time on this PC, "HH:MM".
fn now(update: Update) -> Update {
    // "2026-12-24 15:25:33"
    let at = log_time().get(11..16).unwrap_or_default().to_string();
    Update { at, ..update }
}

fn failed(why: String) -> Update {
    now(Update {
        state: "failed".into(),
        why: Some(why),
        ..Update::default()
    })
}

fn tell(post: &Post, update: Update) {
    post.act(Act::Update {
        update: now(update),
        setup: None,
    });
}

/// The setup that can be read at this point of the first download. Without one it has failed after all.
fn first(engine: &Engine, event: Fetch) -> Act {
    if event.state != "view" && event.state != "ready" {
        return Act::Fetched { event, setup: None };
    }
    let setup = engine.setup();
    match setup.and_then(|s| s.ok_or_else(|| UNREADABLE_MODS.into())) {
        Ok(setup) => {
            let setup = Some(Box::new(setup));
            Act::Fetched { event, setup }
        }
        Err(why) => no_mods(why),
    }
}

fn no_mods(why: String) -> Act {
    let event = Fetch {
        state: "failed".into(),
        why,
        ..Fetch::default()
    };
    Act::Fetched { event, setup: None }
}

impl Desk {
    pub(super) fn update(&mut self, effect: Effect) {
        match effect {
            Effect::Fetch => self.fetch(),
            Effect::Check { asked } => self.check(asked),
            Effect::UsePack(update) => self.queue(move |engine, post| {
                let (update, setup) = match engine.use_pack().and_then(|()| engine.setup()) {
                    Ok(setup) => (now(*update), setup.map(Box::new)),
                    Err(e) => (failed(unreadable_pack(&e)), None),
                };
                post.act(Act::Update { update, setup });
            }),
            Effect::Restart(picks) => self.restart(*picks),
            _ => {}
        }
    }

    /// The setup is read in between, on the line: so the download does not wait for it, and the news stays in order.
    fn fetch(&self) {
        let (engine, post, line) = (self.engine.clone(), self.post.clone(), self.line.clone());
        std::thread::spawn(move || {
            let pass = |act: Box<dyn FnOnce(&Engine) -> Act + Send>| {
                let (engine, post) = (engine.clone(), post.clone());
                line.push(move || post.act(act(&engine)));
            };
            let done = engine.fetch(&mut |event| pass(Box::new(move |engine| first(engine, event))));
            if let Err(why) = done {
                pass(Box::new(move |_| no_mods(trouble::in_words(&why))));
            }
        });
    }

    fn check(&self, asked: bool) {
        let (engine, post) = (self.engine.clone(), self.post.clone());
        std::thread::spawn(move || {
            let done = engine.check(asked, &mut |update| {
                // the model says when a pack is taken into use
                if update.state == "pack" {
                    post.act(Act::PackCame(update));
                } else {
                    tell(&post, update);
                }
            });
            if let Err(why) = done {
                return tell(&post, failed(trouble::in_words(&why)));
            }
            pictures::fetch(&engine, &post);
        });
    }

    /// The app ends once the new version's window is up.
    fn restart(&self, picks: Picks) {
        let (engine, post, at) = (self.engine.clone(), self.post.clone(), self.place);
        std::thread::spawn(move || match engine.restart(&picks, at) {
            Ok(()) => post.send(News::Ask(Ask::Close)),
            Err(why) => tell(&post, failed(why)),
        });
    }

    /// Hands news to the model once the arrow has finished its turn. Of what comes meanwhile the last counts.
    pub(super) fn report(&mut self, update: Update, setup: Setup) {
        if let Some((at, before, read)) = self.arrow.held.take() {
            if read.is_none() {
                self.arrow.held = Some((at, update, setup));
                return;
            }
            // a pack that is in use already is not left out
            self.pass_on(before, read);
        }
        let turning = self.model.flow.update.up.state == "checking";
        let checking = update.state == "checking";
        if turning && !checking {
            let left = TURN - (self.now() - self.arrow.since) % TURN;
            self.arrow.held = Some((self.now() + left, update, setup));
            return;
        }
        if checking && !turning {
            self.arrow.since = self.now();
        }
        self.pass_on(update, setup);
    }

    pub(super) fn pass_on(&mut self, update: Update, setup: Setup) {
        self.apply(Action::Flow(Act::Update { update, setup }));
    }
}
