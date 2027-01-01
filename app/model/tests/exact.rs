//! Exact values: the manifest's `exact`, a number of one's own as a pick, and what the window shows of it.

use dlpack_model::flow::text::{Piece, plain};
use dlpack_model::flow::{Act, Block, Link, Update};
use dlpack_model::view::{ChoiceView, Control, Mark, RowKey, RowView, TuneView};
use dlpack_model::{Action, Effect, GraphicsPart, Model, Panel, Picks, Pictures, Val};
use serde_json::{Value, json};

/// The stretch of the draw distance as the first pack with one has it.
fn far() -> Value {
    json!({"id": "farz", "line": "r_farz", "from": 6000, "to": 12000, "step": 100, "unit": "",
        "at": {"6000": 6000}, "last": "default"})
}

/// The measured PC with this `exact` in the pack; `change` may alter the rest.
fn setup(exact: Value, change: impl Fn(&mut Value)) -> Value {
    let mut setup: Value = serde_json::from_str(include_str!("setups/measured-1080.json")).unwrap();
    if !exact.is_null() {
        setup["exact"] = exact;
    }
    change(&mut setup);
    setup
}

fn load(setup: Value) -> Model {
    let mut model = Model::new();
    model.apply(Action::Load {
        setup: Box::new(serde_json::from_value(setup).unwrap()),
        picks: None,
    });
    model
}

fn model() -> Model {
    load(setup(json!([far()]), |_| {}))
}

fn pick(m: &mut Model, id: &str, value: &str) {
    m.apply(Action::Pick {
        id: id.into(),
        value: Val::text(value),
    });
}

fn at(m: &Model, id: &str) -> String {
    m.pack.value(&m.s, id).map_or(String::new(), |v| v.to_string())
}

#[test]
fn a_malformed_entry_or_one_for_no_row_counts_for_nothing() {
    let with = |key: &str, to: Value| {
        let mut x = far();
        x[key] = to;
        json!([x])
    };
    let has = |exact: Value| {
        load(setup(exact, |_| {}))
            .pack
            .by("farz")
            .unwrap()
            .exact
            .is_some()
    };
    assert!(has(json!([far()])));
    for bad in [
        json!(null),
        json!({"farz": far()}),
        json!([7, "farz", {}]),
        with("id", json!("nothing")),
        with("line", json!("")),
        with("from", json!(12000)),
        with("from", json!("6000")),
        with("step", json!(0)),
        with("step", json!(-100)),
        with("step", json!(700)),
        // 121 places
        with("step", json!(50)),
        with("at", json!({"6000": 6050})),
        with("at", json!({"6000": 5900})),
        with("at", json!({"7000": 7000})),
        with("at", json!({})),
        with("at", json!({"6000": 6000, "default": 12000})),
        with("last", json!("own")),
        // the recommended choice has no place
        with("at", json!({"default": 6000})),
    ] {
        assert!(!has(bad.clone()), "{bad}");
    }
    // rows that have no drawer
    for id in ["fov", "res", "preset", "textures", "low", "voice"] {
        let m = load(setup(with("id", json!(id)), |_| {}));
        assert!(m.pack.settings.iter().all(|d| d.exact.is_none()), "{id}");
    }
}

#[test]
fn a_number_of_ones_own_is_a_pick() {
    let mut m = model();
    pick(&mut m, "farz", "=7500");
    assert_eq!(at(&m, "farz"), "=7500");
    assert_eq!(m.pack.label(&m.s, "farz"), "7500");
    assert_eq!(m.s.for_engine()["farz"], "=7500");
    assert_eq!(m.pack.changes(&m.s), ["farz"]);
    // a number that is a named choice's is that choice
    pick(&mut m, "farz", "=6000");
    assert_eq!(at(&m, "farz"), "6000");
    // outside the stretch or between two steps: not taken
    for no in ["=5900", "=12100", "=7550"] {
        pick(&mut m, "farz", no);
        assert_eq!(at(&m, "farz"), "6000", "{no}");
    }
    pick(&mut m, "farz", "=12000");
    assert_eq!(at(&m, "farz"), "=12000");
    pick(&mut m, "farz", "default");
    assert_eq!(at(&m, "farz"), "default");
}

