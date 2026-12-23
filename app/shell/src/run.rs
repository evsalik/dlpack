//! One install, from the page's picks to what the page is told afterwards. The library does the work; here are
//! the guards around it: one install at a time (also across two copies of the app), the PC read again right
//! before, and a crash that still ends in a message naming the backup.
use crate::fetch::{self, NotReady};
use crate::gain::{self, Gain};
use crate::setup::{Choices, Session};
use dlpack_core::download::HttpDownloader;
use dlpack_core::install::{self, Event, Options, Outcome, StopReason};
use dlpack_core::ps;
use serde::Serialize;
use std::fs::File;
use std::path::PathBuf;

/// A step for the headline and the bar. `share` is 0 to 1 over the whole install.
#[derive(Serialize, Debug, Clone)]
pub struct Step {
    pub name: String,
    pub share: f64,
    /// Minutes until a long download is here, 0 for less than one. None: there is none, or it can't be told.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub left: Option<u32>,
}

#[derive(Serialize, Debug, Clone, Default)]
pub struct Reply {
    pub ok: bool,
    /// The headline when it did not work.
    pub title: String,
    pub why: String,
    /// Things the player should know after an install that worked.
    pub notes: Vec<String>,
    /// What the game gains now and what this install changed, after an install that worked.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gain: Option<Box<Gain>>,
    /// The saved mods were damaged: the page fetches them again.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub refetch: bool,
}

pub const LOG_NAME: &str = "install-log.txt";

/// The builds that go to review only install into a practice folder.
pub const PRACTICE_ONLY: bool = cfg!(feature = "practice-only");

fn refuse(title: &str, why: impl Into<String>) -> Reply {
    Reply {
        ok: false,
        title: title.into(),
        why: why.into(),
        notes: Vec::new(),
        gain: None,
        refetch: false,
    }
}

/// Held while an install runs, or while the program is replaced. The file stays; the lock on it goes with the
/// process.
pub fn lock() -> Result<File, Reply> {
    let path = std::env::temp_dir().join("DeadlockPack-install.lock");
    let busy = || refuse("Nothing was changed", "Another copy of this app is installing.");
    let file = File::options()
        .create(true)
        .truncate(false)
        .write(true)
        .open(&path)
        .map_err(|_| busy())?;
    file.try_lock().map_err(|_| busy())?;
    Ok(file)
}

pub fn install(session: &mut Session, choices: &Choices, on: &mut dyn FnMut(Step)) -> Reply {
    if PRACTICE_ONLY && session.options.sandbox.is_none() {
        return refuse(
            "Nothing was changed",
            "This test build only installs into a practice folder.",
        );
    }
    let _lock = match lock() {
        Ok(file) => file,
        Err(reply) => return reply,
    };
    match fetch::check_for_install(&session.pack.dir) {
        Ok(()) => {}
        Err(NotReady::Downloading) => {
            return refuse("Nothing was changed", "The mods are still downloading.");
        }
        Err(NotReady::Damaged) => {
            return Reply {
                refetch: true,
                ..refuse(
                    "Nothing was changed",
                    "The saved mods were damaged. They are fetched again.",
                )
            };
        }
    }
    // The PC may have changed since the window opened: the game may have rewritten its settings.
    session.reload();
    let before = session.in_game(true);
    let mut reply = attempt(session, choices, on);
    session.reload();
    if reply.ok {
        reply.gain = Some(Box::new(gain::between(&before, &session.in_game(false))));
        session.remember();
    }
    reply
}

fn attempt(session: &Session, choices: &Choices, on: &mut dyn FnMut(Step)) -> Reply {
    let (_, plan) = match session.plan(choices) {
        Ok(planned) => planned,
        Err(e) => return refuse("Nothing was changed", e),
    };
    let Some(ctx) = &session.ctx else {
        return refuse("Nothing was changed", "Deadlock was not found.");
    };
    let env = &session.env;
    let log: PathBuf = env.backup_root.join(LOG_NAME);
    let _ = std::fs::create_dir_all(&env.backup_root);
    let options = Options {
        downloader: &HttpDownloader,
        game_running: &install::game_running,
        log_path: Some(log),
    };
    let mut share = 0.0f64;
    let mut events = |e: Event| {
        let (text, left) = match e {
            Event::Status(text) => (text, None),
            Event::Progress { text, percent, left } => {
                share = share.max(percent / 100.0).min(1.0);
                (text, left)
            }
        };
        on(Step {
            name: text.trim_end_matches('.').to_string(),
            share,
            left,
        });
    };
    let run = std::panic::AssertUnwindSafe(|| {
        install::install(ctx, &session.pack.manifest, &plan, env, &options, &mut events)
    });
    let Ok(outcome) = std::panic::catch_unwind(run) else {
        return refuse(
            "The install stopped early",
            format!(
                "Some files may have changed. The files from before are in {}.",
                ps::show(&env.backup_root)
            ),
        );
    };
    match outcome {
        Outcome::Refused(errors) => refuse("Nothing was changed", errors.join(" ")),
        Outcome::Stopped(s) => match s.reason {
            StopReason::GameRunning => refuse("Deadlock is running", "Close the game, then try again."),
            StopReason::Download | StopReason::Install => refuse("Nothing was changed", s.body),
        },
        Outcome::Finished(f) if f.failed => {
            let mut why = f.error.clone().unwrap_or_default();
            if f.restored {
                refuse("Nothing was changed", why)
            } else {
                if let Some(first) = f.restore_problems.first() {
                    why = format!("{why} {first}");
                }
                why = format!("{why} The files from before are in {}.", ps::show(&f.backup_dir));
                refuse("Not all files were put back", why.trim())
            }
        }
        Outcome::Finished(f) => Reply {
            ok: true,
            title: String::new(),
            why: String::new(),
            notes: f.notes.iter().filter(|n| n.bad).map(|n| n.text.clone()).collect(),
            gain: None,
            refetch: false,
        },
    }
}
