//! What no run of the page can show: what host.js says by itself, answers that come too late, and where the window
//! says something better than the page did.

use dlpack_model::action::Effect;
use dlpack_model::flow::{Act, Copied, Fetch, Link, Piece, Reply, Timer};
use dlpack_model::{Action, Model, Panel, Picks, Setup, State};

fn act(model: &mut Model, act: Act) -> Vec<Effect> {
    model.apply(Action::Flow(act))
}

fn pc() -> Box<Setup> {
    Box::new(Setup {
        found: true,
        pack: "6.6.1".into(),
        pack_in_game: "6.6.1".into(),
        choices: Some(Picks::default()),
        ..Setup::default()
    })
}

/// The page never starts then, host.js writes these words itself.
#[test]
fn nothing_can_be_read() {
    let mut m = Model::new();
    act(&mut m, Act::Unreadable("TypeError: no\n setup".into()));
    let main = m.view().main;
    assert_eq!(main.heading, "The pack could not be read");
    let link = Piece::link(Link::Details, "Copy details");
    assert_eq!(main.sub, [Piece::text("TypeError: no setup "), link]);
    assert!(main.button.hidden && !main.tabs && main.total.is_empty());
    // nothing but the details can be had
    assert!(act(&mut m, Act::Go).is_empty() && m.apply(Action::Toggle(Panel::Map)).is_empty());
    assert_eq!(m.view().main.panel, None);
    let said = "The pack could not be read. TypeError: no setup".to_string();
    let what = Copied::Details;
    let details = Effect::Details { what, said };
    assert_eq!(act(&mut m, Act::Link(Link::Details)), [details]);
}

#[test]
fn a_mod_is_coming_only_while_the_rows_are_there_and_something_comes() {
    let news = |state: &str| Fetch {
        state: state.into(),
        pending: vec!["HUD++".into()],
        ..Fetch::default()
    };
    let mut m = Model::new();
    act(&mut m, Act::Empty);
    let fetched = |m: &mut Model, state: &str, setup| {
        let event = news(state);
        act(m, Act::Fetched { event, setup });
    };
    fetched(&mut m, "getting", None);
    assert!(!m.coming("HUD++"));
    fetched(&mut m, "view", Some(pc()));
    assert!(m.coming("HUD++") && !m.coming("Flat HP bars"));
    fetched(&mut m, "offline", None);
    assert!(!m.coming("HUD++"));
    fetched(&mut m, "ready", Some(pc()));
    assert!(!m.coming("HUD++") && m.first().is_none());
}

/// Answers of an install that was called off or is over change nothing.
#[test]
fn late_answers_are_dropped() {
    let mut m = Model::new();
    m.apply(Action::Load {
        setup: pc(),
        picks: None,
    });
    act(&mut m, Act::Clock(5000));
    act(&mut m, Act::Go);
    let run = m.flow.run;
    act(&mut m, Act::GameRuns { run });
    let fx = act(&mut m, Act::Link(Link::Hold));
    assert!(fx.contains(&Effect::StopWaiting { run }));
    let before = m.clone();
    act(&mut m, Act::GameRuns { run });
    act(&mut m, Act::GameClosed { run, closed: true });
    let reply = Box::new(Reply::threw("late"));
    let setup = None;
    act(&mut m, Act::Installed { run, reply, setup });
    assert_eq!(m, before);
    assert_eq!(m.flow.state, State::Ready);
}

/// A pack that comes in while the engine is at an undo is taken into use 900 ms after the undo ended, whatever
/// became of it; one that comes at any other time at once.
#[test]
fn a_pack_waits_for_the_engine() {
    let news = || dlpack_model::flow::Update {
        state: "pack".into(),
        ..Default::default()
    };
    let take = Effect::UsePack(Box::new(news()));
    let mut m = Model::new();
    assert_eq!(act(&mut m, Act::PackCame(news())), std::slice::from_ref(&take));
    // the engine is busy from the moment it is asked
    m.flow.taking.busy = true;
    assert!(act(&mut m, Act::PackCame(news())).is_empty());
    let run = m.flow.run + 7;
    let reply = Box::new(Reply::threw("no"));
    let setup = None;
    let fx = act(&mut m, Act::WentBack { run, reply, setup });
    let later = Effect::After {
        ms: 900,
        act: Box::new(Act::PackCame(news())),
    };
    assert_eq!(fx, [later]);
    assert_eq!(act(&mut m, Act::PackCame(news())), [take]);
}

