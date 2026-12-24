use crate::pc::{Pc, put};
use dlpack_engine::{Engine, Start, VERSION};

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