/// The game has a number on a step: it is read as that number, and no "Yours" choice is made for it.
#[test]
fn a_number_in_the_game_is_read_as_one() {
    let m = load(setup(json!([far()]), |s| {
        s["choices"]["farz"] = json!("=7500");
        s["yours"]["farz"] = json!("7500");
    }));
    assert_eq!(at(&m, "farz"), "=7500");
    assert_eq!(m.in_game("farz").as_deref(), Some("=7500"));
    assert_eq!(m.pack.by("farz").unwrap().opts.len(), 2);
    assert_eq!(m.unsaved(), None);
}

/// Picks of the last start come back, as far as the stretch still takes them.
#[test]
fn a_number_of_ones_own_is_kept_for_the_next_start() {
    let again = |exact: Value| {
        let mut x = setup(exact, |_| {});
        x["lastPicks"] = json!({"farz": "=7500"});
        let mut m = load(x);
        m.apply(Action::Flow(Act::Clock(1)));
        at(&m, "farz")
    };
    assert_eq!(again(json!([far()])), "=7500");
    assert_eq!(again(Value::Null), "6000");
    let mut narrow = far();
    narrow["from"] = json!(8000);
    narrow["at"] = json!({"6000": 8000});
    assert_eq!(again(json!([narrow])), "6000");
    // held over a restart into a new version
    let mut picks = Picks::default();
    picks.values.insert("farz".into(), Val::text("=7500"));
    for (exact, to) in [(json!([far()]), "=7500"), (Value::Null, "6000")] {
        let mut m = Model::new();
        m.apply(Action::Load {
            setup: Box::new(serde_json::from_value(setup(exact, |_| {})).unwrap()),
            picks: Some(Box::new(picks.clone())),
        });
        assert_eq!(at(&m, "farz"), to);
    }
}

/// What the heading says beside Install, and what "Only my changes" says of the draw distance.
fn figures(m: &mut Model) -> (String, Vec<String>) {
    let heading = plain(&m.view().main.total);
    m.apply(Action::Toggle(Panel::Full));
    m.apply(Action::Flow(Act::Link(Link::Only)));
    let panel = m.view().main.panel.expect("the changes");
    let mut said = Vec::new();
    for block in panel.blocks {
        let Block::Say(say) = block else { continue };
        for piece in say.body {
            if let Piece::Chip(chip) = piece {
                let words: Vec<String> = chip
                    .pieces
                    .iter()
                    .map(|p| match p {
                        Piece::Soft(cost) => format!(" | {cost}"),
                        other => plain(std::slice::from_ref(other)),
                    })
                    .collect();
                said.push(words.concat());
            }
        }
    }
    m.apply(Action::Toggle(Panel::Full));
    (heading, said)
}

/// Estimates with which the draw distance gives 4 % and the whole 76 %, as in the drawings.
fn drawn() -> Model {
    load(setup(json!([far()]), |s| {
        s["estimate"] = json!({"base": 28.353846153846153, "farz": 3, "ext": 1});
    }))
}

/// The same figures as the measured pack's: +76 % as recommended.
#[test]
fn a_number_of_ones_own_counts_the_line_between_the_measured_ones() {
    let mut m = drawn();
    assert_eq!(figures(&mut m).0, "about +76% FPS");
    pick(&mut m, "farz", "=7500");
    let (heading, changes) = figures(&mut m);
    assert_eq!(heading, "about +74% FPS");
    assert_eq!(changes, ["Draw distance 7500 | about \u{2212}1% FPS"]);
    // the right end of the slider, where nothing was measured, counts like the game's own
    pick(&mut m, "farz", "=12000");
    let end = m.pack.config_fps(&m.s, &[]);
    pick(&mut m, "farz", "default");
    assert!((end - m.pack.config_fps(&m.s, &[])).abs() < 1e-9);
}

#[test]
fn a_pack_without_figures_claims_none_for_a_number_of_ones_own() {
    let mut m = load(setup(json!([far()]), |s| {
        s["estimate"] = Value::Null;
    }));
    pick(&mut m, "farz", "=7500");
    assert_eq!(figures(&mut m).1, ["Draw distance 7500"]);
}

/// The draw distance's row on the open Detail part of Graphics.
fn row(m: &Model, id: &str) -> RowView {
    let rows = m.view().rows.expect("a tab is open").rows;
    let key = RowKey::Setting(id.into());
    rows.into_iter().find(|r| r.key == key).expect("the row")
}

