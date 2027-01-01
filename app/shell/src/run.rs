//! One install, from the page's picks to what the page is told afterwards. The library does the work; here are
//! the guards around it: one install at a time (also across two copies of the app), the PC read again right
//! before, and a crash that still ends in a message naming the backup.
use crate::back;
use crate::details;
use crate::fetch::{self, NotReady};
use crate::gain::{self, Gain};
use crate::setup::{self, Choices, Session};
use crate::trouble::{self, Places};
use crate::wait;
use dlpack_core::download::HttpDownloader;
use dlpack_core::env::Env;
use dlpack_core::install::{self, Event, Options, Outcome};
use dlpack_words::t;
use serde::Serialize;
use std::any::Any;
use std::cell::Cell;
use std::fs::File;
use std::io::Write;
use std::path::{Path, PathBuf};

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
    /// After a removal: Steam should check the game's files (`Went::check`).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub check: bool,
    /// What the game gains now and what this install changed, after an install that worked.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gain: Option<Box<Gain>>,
    /// The saved mods were damaged: the page fetches them again.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub refetch: bool,
    /// Deadlock runs, so nothing was changed: the page waits until it is closed and asks again.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub running: bool,
    /// Something went wrong, not only in the way: the page offers the details for somebody who helps.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub fault: bool,
    /// Files in the game are changed now: the page offers the backup folder.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub mixed: bool,
    /// There is no log to open.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub nolog: bool,
    /// An install that failed and left files changed can be undone: the page offers that.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub undo: bool,
    /// The backup of an install that worked, or that can be undone.
    #[serde(skip)]
    pub backup: Option<PathBuf>,
}

pub use install::LOG_NAME;

/// The builds that go to review only install into a practice folder.
pub const PRACTICE_ONLY: bool = cfg!(feature = "practice-only");
/// What such a build answers an install outside a practice folder. The release script looks for these words,
/// here and in the program it is about to publish.
pub const PRACTICE_WORDS: &str = "This test build only installs into a practice folder.";

pub(crate) fn refuse(title: &str, why: impl Into<String>) -> Reply {
    Reply {
        title: title.into(),
        why: why.into(),
        ..Reply::default()
    }
}

/// Like `refuse`, for what the player may need help with. `why` comes from trouble.rs, which keeps the reason.
pub(crate) fn trouble(title: &str, why: String) -> Reply {
    Reply {
        fault: true,
        ..refuse(title, why)
    }
}

/// An install that ended in a crash.
pub fn broke_off(raw: &str) -> Reply {
    Reply {
        mixed: true,
        ..trouble(t("The install stopped early"), trouble::broke_off(raw))
    }
}

/// A line in the install log, beside the library's.
pub(crate) fn note(log: &Path, text: &str) {
    let _ = write_note(log, text);
}

fn write_note(log: &Path, text: &str) -> std::io::Result<()> {
    let line = format!("{}  {text}\r\n", install::log_time());
    File::options()
        .append(true)
        .create(true)
        .open(log)?
        .write_all(line.as_bytes())
}

/// Why no window opened, in the same log. It needs no pack and no session: there may be neither. True: it is there.
pub fn note_no_window(options: &setup::Options, why: &[String]) -> bool {
    let Some(dir) = setup::backup_root(options) else {
        return false;
    };
    let log = dir.join(LOG_NAME);
    let one_line = |text: &String| text.split_whitespace().collect::<Vec<_>>().join(" ");
    std::fs::create_dir_all(&dir).is_ok() && why.iter().all(|why| write_note(&log, &one_line(why)).is_ok())
}

/// Held while an install runs, or while the program is replaced. The file stays; the lock on it goes with the
/// process.
pub fn lock() -> Result<File, Reply> {
    let path = std::env::temp_dir().join("DeadlockPack-install.lock");
    let busy = || {
        refuse(
            t("Nothing was changed"),
            t("Another copy of this app is installing."),
        )
    };
    let file = File::options()
        .create(true)
        .truncate(false)
        .write(true)
        .open(&path)
        .map_err(|e| {
            let at = Places {
                temp: Some(std::env::temp_dir()),
                ..Places::default()
            };
            trouble(
                t("Nothing was changed"),
                trouble::say(&install::explain(&path, e), &at),
            )
        })?;
    file.try_lock().map_err(|_| busy())?;
    Ok(file)
}

/// The line everything that changes the game starts with in the log. `what`: one of those in details.rs.
pub(crate) fn note_start(session: &Session, what: &str) {
    let _ = std::fs::create_dir_all(&session.env.backup_root);
    note(
        &session.env.backup_root.join(LOG_NAME),
        &format!(
            "{what} started. App {}, pack {}, in the game: {}",
            env!("CARGO_PKG_VERSION"),
            session.pack.version,
            details::in_game(session)
        ),
    );
}

/// What the install had changed goes back now, not only at the next start. While the game runs its files are left
/// alone.
pub(crate) fn crashed(session: &Session, raw: &str, running: &dyn Fn() -> bool) -> Reply {
    let cut = dlpack_core::install::back::unfinished(&session.env) && !running();
    match cut.then(|| back::finish(session)) {
        Some(Ok(true)) => trouble("The install stopped early", trouble::back_broke_off(raw, true)),
        _ => broke_off(raw),
    }
}

/// What a crash said, also for the log.
pub(crate) fn crash(log: &Path, cause: Box<dyn Any + Send>) -> String {
    let text = cause.downcast_ref::<String>().map(String::as_str);
    let text = text.or_else(|| cause.downcast_ref::<&str>().copied());
    let raw = format!("The app crashed: {}", text.unwrap_or("no reason given"));
    note(log, &raw);
    raw
}

