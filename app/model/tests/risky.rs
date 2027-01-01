//! The question before a marked value goes into the game: the manifest's `risky`, with made-up figures.

use dlpack_model::flow::text::{Piece, Say, plain};
use dlpack_model::flow::{Act, Block, Link, RiskRow, State};
use dlpack_model::{Action, Effect, Model, Panel, Picks, Val};
use serde_json::{Value, json};

const WORD: &str = "Barely playable";
const TIP: &str = "Buildings and streets go missing. Only to squeeze out the most FPS.";

/// A setup of the tests with the marks: the draw distance below 4500, "Snow" off, the switch "effects" on, the mod
/// "Kill sounds" on.
fn marked(file: &str) -> Value {
    let mut s: Value = serde_json::from_str(file).unwrap();
    s["rows"]["farz"] = json!({"end": true, "named": [{"id": "3500", "tip": "Far buildings are cut off."}]});
    s["rowFigures"]["farz"] = json!({"3500": {"fps": 11.0, "measured": true}});
    s["exact"] = json!([
        {"id": "farz", "line": "r_farz", "from": 3500, "to": 12000, "step": 100, "codeFrom": 6000,
         "at": {"3500": 3500, "6000": 6000}, "last": "default"},
    ]);
    let mark = |id: &str, is: &str| json!({"id": id, "is": [is], "word": "Ugly", "tip": "It looks bad."});
    s["risky"] = json!([
        {"id": "farz", "below": 4500, "word": WORD, "tip": TIP},
        mark("snow", "off"),
        mark("effects", "on"),
        mark("Kill sounds", "on"),
    ]);
    s
}

fn installed() -> Value {
    marked(include_str!("setups/measured-1080.json"))
}

fn first_install() -> Value {
    marked(include_str!("setups/first-4k.json"))
}

fn load(setup: Value) -> Model {
    let mut m = Model::new();
    m.apply(Action::Load {
        setup: Box::new(serde_json::from_value(setup).unwrap()),
        picks: None,
    });
    m
}

fn pick(m: &mut Model, id: &str, value: &str) {
    m.apply(Action::Pick {
        id: id.into(),
        value: Val::text(value),
    });
}

/// The draw distance at this number.
fn distance(m: &mut Model, n: u32) {
    let place = if n > 12000 {
        86
    } else {
        ((n - 3500) / 100) as usize
    };
    m.apply(Action::Exact {
        id: "farz".into(),
        place,
    });
}

fn act(m: &mut Model, act: Act) -> Vec<Effect> {
    m.apply(Action::Flow(act))
}

fn go(m: &mut Model) -> Vec<Effect> {
    act(m, Act::Go)
}

fn press(m: &mut Model, link: Link) -> Vec<Effect> {
    act(m, Act::Link(link))
}

/// A second later.
fn wait(m: &mut Model) {
    let now = m.flow.now + 1100;
    act(m, Act::Clock(now));
}

fn asks(m: &Model) -> bool {
    m.view().main.state == State::Ask
}

fn writes(fx: &[Effect]) -> usize {
    let writes = |e: &&Effect| matches!(e, Effect::AwaitGame { .. } | Effect::Install { .. });
    fx.iter().filter(writes).count()
}

fn blocks(m: &Model) -> Vec<Block> {
    m.view().main.panel.map(|p| p.blocks).unwrap_or_default()
}

fn lit(m: &Model) -> Vec<RiskRow> {
    let of = |b| match b {
        Block::Risk(row) => Some(row),
        _ => None,
    };
    blocks(m).into_iter().filter_map(of).collect()
}

fn says(m: &Model) -> Vec<Say> {
    let of = |b| match b {
        Block::Say(say) => Some(say),
        _ => None,
    };
    blocks(m).into_iter().filter_map(of).collect()
}

fn leads(m: &Model) -> Vec<String> {
    let of = |b| match b {
        Block::Lead { text, .. } => Some(text),
        _ => None,
    };
    blocks(m).into_iter().filter_map(of).collect()
}

