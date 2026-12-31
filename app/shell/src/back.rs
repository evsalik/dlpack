//! Going back, for the window: undoing the last install, taking everything out, deleting old backups, and Steam's own
//! file check. The library does the work (dlpack_core::install::back). Here are the guards an install has too, and
//! the app's own notes: `app.json` in a backup folder keeps state.json as it was before that install, so that after
//! an undo the app knows the pack in the game as it did then.
use crate::details::{REMOVAL, UNDO};
use crate::fetch::{self, NotReady};
use crate::run::{self, LOG_NAME, Reply, Step, refuse, trouble};
use crate::setup::{Session, record_id};
use crate::trouble::{self as words, Places};
use crate::wait;
use dlpack_core::install::back::{self, Went};
use dlpack_core::install::journal;
use dlpack_core::ps::{self, prop, str_of};
use dlpack_words::t;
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

fn is_zero(n: &usize) -> bool {
    *n == 0
}

/// What "Remove everything" would do now.
#[derive(Serialize, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Remove {
    pub mods: usize,
    pub own: usize,
    /// Own mods that an install switched off and that come back if the own mods are kept.
    #[serde(skip_serializing_if = "is_zero")]
    pub back: usize,
    pub sol: u64,
    pub sol_back: bool,
    pub size: u64,
    /// The autoexec.cfg from before the pack comes back, after a first install that started clean.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub autoexec_back: bool,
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

/// An install that was cut off (no power, the program ended) goes back, and an undo or a removal that was is
/// finished, before anything else happens to the game. Call it while holding the install lock, with the game closed.
/// True: a cut off install was put back. The error is the library's reasons, a line each.
pub(crate) fn finish(session: &Session) -> Result<bool, String> {
    let game = session.ctx.as_ref().map(|c| c.game_path.as_path());
    let log = session.env.backup_root.join(LOG_NAME);
    if back::recover(&session.env, game).inspect_err(|e| not_finished(session, e))? {
        run::note(&log, "An undo or a removal had been cut off. It is finished now.");
    }
    // (this one writes its own lines)
    back::recover_install(&session.env, game).inspect_err(|e| not_finished(session, e))
}

fn not_finished(session: &Session, why: &str) {
    let log = session.env.backup_root.join(LOG_NAME);
    for e in why.lines() {
        run::note(&log, &format!("Finishing what was cut off: {e}"));
    }
}

fn game_runs() -> Reply {
    Reply {
        running: true,
        ..refuse(t("Deadlock is running"), t("Close the game, then try again."))
    }
}

/// The guards before anything in the game changes. The lock is held as long as the answer lives.
pub(crate) fn ready(session: &Session, running: &dyn Fn() -> bool) -> Result<File, Reply> {
    if run::PRACTICE_ONLY && session.options.sandbox.is_none() {
        return Err(refuse(t("Nothing was changed"), t(run::PRACTICE_WORDS)));
    }
    let lock = run::lock()?;
    if back::unfinished(&session.env) {
        if running() {
            return Err(game_runs());
        }
        finish(session).map_err(|e| {
            let reasons: Vec<String> = e.lines().map(String::from).collect();
            let why = words::refused(&reasons, &Places::of(session));
            Reply {
                mixed: true,
                ..trouble(t("Not all files are back yet"), why)
            }
        })?;
    }
    Ok(lock)
}

