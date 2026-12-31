//! One control for every amount: two or three named values in the row, the picked one opens the slider. On a
//! pack with the four rows of values, with made-up figures.

use dlpack_model::view::{ChoiceView, Control, RowKey, RowView, TuneView};
use dlpack_model::{Action, GraphicsPart, Model, Panel, Picks, Val};
use serde_json::{Value, json};

fn step(id: &str, label: &str, tip: &str, end: bool) -> Value {
    json!({"id": id, "label": label, "tip": tip, "end": end})
}

fn row(id: &str, name: &str, start: &str, positions: Value) -> Value {
    json!({"id": id, "name": name, "tip": "A row.", "tab": "detail", "start": start, "positions": positions})
}

/// +76 % as recommended, the draw distance giving 4 % of it.
fn setup(overlap: f64) -> Value {
    let mut s: Value = serde_json::from_str(include_str!("setups/measured-1080.json")).unwrap();
    s["estimate"] = json!({"base": 28.2227, "farz": 3, "ext": 1});
    s["switches"].as_array_mut().unwrap().retain(|x| x["id"] != "far");
    s["steps"] = json!([
        row(
            "far",
            "Small things far away",
            "off",
            json!([
                step("half", "0.5x", "Crates and troopers vanish sooner.", false),
                step("off", "1.0x", "What looks small is not drawn.", false),
                step("on", "Game's own", "Crates stay visible farther away.", true),
            ])
        ),
        row(
            "smooth",
            "Effect smoothness",
            "full",
            json!([
                step("30", "30", "Effects can lag behind.", false),
                step("60", "60", "No difference seen.", false),
                step("full", "Every frame", "Effects move with every frame.", false),
            ])
        ),
        row(
            "fxfar",
            "Effects far away",
            "all",
            json!([
                step("2500", "2500", "Effects farther away are not drawn.", false),
                step("all", "All", "Every effect is drawn.", false),
            ])
        ),
    ]);
    for (id, at) in [("smooth", "full"), ("fxfar", "all")] {
        s["choices"]["see"][id] = json!(at);
    }
    s["rows"]["farz"] = json!({"end": true, "named": [{"id": "3500", "tip": "Far buildings are cut off."}]});
    s["overlap"] = json!(overlap);
    // the named distance comes with what it gives over the game's own: 4 % and then 5.8 %
    let figure = |fps: f64| json!({"fps": fps, "measured": true});
    s["rowFigures"]["farz"] = json!({"3500": figure(100.0 * (1.04 * 1.058 - 1.0))});
    s["rowFigures"]["see-far"] = json!({"half": figure(6.5), "on": figure(-6.0)});
    s["rowFigures"]["see-smooth"] = json!({"30": figure(4.1), "60": figure(3.3)});
    s["rowFigures"]["see-fxfar"] = json!({"2500": figure(1.6)});
    s["exact"] = json!([
        {"id": "farz", "line": "r_farz", "from": 3500, "to": 12000, "step": 100, "codeFrom": 6000,
         "at": {"3500": 3500, "6000": 6000}, "last": "default"},
        {"id": "far", "line": "r_size_cull_threshold", "from": 0.5, "to": 2, "step": 0.1, "unit": "x",
         "at": {"half": 0.5, "off": 1, "on": 2}, "gains": {"0.67": 5.1}},
        {"id": "smooth", "line": "r_particle_min_timestep", "from": 30, "to": 120, "step": 10,
         "at": {"30": 30, "60": 60}, "last": "full"},
        {"id": "fxfar", "line": "r_particle_max_draw_distance", "from": 2500, "to": 10000, "step": 100,
         "at": {"2500": 2500}, "last": "all"},
    ]);
    s
}

fn load(setup: Value, picks: Option<Picks>) -> Model {
    let mut m = Model::new();
    m.apply(Action::Load {
        setup: Box::new(serde_json::from_value(setup).unwrap()),
        picks: picks.map(Box::new),
    });
    m.apply(Action::Toggle(Panel::Graphics));
    m.apply(Action::Part(GraphicsPart::Detail));
    m
}