/// Every text of the lists under the lit rows.
fn listed(m: &Model) -> String {
    says(m)
        .iter()
        .map(|s| format!("{} {}", s.name, plain(&s.body)))
        .collect::<Vec<_>>()
        .join("\n")
}

/// Whether a warning word stands anywhere in these pieces.
fn warnings(pieces: &[Piece]) -> Vec<String> {
    let mut out = Vec::new();
    for p in pieces {
        match p {
            Piece::Warn(w) => out.push(w.trim().to_string()),
            Piece::Line(l) | Piece::One(l) => out.extend(warnings(l)),
            Piece::Chip(c) => out.extend(warnings(&c.pieces)),
            _ => {}
        }
    }
    out
}

fn warning_words(m: &Model) -> Vec<String> {
    says(m).iter().flat_map(|s| warnings(&s.body)).collect()
}

/// The effects of Install with the marks taken out of the setup.
fn without_marks(mut setup: Value, change: impl Fn(&mut Model)) -> Vec<Effect> {
    setup.as_object_mut().unwrap().remove("risky");
    let mut m = load(setup);
    change(&mut m);
    go(&mut m)
}

#[test]
fn without_a_marked_value_install_is_as_it_was() {
    let change = |m: &mut Model| distance(m, 4500);
    let mut m = load(installed());
    change(&mut m);
    assert_eq!(go(&mut m), without_marks(installed(), change));
    assert!(!asks(&m));
}

#[test]
fn only_very_small_distances_ask() {
    for n in [3500, 4400] {
        let mut m = load(installed());
        distance(&mut m, n);
        let fx = go(&mut m);
        assert!(asks(&m), "{n}");
        assert_eq!(writes(&fx), 0, "{n}");
    }
    for n in [4500, 5900, 6000, 12000, 12100] {
        let mut m = load(installed());
        distance(&mut m, n);
        go(&mut m);
        assert!(!asks(&m), "{n}");
    }
}

#[test]
fn a_choice_a_switch_and_a_mod_ask_too() {
    let mut m = load(installed());
    pick(&mut m, "snow", "off");
    go(&mut m);
    assert!(asks(&m));
    let mut m = load(installed());
    m.apply(Action::Flip("see-effects".into()));
    go(&mut m);
    assert!(asks(&m));
    let mut m = load(installed());
    m.apply(Action::Mod("Kill sounds".into()));
    go(&mut m);
    assert!(asks(&m));
    assert_eq!(lit(&m)[0].name, "Kill sounds");
}

#[test]
fn what_is_in_the_game_already_is_not_asked_about() {
    let inside = |value: &str, dropped: bool| {
        let mut s = installed();
        s["choices"]["farz"] = json!(value);
        if dropped {
            s["choices"]["dropped"] = json!("gameinfo");
        }
        load(s)
    };
    // the same value, or a step back towards recommended
    for (have, to) in [("3500", 3500), ("3500", 4400), ("=3900", 3900)] {
        let mut m = inside(have, false);
        distance(&mut m, to);
        go(&mut m);
        assert!(!asks(&m), "{have} to {to}");
    }
    // going further asks
    for (have, to) in [("=4500", 3500), ("=4400", 4300), ("default", 3500)] {
        let mut m = inside(have, false);
        distance(&mut m, to);
        go(&mut m);
        assert!(asks(&m), "{have} to {to}");
    }
    // after a game update dropped the pack, the value of the last install counts
    let mut m = inside("3500", true);
    go(&mut m);
    assert!(!asks(&m));
}

#[test]
fn a_first_install_always_asks() {
    let mut m = load(first_install());
    distance(&mut m, 3500);
    let fx = go(&mut m);
    assert!(asks(&m));
    assert_eq!(writes(&fx), 0);
}

#[test]
fn a_first_install_asks_about_a_marked_value_the_game_has_already() {
    let mut s = first_install();
    s["choices"]["farz"] = json!("3500");
    let mut m = load(s);
    go(&mut m);
    assert!(asks(&m));
}