/// At the start: the same, before the game is read. Another copy of the app may be at it right now, and while the
/// game runs its files are left alone.
pub fn at_start(session: &Session, running: &dyn Fn() -> bool) {
    let cut = back::unfinished(&session.env);
    if (cut || back::untidy(&session.env))
        && !running()
        && let Ok(_lock) = run::lock()
    {
        if cut {
            let _ = finish(session);
        }
        back::tidy(&session.env);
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
    // what is still half done would be read as how the game is
    at_start(session, &wait::game_running);
    // the game may have been updated, or another program been at its files, since the window opened
    session.reload();
    let at = Places::of(session);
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
            stays: u.stays.iter().map(|s| words::say(s, &at)).collect(),
            blocked: if u.blocked.is_empty() {
                u.blocked
            } else {
                words::say(&u.blocked, &at)
            },
        }),
        remove: ways.remove.map(|r| Remove {
            mods: r.mods,
            own: r.own,
            back: r.back,
            sol: r.sol,
            sol_back: r.sol_back,
            size: r.size,
            autoexec_back: r.autoexec_back,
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

/// An undo or a removal that ended in a crash.
pub fn broke_off(raw: &str) -> Reply {
    Reply {
        mixed: true,
        ..trouble(t("This stopped early"), words::back_broke_off(raw, false))
    }
}

/// Runs one of the two ways back behind the guards. `what`: its name in the log. `then` gets the backup folder of one
/// that worked.
fn go(
    session: &mut Session,
    what: &str,
    running: &dyn Fn() -> bool,
    on: &mut dyn FnMut(Step),
    work: Box<Work>,
    then: &dyn Fn(&Session, &Path),
) -> Reply {
    let _lock = match ready(session, running) {
        Ok(lock) => lock,
        Err(reply) => return reply,
    };
    session.reload();
    if session.ctx.is_none() {
        return refuse(t("Nothing was changed"), t("Deadlock was not found."));
    }
    run::note_start(session, what);
    let at = Places::of(session);
    let run = std::panic::AssertUnwindSafe(|| work(session, on));
    let went = std::panic::catch_unwind(run);
    let reply = match went {
        // what was cut off is put right now, not only at the next start
        Err(cause) => {
            let raw = run::crash(&session.env.backup_root.join(LOG_NAME), cause);
            match finish(session) {
                Ok(_) => trouble(t("This stopped early"), words::back_broke_off(&raw, true)),
                Err(_) => broke_off(&raw),
            }
        }
        Ok(w) if w.ok => {
            then(session, &w.backup);
            Reply {
                ok: true,
                notes: w.notes.iter().map(|n| words::say(n, &at)).collect(),
                check: w.check,
                ..Reply::default()
            }
        }
        Ok(w) if w.running => game_runs(),
        // (without a list of what is left to do only files beside the game's own are left over)
        Ok(w) if w.untouched || !back::unfinished(&session.env) => {
            trouble(t("Nothing was changed"), words::say(&w.why, &at))
        }
        Ok(w) => Reply {
            mixed: true,
            ..trouble(t("Not all files were put back"), words::halfway(&w.why))
        },
    };
    session.reload();
    reply
}

/// Without a log there is none to offer.
fn told(session: &Session, reply: Reply) -> Reply {
    Reply {
        nolog: !reply.ok && run::no_log(session),
        ..reply
    }
}

pub fn undo(session: &mut Session, on: &mut dyn FnMut(Step)) -> Reply {
    undo_with(session, &wait::game_running, on)
}

/// `running`: is Deadlock running? Asked right before the first change, and before one that was cut off is finished.
pub fn undo_with(session: &mut Session, running: &dyn Fn() -> bool, on: &mut dyn FnMut(Step)) -> Reply {
    let work = |s: &Session, on: &mut dyn FnMut(Step)| match &s.ctx {
        Some(ctx) => run::with_options(&s.env, running, |o| {
            back::undo(ctx, &s.pack.manifest, &s.env, o, &mut run::steps(on))
        }),
        None => Went::default(),
    };
    let reply = go(session, UNDO, running, on, Box::new(work), &|s, dir| {
        // (without the notes the install record in the game no longer fits state.json, which then says nothing)
        if let Some(notes) = notes_in(dir) {
            s.set_state(prop(&notes, "state").filter(|v| v.is_object()));
        }
        // they were made on top of the install that is gone
        s.keep_picks(None);
    });
    told(session, reply)
}

/// `own`: the player's own mods stay.
pub fn remove(session: &mut Session, own: bool, on: &mut dyn FnMut(Step)) -> Reply {
    remove_with(session, own, &wait::game_running, on)
}

/// `running`: as in `undo_with`.
pub fn remove_with(
    session: &mut Session,
    own: bool,
    running: &dyn Fn() -> bool,
    on: &mut dyn FnMut(Step),
) -> Reply {
    // which mods are the pack's is told by its files
    match fetch::check_for_install(&session.pack.dir) {
        Ok(()) => {}
        Err(NotReady::Downloading) => {
            let reply = refuse(t("Nothing was changed"), t("The mods are still downloading."));
            return told(session, reply);
        }
        Err(NotReady::Damaged) => {
            let why = t(
                "The pack saved on this PC was damaged. Close the app and open it again, then it gets a new one. Then try again.",
            );
            return told(session, trouble(t("Nothing was changed"), why.into()));
        }
    }
    let state = session.state();
    let pack = noted_pack(session, &state);
    let work = move |s: &Session, on: &mut dyn FnMut(Step)| match &s.ctx {
        Some(ctx) => run::with_options(&s.env, running, |o| {
            back::remove(ctx, &s.pack.manifest, &s.env, own, o, &mut run::steps(on))
        }),
        None => Went::default(),
    };
    let reply = go(session, REMOVAL, running, on, Box::new(work), &|s, dir| {
        keep_notes(dir, &pack, &state);
        // as if the pack had never been here: nothing offers to put it back
        s.set_state(None);
        s.keep_picks(None);
        s.forget_seen();
    });
    told(session, reply)
}

/// No clean-up at all: `left` backups are still there.
pub fn not_cleaned(left: usize, why: String) -> Cleaned {
    Cleaned {
        removed: 0,
        freed: 0,
        left,
        why,
    }
}

/// Deletes the old backups the page has shown.
pub fn clean(session: &Session, names: &[String]) -> Cleaned {
    let _lock = match ready(session, &wait::game_running) {
        Ok(lock) => lock,
        Err(reply) if reply.running => {
            return not_cleaned(
                names.len(),
                t("Deadlock is running. Close the game, then try again.").into(),
            );
        }
        Err(reply) => return not_cleaned(names.len(), reply.why),
    };
    let c = back::clean(session.ctx.as_ref(), &session.env, names);
    Cleaned {
        removed: c.removed,
        freed: c.freed,
        left: c.left,
        why: if c.why.is_empty() {
            c.why
        } else {
            words::say(&c.why, &Places::of(session))
        },
    }
}

/// Has Steam check the game's files. Only ever after the player has pressed the link for it: Steam puts back every
/// file that is not Valve's.
pub fn steam_check(session: &Session) -> Result<(), String> {
    if session.options.sandbox.is_some() {
        return Err(t("Not in a practice run.").into());
    }
    if session.env.steam_path.is_none() {
        return Err(t("Steam was not found.").into());
    }
    #[cfg(windows)]
    {
        let system = std::path::PathBuf::from(std::env::var_os("SystemRoot").unwrap_or_default());
        std::process::Command::new(system.join("explorer.exe"))
            .arg("steam://validate/1422450")
            .spawn()
            .map(|_| ())
            .map_err(|e| words::no_steam_check(&e.to_string()))
    }
    #[cfg(not(windows))]
    Err(t("Only on Windows.").into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::setup::{MARKER, Options};
    use std::path::PathBuf;
    use std::sync::{Mutex, MutexGuard};

    /// Only one test at a time can hold the install lock.
    fn turn() -> MutexGuard<'static, ()> {
        static ONE: Mutex<()> = Mutex::new(());
        ONE.lock().unwrap_or_else(|p| p.into_inner())
    }

    /// A practice folder and the smallest pack there can be. The library's part is made up in each test.
    fn session(tag: &str) -> (PathBuf, Session) {
        let root = std::env::temp_dir().join(format!("dlp-go-{}-{tag}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let citadel = root.join("game/game/citadel");
        for (file, text) in [
            (root.join(MARKER), ""),
            (citadel.join("gameinfo.gi"), "\"GameInfo\"\r\n{\r\n}\r\n"),
            (
                root.join("pack/manifest.json"),
                r#"{"title": "t", "version": "9", "mods": [{"file": "pak01_dir.vpk", "name": "One"}]}"#,
            ),
            (root.join("pack/CHANGELOG.txt"), "9 (23 Dec)\n- New.\n"),
            (root.join("pack/gameinfo.gi"), ""),
            (root.join("pack/video.txt"), ""),
            (root.join("pack/autoexec.cfg"), ""),
        ] {
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(file, text).unwrap();
        }
        let options = Options {
            sandbox: Some(root.clone()),
            ..Options::default()
        };
        let session = Session::new(options, root.join("pack")).unwrap();
        (root, session)
    }

    /// As the library leaves it when gameinfo.gi was changing places. `list`: what its list of that says.
    fn half_done(s: &Session, list: Option<&str>) {
        let gameinfo = s.ctx.as_ref().unwrap().gameinfo_path.clone();
        std::fs::rename(&gameinfo, gameinfo.with_file_name("gameinfo.gi.dlp_old")).unwrap();
        std::fs::write(&gameinfo, "half").unwrap();
        let made = json!({ "done": false, "files": [{ "path": gameinfo, "new": true, "old": true }] });
        let name = match journal::this_pc().as_str() {
            "" => "unfinished.json".into(),
            pc => format!("unfinished {pc}.json"),
        };
        std::fs::create_dir_all(&s.env.backup_root).unwrap();
        let text = list.map_or_else(|| made.to_string(), String::from);
        std::fs::write(s.env.backup_root.join(name), text).unwrap();
    }

    /// As the library leaves it when an install was cut off after gameinfo.gi.
    fn half_installed(s: &Session) -> PathBuf {
        let gameinfo = s.ctx.as_ref().unwrap().gameinfo_path.clone();
        let name = "2026-12-26_10-00-00";
        let dir = s.env.backup_root.join(name);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::rename(&gameinfo, dir.join("gameinfo.gi")).unwrap();
        let was = journal::sha(&dir.join("gameinfo.gi")).unwrap();
        std::fs::write(&gameinfo, "half").unwrap();
        let list = match journal::this_pc().as_str() {
            "" => "installing.json".into(),
            pc => format!("installing {pc}.json"),
        };
        let text = json!({ "backup": name, "prev": "", "files": [
            { "path": gameinfo, "kind": "gameinfo", "copy": "gameinfo.gi", "source": null,
              "was": was, "text": "68616C667761792074686572" } ] });
        std::fs::write(s.env.backup_root.join(list), text.to_string()).unwrap();
        gameinfo
    }

    #[test]
    fn an_install_that_was_cut_off_is_put_back_at_the_next_start() {
        let _turn = turn();
        let (root, s) = session("cut-install");
        let before = std::fs::read(&s.ctx.as_ref().unwrap().gameinfo_path).unwrap();
        let gameinfo = half_installed(&s);
        // not while the game runs
        at_start(&s, &|| true);
        assert_eq!(std::fs::read(&gameinfo).unwrap(), b"half");
        at_start(&s, &|| false);
        assert_eq!(std::fs::read(&gameinfo).unwrap(), before);
        assert!(!back::unfinished(&s.env));
        let log = std::fs::read_to_string(root.join("backup").join(LOG_NAME)).unwrap();
        assert!(
            log.contains("An install had been cut off. Your files are back"),
            "{log}"
        );
        assert!(!log.contains("An undo or a removal"), "{log}");
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn an_install_that_crashed_is_not_put_back_while_the_game_runs() {
        let _turn = turn();
        let (root, s) = session("crash-install");
        let before = std::fs::read(&s.ctx.as_ref().unwrap().gameinfo_path).unwrap();
        let gameinfo = half_installed(&s);
        assert!(run::crashed(&s, "The app crashed: x", &|| true).mixed);
        assert_eq!(std::fs::read(&gameinfo).unwrap(), b"half");
        assert!(back::unfinished(&s.env));
        assert!(!run::crashed(&s, "The app crashed: x", &|| false).mixed);
        assert_eq!(std::fs::read(&gameinfo).unwrap(), before);
        std::fs::remove_dir_all(root).unwrap();
    }

    /// Power can go between a list being written and getting its name. Nothing is cut off then, and the file goes.
    #[test]
    fn a_half_written_list_is_cleared_away_at_the_next_start() {
        let _turn = turn();
        let (root, s) = session("half-written");
        std::fs::create_dir_all(&s.env.backup_root).unwrap();
        let pc = match journal::this_pc().as_str() {
            "" => String::new(),
            pc => format!(" {pc}"),
        };
        let left =
            ["installing", "unfinished"].map(|n| s.env.backup_root.join(format!("{n}{pc}.json.dlp_new")));
        for file in &left {
            std::fs::write(file, "{").unwrap();
        }
        // another window may be writing one of them right now
        let Ok(other) = run::lock() else {
            panic!("the lock");
        };
        at_start(&s, &|| false);
        assert!(left.iter().all(|f| f.is_file()));
        drop(other);
        at_start(&s, &|| false);
        assert!(left.iter().all(|f| !f.exists()) && !back::unfinished(&s.env));
        std::fs::remove_dir_all(root).unwrap();
    }

    /// While one window writes the new files beside their places, another one that opens leaves them alone.
    #[test]
    fn what_another_window_is_writing_is_left_alone() {
        let _turn = turn();
        let (root, s) = session("two-windows");
        let gameinfo = s.ctx.as_ref().unwrap().gameinfo_path.clone();
        let temp = gameinfo.with_file_name("gameinfo.gi.dlp_new");
        std::fs::write(&temp, "new").unwrap();
        let name = match journal::this_pc().as_str() {
            "" => "unfinished.json".into(),
            pc => format!("unfinished {pc}.json"),
        };
        std::fs::create_dir_all(&s.env.backup_root).unwrap();
        let text = json!({ "staging": true, "files": [{ "path": gameinfo }] });
        std::fs::write(s.env.backup_root.join(name), text.to_string()).unwrap();
        let Ok(other) = run::lock() else {
            panic!("the lock");
        };
        at_start(&s, &|| false);
        assert!(temp.is_file());
        drop(other);
        at_start(&s, &|| false);
        assert!(!temp.exists() && gameinfo.is_file() && !back::unfinished(&s.env));
        let log = std::fs::read_to_string(root.join("backup").join(LOG_NAME)).unwrap_or_default();
        assert!(!log.contains("had been cut off"), "{log}");
        std::fs::remove_dir_all(root).unwrap();
    }

    fn run(s: &mut Session, work: impl FnOnce(&Session) -> Went) -> Reply {
        let work = Box::new(|s: &Session, _: &mut dyn FnMut(Step)| work(s));
        go(s, UNDO, &|| false, &mut |_| {}, work, &|_, _| {})
    }

    #[test]
    fn each_way_it_can_end_has_its_words() {
        let _turn = turn();
        let (root, mut s) = session("ends");
        let gameinfo = s.ctx.as_ref().unwrap().gameinfo_path.clone();
        let before = std::fs::read(&gameinfo).unwrap();
        let log = root.join("backup").join(LOG_NAME);
        let flags = |r: &Reply| (r.ok, r.running, r.fault, r.mixed);
        let raw = format!("Access to the path '{}' is denied.", gameinfo.display());

        // nothing changed
        let (why, untouched) = (raw.clone(), true);
        let r = run(&mut s, |_| Went {
            why,
            untouched,
            ..Went::default()
        });
        assert_eq!(flags(&r), (false, false, true, false));
        assert_eq!(r.title, "Nothing was changed");
        assert!(
            r.why
                .starts_with("Windows did not let the app open gameinfo.gi in the game folder.")
        );
        assert_eq!(words::reason(&r.why).as_deref(), Some(raw.as_str()));

        // some files could not be put back
        let why = raw.clone();
        let r = run(&mut s, |s| {
            half_done(s, None);
            Went {
                why,
                ..Went::default()
            }
        });
        assert_eq!(flags(&r), (false, false, true, true));
        assert_eq!(r.title, "Not all files were put back");
        assert!(
            r.why.ends_with("The app puts your files back first."),
            "{}",
            r.why
        );
        assert_eq!(words::reason(&r.why).as_deref(), Some(raw.as_str()));
        // the next try does that, whatever comes of it then
        let r = run(&mut s, |s| {
            assert_eq!(
                std::fs::read(&s.ctx.as_ref().unwrap().gameinfo_path).unwrap(),
                before
            );
            Went {
                running: true,
                ..Went::default()
            }
        });
        assert_eq!(flags(&r), (false, true, false, false));

        // a crash halfway is put right at once
        let r = run(&mut s, |s| {
            half_done(s, None);
            panic!("oh no")
        });
        assert_eq!(flags(&r), (false, false, true, false));
        assert_eq!(r.title, "This stopped early");
        assert!(!r.why.to_lowercase().contains("install"), "{}", r.why);
        assert_eq!(std::fs::read(&gameinfo).unwrap(), before);
        assert_eq!(words::reason(&r.why).as_deref(), Some("The app crashed: oh no"));

        // and when that is not possible
        let r = run(&mut s, |s| {
            half_done(s, Some("{"));
            panic!("oh no")
        });
        assert_eq!(flags(&r), (false, false, true, true));
        assert_eq!((&r.title, &r.why), (&broke_off("x").title, &broke_off("x").why));
        // nothing begins before it is
        let r = run(&mut s, |_| panic!("not asked"));
        assert_eq!(flags(&r), (false, false, true, true));
        assert_eq!(r.title, "Not all files are back yet");
        assert!(
            r.why.starts_with("The app can't read its note about"),
            "{}",
            r.why
        );
        let c = clean(&s, &["2026-01-01_10-00-00".into()]);
        assert_eq!((c.left, c.why), (1, r.why));

        let log = std::fs::read_to_string(log).unwrap();
        assert_eq!(log.matches("Undo started. App ").count(), 5, "{log}");
        assert!(log.contains("The app crashed: oh no") && log.contains("Finishing what was cut off: "));
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn what_was_cut_off_waits_for_the_game_to_close() {
        let _turn = turn();
        let (root, mut s) = session("waits");
        let gameinfo = s.ctx.as_ref().unwrap().gameinfo_path.clone();
        let before = std::fs::read(&gameinfo).unwrap();
        let read = || std::fs::read(&gameinfo).unwrap();
        half_done(&s, None);
        at_start(&s, &|| true);
        assert_eq!(read(), b"half");
        for r in [
            undo_with(&mut s, &|| true, &mut |_| {}),
            remove_with(&mut s, true, &|| true, &mut |_| {}),
        ] {
            assert!(r.running && !r.ok && !r.fault && !r.mixed, "{r:?}");
        }
        assert_eq!(read(), b"half");
        // the panel reads the game after it is put right
        going_back(&mut s);
        assert_eq!(read(), before);
        assert!(!back::unfinished(&s.env));
        std::fs::remove_dir_all(root).unwrap();
    }
}