fn model() -> Model {
    load(setup(0.5), None)
}

fn view(m: &Model, id: &str) -> RowView {
    let key = RowKey::Setting(id.to_string());
    let panel = m.view().rows.expect("a tab is open");
    panel.rows.into_iter().find(|r| r.key == key).expect("the row")
}

fn choice(m: &Model, id: &str) -> ChoiceView {
    match view(m, id).control {
        Control::Choice(c) => c,
        other => panic!("{id}: {other:?}"),
    }
}

/// The row as it reads: "*" on the picked plate, the figure behind.
fn reads(m: &Model, id: &str) -> String {
    let plate = |o: dlpack_model::view::OptionView| {
        let mark = if o.picked { "*" } else { "" };
        let figure = o.gain.map_or(String::new(), |g| format!(" {g}"));
        format!("{mark}{}{figure}", o.label)
    };
    choice(m, id)
        .options
        .into_iter()
        .map(plate)
        .collect::<Vec<_>>()
        .join(" | ")
}

fn drawer(m: &Model, id: &str) -> TuneView {
    *choice(m, id).tune.expect("a drawer")
}

fn put(m: &mut Model, id: &str, place: usize) {
    m.apply(Action::Exact { id: id.into(), place });
}

fn pick(m: &mut Model, id: &str, value: &str) {
    m.apply(Action::Pick {
        id: id.into(),
        value: Val::text(value),
    });
}

/// The whole per cent of the heading.
fn total(m: &Model) -> i64 {
    (100.0 * m.total().expect("a figure")).round() as i64
}

#[test]
fn the_rows_at_rest() {
    let m = model();
    assert_eq!(reads(&m, "farz"), "3500 +6% | *6000");
    assert_eq!(reads(&m, "see-far"), "0.5x +7% | *1.0x");
    assert_eq!(reads(&m, "see-smooth"), "30 +4% | 60 +3% | *Every frame");
    assert_eq!(reads(&m, "see-fxfar"), "2500 +2% | *All");
    let rows = m.view().rows.unwrap().rows;
    let seen: Vec<String> = rows.iter().filter(|r| r.shown).map(|r| r.name.clone()).collect();
    assert_eq!(
        seen[1..],
        [
            "Filtering",
            "Shader detail",
            "Processor type",
            "Draw distance",
            "Small things far away",
            "Effect smoothness",
            "Effects far away"
        ]
    );
    assert_eq!(total(&m), 76);
}

#[test]
fn a_measured_value_says_its_figure_and_one_between_two_says_about() {
    let mut m = model();
    for (row, place, says) in [
        ("see-far", 0, "*0.5x +7% FPS"),
        ("see-far", 2, "*0.7x about +5% FPS"),
        ("see-far", 4, "*0.9x about +2% FPS"),
        ("see-smooth", 3, "*60 +3% FPS"),
        ("see-smooth", 6, "*90 about +2% FPS"),
    ] {
        put(&mut m, row, place);
        assert!(reads(&m, row).contains(says), "{row} {place}: {}", reads(&m, row));
    }
}

#[test]
fn the_heading_counts_the_largest_gain_in_full_and_the_others_in_part() {
    let mut m = model();
    put(&mut m, "see-far", 0);
    assert_eq!(total(&m), 87);
    put(&mut m, "see-far", 2);
    assert_eq!(total(&m), 84);
    for (overlap, both) in [(0.5, 91), (0.0, 87), (1.0, 95)] {
        let mut m = load(setup(overlap), None);
        put(&mut m, "see-far", 0);
        put(&mut m, "see-smooth", 0);
        assert_eq!(total(&m), both, "overlap {overlap}");
    }
}

