//! The start and an install where no run of the page can show it: what host.js says by itself, and answers that
//! come too late.

use dlpack_model::action::Effect;
use dlpack_model::flow::{Act, Copied, Fetch, Link, Piece, Reply};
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
