use crate::common::{self, need_pack};
use crate::pc::{Pc, pack_dir, put, turn};
use dlpack_engine::{Engine, Start};
use dlpack_model::flow::{Reply, Step};
use dlpack_shell::run;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, mpsc};

/// Installs what a first install starts with.
fn install(engine: &Engine) -> (Reply, Vec<Step>) {
    let picks = engine.setup().unwrap().unwrap().choices.unwrap();
    let mut steps = Vec::new();
    let reply = engine.install(&picks.for_engine(), &mut |s| steps.push(s));
    (reply.unwrap(), steps)
}

#[test]
fn an_install_an_undo_and_a_removal() {
    need_pack!();
    let _turn = turn();
    let pc = Pc::new("install");
    let engine = pc.with_pack().with_menu(pc.menu());
    let before = pc.files();
    let (reply, steps) = install(&engine);
    assert!(reply.ok && reply.gain.is_some_and(|g| g.first), "{}", reply.why);
    assert!(steps.iter().all(|s| !s.name.is_empty()));
    assert!(steps.windows(2).all(|w| w[0].share <= w[1].share));
    assert_eq!(steps.last().unwrap().share, 1.0);
    assert!(pc.menu_entry().is_file(), "the first install makes the entry");
    let setup = engine.setup().unwrap().unwrap();
    assert_eq!(setup.pack, setup.pack_in_game);
    let installed = pc.files();
    assert_ne!(before, installed);

    let mut steps = 0;
    let reply = engine.undo(&mut |_| steps += 1).unwrap();
    assert!(reply.ok && steps > 0, "{}", reply.why);
    assert!(pc.files() == before);

    assert!(install(&engine).0.ok);
    let reply = engine.remove(true, &mut |_| {}).unwrap();
    assert!(reply.ok, "{}", reply.why);
    assert!(engine.setup().unwrap().unwrap().pack_in_game.is_empty());
    assert!(!engine.changing());
}

#[test]
fn nothing_is_changed_while_deadlock_runs() {
    need_pack!();
    let _turn = turn();
    let pc = Pc::new("runs");
    let engine = pc.with_pack().with_game(|| true);
    let before = pc.files();
    let (reply, _) = install(&engine);
    assert!(!reply.ok && reply.running);
    assert!(pc.files() == before);
}

#[test]
fn a_second_change_is_refused_while_one_runs() {
    need_pack!();
    let _turn = turn();
    let pc = Pc::new("second");
    let engine = Arc::new(pc.with_pack());
    let picks = engine.setup().unwrap().unwrap().choices.unwrap().for_engine();
    let (at, reached) = mpsc::channel();
    let (go, on) = mpsc::channel::<()>();
    let first = {
        let (engine, picks) = (engine.clone(), picks.clone());
        std::thread::spawn(move || {
            let mut stopped = false;
            let mut hold = |_| {
                if !std::mem::replace(&mut stopped, true) {
                    at.send(()).unwrap();
                    on.recv().unwrap();
                }
            };
            engine.install(&picks, &mut hold)
        })
    };
    reached.recv().unwrap();
    assert!(engine.changing());
    let refused = Err("An install is already running.".to_string());
    assert_eq!(engine.install(&picks, &mut |_| {}), refused);
    assert_eq!(engine.undo(&mut |_| {}), refused);
    go.send(()).unwrap();
    assert!(first.join().unwrap().unwrap().ok);
    assert!(!engine.changing());
}

#[test]
fn a_crash_ends_in_an_answer_and_the_next_install_works() {
    need_pack!();
    let _turn = turn();
    let pc = Pc::new("crash");
    let falls = Arc::new(AtomicBool::new(true));
    let armed = falls.clone();
    let engine = pc.with_pack().with_game(move || {
        assert!(!armed.load(Ordering::SeqCst), "fell over");
        false
    });
    let (reply, _) = install(&engine);
    let page = run::broke_off("x");
    assert!(!reply.ok && reply.mixed && reply.fault);
    assert_eq!(reply.title, page.title);
    assert!(!engine.changing());
    falls.store(false, Ordering::SeqCst);
    assert!(install(&engine).0.ok);
}

#[test]
fn nothing_can_be_installed_before_there_are_mods() {
    let pc = Pc::new("no mods");
    let engine = Engine::new(pc.start()).with_game(|| false);
    let missing = Err("The mods are not here yet.".to_string());
    assert_eq!(engine.install(&serde_json::json!({}), &mut |_| {}), missing);
}

#[test]
fn a_practice_run_does_not_start_steam() {
    need_pack!();
    let why = Pc::new("steam").with_pack().steam_check().unwrap_err();
    assert_eq!(why, "Not in a practice run.");
}

#[test]
fn old_backups_go_by_the_names_that_were_shown() {
    need_pack!();
    let _turn = turn();
    let pc = Pc::new("tidy");
    for i in 1..=8 {
        let backup = pc.root.join(format!("backup/2026-01-0{i}_10-00-00"));
        put(&backup.join("HOW TO RESTORE.txt"), "how");
    }
    let engine = pc.with_pack();
    let backups = || engine.going_back().unwrap().unwrap().backups;
    let old = backups().old.unwrap();
    assert_eq!((old.count, old.names.len()), (2, 2));
    let cleaned = engine.clean_backups(&old.names).unwrap();
    assert_eq!((cleaned.removed, cleaned.left, cleaned.why.as_str()), (2, 0, ""));
    assert_eq!((backups().count, backups().old), (6, None));
}

#[test]
fn a_mod_the_pack_renames_stays_on() {
    need_pack!();
    let _turn = turn();
    let pc = Pc::new("renamed mod");
    let engine = pc.with_pack();
    let mut picks = engine.setup().unwrap().unwrap().choices.unwrap().for_engine();
    assert_eq!(picks["mods"]["No music, quieter guns"], false);
    picks["mods"]["No music, quieter guns"] = true.into();
    assert!(engine.install(&picks, &mut |_| {}).unwrap().ok);

    // the same pack, but for the name of that mod
    let renamed = pc.root.join("renamed pack");
    copy(&pack_dir(), &renamed);
    let manifest = renamed.join("manifest.json");
    let text = std::fs::read_to_string(&manifest).unwrap();
    let (old, new) = (
        r#""name": "No music, quieter guns""#,
        r#""name": "Silent music", "was": "No music, quieter guns""#,
    );
    assert_eq!(text.matches(old).count(), 1);
    put(&manifest, text.replace(old, new));

    let engine = Engine::new(Start {
        pack: Some(renamed),
        ..pc.start()
    });
    let setup = engine.setup().unwrap().unwrap();
    let choices = setup.choices.as_ref().unwrap().for_engine();
    assert_eq!(choices["mods"]["Silent music"], true);
    assert!(setup.whats_new.iter().all(|n| n.name != "Silent music"));
}

fn copy(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap().flatten() {
        let into = to.join(entry.file_name());
        if entry.path().is_dir() {
            copy(&entry.path(), &into);
        } else {
            std::fs::copy(entry.path(), into).unwrap();
        }
    }
}
