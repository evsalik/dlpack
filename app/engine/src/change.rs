//! What changes the game: an install, an undo, a removal and the clean-up of old backups. One at a time, whatever the
//! window does, and a crash in one still ends in an answer that names the backup.
use crate::{Engine, marks, same::same};
use dlpack_model::flow::{Cleaned, Reply, Step};
use dlpack_shell::setup::{Choices, Session};
use dlpack_shell::{back, run, trouble};
use dlpack_words::t;
use serde::Deserialize;
use serde_json::Value;
use std::sync::atomic::Ordering;

/// What somebody does with every step of an install, an undo or a removal.
pub type OnStep<'a> = &'a mut dyn FnMut(Step);

/// The shell's steps as the model takes them.
fn steps(on: OnStep<'_>) -> impl FnMut(run::Step) {
    move |step| {
        if let Ok(step) = same::<Step>(&step) {
            if marks::on() {
                marks::mark(&format!("install: step {:.2} {}", step.share, step.name));
            }
            on(step);
        }
    }
}

impl Engine {
    /// Something is written to the game right now, or the program is replaced: the window may not be closed.
    pub fn changing(&self) -> bool {
        self.changing.load(Ordering::SeqCst)
    }

    /// `crashed` makes the answer when `work` fell over.
    fn change<T>(
        &self,
        work: impl FnOnce(&mut Session) -> T,
        crashed: impl FnOnce(&str) -> T,
    ) -> Result<T, String> {
        if self.changing.swap(true, Ordering::SeqCst) {
            return Err(t("An install is already running.").into());
        }
        let done = self.session(work);
        self.changing.store(false, Ordering::SeqCst);
        match done {
            Ok(done) => done.ok_or_else(|| t("The mods are not here yet.").to_string()),
            Err(e) => Ok(crashed(&e)),
        }
    }

    /// Installs. `choices`: `Picks::for_engine`. The first install that works puts the app into the Start menu.
    pub fn install(&self, choices: &Value, on: OnStep<'_>) -> Result<Reply, String> {
        let choices = Choices::deserialize(choices).map_err(|e| e.to_string())?;
        let work = |s: &mut Session| {
            let reply = run::install_with(s, &choices, &self.running, &mut steps(on));
            if let Some(menu) = self.menu.as_ref().filter(|_| reply.ok) {
                menu.installed(&s.env.backup_root.join(run::LOG_NAME));
            }
            reply
        };
        marks::mark("install: begins");
        let reply = same(&self.change(work, run::broke_off)?);
        marks::mark("install: done");
        reply
    }

    /// Undoes the last install or removal.
    pub fn undo(&self, on: OnStep<'_>) -> Result<Reply, String> {
        let work = |s: &mut Session| back::undo_with(s, &self.running, &mut steps(on));
        same(&self.change(work, back::broke_off)?)
    }

    /// Takes the pack out of the game. `own`: the player's own mods stay.
    pub fn remove(&self, own: bool, on: OnStep<'_>) -> Result<Reply, String> {
        let work = |s: &mut Session| back::remove_with(s, own, &self.running, &mut steps(on));
        same(&self.change(work, back::broke_off)?)
    }

    /// Deletes these old backups.
    pub fn clean_backups(&self, names: &[String]) -> Result<Cleaned, String> {
        let crashed = |e: &str| back::not_cleaned(names.len(), trouble::clean_broke_off(e));
        same(&self.change(|s| back::clean(s, names), crashed)?)
    }

    /// Starts Steam's own check of the game's files. Only after the player has pressed the link for it.
    pub fn steam_check(&self) -> Result<(), String> {
        self.session(|s| back::steam_check(s))?.unwrap_or(Ok(()))
    }
}
