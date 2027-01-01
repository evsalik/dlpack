use crate::action::{Cue, Effect};
use crate::flow::{Act, State, Timer, TitleView, Update};
use crate::setup::{News, Setup};
use crate::{Action, Model, Panel};
use serde_json::{Value, json};

fn told(model: &mut Model, update: Value, setup: Option<Setup>) -> Vec<Effect> {
    let update: Update = serde_json::from_value(update).expect("an update");
    let setup = setup.map(Box::new);
    model.apply(Action::Flow(Act::Update { update, setup }))
}

/// What the page shows right after the start of a new version, from the page's own run.
#[test]
fn the_news_is_open_once_after_an_update() {
    let trace = crate::flow::trace::trace("update-welcome");
    let mut model = Model::new();
    let about = serde_json::from_value(trace["world"]["about"].clone()).expect("about");
    model.apply(Action::Flow(Act::About(about)));
    let mut fx = Vec::new();
    super::welcome(&mut model, &mut fx);
    assert_eq!(fx, [Effect::Seen, Effect::Cue(Cue::Version)]);
    let page = &trace["steps"][0]["main"];
    let main = model.view().main;
    let same = |part: Value, name: &str| assert_eq!(part, page[name], "{name}");
    same(json!(main.panel), "panel");
    same(json!(main.hint), "hint");
    assert_eq!(
        serde_json::from_value::<TitleView>(page["title"].clone()).expect("a title"),
        main.title
    );
    model.apply(Action::Toggle(Panel::About));
    assert_eq!(model.view().main.hint, "");
}

#[test]
fn no_news_without_an_update_or_a_game() {
    let mut fx = Vec::new();
    let mut model = Model::new();
    super::welcome(&mut model, &mut fx);
    model.flow.world.about.updated_from = "1.2.0".into();
    model.flow.state = State::Lost;
    super::welcome(&mut model, &mut fx);
    assert!(fx.is_empty() && model.ui.open.is_none());
}

#[test]
fn a_new_pack_comes_up_in_the_accent_and_an_overtaken_fading_does_nothing() {
    let mut model = Model::new();
    let first = told(&mut model, json!({ "state": "current", "at": "12:00" }), None);
    model.s.fresh = false;
    let setup = Setup {
        found: true,
        pack: "6.7.0".into(),
        pack_in_game: "6.6.1".into(),
        newer: true,
        ..Setup::default()
    };
    let fx = told(
        &mut model,
        json!({ "state": "pack", "at": "12:01" }),
        Some(setup.clone()),
    );
    assert!(fx.contains(&Effect::Cue(Cue::Arrived)), "{fx:?}");
    let timer = |fx: &[Effect]| {
        fx.iter().find_map(|x| match x {
            Effect::After { ms, act } => Some((*ms, (**act).clone())),
            _ => None,
        })
    };
    assert_eq!(timer(&first), Some((3000, Act::Timer(Timer::Bye(1)))));
    assert_eq!(timer(&fx), Some((6000, Act::Timer(Timer::Bye(2)))));
    model.apply(Action::Flow(Act::Timer(Timer::Bye(1))));
    assert!(!model.view().main.title.bye);
    model.apply(Action::Flow(Act::Timer(Timer::Bye(2))));
    assert!(model.view().main.title.bye);

    // in any other state it is only a link in the title bar
    model.flow.state = State::Failed;
    let fx = told(&mut model, json!({ "state": "pack" }), Some(setup));
    assert!(!fx.contains(&Effect::Cue(Cue::Arrived)) && timer(&fx).is_none());
}

#[test]
fn odd_news_is_no_trouble() {
    let mut model = Model::new();
    model.ui.open = Some(Panel::About);
    for state in [
        "",
        "checking",
        "current",
        "downloading",
        "restart",
        "pack",
        "offline",
        "failed",
        "closed",
        "?",
    ] {
        told(&mut model, json!({ "state": state }), None);
        model.view();
    }
    // the page needs what is in the game for "What's new"; without it everything counts as new
    model.flow.world.whats_new = vec![News::default()];
    model.ui.open = Some(Panel::Changes);
    model.view();
}

/// The app came without a pack and there is none for it yet.
#[test]
fn without_a_pack_the_versions_name_none() {
    let mut model = Model::new();
    model.ui.open = Some(Panel::About);
    told(&mut model, json!({ "state": "current", "at": "12:41" }), None);
    let said = json!(model.view().main.panel).to_string();
    assert!(
        said.contains("No pack for this app yet, checked at 12:41."),
        "{said}"
    );
}
