//! Going back, for the window: undoing the last install, taking everything out, deleting old backups, and Steam's own
//! file check. The library does the work (dlpack_core::install::back). Here are the guards an install has too, and
//! the app's own notes: `app.json` in a backup folder keeps state.json as it was before that install, so that after
//! an undo the app knows the pack in the game as it did then.
use crate::fetch::{self, NotReady};
use crate::run::{self, Reply, Step, refuse};
use crate::setup::{Session, record_id};
use crate::wait;
use dlpack_core::install::back::{self, Went};
use dlpack_core::install::journal;
use dlpack_core::ps::{self, prop, str_of};
use serde::Serialize;
use serde_json::{Value, json};
use std::fs::File;
use std::path::Path;

/// What "Undo the last install" would do now.
#[derive(Serialize, Debug, PartialEq)]
pub struct Undo {
    /// "install" or "removal".
    pub what: String,
    /// "2026-12-24_03-12-05"
    pub when: String,
    /// The pack that install put in, "" for a removal.
    pub pack: String,
    /// The pack that comes back, "" when nobody noted it.
    pub to: String,
    /// The game had no pack before.
    pub first: bool,
    pub changed: Vec<String>,
    pub stays: Vec<String>,
    /// Why it can't be undone, "" when it can.
    pub blocked: String,
}

/// What "Remove everything" would do now.
#[derive(Serialize, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Remove {
    pub mods: usize,
    pub own: usize,
    pub sol: u64,
    pub sol_back: bool,
    pub size: u64,
}

#[derive(Serialize, Debug, PartialEq)]
pub struct Old {
    pub count: usize,
    pub bytes: u64,
    pub names: Vec<String>,
    pub first: String,
    pub last: String,
}

#[derive(Serialize, Debug, PartialEq)]
pub struct Backups {
    pub count: usize,
    pub bytes: u64,
    pub dir: String,
    pub old: Option<Old>,
}

#[derive(Serialize, Debug, PartialEq)]
pub struct GoingBack {
    pub undo: Option<Undo>,
    pub remove: Option<Remove>,
    pub backups: Backups,
}

#[derive(Serialize, Debug, PartialEq)]
pub struct Cleaned {
    pub removed: usize,
    pub freed: u64,
    pub left: usize,
    pub why: String,
}

/// An undo or a removal that was cut off (no power, the program ended) is finished before anything else happens to
/// the game. Call it while holding the install lock.
fn finish(session: &Session) -> Result<(), Reply> {
    let game = session.ctx.as_ref().map(|c| c.game_path.as_path());
    back::recover(&session.env, game).map(|_| ()).map_err(|e| {
        refuse(
            "Nothing was changed",
            format!(
                "The app was closed while it was putting files back, and that could not be finished. {e}"
            ),
        )
    })
}

/// The guards before anything in the game changes. The lock is held as long as the answer lives.
pub(crate) fn ready(session: &Session) -> Result<File, Reply> {
    if run::PRACTICE_ONLY && session.options.sandbox.is_none() {
        return Err(refuse(
            "Nothing was changed",
            "This test build only installs into a practice folder.",
        ));
    }
    let lock = run::lock()?;
    finish(session)?;
    Ok(lock)
}

/// At the start: the same, before the game is read. Another copy of the app may be at it right now.
pub(crate) fn at_start(session: &Session) {
    if back::unfinished(&session.env)
        && let Ok(_lock) = run::lock()
    {
        let _ = finish(session);
    }
}

/// The pack in the game, as the last install noted it.
pub(crate) fn noted_pack(session: &Session, state: &Value) -> String {
    let known = session
        .ctx
        .as_ref()
        .is_some_and(|c| !c.first_install && str_of(prop(state, "record")) == record_id(c));
    if known {
        str_of(prop(state, "pack"))
    } else {
        String::new()
    }
}

/// Keeps the app's notes from before an install or a removal in its backup.
pub(crate) fn keep_notes(dir: &Path, to: &str, state: &Value) {
    let _ = std::fs::write(
        dir.join(journal::APP),
        json!({ "to": to, "state": state }).to_string(),
    );
}

fn notes_in(dir: &Path) -> Option<Value> {
    serde_json::from_str(&ps::read_text(&dir.join(journal::APP))?).ok()
}

/// "6.5.0 (2026-12-23)" -> "6.5.0"
fn short(version: &str) -> String {
    version.split(' ').next().unwrap_or_default().to_string()
}

pub fn going_back(session: &mut Session) -> GoingBack {
    // the game may have been updated, or another program been at its files, since the window opened
    session.reload();
    let ways = back::ways(session.ctx.as_ref(), &session.pack.manifest, &session.env);
    GoingBack {
        undo: ways.undo.map(|u| Undo {
            to: notes_in(&u.backup)
                .map(|n| str_of(prop(&n, "to")))
                .unwrap_or_default(),
            what: u.what,
            when: u.when,
            pack: short(&u.pack),
            first: u.first,
            changed: u.changed,
            stays: u.stays,
            blocked: u.blocked,
        }),
        remove: ways.remove.map(|r| Remove {
            mods: r.mods,
            own: r.own,
            sol: r.sol,
            sol_back: r.sol_back,
            size: r.size,
        }),
        backups: Backups {
            count: ways.backups.count,
            bytes: ways.backups.bytes,
            dir: ps::show(&session.env.backup_root),
            old: ways.backups.old.map(|o| Old {
                count: o.names.len(),
                bytes: o.bytes,
                first: o.names.first().cloned().unwrap_or_default(),
                last: o.names.last().cloned().unwrap_or_default(),
                names: o.names,
            }),
        },
    }
}

