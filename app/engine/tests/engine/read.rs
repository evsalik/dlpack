use crate::common::{self, need_pack};
use crate::pc::{Pc, pack_dir, put};
use dlpack_engine::{Engine, Start, VERSION};
use dlpack_shell::Mods;
use dlpack_shell::back;
use serde_json::{Value, to_value};

#[test]
fn about_says_the_version_and_its_news() {
    let pc = Pc::new("about");
    let about = Engine::new(pc.start()).about();
    assert_eq!(about.version, VERSION);
    // the entry of this version is on top, with its lines
    assert_eq!(about.app_news[0].0, VERSION);
    assert!(!about.app_news[0].1.is_empty());
    assert!(about.updated_from.is_empty() && about.picks.is_none());
}

#[test]
fn the_news_of_an_update_is_told_until_it_was_seen() {
    let pc = Pc::new("seen");
    pc.store().seen("1.0.0");
    let engine = Engine::new(pc.start());
    assert_eq!(engine.about().updated_from, "1.0.0");
    engine.seen();
    assert_eq!(engine.about().updated_from, "");
}

#[test]
fn the_picks_of_before_a_restart_go_to_the_new_version_once() {
    let pc = Pc::new("picks");
    let file = pc.root.join("picks.json");
    // as the page of 1.3 wrote it
    let picks = r#"{"fresh":false,"now":"","hz":0,"mods":{"HUD++":true},"light":"sol","fov":2.3}"#;
    let restarted = || Start {
        drawn: Some(pc.root.join("up-1")),
        ..pc.start()
    };
    put(&file, picks);
    let engine = Engine::new(restarted());
    let given = engine.about().picks.unwrap();
    assert!(given.has("HUD++") && given.is("light", "sol") && given.fov() == 2.3);
    assert!(engine.about().picks.is_none() && !file.exists());

    // a start that was no restart: they are old, and go
    put(&file, picks);
    assert!(Engine::new(pc.start()).about().picks.is_none());
    assert!(!file.exists());
}

/// Without what stands for "nothing", which one side may leave out.
fn told(mut json: Value) -> Value {
    if let Some(map) = json.as_object_mut() {
        map.retain(|_, v| !v.is_null() && v != "");
        map.values_mut().for_each(|v| *v = told(v.take()));
    }
    json
}

#[test]
fn a_pc_without_mods_has_nothing_to_read() {
    let pc = Pc::new("nothing");
    let engine = Engine::new(pc.start());
    // a development build also takes a pack folder beside the program, and there is none here
    assert!(engine.setup().unwrap().is_none());
    assert!(engine.going_back().unwrap().is_none());
}

#[test]
fn the_setup_says_all_that_the_page_was_told() {
    need_pack!();
    let pc = Pc::new("setup");
    let start = pc.start();
    let mods = Mods::new(start.options, Some(pack_dir()));
    let page = mods.with(|s| s.setup(VERSION)).unwrap().unwrap();
    let ours = pc.with_pack().setup().unwrap().unwrap();
    assert!(ours.found && ours.practice && !ours.mods.is_empty() && ours.choices.is_some());
    assert_eq!(told(to_value(&ours).unwrap()), told(to_value(&page).unwrap()));

    let page = mods.with(back::going_back).unwrap().unwrap();
    let ours = pc.with_pack().going_back().unwrap().unwrap();
    assert_eq!(told(to_value(&ours).unwrap()), told(to_value(&page).unwrap()));
}

#[test]
fn a_pack_that_cannot_be_read_is_said_in_plain_words() {
    let pc = Pc::new("unread");
    let engine = Engine::new(Start {
        pack: Some(pc.root.join("no pack here")),
        ..pc.start()
    });
    let why = engine.setup().unwrap_err();
    assert!(!why.is_empty() && !why.contains("os error"), "{why}");
}

#[test]
fn the_details_hold_what_the_window_said() {
    need_pack!();
    let text = Pc::new("details")
        .with_pack()
        .details("Nothing was changed.")
        .unwrap();
    assert!(
        text.contains(VERSION) && text.contains("Nothing was changed."),
        "{text}"
    );
}
