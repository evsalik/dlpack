//! The first start: the introduction below the heading and its switch "Start clean".

use dlpack_model::action::Effect;
use dlpack_model::flow::text::plain;
use dlpack_model::flow::{Act, Block, Fetch, Link, Reply, Timer};
use dlpack_model::{Action, Model, Panel, Picks, Setup, State};
use serde_json::{Value, json};

fn act(model: &mut Model, act: Act) -> Vec<Effect> {
    model.apply(Action::Flow(act))
}

/// The engine's own answer for a PC the pack was never on. `clean`: with the switch, standing that way at the start,
/// and `own`: with a mod of the player's own.
fn answer(clean: Option<bool>, own: bool, pack: &str) -> Value {
    let mut s: Value = serde_json::from_str(include_str!("setups/first-4k.json")).unwrap();
    s["pack"] = json!(pack);
    if own {
        s["skins"] = json!([{"name": "Abrams skin", "file": "pak60_dir.vpk", "note": ""}]);
        s["choices"]["skins"] = json!({"Abrams skin": true});
    }
    let Some(on) = clean else { return s };
    // switched off, the player's own draw distance is theirs still
    let mut off = s.clone();
    off["choices"]["clean"] = json!("off");
    off["choices"]["farz"] = json!("keep");
    off["yours"] = json!({"farz": "9000"});
    let mut with = s;
    with["choices"]["clean"] = json!("on");
    let (mut start, other) = if on { (with, off) } else { (off, with) };
    start["clean"] = json!({"on": on, "other": other});
    start
}

fn setup(v: Value) -> Box<Setup> {
    Box::new(serde_json::from_value(v).unwrap())
}

fn loaded(v: Value, picks: Option<Picks>) -> Model {
    let mut m = Model::new();
    m.apply(Action::Load {
        setup: setup(v),
        picks: picks.map(Box::new),
    });
    m
}

fn switch(m: &Model) -> Option<(String, String, bool)> {
    m.view().intro?.clean.map(|c| (c.name, c.text, c.on))
}

fn line(m: &Model) -> String {
    plain(&m.view().main.sub)
}

#[test]
fn the_words_with_the_recommended_setup_picked() {
    let m = loaded(answer(None, false, "6.7.1"), None);
    let intro = m.view().intro.unwrap();
    assert_eq!(intro.title, "More FPS and clearer fights in Deadlock");
    assert_eq!(
        intro.what,
        "This pack puts tested mods and settings into your game. The recommended setup is already picked."
    );
    let names: Vec<&str> = intro.parts.iter().map(|p| p.0.as_str()).collect();
    assert_eq!(names, ["Faster", "Clearer", "Fixed", "Plainer"]);
    assert_eq!(
        intro.how.as_deref(),
        Some(
            "Press Install to use the recommended values, or go through the tabs above and change what you like first."
        )
    );
    assert_eq!(intro.clean, None);
    assert_eq!(
        intro.safe,
        "Resolution and keybinds stay, your other graphics settings are replaced. All of it is backed up first: to go back, press Deadlock Pack at the top."
    );
}

#[test]
fn own_mods_stay_is_said_only_while_every_one_is_on() {
    let mut m = loaded(answer(Some(false), true, "6.7.1"), None);
    let safe = |m: &Model| m.view().intro.unwrap().safe;
    assert!(safe(&m).starts_with("Your own mods stay. Resolution and keybinds stay"));
    m.apply(Action::Skin("Abrams skin".into()));
    assert!(
        safe(&m).starts_with("Resolution and keybinds stay"),
        "{}",
        safe(&m)
    );
    m.apply(Action::Skin("Abrams skin".into()));
    assert!(safe(&m).starts_with("Your own mods stay. "));
}

#[test]
fn it_makes_way_for_a_panel_and_comes_back() {
    let mut m = loaded(answer(Some(true), false, "6.7.1"), None);
    assert!(m.view().intro.is_some());
    act(&mut m, Act::Escape);
    assert!(m.view().intro.is_some(), "it is no panel the player opened");
    for panel in [Panel::Graphics, Panel::Full] {
        m.apply(Action::Toggle(panel));
        assert_eq!(m.view().intro, None, "{panel:?}");
        m.apply(Action::Toggle(panel));
        assert!(m.view().intro.is_some(), "{panel:?}");
    }
    act(&mut m, Act::Go);
    assert_eq!((m.flow.state, m.view().intro), (State::Installing, None));
}