fn on_detail(mut m: Model) -> Model {
    m.apply(Action::Toggle(Panel::Graphics));
    m.apply(Action::Part(GraphicsPart::Detail));
    m
}

fn choice(m: &Model) -> ChoiceView {
    match row(m, "farz").control {
        Control::Choice(c) => c,
        _ => panic!("no choices"),
    }
}

/// The row's choices: "*" picked, "!" recommended, "o" in the game, then the figure.
fn choices(m: &Model) -> Vec<String> {
    let said = choice(m).options.into_iter().map(|o| {
        let mark = |on: bool, sign: &'static str| if on { sign } else { "" };
        let marks = [
            mark(o.picked, "*"),
            mark(o.recommended, "!"),
            mark(o.in_game, "o"),
        ];
        let gain = o.gain.map(|g| format!(" ({g})")).unwrap_or_default();
        format!("{}{}{gain}", marks.concat(), o.label)
    });
    said.collect()
}

fn drawer(m: &Model) -> TuneView {
    *choice(m).tune.expect("the picked choice carries the arrow")
}

fn open(m: &Model) -> bool {
    choice(m).tune.is_some_and(|t| t.open)
}

fn tune(m: &mut Model) {
    m.apply(Action::Tune("farz".into()));
}

fn exact(m: &mut Model, place: usize) {
    m.apply(Action::Exact {
        id: "farz".into(),
        place,
    });
}

fn typed(m: &mut Model, text: &str) {
    m.apply(Action::ExactTyped {
        id: "farz".into(),
        text: text.into(),
    });
}

#[test]
fn without_exact_the_row_is_as_it_was() {
    let m = on_detail(load(setup(Value::Null, |_| {})));
    assert!(choice(&m).tune.is_none());
    let mut again = on_detail(load(setup(Value::Null, |_| {})));
    tune(&mut again);
    exact(&mut again, 15);
    typed(&mut again, "7500");
    assert_eq!(again, m);
    // and with it, shut and as recommended, nothing but the arrow is new
    let mut with = on_detail(model()).view();
    let rows = &mut with.rows.as_mut().unwrap().rows;
    let mut arrows = 0;
    for r in rows
        .iter_mut()
        .filter(|r| r.key == RowKey::Setting("farz".into()))
    {
        if let Control::Choice(c) = &mut r.control {
            arrows += usize::from(c.tune.take().is_some());
        }
    }
    assert_eq!(arrows, 1);
    assert_eq!(with, m.view());
}

#[test]
fn the_drawer_shows_the_track_and_its_labels() {
    let mut m = on_detail(model());
    assert!(!open(&m));
    tune(&mut m);
    let t = drawer(&m);
    assert!(t.open);
    assert_eq!((t.places, t.last, t.at, t.end()), (61, true, 0, 61));
    assert_eq!((t.text.as_str(), t.span), ("6000", 0.72));
    let stops: Vec<_> = t
        .stops
        .iter()
        .map(|s| (s.label.as_str(), s.place, s.share, s.named, s.tick, s.on))
        .collect();
    assert_eq!(
        stops,
        [
            ("6000", 0, 0.0, true, true, true),
            ("12000", 60, 0.72, false, true, false),
            ("Game's own", 61, 1.0, true, false, false),
        ]
    );
    assert_eq!(t.said, "Draw distance, 6000, recommended 6000");
    assert_eq!(
        (t.min, t.max, t.step, t.value),
        (6000.0, 12000.0, 100.0, Some(6000.0))
    );
    assert_eq!(t.last_label.as_deref(), Some("Game's own"));
    // the knob jumps between the end of the numbers and the last stop
    assert_eq!(t.place_at(0.0), 0);
    assert_eq!(t.place_at(0.18), 15);
    assert_eq!(t.place_at(0.85), 60);
    assert_eq!(t.place_at(0.87), 61);
    assert_eq!((t.share_of(15), t.share_of(61)), (0.18, 1.0));
    // the dot is under the knob
    assert!(t.marks.best.as_ref().unwrap().off);

    exact(&mut m, 61);
    let t = drawer(&m);
    assert_eq!(
        (t.text.as_str(), t.value, at(&m, "farz").as_str()),
        ("Own", None, "default")
    );
    assert_eq!(t.said, "Draw distance, Game's own, recommended 6000");
    assert!(!t.marks.best.unwrap().off);
}