#[test]
fn the_question_names_the_value_and_waits_on_cancel() {
    let mut m = load(installed());
    m.apply(Action::Toggle(Panel::Graphics));
    distance(&mut m, 3500);
    let fx = go(&mut m);
    let v = m.view().main;
    assert_eq!(v.heading, "Install it like this?");
    assert_eq!(plain(&v.sub), "Highly not recommended Cancel");
    assert_eq!(v.button.label, "Install anyway");
    assert!(!v.button.installs);
    assert!(!v.tabs);
    assert!(fx.contains(&Effect::Focus(dlpack_model::action::Focus::Link(Link::Stay))));
    let row = lit(&m).remove(0);
    assert_eq!((row.name.as_str(), row.value.as_str()), ("Draw distance", "3500"));
    assert_eq!((row.word.as_str(), row.text.as_str()), (WORD, TIP));
    assert_eq!(row.plate, "Use 6000");
    assert!(row.fps.ends_with("FPS"), "{}", row.fps);
    assert!(!row.calm);
    assert!(!listed(&m).contains("Draw distance"));
}

#[test]
fn only_one_press_after_a_quiet_second_installs() {
    let mut m = load(installed());
    distance(&mut m, 3500);
    go(&mut m);
    // a double and a triple click stay on the question
    for _ in 0..2 {
        assert_eq!(writes(&go(&mut m)), 0);
        assert!(asks(&m));
    }
    wait(&mut m);
    let fx = go(&mut m);
    assert_eq!(writes(&fx), 1);
    assert_eq!(m.view().main.state, State::Installing);
}

/// Deadlock runs, and "Install later".
fn later(m: &mut Model) {
    let run = m.flow.run;
    act(m, Act::GameRuns { run });
    press(m, Link::Hold);
    assert_ne!(m.view().main.state, State::Installing);
}

#[test]
fn agreed_once_is_not_asked_again_until_it_goes_further() {
    let mut m = load(installed());
    distance(&mut m, 3900);
    go(&mut m);
    wait(&mut m);
    go(&mut m);
    later(&mut m);
    assert_eq!(writes(&go(&mut m)), 1, "not asked again");
    later(&mut m);
    distance(&mut m, 4400);
    assert_eq!(writes(&go(&mut m)), 1, "a milder value");
    later(&mut m);
    distance(&mut m, 3500);
    assert_eq!(writes(&go(&mut m)), 0, "further");
    assert!(asks(&m));
}

#[test]
fn use_the_recommended_and_back() {
    let mut m = load(installed());
    let total = |m: &Model| blocks(m).len();
    distance(&mut m, 3500);
    go(&mut m);
    let long = total(&m);
    press(&mut m, Link::Rec(0));
    let row = lit(&m).remove(0);
    assert!(row.calm);
    assert_eq!(
        (row.value.as_str(), row.word.as_str()),
        ("6000", "As recommended")
    );
    assert_eq!((row.plate.as_str(), row.fps.as_str()), ("Back to 3500", ""));
    assert_eq!(total(&m), long);
    let v = m.view().main;
    assert_eq!(v.heading, "Ready to install");
    assert_eq!(plain(&v.sub), "Nothing risky left Cancel");
    // the draw distance was the only change in the game
    assert_eq!(v.button.label, "Install again");
    assert!(v.button.again && !v.button.installs);
    press(&mut m, Link::Rec(0));
    assert_eq!(m.view().main.heading, "Install it like this?");
    assert_eq!(lit(&m)[0].value, "3500");
}

