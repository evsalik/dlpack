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

/// What the window says the snow stands at, in an app that has just started.
fn snow_shown(pc: &Pc) -> serde_json::Value {
    pc.with_pack()
        .setup()
        .unwrap()
        .unwrap()
        .choices
        .unwrap()
        .for_engine()["snow"]
        .clone()
}

/// An install with these picks changed, and everything else as the window has it.
fn install_with(pc: &Pc, set: &[(&str, &str)]) {
    let mut picks = pc
        .with_pack()
        .setup()
        .unwrap()
        .unwrap()
        .choices
        .unwrap()
        .for_engine();
    for (key, value) in set {
        picks[*key] = json!(value);
    }
    let reply = pc.with_pack().install(&picks, &mut |_| {}).unwrap();
    assert!(reply.ok, "{}", reply.why);
}

fn undo(pc: &Pc) {
    let reply = pc.with_pack().undo(&mut |_| {}).unwrap();
    assert!(reply.ok, "{}", reply.why);
}

#[test]
fn the_snow_pick_outlasts_an_install_without_the_low_detail_map() {
    need_pack!();
    let _turn = crate::pc::turn();
    let pc = Pc::new("snow pick");
    for snow in ["off", "falling", "ground"] {
        install_with(&pc, &[("low", "on"), ("snow", snow)]);
        install_with(&pc, &[("low", "off")]);
        assert_eq!(
            snow_shown(&pc),
            json!(snow),
            "{snow}: after an install without the map"
        );
        // and through another one that leaves it out
        install_with(&pc, &[]);
        assert_eq!(snow_shown(&pc), json!(snow), "{snow}: after the next one");
        install_with(&pc, &[("low", "on")]);
        assert_eq!(snow_shown(&pc), json!(snow), "{snow}: with the map back");
    }
}

#[test]
fn with_the_low_detail_map_in_the_game_its_file_says_what_the_snow_is() {
    need_pack!();
    let _turn = crate::pc::turn();
    let pc = Pc::new("snow file");
    let map = pc.root.join("game/game/citadel/addons/pak04_dir.vpk");
    install_with(&pc, &[("low", "on"), ("snow", "off")]);
    let without_snow = std::fs::read(&map).unwrap();
    install_with(&pc, &[("snow", "falling")]);
    // the file is no longer what was noted: the window goes by the file
    std::fs::write(&map, without_snow).unwrap();
    assert_eq!(snow_shown(&pc), json!("off"));
}

#[test]
fn undo_takes_the_noted_snow_pick_back_too() {
    need_pack!();
    let _turn = crate::pc::turn();
    let pc = Pc::new("snow undo");
    install_with(&pc, &[("low", "on"), ("snow", "off")]);
    install_with(&pc, &[("snow", "falling")]);
    undo(&pc);
    assert_eq!(snow_shown(&pc), json!("off"), "with the map in the game");

    // back to a state without the map: what was noted then, not what was picked since
    install_with(&pc, &[("low", "off")]);
    install_with(&pc, &[("low", "on"), ("snow", "falling")]);
    undo(&pc);
    assert_eq!(snow_shown(&pc), json!("off"), "without the map");
}

#[test]
fn after_remove_everything_no_snow_pick_is_left() {
    need_pack!();
    let _turn = crate::pc::turn();
    let pc = Pc::new("snow removed");
    install_with(&pc, &[("low", "on"), ("snow", "off")]);
    install_with(&pc, &[("low", "off")]);
    let reply = pc.with_pack().remove(true, &mut |_| {}).unwrap();
    assert!(reply.ok, "{}", reply.why);
    install_with(&pc, &[("low", "off")]);
    assert_eq!(snow_shown(&pc), json!("ground"));
}