#[test]
fn a_number_of_ones_own_has_its_own_choice_between_the_named_ones() {
    let mut m = on_detail(model());
    tune(&mut m);
    assert_eq!(choices(&m), ["*!6000", "Game's own (about \u{2212}3%)"]);
    exact(&mut m, 15);
    assert!(open(&m), "the drawer stays");
    assert_eq!(
        choices(&m),
        ["!o6000", "*7500 (about \u{2212}1% FPS)", "Game's own"]
    );
    let t = drawer(&m);
    assert_eq!((t.text.as_str(), t.at), ("7500", 15));
    let line = t.crowded.expect("a line for a row too narrow").line();
    assert_eq!(
        line,
        "How far away the game still draws. about \u{2212}1% FPS. Recommended 6000."
    );
    // another choice only picks it; the number is gone, the drawer stays
    pick(&mut m, "farz", "default");
    assert!(open(&m));
    assert_eq!(choices(&m), ["!o6000", "*Game's own (about \u{2212}3% FPS)"]);
    assert!(drawer(&m).crowded.is_none());
    // and one press shuts it
    tune(&mut m);
    assert!(!open(&m));
}

#[test]
fn a_number_in_the_game_keeps_its_choice_and_its_ring() {
    let mut m = on_detail(load(setup(json!([far()]), |s| {
        s["choices"]["farz"] = json!("=7500");
    })));
    assert_eq!(
        choices(&m),
        ["!6000", "*7500 (about \u{2212}1% FPS)", "Game's own"]
    );
    pick(&mut m, "farz", "6000");
    tune(&mut m);
    assert_eq!(choices(&m), ["*!6000", "Game's own (about \u{2212}3%)"]);
    assert_eq!(drawer(&m).marks.ring, Some(0.18));
    let legend = m.view().rows.unwrap().foot.legend;
    assert!(
        legend
            .iter()
            .any(|k| k.text == "In your game now" && k.marks == [Mark::Ball])
    );
    // another number of one's own
    exact(&mut m, 40);
    assert_eq!(
        choices(&m),
        ["!6000", "*10000 (about \u{2212}2% FPS)", "Game's own"]
    );
    // back to the one in the game
    pick(&mut m, "farz", "=7500");
    assert_eq!(
        choices(&m),
        ["!6000", "*7500 (about \u{2212}1% FPS)", "Game's own"]
    );
}

/// The player's own 4500, 7550 and 20000 have no place: no arrow, and they are written back untouched.
#[test]
fn a_value_off_the_stretch_stays_yours() {
    for own in ["4500", "7550", "20000"] {
        let mut m = on_detail(load(setup(json!([far()]), |s| {
            s["choices"]["farz"] = json!("keep");
            s["yours"]["farz"] = json!(own);
        })));
        let yours = format!("*Yours: {own}");
        let plain = ["!6000", "Game's own (about \u{2212}3%)"];
        assert_eq!(choices(&m), [plain[0], plain[1], &yours]);
        assert!(choice(&m).tune.is_none(), "{own}");
        tune(&mut m);
        assert_eq!(m.ui.tuned, None);
        assert_eq!(m.s.for_engine()["farz"], "keep");
        // an own number stands before the last stop, not behind "Yours"
        pick(&mut m, "farz", "=8000");
        let gain = "*8000 (about \u{2212}1% FPS)";
        let their = format!("oYours: {own}");
        assert_eq!(choices(&m), ["!6000", gain, "Game's own", &their]);
        assert_eq!(m.unsaved().unwrap()["farz"], "=8000");
    }
}

#[test]
fn a_typed_number_is_rounded_or_refused() {
    let mut m = on_detail(model());
    tune(&mut m);
    for (text, to) in [
        ("6000", "6000"),
        ("12000", "=12000"),
        ("6149", "=6100"),
        (" 7500 ", "=7500"),
        ("8000,0", "=8000"),
        ("9 ", "=8000"),
        // a space between the thousands
        ("7 500", "=7500"),
        ("8000", "=8000"),
    ] {
        typed(&mut m, text);
        assert_eq!(at(&m, "farz"), to, "{text:?}");
    }
    // "7,5" reads as it would in the field of view: 7.5
    for text in ["5999", "12001", "5 500", "7,5", "far", "9"] {
        typed(&mut m, text);
        assert_eq!(at(&m, "farz"), "=8000", "{text:?}");
        let t = drawer(&m);
        assert_eq!(t.refused.as_deref(), Some("6000 to 12000 only"), "{text:?}");
        assert_eq!(t.text, "8000");
        m.apply(Action::FovTyping);
        assert_eq!(drawer(&m).refused, None);
    }
    // an emptied box gets its number back without a word; a pick or a drag takes a reason away
    typed(&mut m, "");
    assert_eq!((drawer(&m).refused, at(&m, "farz").as_str()), (None, "=8000"));
    typed(&mut m, "1");
    exact(&mut m, 1);
    assert_eq!(drawer(&m).refused, None);
    typed(&mut m, "1");
    pick(&mut m, "farz", "6000");
    assert_eq!(drawer(&m).refused, None);
    // "Own" left as it stands is no typing
    exact(&mut m, 61);
    typed(&mut m, "Own");
    assert_eq!((drawer(&m).refused, at(&m, "farz").as_str()), (None, "default"));
}