#[test]
fn with_more_to_install_the_button_is_in_the_accent_once_nothing_is_risky() {
    let mut m = load(installed());
    distance(&mut m, 3500);
    pick(&mut m, "snow", "off");
    go(&mut m);
    assert_eq!(lit(&m).len(), 2);
    assert_eq!(leads(&m), Vec::<String>::new());
    press(&mut m, Link::Rec(0));
    assert_eq!(m.view().main.heading, "Install it like this?");
    press(&mut m, Link::Rec(1));
    let v = m.view().main;
    assert_eq!(v.heading, "Ready to install");
    // the snow as recommended is not what the game has
    assert_eq!(v.button.label, "Install again");
    let mut m = load(installed());
    distance(&mut m, 3500);
    m.apply(Action::Mod("HUD++".into()));
    go(&mut m);
    assert_eq!(leads(&m), ["This install also changes"]);
    assert!(listed(&m).contains("HUD++"));
    press(&mut m, Link::Rec(0));
    let v = m.view().main;
    assert_eq!(v.button.label, "Install");
    assert!(v.button.installs && !v.button.again);
}

#[test]
fn a_first_install_lists_what_else_is_other_than_recommended() {
    let mut m = load(first_install());
    distance(&mut m, 3500);
    m.apply(Action::Mod("HUD++".into()));
    go(&mut m);
    assert_eq!(leads(&m), ["Also other than recommended"]);
    assert!(listed(&m).contains("HUD++"));
    assert!(!listed(&m).contains("Draw distance"));
    assert!(says(&m).iter().all(|s| s.go.is_none()));
}

#[test]
fn cancel_and_escape_lead_back_with_the_picks() {
    for escape in [false, true] {
        let mut m = load(installed());
        m.apply(Action::Toggle(Panel::Graphics));
        distance(&mut m, 3500);
        go(&mut m);
        let fx = if escape {
            act(&mut m, Act::Escape)
        } else {
            press(&mut m, Link::Stay)
        };
        assert!(!asks(&m));
        assert_eq!(m.ui.open, Some(Panel::Graphics));
        assert_eq!(m.s.get("farz").map(Val::to_string).as_deref(), Some("3500"));
        assert!(fx.contains(&Effect::Focus(dlpack_model::action::Focus::Go)));
        assert_eq!(writes(&fx), 0);
    }
}

#[test]
fn try_again_asks_too_and_cancel_brings_the_failure_back() {
    let mut m = load(installed());
    go(&mut m);
    let run = m.flow.run;
    let reply = dlpack_model::flow::engine::Reply {
        why: "A file is in use.".into(),
        ..Default::default()
    };
    act(
        &mut m,
        Act::Installed {
            run,
            reply: Box::new(reply),
            setup: None,
        },
    );
    assert_eq!(m.view().main.state, State::Failed);
    let before = m.view().main;
    distance(&mut m, 3500);
    go(&mut m);
    assert!(asks(&m));
    press(&mut m, Link::Stay);
    assert_eq!(m.view().main.state, State::Failed);
    assert_eq!(m.view().main.heading, before.heading);
}

#[test]
fn another_screen_ends_the_question() {
    let mut m = load(installed());
    distance(&mut m, 3500);
    go(&mut m);
    press(&mut m, Link::About);
    assert!(!asks(&m));
    let fx = go(&mut m);
    assert!(asks(&m));
    assert_eq!(writes(&fx), 0);
}

#[test]
fn the_warning_word_stands_in_the_lists() {
    let mut m = load(installed());
    distance(&mut m, 3500);
    m.apply(Action::Mod("Kill sounds".into()));
    m.apply(Action::Toggle(Panel::Full));
    assert_eq!(warning_words(&m), [WORD, "Ugly"], "this install changes");
    press(&mut m, Link::Only);
    assert_eq!(m.ui.open, Some(Panel::Plan));
    assert_eq!(warning_words(&m), ["Ugly", WORD], "only my changes");
    // and among what stays, once it is in the game
    let mut s = installed();
    s["choices"]["farz"] = json!("3500");
    let mut m = load(s);
    m.apply(Action::Toggle(Panel::Full));
    press(&mut m, Link::Rest);
    assert_eq!(warning_words(&m), [WORD]);
}