/// The picks of an install as the engine reads them, on a PC with this mip bias in the game.
fn installs(textures: serde_json::Value) -> serde_json::Value {
    let text = include_str!("setups/installed-1080.json");
    let mut setup: serde_json::Value = serde_json::from_str(text).expect("a setup");
    setup["choices"]["textures"] = textures;
    let setup = serde_json::from_value(setup).expect("a setup");
    let mut m = Model::new();
    m.apply(Action::Load { setup, picks: None });
    act(&mut m, Act::Clock(5000));
    act(&mut m, Act::Go);
    let run = m.flow.run;
    let closed = Act::GameClosed { run, closed: true };
    let sent = act(&mut m, closed).into_iter().find_map(|fx| match fx {
        Effect::Install { picks, .. } => Some(picks),
        _ => None,
    });
    serde_json::to_value(sent.expect("an install")).expect("picks")
}

/// The engine takes the mip bias and the voice volume as whole numbers, and a number written "4.0" for none.
#[test]
fn an_install_writes_whole_numbers_as_the_engine_reads_them() {
    let sent = installs(4.into());
    assert_eq!(sent["textures"].as_u64(), Some(4));
    assert_eq!(sent["voice"].as_u64(), Some(100));
    assert_eq!(sent["fov"].as_f64(), Some(2.4));
}

/// The window holds a mip bias the pack has no step for as a number of its own. The engine's word for it is
/// "yours" (host.js `choices`).
#[test]
fn an_install_leaves_a_mip_bias_of_ones_own() {
    assert_eq!(installs("yours".into())["textures"], "yours");
}

/// "Drop them" while a shared setup is in use: the setup is offered anew, and there is no "mine" to put back. The
/// page went on saying "Picked. Now press Install".
#[test]
fn drop_them_ends_a_shared_setup() {
    use dlpack_model::flow::memory::{Given, Pasted, Swap};
    let given = Given {
        what: Pasted::Shut,
        used: Some(Vec::new()),
    };
    let mut m = Model::new();
    m.apply(Action::Load {
        setup: pc(),
        picks: None,
    });
    m.flow.memory.given = Some(given.clone());
    m.flow.memory.swap = Some(Swap {
        mine: m.s.clone(),
        ids: Vec::new(),
        aside: None,
        given,
    });
    m.last = true;
    act(&mut m, Act::Link(Link::Forget));
    assert_eq!(m.flow.memory.swap, None);
    assert_eq!(m.flow.memory.given.map(|g| g.used), Some(None));
}

/// Once a downloaded pack is installed, nothing says any more that it was downloaded: nothing newer is known
/// since it came. The page went on saying so in the title bar and under "Updates".
#[test]
fn an_installed_pack_is_no_longer_announced() {
    let mut m = Model::new();
    m.apply(Action::Load {
        setup: pc(),
        picks: None,
    });
    let newer = Box::new(Setup {
        pack: "6.7.0".into(),
        newer: true,
        ..*pc()
    });
    let update = dlpack_model::flow::Update {
        state: "pack".into(),
        version: Some("6.7.0".into()),
        at: "12:05".into(),
        ..Default::default()
    };
    let setup = Some(newer);
    act(&mut m, Act::Update { update, setup });
    assert_eq!(
        dlpack_model::flow::text::plain(&m.view().main.title.line),
        "Pack 6.7.0 downloaded"
    );
    act(&mut m, Act::Go);
    let run = m.flow.run;
    act(&mut m, Act::GameClosed { run, closed: true });
    let after = Box::new(Setup {
        pack: "6.7.0".into(),
        pack_in_game: "6.7.0".into(),
        ..*pc()
    });
    let reply = Box::new(Reply {
        ok: true,
        ..Default::default()
    });
    let setup = Some(after);
    act(&mut m, Act::Installed { run, reply, setup });
    // the full bar is seen first
    assert_eq!(m.view().main.button.label, "100%");
    act(&mut m, Act::Timer(Timer::Full(run - 1)));
    assert_eq!(m.flow.state, State::Installing, "the timer of another install");
    act(&mut m, Act::Timer(Timer::Full(run)));
    assert_eq!(m.flow.state, State::Done);
    act(&mut m, Act::Link(Link::Again));
    assert_eq!(m.flow.state, State::Ready);
    let title = m.view().main.title;
    let line = dlpack_model::flow::text::plain(&title.line);
    assert!(!line.contains("downloaded") && title.bye, "{line}");
    assert_eq!(m.flow.update.up.state, "current");
    act(&mut m, Act::Link(Link::About));
    let panel = m.view().main.panel.expect("the versions");
    let said = serde_json::to_string(&panel).expect("JSON");
    assert!(
        said.contains("Nothing newer than pack ") && !said.contains("downloaded"),
        "{said}"
    );
}