type Work<'a> = dyn FnOnce(&Session, &mut dyn FnMut(Step)) -> Went + 'a;

/// Runs one of the two ways back behind the guards. `then` gets the backup folder of one that worked.
fn go(
    session: &mut Session,
    on: &mut dyn FnMut(Step),
    work: Box<Work>,
    then: &dyn Fn(&Session, &Path),
) -> Reply {
    let _lock = match ready(session) {
        Ok(lock) => lock,
        Err(reply) => return reply,
    };
    session.reload();
    if session.ctx.is_none() {
        return refuse("Nothing was changed", "Deadlock was not found.");
    }
    let run = std::panic::AssertUnwindSafe(|| work(session, on));
    let went = std::panic::catch_unwind(run);
    let dir = ps::show(&session.env.backup_root);
    let reply = match went {
        // what was cut off is put right now, not only at the next start
        Err(_) => match finish(session) {
            Ok(()) => refuse("This stopped early", "Your files are as they were before."),
            Err(_) => refuse(
                "This stopped early",
                format!("Some files may have changed. The files from before are in {dir}."),
            ),
        },
        Ok(w) if w.ok => {
            then(session, &w.backup);
            Reply {
                ok: true,
                notes: w.notes,
                check: w.check,
                ..Reply::default()
            }
        }
        Ok(w) if w.running => Reply {
            running: true,
            ..refuse("Deadlock is running", "Close the game, then try again.")
        },
        Ok(w) if w.untouched => refuse("Nothing was changed", w.why),
        Ok(w) => refuse(
            "Not all files were put back",
            format!(
                "{} Start the app again to finish it. The files from before are in {dir}.",
                w.why
            ),
        ),
    };
    session.reload();
    reply
}

pub fn undo(session: &mut Session, on: &mut dyn FnMut(Step)) -> Reply {
    let work = |s: &Session, on: &mut dyn FnMut(Step)| match &s.ctx {
        Some(ctx) => run::with_options(&s.env, &wait::game_running, |o| {
            back::undo(ctx, &s.pack.manifest, &s.env, o, &mut run::steps(on))
        }),
        None => Went::default(),
    };
    go(session, on, Box::new(work), &|s, dir| {
        // (without the notes the install record in the game no longer fits state.json, which then says nothing)
        if let Some(notes) = notes_in(dir) {
            s.set_state(prop(&notes, "state").filter(|v| v.is_object()));
        }
    })
}

/// `own`: the player's own mods stay.
pub fn remove(session: &mut Session, own: bool, on: &mut dyn FnMut(Step)) -> Reply {
    // which mods are the pack's is told by its files
    match fetch::check_for_install(&session.pack.dir) {
        Ok(()) => {}
        Err(NotReady::Downloading) => {
            return refuse("Nothing was changed", "The mods are still downloading.");
        }
        Err(NotReady::Damaged) => {
            return refuse(
                "Nothing was changed",
                "The saved mods were damaged. Start the app again, it fetches them. Then try again.",
            );
        }
    }
    let state = session.state();
    let pack = noted_pack(session, &state);
    let work = move |s: &Session, on: &mut dyn FnMut(Step)| match &s.ctx {
        Some(ctx) => run::with_options(&s.env, &wait::game_running, |o| {
            back::remove(ctx, &s.pack.manifest, &s.env, own, o, &mut run::steps(on))
        }),
        None => Went::default(),
    };
    go(session, on, Box::new(work), &|s, dir| {
        keep_notes(dir, &pack, &state);
        // as if the pack had never been here: nothing offers to put it back
        s.set_state(None);
        s.keep_picks(None);
    })
}

/// No clean-up at all: `left` backups are still there.
pub fn not_cleaned(left: usize, why: &str) -> Cleaned {
    Cleaned {
        removed: 0,
        freed: 0,
        left,
        why: why.into(),
    }
}

/// Deletes the old backups the page has shown.
pub fn clean(session: &Session, names: &[String]) -> Cleaned {
    let _lock = match ready(session) {
        Ok(lock) => lock,
        Err(reply) => return not_cleaned(names.len(), &reply.why),
    };
    let c = back::clean(session.ctx.as_ref(), &session.env, names);
    Cleaned {
        removed: c.removed,
        freed: c.freed,
        left: c.left,
        why: c.why,
    }
}

/// Has Steam check the game's files. Only ever after the player has pressed the link for it: Steam puts back every
/// file that is not Valve's.
pub fn steam_check(session: &Session) -> Result<(), String> {
    if session.options.sandbox.is_some() {
        return Err("Not in a practice run.".into());
    }
    if session.env.steam_path.is_none() {
        return Err("Steam was not found.".into());
    }
    #[cfg(windows)]
    {
        let system = std::path::PathBuf::from(std::env::var_os("SystemRoot").unwrap_or_default());
        std::process::Command::new(system.join("explorer.exe"))
            .arg("steam://validate/1422450")
            .spawn()
            .map(|_| ())
            .map_err(|e| e.to_string())
    }
    #[cfg(not(windows))]
    Err("Only on Windows.".into())
}
