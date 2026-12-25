//! What changes the game, and the wait for Deadlock before it.
use super::{Desk, pictures};
use crate::{Engine, OnStep, marks};
use dlpack_model::Effect;
use dlpack_model::flow::{Act, Reply};
use std::time::Duration;

/// Whether the game runs could not be found out: so long later the install goes on, it looks for the game itself.
const UNKNOWN: Duration = Duration::from_secs(2);

impl Desk {
    pub(super) fn change(&mut self, effect: Effect) {
        match effect {
            Effect::AwaitGame { run, seen } => self.await_game(run, seen),
            Effect::StopWaiting { run } => self.engine.stop_waiting(run),
            Effect::Install { run, picks } => {
                self.flush();
                self.queue_change(move |engine, post| {
                    let mut step = |step| post.act(Act::Step { run, step });
                    let reply = engine.install(&picks.for_engine(), &mut step);
                    let mut reply = reply.unwrap_or_else(|e| Reply::threw(&e));
                    let mut setup = None;
                    if reply.ok {
                        // the first install makes the entry
                        let state = engine.start_menu().unwrap_or_default();
                        post.act(Act::StartMenu {
                            state,
                            refused: false,
                        });
                        marks::mark("install: start menu");
                        setup = engine.setup().ok().flatten().map(Box::new);
                        marks::mark("install: PC read again");
                    } else {
                        // the saved mods may have turned out damaged and been thrown away: then they are fetched
                        // again first
                        reply.lost = reply.refetch || matches!(engine.setup(), Ok(None));
                    }
                    let reply = Box::new(reply);
                    Act::Installed { run, reply, setup }
                });
            }
            // as before an install: a write still due would land after it, and the picks would be back
            Effect::Undo { run } => {
                self.flush();
                self.go_back(run, |engine, step| engine.undo(step));
            }
            Effect::Remove { run, own } => {
                self.flush();
                let post = self.post.clone();
                self.go_back(run, move |engine, step| {
                    let reply = engine.remove(own, step);
                    if reply.as_ref().is_ok_and(|r| r.ok) {
                        engine.remove_pictures();
                        pictures::show(engine, &post);
                    }
                    reply
                });
            }
            _ => {}
        }
    }

    fn go_back(
        &self,
        run: u64,
        back: impl FnOnce(&Engine, OnStep<'_>) -> Result<Reply, String> + Send + 'static,
    ) {
        self.queue_change(move |engine, post| {
            let reply = back(engine, &mut |step| post.act(Act::Step { run, step }));
            let reply = reply.unwrap_or_else(|e| Reply::threw(&e));
            let setup = if reply.ok { engine.setup() } else { Ok(None) };
            Act::WentBack {
                run,
                reply: Box::new(reply),
                setup: setup.ok().flatten().map(Box::new),
            }
        });
    }

    /// Waits on a thread of its own: it can take hours, and everything else goes on.
    fn await_game(&self, run: u64, seen: bool) {
        let (engine, post, line) = (self.engine.clone(), self.post.clone(), self.line.clone());
        std::thread::spawn(move || {
            let closed = wait(&engine, run, seen, || post.act(Act::GameRuns { run }));
            let closed = closed.unwrap_or_else(|_| {
                std::thread::sleep(UNKNOWN);
                true
            });
            // a pack that came in meanwhile is the one that is installed: it is read before this goes on
            line.push(move || post.act(Act::GameClosed { run, closed }));
        });
    }
}

/// True once the game is closed, false when the wait was called off. `runs` is told if there is something to wait
/// for.
fn wait(engine: &Engine, run: u64, seen: bool, runs: impl FnOnce()) -> Result<bool, String> {
    if !seen && !engine.game_running()? {
        return Ok(true);
    }
    runs();
    engine.wait_for_game(run)
}
