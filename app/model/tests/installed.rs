//! The game holds what is picked: right after an install Install rests until something changes, and found like
//! that it is offered again, quietly.

use dlpack_model::action::Effect;
use dlpack_model::flow::{Act, Folder, Link, Reply, Update};
use dlpack_model::{Action, Model, Panel, Setup, State, Val};

fn act(model: &mut Model, act: Act) -> Vec<Effect> {
    model.apply(Action::Flow(act))
}

fn setup(change: impl Fn(&mut serde_json::Value)) -> Box<Setup> {
    let mut s: serde_json::Value = serde_json::from_str(include_str!("setups/installed-1080.json")).unwrap();
    s["choices"]["own"] = serde_json::json!({ "fps": false });
    change(&mut s);
    Box::new(serde_json::from_value(s).unwrap())
}

fn with(change: impl Fn(&mut serde_json::Value)) -> Model {
    let mut m = Model::new();
    m.apply(Action::Load {
        setup: setup(change),
        picks: None,
    });
    m
}

fn open() -> Model {
    with(|_| {})
}

/// Install, the finished screen, "Change something".
fn installed() -> Model {
    install(open())
}

fn install(mut m: Model) -> Model {
    act(&mut m, Act::Go);
    let run = m.flow.run;
    act(&mut m, Act::GameClosed { run, closed: true });
    let reply = Box::new(Reply {
        ok: true,
        ..Reply::default()
    });
    let mut fx = act(
        &mut m,
        Act::Installed {
            run,
            reply,
            setup: None,
        },
    );
    while let Some(effect) = fx.pop() {
        if let Effect::After { act: later, .. } = effect {
            fx.extend(act(&mut m, *later));
        }
    }
    assert_eq!(m.flow.state, State::Done);
    act(&mut m, Act::Link(Link::Again));
    assert_eq!(m.flow.state, State::Ready);
    m
}

/// The label, whether it is greyed out, whether it takes a press.
fn button(model: &Model) -> (String, bool, bool) {
    let b = model.view().main.button;
    (b.label, b.spent, !b.inert)
}

fn there() -> (String, bool, bool) {
    ("Install".into(), false, true)
}

fn greyed() -> (String, bool, bool) {
    ("Install".into(), true, false)
}

#[test]
fn an_install_keeps_the_time_of_the_last_check() {
    let mut m = open();
    let update = Update {
        state: "pack".into(),
        at: "14:05".into(),
        ..Update::default()
    };
    act(&mut m, Act::Update { update, setup: None });
    let mut m = install(m);
    m.apply(Action::Toggle(Panel::About));
    let said = format!("{:?}", m.view());
    assert!(said.contains("checked at 14:05."), "{said}");
}

#[test]
fn install_rests_until_something_changes() {
    let mut m = installed();
    assert_eq!(button(&m), greyed());
    assert!(
        act(&mut m, Act::Go).is_empty(),
        "no second install by the keyboard either"
    );
    assert_eq!(m.flow.state, State::Ready);
    m.apply(Action::Mod("HUD++".into()));
    assert_eq!(button(&m), there());
    m.apply(Action::Mod("HUD++".into()));
    assert_eq!(button(&m), greyed(), "changed back");
}

#[test]
fn every_kind_of_pick_wakes_it() {
    for change in [
        Action::Pick {
            id: "light".into(),
            value: Val::text("game"),
        },
        Action::Flip("low".into()),
        Action::Fov(2.9),
        Action::Own("fps".into()),
    ] {
        let mut m = installed();
        m.apply(change.clone());
        assert_eq!(button(&m), there(), "{change:?}");
    }
}

/// Grey, and to be pressed all the same.
fn again() -> (String, bool, bool) {
    ("Install again".into(), false, true)
}

fn quiet(model: &Model) -> bool {
    model.view().main.button.again
}

/// Opened on a game that holds all that is picked, there is nothing to do: the button is quiet and still works.
#[test]
fn opened_anew_it_offers_to_install_again() {
    let mut m = open();
    assert_eq!(button(&m), again());
    assert!(quiet(&m));
    assert!(!act(&mut m, Act::Go).is_empty(), "a repair stays possible");
    assert_eq!(m.flow.state, State::Installing);

    let mut m = installed();
    m.apply(Action::Load {
        setup: setup(|_| {}),
        picks: None,
    });
    assert_eq!(button(&m), again());
}

#[test]
fn the_first_change_brings_install_back() {
    let mut m = open();
    m.apply(Action::Mod("HUD++".into()));
    assert_eq!(button(&m), there());
    assert!(!quiet(&m));
    m.apply(Action::Mod("HUD++".into()));
    assert_eq!(button(&m), again(), "changed back");
}

/// What Install would bring keeps it in the accent: nothing in the game, the pack switched off, a newer pack, the picks
/// of last time.
#[test]
fn with_something_to_do_it_says_install() {
    for (what, m) in [
        ("first install", with(|s| s["choices"]["fresh"] = true.into())),
        (
            "switched off",
            with(|s| s["choices"]["dropped"] = "gameinfo".into()),
        ),
        ("newer pack", with(|s| s["newer"] = true.into())),
        (
            "last picks",
            with(|s| s["lastPicks"] = serde_json::json!({ "fov": 2.9 })),
        ),
    ] {
        assert_eq!(button(&m), there(), "{what}");
        assert!(!quiet(&m), "{what}");
    }
}