/// There was no install before this one, or the backup folder is out of reach.
pub(crate) fn no_log(session: &Session) -> bool {
    !session.env.backup_root.join(LOG_NAME).is_file()
}

pub fn install(session: &mut Session, choices: &Choices, on: &mut dyn FnMut(Step)) -> Reply {
    install_with(session, choices, &wait::game_running, on)
}

/// `running`: is Deadlock running? Asked before anything is downloaded, and again right before the first change.
pub fn install_with(
    session: &mut Session,
    choices: &Choices,
    running: &dyn Fn() -> bool,
    on: &mut dyn FnMut(Step),
) -> Reply {
    let _lock = match back::ready(session, running) {
        Ok(file) => file,
        Err(reply) => {
            return Reply {
                nolog: no_log(session),
                ..reply
            };
        }
    };
    match fetch::check_for_install(&session.pack.dir) {
        Ok(()) => {}
        Err(NotReady::Downloading) => {
            return Reply {
                nolog: no_log(session),
                ..refuse(t("Nothing was changed"), t("The mods are still downloading."))
            };
        }
        Err(NotReady::Damaged) => {
            return Reply {
                refetch: true,
                nolog: no_log(session),
                ..trouble(
                    t("Nothing was changed"),
                    t("The pack saved on this PC was damaged. Try again, and the app downloads what it needs first.")
                        .into(),
                )
            };
        }
    }
    // The PC may have changed since the window opened: the game may have rewritten its settings.
    session.reload();
    let before = session.in_game(true);
    let state = session.state();
    let pack = back::noted_pack(session, &state);
    let mut reply = attempt(session, choices, running, on);
    session.reload();
    if let Some(dir) = &reply.backup {
        back::keep_notes(dir, &pack, &state);
    }
    if reply.ok {
        reply.gain = Some(Box::new(gain::between(&before, &session.in_game(false))));
        session.remember_snow(Some(&choices.snow));
    } else {
        reply.nolog = no_log(session);
    }
    reply
}

/// Runs `work` with the options of every change to the game: its log lies with the backups.
pub(crate) fn with_options<T>(env: &Env, running: &dyn Fn() -> bool, work: impl FnOnce(&Options) -> T) -> T {
    let _ = std::fs::create_dir_all(&env.backup_root);
    work(&Options {
        downloader: &HttpDownloader,
        game_running: running,
        log_path: Some(env.backup_root.join(LOG_NAME)),
    })
}

/// The library's events as the page's steps. The bar never goes back.
pub(crate) fn steps(on: &mut dyn FnMut(Step)) -> impl FnMut(Event) {
    let mut share = 0.0f64;
    move |e: Event| {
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
    }
}

fn attempt(
    session: &Session,
    choices: &Choices,
    running: &dyn Fn() -> bool,
    on: &mut dyn FnMut(Step),
) -> Reply {
    // the same view of the PC that the plan is made from: an install that starts clean reads nothing of the old files
    let Some(ctx) = session.context_for(choices) else {
        return refuse(t("Nothing was changed"), t("Deadlock was not found."));
    };
    let ctx = ctx.as_ref();
    let env = &session.env;
    let log: PathBuf = env.backup_root.join(LOG_NAME);
    note_start(session, details::INSTALL);
    let at = Places::of(session);
    let not_begun = |errors: &[String]| {
        for e in errors {
            note(&log, &format!("Not installed: {e}"));
        }
        trouble(t("Nothing was changed"), trouble::refused(errors, &at))
    };
    let (_, plan) = match session.plan(choices) {
        Ok(planned) => planned,
        Err(e) => return not_begun(&[e]),
    };
    // Only the first of the two looks has a reason of its own. After either of them the install goes no further when
    // the game runs, so what the last one said is why it stopped.
    let runs = Cell::new(false);
    let look = || {
        runs.set(running());
        runs.get()
    };
    let run = std::panic::AssertUnwindSafe(|| {
        with_options(env, &look, |options| {
            install::install(ctx, &session.pack.manifest, &plan, env, options, &mut steps(on))
        })
    });
    let outcome = match std::panic::catch_unwind(run) {
        Ok(outcome) => outcome,
        Err(cause) => return crashed(session, &crash(&log, cause), running),
    };
    match outcome {
        Outcome::Refused(errors) => not_begun(&errors),
        Outcome::Stopped(_) if runs.get() => Reply {
            running: true,
            ..refuse(t("Deadlock is running"), t("Close the game, then try again."))
        },
        Outcome::Stopped(s) => trouble(t("Nothing was changed"), trouble::say(&s.body, &at)),
        Outcome::Finished(f) if f.failed => {
            // the error, the checks that failed and what could not be put back, a line each
            let bad: Vec<&str> = f
                .notes
                .iter()
                .filter(|n| n.bad)
                .map(|n| n.text.as_str())
                .collect();
            let raw = bad.join("\n");
            if !f.restored {
                let folder = (!f.undo).then_some(f.backup_dir.as_path());
                return Reply {
                    mixed: true,
                    undo: f.undo,
                    backup: f.undo.then(|| f.backup_dir.clone()),
                    ..trouble(t("Not all files were put back"), trouble::mixed(&raw, folder))
                };
            }
            let why = match (&f.error, f.checks.iter().find(|c| !c.ok)) {
                (None, Some(check)) => trouble::not_as_written(&check.detail, &raw),
                (error, _) => trouble::say(error.as_deref().unwrap_or(&raw), &at),
            };
            trouble(t("Nothing was changed"), why)
        }
        Outcome::Finished(f) => Reply {
            ok: true,
            notes: f.notes.iter().filter(|n| n.bad).map(|n| n.text.clone()).collect(),
            backup: Some(f.backup_dir),
            ..Reply::default()
        },
    }
}