#[test]
fn the_games_own_is_the_sliders_end_and_stands_in_the_row_while_it_is_picked() {
    let mut m = model();
    let at_rest = total(&m);
    // the end of the draw distance's slider is the last stop, that of "Small things" its last number
    let end = drawer(&m, "farz").places;
    put(&mut m, "farz", end);
    assert_eq!(reads(&m, "farz"), "6000 | *Game's own about \u{2212}4% FPS");
    assert!(total(&m) < at_rest);
    m.apply(Action::Tune("see-far".into()));
    put(&mut m, "see-far", 15);
    assert_eq!(reads(&m, "see-far"), "1.0x | *Game's own \u{2212}6% FPS");
    let hint = view(&m, "see-far").hint.line();
    assert!(hint.starts_with("Game's own: Crates stay"), "{hint}");
    // shut, and read again as a new start reads it: still the picked plate
    m.apply(Action::Tune("see-far".into()));
    let again = load(setup(0.5), Some(m.s.clone()));
    assert_eq!(reads(&again, "see-far"), "1.0x | *Game's own \u{2212}6% FPS");
    assert_eq!(reads(&again, "farz"), "6000 | *Game's own about \u{2212}4% FPS");
    pick(&mut m, "farz", "6000");
    pick(&mut m, "see-far", "off");
    assert_eq!(reads(&m, "farz"), "3500 +6% | *6000");
    assert_eq!(reads(&m, "see-far"), "0.5x +7% | *1.0x");
    assert_eq!(total(&m), at_rest);
}

#[test]
fn a_number_of_ones_own_takes_the_place_of_a_name() {
    let mut m = model();
    let farz = |n: f64| (n as usize - 3500) / 100;
    put(&mut m, "farz", farz(8000.0));
    assert!(reads(&m, "farz").starts_with("6000 | *8000 about \u{2212}1% FPS"));
    put(&mut m, "farz", farz(5000.0));
    assert!(
        reads(&m, "farz").starts_with("*5000 about +"),
        "{}",
        reads(&m, "farz")
    );
    assert!(reads(&m, "farz").ends_with("| 6000"));
    put(&mut m, "see-smooth", 6);
    assert_eq!(reads(&m, "see-smooth"), "30 | *90 about +2% FPS | Every frame");
    put(&mut m, "see-fxfar", 17);
    assert!(
        reads(&m, "see-fxfar").starts_with("*4200 about +"),
        "{}",
        reads(&m, "see-fxfar")
    );
    assert!(reads(&m, "see-fxfar").ends_with("| All"));
    // every place of every slider: never more plates than at rest
    for (row, rest) in [("farz", 2), ("see-far", 2), ("see-smooth", 3), ("see-fxfar", 2)] {
        let t = drawer(&m, row);
        for place in 0..=t.end() {
            put(&mut m, row, place);
            assert_eq!(
                choice(&m, row).options.len(),
                rest,
                "{row} at {place}: {}",
                reads(&m, row)
            );
        }
    }
}

#[test]
fn the_heading_moves_one_way_along_a_slider() {
    let mut m = model();
    for row in ["farz", "see-far", "see-smooth", "see-fxfar"] {
        let t = drawer(&m, row);
        let before = m.s.clone();
        let mut last = f64::INFINITY;
        for place in 0..=t.end() {
            put(&mut m, row, place);
            let now = m.total().expect("a figure");
            assert!(now <= last + 1e-9, "{row} at {place}: {now} after {last}");
            last = now;
        }
        m.s = before;
    }
}

#[test]
fn a_share_code_counts_the_places_from_6000() {
    let m = model();
    let exact = m.pack.by("farz").unwrap().exact.clone().unwrap();
    for (n, code) in [
        (6000.0, 0),
        (7500.0, 15),
        (12000.0, 60),
        (5900.0, 61),
        (3500.0, 85),
    ] {
        let place = exact.place(n).unwrap();
        assert_eq!(exact.coded(place), code, "{n}");
        assert_eq!(exact.decoded(code), Some(place), "{n}");
    }
    assert_eq!(exact.decoded(86), None);
    // and a code of an app that knows the slider from 6000 only says the same number here
    for n in [6100.0, 7500.0, 11900.0] {
        assert_eq!(exact.coded(exact.place(n).unwrap()), (n as usize - 6000) / 100);
    }
}