/// Undo, "Remove everything" and another game folder leave a game that the last install is not in.
#[test]
fn a_game_that_changed_since_can_be_installed_into() {
    let undo = serde_json::json!({
        "undo": {"what": "install", "when": "2026-12-24_03-12-05", "pack": "6.6.1", "to": "6.6.0",
                 "first": false, "changed": [], "stays": [], "blocked": ""},
        "remove": null,
        "backups": {"count": 1, "bytes": 1, "dir": "B:\\Games\\DeadlockPack\\backup", "old": null}
    });
    let mut m = installed();
    m.apply(Action::Toggle(Panel::About));
    act(&mut m, Act::Link(Link::Back));
    let look = m.flow.back.looks;
    let back = serde_json::from_value(undo).unwrap();
    act(&mut m, Act::Back { look, back });
    act(&mut m, Act::Go);
    let run = m.flow.run;
    act(&mut m, Act::GameClosed { run, closed: true });
    let reply = Box::new(Reply {
        ok: true,
        ..Reply::default()
    });
    act(
        &mut m,
        Act::WentBack {
            run,
            reply,
            setup: Some(setup(|_| {})),
        },
    );
    assert_eq!(m.flow.state, State::Went);
    act(&mut m, Act::Link(Link::Again));
    assert_eq!(button(&m), again(), "after an undo");

    let mut m = installed();
    let other = setup(|s| s["path"] = "B:\\Games\\Other".into());
    act(&mut m, Act::Folder(Folder::Read(other)));
    assert_eq!(button(&m), again(), "another folder");
}

/// The finished screen, reached at this time.
fn finished_at(m: &mut Model, at: u64) {
    act(m, Act::Clock(at));
    act(m, Act::Go);
    let run = m.flow.run;
    act(m, Act::GameClosed { run, closed: true });
    let reply = Box::new(Reply {
        ok: true,
        ..Reply::default()
    });
    let mut fx = act(
        m,
        Act::Installed {
            run,
            reply,
            setup: None,
        },
    );
    while let Some(effect) = fx.pop() {
        if let Effect::After { act: later, .. } = effect {
            fx.extend(act(m, *later));
        }
    }
    assert_eq!(m.flow.state, State::Done);
}

fn press_at(m: &mut Model, at: u64) -> Vec<Effect> {
    act(m, Act::Clock(at));
    act(m, Act::Go)
}

/// "Close" comes where "Install" was: whoever is still clicking on "Install" must not close the app with it.
#[test]
fn clicking_on_and_on_at_install_never_closes_the_app() {
    let mut m = open();
    finished_at(&mut m, 10_000);
    for n in 0..20 {
        assert!(press_at(&mut m, 10_100 + n * 400).is_empty(), "click {n}");
    }
    assert_eq!(m.flow.state, State::Done);
    // the clicking stops, and a second later "Close" is meant
    assert_eq!(press_at(&mut m, 10_100 + 19 * 400 + 1000), [Effect::Close]);
}

#[test]
fn close_takes_a_press_a_second_after_it_appears() {
    let mut m = open();
    finished_at(&mut m, 10_000);
    assert_eq!(press_at(&mut m, 11_000), [Effect::Close]);
}

/// The same "Close" comes after an undo and after "Remove everything", where "Undo" or "Remove" was.
#[test]
fn clicking_on_and_on_at_undo_or_remove_never_closes_the_app() {
    let undo = serde_json::json!({
        "what": "install", "when": "2026-12-24_03-12-05", "pack": "6.6.1", "to": "6.6.0",
        "first": false, "changed": [], "stays": [], "blocked": ""
    });
    let remove = serde_json::json!({
        "restores": "your own settings", "own": 0, "files": 1, "pack": "6.6.1"
    });
    for link in [Link::Back, Link::Out] {
        let back = serde_json::json!({
            "undo": undo,
            "remove": remove,
            "backups": {"count": 1, "bytes": 1, "dir": "B:\\Games\\DeadlockPack\\backup", "old": null}
        });
        let mut m = installed();
        m.apply(Action::Toggle(Panel::About));
        act(&mut m, Act::Link(link));
        let look = m.flow.back.looks;
        let back = serde_json::from_value(back).unwrap();
        act(&mut m, Act::Back { look, back });
        assert_eq!(m.flow.state, State::Ask, "{link:?}");
        assert!(press_at(&mut m, 10_000).iter().all(|e| *e != Effect::Close));
        let run = m.flow.run;
        act(&mut m, Act::GameClosed { run, closed: true });
        let reply = Box::new(Reply {
            ok: true,
            ..Reply::default()
        });
        act(
            &mut m,
            Act::WentBack {
                run,
                reply,
                setup: Some(setup(|_| {})),
            },
        );
        assert_eq!(m.flow.state, State::Went, "{link:?}");
        for n in 0..20 {
            assert!(
                press_at(&mut m, 10_100 + n * 400).is_empty(),
                "{link:?}, click {n}"
            );
        }
        assert_eq!(press_at(&mut m, 10_100 + 19 * 400 + 1000), [Effect::Close]);
    }
}