#[test]
fn the_drawer_shuts_with_its_tab_at_install_and_at_recommended() {
    let opened = || {
        let mut m = on_detail(model());
        tune(&mut m);
        assert_eq!(m.ui.tuned.as_deref(), Some("farz"));
        m
    };
    for action in [
        Action::Part(GraphicsPart::Main),
        Action::Toggle(Panel::Map),
        Action::Toggle(Panel::Graphics),
        Action::Toggle(Panel::Full),
        Action::Flow(Act::Go),
        Action::Flow(Act::Link(Link::Reset)),
    ] {
        let mut m = opened();
        m.apply(action.clone());
        assert_eq!(m.ui.tuned, None, "{action:?}");
    }
    // Escape shuts it and nothing else, and the keyboard goes back to the row
    let mut m = opened();
    let fx = m.apply(Action::Flow(Act::Escape));
    assert_eq!(fx, [Effect::FocusRow("farz".into())]);
    assert_eq!((m.ui.tuned.as_deref(), m.ui.open), (None, Some(Panel::Graphics)));
    // a click elsewhere leaves it open
    let mut m = opened();
    m.apply(Action::Flip("hide".into()));
    assert!(open(&m));
}

/// One drawer at a time.
#[test]
fn opening_a_second_drawer_shuts_the_first() {
    let shader = json!({"id": "shader", "line": "x", "from": 0, "to": 2, "step": 1,
        "at": {"low": 0, "med": 1, "high": 2}});
    let mut m = on_detail(load(setup(json!([far(), shader]), |_| {})));
    tune(&mut m);
    m.apply(Action::Tune("shader".into()));
    assert_eq!(m.ui.tuned.as_deref(), Some("shader"));
    assert!(!open(&m));
}

/// An open picture keeps the named choices on its two sides.
#[test]
fn a_number_of_ones_own_has_no_picture_of_its_own() {
    let mut m = on_detail(model());
    let have = [(
        "farz".to_string(),
        vec!["6000".to_string(), "default".to_string()],
    )];
    m.apply(Action::Pictures(Pictures(have.into())));
    let before = row(&m, "farz").sides.unwrap();
    exact(&mut m, 15);
    assert_eq!(before.right, Some(Val::text("default")));
    assert_eq!(row(&m, "farz").sides, Some(before));
}

/// A pack with `exact` comes in while the window is open.
#[test]
fn a_pack_with_exact_arriving_live_keeps_every_pick() {
    let update = |m: &mut Model, to: Value| {
        let update = Update {
            state: "pack".into(),
            ..Update::default()
        };
        let setup = Some(Box::new(serde_json::from_value(to).unwrap()));
        m.apply(Action::Flow(Act::Update { update, setup }));
    };
    // 7500 is in the game, which a pack without a stretch calls "Yours"
    let game = |farz: &'static str| {
        move |s: &mut Value| {
            s["choices"]["farz"] = json!(farz);
            s["yours"]["farz"] = json!("7500");
        }
    };
    let mut m = on_detail(load(setup(Value::Null, game("keep"))));
    pick(&mut m, "shader", "high");
    pick(&mut m, "filter", "a16");
    update(&mut m, setup(json!([far()]), game("=7500")));
    assert_eq!(at(&m, "farz"), "=7500");
    assert_eq!(
        (at(&m, "shader"), at(&m, "filter")),
        ("high".into(), "a16".into())
    );
    assert_eq!(m.in_game("farz").as_deref(), Some("=7500"));
    assert_eq!(
        choices(&m),
        ["!6000", "*7500 (about \u{2212}1% FPS)", "Game's own"]
    );
    let kept = m.unsaved().unwrap();
    assert!(kept.get("farz").is_none(), "{kept}");

    // a later one that drops the stretch: the value stays as the player's own
    update(&mut m, setup(Value::Null, game("keep")));
    assert_eq!(at(&m, "farz"), "keep");
    assert_eq!(
        choices(&m),
        ["!6000", "Game's own (about \u{2212}3%)", "*Yours: 7500"]
    );
    assert_eq!(
        (at(&m, "shader"), at(&m, "filter")),
        ("high".into(), "a16".into())
    );

    // a pick that was not installed and that no stretch takes any more gives way to what the game has
    let mut m = on_detail(model());
    exact(&mut m, 50);
    let mut narrow = far();
    narrow["to"] = json!(8000);
    update(&mut m, setup(json!([narrow]), |_| {}));
    assert_eq!(at(&m, "farz"), "6000");
    assert_eq!(m.unsaved(), None);
}

