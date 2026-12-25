use crate::common::{self, need_pack};
use crate::pc::Pc;
use dlpack_engine::Engine;
use dlpack_model::action::Place;
use serde_json::json;

#[test]
fn kept_picks_are_there_at_the_next_start_until_they_are_dropped() {
    need_pack!();
    let pc = Pc::new("kept");
    let last = || pc.with_pack().setup().unwrap().unwrap().last_picks;
    assert_eq!(last(), None);
    let picks = json!({"light": "sol", "files": {}});
    pc.with_pack().keep_picks(Some(&picks)).unwrap();
    assert_eq!(last(), Some(picks));
    pc.with_pack().keep_picks(None).unwrap();
    assert_eq!(last(), None);
}

#[test]
fn a_practice_run_keeps_its_folder() {
    need_pack!();
    let pc = Pc::new("folder");
    let engine = pc.with_pack();
    assert_eq!(engine.game().unwrap().unwrap().unwrap(), pc.root.join("game"));
    let why = engine.choose_folder(&pc.root).unwrap_err();
    assert_eq!(why, "This is a practice run.");
}

#[test]
fn no_folder_is_picked_before_there_are_mods() {
    let pc = Pc::new("no folder");
    assert!(Engine::new(pc.start()).game().unwrap().is_none());
}

#[test]
fn the_start_menu_entry_is_made_and_taken_out() {
    let pc = Pc::new("menu");
    let engine = Engine::new(pc.start()).with_menu(pc.menu());
    let is = |state: &str| Ok(Some(state.to_string()));
    assert_eq!(engine.start_menu(), is("out"));
    assert_eq!(engine.set_start_menu(true), is("in"));
    assert!(pc.menu_entry().is_file());
    assert_eq!(engine.start_menu(), is("in"));
    assert_eq!(engine.set_start_menu(false), is("out"));
    assert!(!pc.menu_entry().exists());
}

#[test]
fn a_practice_run_has_no_say_in_the_start_menu() {
    let pc = Pc::new("no menu");
    let engine = Engine::new(pc.start());
    assert_eq!(engine.start_menu(), Ok(None));
    assert_eq!(engine.set_start_menu(true), Ok(None));
}

#[test]
fn the_backup_folder_and_the_log_in_it() {
    need_pack!();
    let pc = Pc::new("places");
    let engine = pc.with_pack();
    let backup = pc.root.join("backup");
    assert_eq!(engine.place(Place::Log), Ok(Some(backup.join("install-log.txt"))));
    assert_eq!(engine.place(Place::Backup), Ok(Some(backup)));
}
