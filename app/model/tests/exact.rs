//! Exact values: the manifest's `exact`, a number of one's own as a pick, and what the window shows of it.

use dlpack_model::flow::text::{Piece, plain};
use dlpack_model::flow::{Act, Block, Link};
use dlpack_model::{Action, Model, Panel, Picks, Val};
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
fn a_number_of_ones_own_counts_the_smaller_figure() {
    let mut m = drawn();
    assert_eq!(figures(&mut m).0, "about +76% FPS");
    pick(&mut m, "farz", "=7500");
    let (heading, changes) = figures(&mut m);
    assert_eq!(heading, "about +69% FPS");
    assert_eq!(changes, ["Draw distance 7500 | 0 to \u{2212}3.8% FPS"]);
    // the last digit is that of the game's own distance
    let own = m.pack.config_fps(&m.s, &[]);
    pick(&mut m, "farz", "default");
    assert_eq!(own.to_bits(), m.pack.config_fps(&m.s, &[]).to_bits());
}

#[test]
fn a_pack_without_figures_claims_none_for_a_number_of_ones_own() {
    let mut m = load(setup(json!([far()]), |s| {
        s["estimate"] = Value::Null;
    }));
    pick(&mut m, "farz", "=7500");
    assert_eq!(figures(&mut m).1, ["Draw distance 7500"]);
}