/// The share code, then the rows of every tab and part of Graphics, without the arrow and its drawer.
fn everything(mut m: Model) -> Vec<String> {
    let mut seen = vec![m.share_code()];
    let mut shot = |m: &Model| {
        let mut view = m.view();
        for r in view.rows.iter_mut().flat_map(|p| &mut p.rows) {
            if let Control::Choice(c) = &mut r.control {
                c.tune = None;
            }
        }
        seen.push(serde_json::to_string(&view.rows).unwrap());
    };
    for panel in [Panel::Map, Panel::Network, Panel::Sound, Panel::Mods] {
        m.apply(Action::Toggle(panel));
        shot(&m);
    }
    m.apply(Action::Toggle(Panel::Graphics));
    for part in [GraphicsPart::Main, GraphicsPart::Detail, GraphicsPart::More] {
        m.apply(Action::Part(part));
        shot(&m);
    }
    seen
}

#[test]
fn a_pack_without_exact_has_the_same_rows_and_codes() {
    let without = everything(load(setup(Value::Null, |_| {})));
    assert_eq!(everything(load(setup(json!([]), |_| {}))), without);
    // at a named choice a stretch changes nothing but the arrow, in the rows or in the code
    assert_eq!(everything(model()), without);
}

/// The hero voices: a box beside the slider, only with a pack that has finer steps than the four.
#[test]
fn the_voices_have_a_box_with_finer_steps() {
    let voice = |m: &Model| match row(m, "voice").control {
        Control::Choice(c) => c,
        _ => panic!("no row of choices"),
    };
    let drawer = |m: &Model| voice(m).tune.expect("a drawer");
    let mut m = model();
    m.apply(Action::Toggle(Panel::Sound));
    // four values: each has its plate, and there is nothing to type
    assert!(voice(&m).tune.is_none());
    assert_eq!(voice(&m).options.len(), 4);
    let mut m = load(setup(Value::Null, |s| {
        let step = |n: i32| json!({"id": n, "label": format!("{n}%"), "tip": ""});
        let steps: Vec<Value> = (5..=20).map(|n| step(n * 5)).collect();
        let mods = s["choiceMods"].as_array_mut().unwrap();
        mods.retain(|c| c["id"] != "voice");
        mods.push(
            json!({"mod": "Voice lines", "id": "voice", "name": "Hero voices", "tab": "sound",
            "rec": 100, "recommended": false, "options": steps}),
        );
    }));
    m.apply(Action::Toggle(Panel::Sound));
    let plates: Vec<String> = voice(&m).options.iter().map(|o| o.label.clone()).collect();
    assert_eq!(plates, ["25%", "50%", "100%"]);
    let entry = drawer(&m);
    assert_eq!((entry.min, entry.max, entry.refused), (25.0, 100.0, None));
    let typed = |m: &mut Model, text: &str| {
        m.apply(Action::ExactTyped {
            id: "voice".into(),
            text: text.into(),
        });
    };
    typed(&mut m, "68%");
    assert_eq!(drawer(&m).text, "70%");
    // a value without a plate takes the place of the nearest name that isn't Deadlock's own
    let plates: Vec<String> = voice(&m).options.iter().map(|o| o.label.clone()).collect();
    assert_eq!(plates, ["25%", "70%", "100%"]);
    typed(&mut m, "24");
    assert_eq!(drawer(&m).refused.as_deref(), Some("25 to 100 only"));
    assert_eq!(drawer(&m).text, "70%");
    m.apply(Action::FovTyping);
    typed(&mut m, "");
    assert_eq!(drawer(&m).refused, None);
}