#[test]
fn never_where_the_pack_was_before() {
    let mut v = answer(None, false, "6.7.1");
    v["choices"]["fresh"] = json!(false);
    assert_eq!(loaded(v, None).view().intro, None);
    assert_eq!(loaded(json!({"found": false}), None).view().intro, None);
}

#[test]
fn while_the_mods_are_fetched_there_is_nothing_to_pick_yet() {
    let mut m = Model::new();
    act(&mut m, Act::Empty);
    let intro = m.view().intro.unwrap();
    assert_eq!((intro.how, intro.clean), (None, None));
    let event = Fetch {
        state: "offline".into(),
        ..Fetch::default()
    };
    act(&mut m, Act::Fetched { event, setup: None });
    assert_eq!((m.flow.state, m.view().intro), (State::Nonet, None));
}

#[test]
fn the_switch_by_whether_there_are_own_mods() {
    let (name, text, on) = switch(&loaded(answer(Some(true), false, "6.7.1"), None)).unwrap();
    assert_eq!((name.as_str(), on), ("Start clean (recommended)", true));
    assert_eq!(
        text,
        "Takes out settings files and commands from guides or other packs. Your in-game keybinds and resolution stay."
    );
    let mut m = loaded(answer(Some(false), true, "6.7.1"), None);
    let (name, text, on) = switch(&m).unwrap();
    assert_eq!((name.as_str(), on), ("Start clean", false));
    assert!(text.ends_with("Your mods, resolution and in-game keybinds stay."));
    // their own distance is picked, so the words say so
    let intro = m.view().intro.unwrap();
    assert!(intro.what.ends_with("Some values are still your own."));
    assert!(
        intro
            .how
            .unwrap()
            .starts_with("Press Install to use what is picked now")
    );
    // and the words of the switch stay when it is moved
    act(&mut m, Act::Link(Link::Clean));
    assert_eq!(switch(&m).unwrap(), (name, text, true));
}

/// A mod of the player's own that the pack has too is in no list, and still theirs.
#[test]
fn a_switch_that_starts_off_says_that_their_mods_stay() {
    let (name, text, on) = switch(&loaded(answer(Some(false), false, "6.7.1"), None)).unwrap();
    assert_eq!((name.as_str(), on), ("Start clean", false));
    assert!(text.ends_with("Your mods, resolution and in-game keybinds stay."));
}

#[test]
fn a_flip_keeps_what_was_picked_and_moves_the_count() {
    let mut m = loaded(answer(Some(true), false, "6.7.1"), None);
    let start = m.s.clone();
    assert!(line(&m).ends_with("recommended settings"), "{}", line(&m));
    act(&mut m, Act::Link(Link::Clean));
    assert_eq!((m.s.word("clean"), m.s.word("farz")), ("off", "keep"));
    assert_eq!(line(&m), "1 change from recommended");
    act(&mut m, Act::Link(Link::Clean));
    assert_eq!(m.s, start);
    m.apply(Action::Mod("HUD++".into()));
    act(&mut m, Act::Link(Link::Clean));
    assert!(!m.s.has("HUD++"));
    assert_eq!(line(&m), "2 changes from recommended");
}

#[test]
fn the_switch_is_kept_for_the_next_start_and_over_a_restart() {
    let mut m = loaded(answer(Some(true), false, "6.7.1"), None);
    assert_eq!(m.unsaved(), None);
    act(&mut m, Act::Link(Link::Clean));
    assert_eq!(m.unsaved(), Some(json!({"clean": "off"})));
    // the next start
    let mut v = answer(Some(true), false, "6.7.1");
    v["lastPicks"] = json!({"clean": "off"});
    let next = loaded(v, None);
    assert_eq!((next.s.word("clean"), next.s.word("farz")), ("off", "keep"));
    assert_eq!(next.unsaved(), Some(json!({"clean": "off"})));
    // a restart into a new version of the app
    let again = loaded(answer(Some(true), false, "6.7.1"), Some(m.s.clone()));
    assert_eq!((again.s.word("clean"), again.s.word("farz")), ("off", "keep"));
    // where there is no switch any more, nothing is said of it
    let without = loaded(answer(None, false, "6.7.1"), Some(m.s.clone()));
    assert_eq!(without.s.get("clean"), None);
    assert!(without.unsaved().is_none_or(|u| u.get("clean").is_none()));
    // "Drop them" puts it back where it starts
    let mut next = next;
    act(&mut next, Act::Link(Link::Forget));
    assert_eq!((next.s.word("clean"), next.unsaved()), ("on", None));
}