#[test]
fn a_shared_setup_shows_the_word_and_install_asks() {
    let mut from = load(installed());
    distance(&mut from, 3500);
    from.apply(Action::Toggle(Panel::Full));
    let fx = press(&mut from, Link::Copy);
    let code = fx.iter().find_map(|e| match e {
        Effect::Copy { text, .. } => Some(text.clone()),
        _ => None,
    });
    let mut m = load(installed());
    act(&mut m, Act::Paste(code));
    assert_eq!(warning_words(&m), [WORD]);
    press(&mut m, Link::Use);
    assert!(!asks(&m));
    go(&mut m);
    assert!(asks(&m));
}

#[test]
fn the_foot_of_the_row_says_it_before_and_after_picking() {
    let said = format!(
        "{WORD}: buildings and streets go missing. Only to squeeze out the most FPS. Highly not recommended."
    );
    let mut m = load(installed());
    m.apply(Action::Toggle(Panel::Graphics));
    let row = |m: &Model| {
        let rows = m.view().rows.expect("a tab is open").rows;
        let key = dlpack_model::view::RowKey::Setting("farz".into());
        rows.into_iter().find(|r| r.key == key).expect("the row")
    };
    let choice = |m: &Model| match row(m).control {
        dlpack_model::view::Control::Choice(c) => c,
        other => panic!("{other:?}"),
    };
    let small = choice(&m)
        .options
        .into_iter()
        .find(|o| o.label == "3500")
        .expect("3500");
    assert_eq!(small.hint.text, said);
    distance(&mut m, 3500);
    assert_eq!(row(&m).hint.text, said);
    distance(&mut m, 4500);
    assert!(!row(&m).hint.line().contains("not recommended"));
    let _ = Picks::default();
}

const NEAR_40: &str =
    "Enemy heroes and their health bars vanish from about 40 m. Only to squeeze out the most FPS.";
const NEAR_50: &str =
    "Enemy heroes and their health bars vanish from about 50 m. Only to squeeze out the most FPS.";

/// "Small things far away" as a row of values, with its two marks.
fn small_things() -> Value {
    let mut s = installed();
    s["switches"].as_array_mut().unwrap().retain(|x| x["id"] != "far");
    let step = |id: &str, label: &str| json!({"id": id, "label": label, "tip": "A tip.", "end": false});
    s["steps"] = json!([{
        "id": "far", "name": "Small things far away", "tip": "A row.", "tab": "detail", "start": "off",
        "positions": [step("half", "0.5x"), step("off", "1.0x"), step("on", "Game's own")],
    }]);
    s["exact"] = json!([{"id": "far", "line": "r_size_cull_threshold", "inverse": 1.6, "from": 0.5, "to": 2,
        "step": 0.1, "unit": "x", "at": {"half": 0.5, "off": 1, "on": 2}}]);
    let mark =
        |below: f64, tip: &str| json!({"id": "far", "below": below, "word": "Hides far enemies", "tip": tip});
    // the milder one first: the order does not count
    s["risky"] = json!([mark(0.8, NEAR_50), mark(0.6, NEAR_40)]);
    s
}

#[test]
fn small_far_things_are_marked_below_0_8_and_the_deeper_mark_counts() {
    for (place, tip) in [(0, NEAR_40), (1, NEAR_50), (2, NEAR_50)] {
        let mut m = load(small_things());
        m.apply(Action::Exact {
            id: "see-far".into(),
            place,
        });
        go(&mut m);
        assert!(asks(&m), "place {place}");
        assert_eq!(
            (lit(&m)[0].word.as_str(), lit(&m)[0].text.as_str()),
            ("Hides far enemies", tip)
        );
    }
    // 0.8x, the pack's 1.0x and the game's own
    for place in [3, 5, 15] {
        let mut m = load(small_things());
        m.apply(Action::Exact {
            id: "see-far".into(),
            place,
        });
        go(&mut m);
        assert!(!asks(&m), "place {place}");
    }
}