/// "Copy setup" as the window does it.
fn copied(m: &mut Model) -> String {
    m.apply(Action::Toggle(Panel::Full));
    let fx = m.apply(Action::Flow(Act::Link(Link::Copy)));
    let text = fx.into_iter().find_map(|e| match e {
        Effect::Copy { text, .. } => Some(text),
        _ => None,
    });
    text.expect("a text for the clipboard")
}

/// "Paste setup", then "Use this setup". What the window said before the second press.
fn pasted(m: &mut Model, text: &str) -> String {
    m.apply(Action::Flow(Act::Paste(Some(text.to_string()))));
    let panel = m.view().main.panel.expect("the pasted setup");
    let said = serde_json::to_string(&panel).unwrap();
    m.apply(Action::Flow(Act::Link(Link::Use)));
    said
}

#[test]
fn a_share_code_carries_a_number_of_ones_own() {
    let mut from = model();
    let plain = copied(&mut from);
    pick(&mut from, "farz", "=7500");
    let code = copied(&mut from);
    assert_ne!(code, plain);

    // into the same app
    let mut to = model();
    pick(&mut to, "farz", "default");
    let said = pasted(&mut to, &code);
    assert!(said.contains("7500") && !said.contains("Left out"), "{said}");
    assert_eq!(at(&to, "farz"), "=7500");
    assert_eq!(to.share_code(), code);

    // into one whose pack has no stretch: the named choice, and two things it does not have
    let mut to = load(setup(Value::Null, |_| {}));
    pick(&mut to, "farz", "default");
    let said = pasted(&mut to, &code);
    assert!(said.contains("2 picks your pack doesn't have."), "{said}");
    assert_eq!(at(&to, "farz"), "6000");

    // a code without a number of one's own takes one back to its choice
    let mut to = model();
    pick(&mut to, "farz", "=7500");
    let said = pasted(&mut to, &plain);
    assert!(!said.contains("Left out"), "{said}");
    assert_eq!(at(&to, "farz"), "6000");

    // a pasted number is given back by "Put mine back"
    let mut to = model();
    pick(&mut to, "farz", "=9000");
    pasted(&mut to, &code);
    assert_eq!(at(&to, "farz"), "=7500");
    to.apply(Action::Flow(Act::Link(Link::Mine)));
    assert_eq!(at(&to, "farz"), "=9000");
}

/// What the code says beside the number is the closest named choice, the recommended one of two as close.
#[test]
fn a_code_names_the_closest_choice() {
    let two = json!({"id": "farz", "line": "r_farz", "from": 6000, "to": 12000, "step": 100,
        "at": {"6000": 6000, "default": 12000}});
    let without = |n: &str| {
        let mut m = load(setup(json!([two]), |_| {}));
        pick(&mut m, "farz", n);
        let code = m.share_code();
        let mut to = load(setup(Value::Null, |_| {}));
        pasted(&mut to, &code);
        at(&to, "farz")
    };
    assert_eq!(without("=8000"), "6000");
    assert_eq!(without("=9000"), "6000");
    assert_eq!(without("=10000"), "default");
}

/// The list of everything an install puts in names the number.
#[test]
fn the_full_list_says_the_number() {
    let mut m = load(setup(json!([far()]), |s| {
        s["choices"]["farz"] = json!("=7500");
    }));
    m.apply(Action::Toggle(Panel::Full));
    // with the pack in the game what stays as it is waits behind "Show it"
    let show = m
        .view()
        .main
        .panel
        .unwrap()
        .blocks
        .into_iter()
        .find_map(|b| match b {
            Block::Lead { link, .. } => link,
            _ => None,
        });
    if let Some(link) = show {
        m.apply(Action::Flow(Act::Link(link.act)));
    }
    let panel = m.view().main.panel.unwrap();
    let said = panel.blocks.iter().any(|b| {
        let Block::Say(say) = b else { return false };
        say.body
            .iter()
            .any(|p| matches!(p, Piece::Chip(c) if plain(&c.pieces) == "Draw distance 7500"))
    });
    assert!(said, "{panel:?}");
}