#[test]
fn a_new_pack_finds_the_switch_where_it_was_put() {
    let mut m = loaded(answer(Some(true), false, "6.7.1"), None);
    act(&mut m, Act::Link(Link::Clean));
    m.apply(Action::Mod("Kill sounds".into()));
    let update = dlpack_model::flow::Update {
        state: "pack".into(),
        ..Default::default()
    };
    let setup = Some(setup(answer(Some(true), false, "6.7.2")));
    act(&mut m, Act::Update { update, setup });
    assert_eq!((m.s.word("clean"), m.s.word("farz")), ("off", "keep"));
    assert!(m.s.has("Kill sounds"));
    assert!(!switch(&m).unwrap().2);
}

#[test]
fn use_everything_recommended_leaves_the_switch() {
    let mut m = loaded(answer(Some(false), true, "6.7.1"), None);
    act(&mut m, Act::Link(Link::Reset));
    assert_eq!((m.s.word("clean"), m.s.word("farz")), ("off", "6000"));
}

fn said(m: &Model, name: &str) -> Option<String> {
    let blocks = m.view().main.panel?.blocks;
    blocks.iter().find_map(|b| match b {
        Block::Say(s) if s.name == name => Some(plain(&s.body)),
        _ => None,
    })
}

#[test]
fn full_list_says_what_becomes_of_the_old_config() {
    let mut m = loaded(answer(Some(true), false, "6.7.1"), None);
    m.apply(Action::Toggle(Panel::Full));
    assert_eq!(said(&m, "Old config").as_deref(), Some("Goes to the backup"));
    m.apply(Action::Toggle(Panel::Full));
    act(&mut m, Act::Link(Link::Clean));
    m.apply(Action::Toggle(Panel::Full));
    assert_eq!(
        said(&m, "Old config").as_deref(),
        Some("Your own commands and values stay")
    );
    let mut without = loaded(answer(None, false, "6.7.1"), None);
    without.apply(Action::Toggle(Panel::Full));
    assert_eq!(said(&without, "Old config"), None);
}

#[test]
fn the_finished_screen_says_that_the_old_config_went() {
    for (clean, expected) in [(true, true), (false, false)] {
        let mut m = loaded(answer(Some(clean), false, "6.7.1"), None);
        act(&mut m, Act::Go);
        let run = m.flow.run;
        let fx = act(&mut m, Act::GameClosed { run, closed: true });
        let sent = fx.iter().find_map(|e| match e {
            Effect::Install { picks, .. } => Some(picks.for_engine()["clean"].clone()),
            _ => None,
        });
        assert_eq!(sent, Some(json!(if clean { "on" } else { "off" })));
        let reply = Box::new(Reply {
            ok: true,
            ..Reply::default()
        });
        act(
            &mut m,
            Act::Installed {
                run,
                reply,
                setup: None,
            },
        );
        act(&mut m, Act::Timer(Timer::Full(run)));
        assert_eq!(m.flow.state, State::Done);
        assert_eq!(m.s.get("clean"), None);
        let facts = format!("{:?}", m.view().main.panel.unwrap().blocks);
        assert_eq!(facts.contains("Old config taken out"), expected, "{facts}");
    }
}

#[test]
fn the_question_before_removing_names_the_old_file_that_comes_back() {
    for back in [true, false] {
        let mut v = answer(None, false, "6.7.1");
        v["choices"]["fresh"] = json!(false);
        v["packInGame"] = json!("6.7.1");
        let mut m = loaded(v, None);
        act(&mut m, Act::Link(Link::About));
        let going: dlpack_model::flow::GoingBack = serde_json::from_value(json!({
            "remove": {"mods": 3, "size": 10, "autoexecBack": back},
            "backups": {},
        }))
        .unwrap();
        let look = m.flow.back.looks;
        act(
            &mut m,
            Act::Back {
                look,
                back: Some(Box::new(going)),
            },
        );
        act(&mut m, Act::Link(Link::Out));
        assert_eq!(m.flow.state, State::Ask);
        let stays = said(&m, "Stays").unwrap();
        let comes = said(&m, "Comes back");
        if back {
            assert_eq!(stays, "Your keybinds");
            assert_eq!(comes.as_deref(), Some("Your autoexec.cfg from before the pack"));
        } else {
            assert_eq!(stays, "Your keybinds and your own lines in autoexec.cfg");
            assert_eq!(comes, None);
        }
    }
}
