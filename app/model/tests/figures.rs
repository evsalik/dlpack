//! The FPS figures at the rows: all of them come from the pack. `measured-1080.json` is the engine's answer with
//! pack 6.7.1, the first one with measured figures.

use dlpack_model::flow::text::plain;
use dlpack_model::view::{Control, RowKey};
use dlpack_model::{Action, Group, Model, Panel, Val};
use serde_json::{Value, json};

fn model(change: impl Fn(&mut Value)) -> Model {
    let mut setup: Value = serde_json::from_str(include_str!("setups/measured-1080.json")).unwrap();
    change(&mut setup);
    let mut model = Model::new();
    model.apply(Action::Load {
        setup: Box::new(serde_json::from_value(setup).unwrap()),
        picks: None,
    });
    model
}

/// The same PC with a pack that says nothing of FPS anywhere.
fn bare(setup: &mut Value) {
    setup["rowFigures"] = json!({});
    setup["measured"] = Value::Null;
    setup["estimate"] = Value::Null;
    setup["figures"] = json!([]);
    for switch in setup["switches"].as_array_mut().unwrap() {
        switch["fps"] = Value::Null;
    }
    for row in ["low", "light"] {
        setup["mapMods"][row]["fps"] = Value::Null;
    }
}

/// The labels at the rows of a tab: the row, or the row and its choice, and what stands there.
fn labels(model: &mut Model, panel: Panel) -> Vec<(String, String)> {
    model.apply(Action::Toggle(panel));
    let rows = model.view().rows.expect("a tab with rows is open").rows;
    let mut out = Vec::new();
    for row in rows {
        let name = match row.key {
            RowKey::Setting(name) | RowKey::Mod(name) => name,
            _ => continue,
        };
        match row.control {
            Control::Switch(s) => out.extend(s.gain.map(|g| (name, g))),
            Control::Choice(c) => {
                for o in c.options {
                    out.extend(o.gain.map(|g| (format!("{name} {}", o.value), g)));
                }
            }
            _ => {}
        }
    }
    model.apply(Action::Toggle(panel));
    out
}

fn those(list: &[(&str, &str)]) -> Vec<(String, String)> {
    list.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect()
}

/// The small heading over the switches for what the pack hides.
fn heading(model: &mut Model) -> String {
    model.apply(Action::Toggle(Panel::Graphics));
    let rows = model.view().rows.expect("the tab is open").rows;
    let head = rows.into_iter().find(|r| r.key == RowKey::SeeHead);
    match head.expect("a heading").control {
        Control::Part(text) => text,
        other => panic!("{other:?}"),
    }
}

#[test]
fn every_figure_is_the_packs() {
    let mut m = model(|s| {
        s["rowFigures"] = json!({
            "textures": {"4": {"fps": 0, "measured": true}, "0": {"fps": -2, "measured": true}},
            "filter": {"bi": {"fps": 0, "measured": true}, "a16": {"fps": -1.24, "measured": true}},
            "shader": {"low": {"fps": 0, "measured": true}, "high": {"fps": -6, "measured": false}},
            "snow": {"off": {"fps": 1.5, "measured": true}},
            "hide": {"off": {"fps": 1.1, "measured": true}},
            "light": {"game": {"fps": -2, "measured": true}}
        });
        s["estimate"] = json!({"base": 20, "farz": 3, "ext": 1.5});
    });
    let graphics = [
        // its three parts together, and one of them is an estimate
        ("preset qual", "about −9% FPS"),
        ("textures 0", "−2% FPS"),
        ("filter a16", "−1.2% FPS"),
        // the pack says nothing of the middle one, so the window's own stands
        ("shader med", "about −2% FPS"),
        ("shader high", "about −6% FPS"),
        ("farz 6000", "about +4.5% FPS"),
        ("see-far", "−6% FPS"),
        ("see-heroes", "no FPS cost"),
        ("see-effects", "no FPS cost"),
        ("see-glow", "no FPS cost"),
    ];
    assert_eq!(labels(&mut m, Panel::Graphics), those(&graphics));
    let map = [
        ("light game", "−2% FPS"),
        ("light brighter", "+2.1% FPS"),
        ("low", "+1.4% FPS"),
        ("snow off", "+1.5% FPS"),
        ("hide", "−1.1% FPS"),
    ];
    assert_eq!(labels(&mut m, Panel::Map), those(&map));
    // the words for a missing figure go where there is one
    let tip = |row: &str, v: &str| {
        let row = m.pack.by(row).unwrap();
        row.opts.iter().find(|o| o.id.is(v)).unwrap().tip.clone()
    };
    assert_eq!(tip("snow", "off"), "No snow at all.");
}

#[test]
fn a_pack_without_figures_leaves_the_windows_own() {
    let mut m = model(bare);
    let graphics = [
        ("filter a16", "about −1% FPS"),
        ("shader med", "about −2% FPS"),
        ("shader high", "about −4% FPS"),
        ("farz 6000", "about +3% FPS"),
    ];
    assert_eq!(labels(&mut m, Panel::Graphics), those(&graphics));
    let map = [("light brighter", "+2.1% FPS"), ("low", "+1.4% FPS")];
    assert_eq!(labels(&mut m, Panel::Map), those(&map));
    assert_eq!(heading(&mut m), "Show more (costs FPS)");
}

#[test]
fn what_was_measured_as_nothing_says_so_only_where_one_expects_fps() {
    let mut m = model(|s| {
        for m in s["mods"].as_array_mut().unwrap() {
            m["fps"] = json!("0");
        }
        for row in ["low", "light"] {
            s["mapMods"][row]["fps"] = json!("0");
        }
        s["rowFigures"] = json!({"filter": {"a16": {"fps": 0.04, "measured": true}}});
    });
    let map = labels(&mut m, Panel::Map);
    assert_eq!(map, those(&[("low", "no FPS gain")]));
    let filter = m.pack.by("filter").unwrap();
    assert!(filter.opts.iter().all(|o| o.fps.is_none()));
    let mods = labels(&mut m, Panel::Mods);
    assert!(!mods.is_empty() && mods.iter().all(|(_, said)| said == "no FPS gain"));
    for (name, _) in mods {
        assert_eq!(m.pack.mod_named(&name).unwrap().group, Group::Fps, "{name}");
    }
}

#[test]
fn the_heading_says_costs_fps_while_all_of_them_do() {
    let of = |figures: [Value; 4]| {
        heading(&mut model(|s| {
            for (switch, fps) in s["switches"].as_array_mut().unwrap().iter_mut().zip(&figures) {
                switch["fps"] = fps.clone();
            }
        }))
    };
    let all = "Show more (costs FPS)";
    assert_eq!(of([json!(-6), json!(-1), json!(-0.5), json!(-2)]), all);
    // one without a figure is no reason to take it back
    assert_eq!(of([json!(-6), Value::Null, Value::Null, Value::Null]), all);
    assert_eq!(of([json!(-6), json!(0), json!(-0.5), json!(-2)]), "Show more");
    assert_eq!(of([json!(-6), json!(0.7), json!(-0.5), json!(-2)]), "Show more");
}

/// The words of a text, whatever they look like.
fn words(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Array(l) => l.iter().map(words).collect(),
        Value::Object(o) => o.values().map(words).collect(),
        _ => String::new(),
    }
}

/// What the full list says at a name, line by line.
fn listed(m: &mut Model, name: &str) -> Vec<String> {
    m.apply(Action::Toggle(Panel::Full));
    let panel = serde_json::to_value(m.view().main.panel).unwrap();
    m.apply(Action::Toggle(Panel::Full));
    let blocks = panel["blocks"].as_array().unwrap();
    let say = blocks.iter().find(|b| b["say"]["name"] == name);
    say.map_or_else(Vec::new, |b| {
        b["say"]["body"].as_array().unwrap().iter().map(words).collect()
    })
}

fn percent(m: &Model) -> Option<f64> {
    m.total().map(|x| (x * 10000.0).round() / 100.0)
}

/// What stands beside Install, and what it says when it is pointed at.
fn beside(m: &Model) -> (String, String) {
    let main = m.view().main;
    (plain(&main.total), main.total_tip)
}

fn pick(m: &mut Model, id: &str, value: &str) {
    let on = m.pack.by(id).is_some_and(|d| d.toggle);
    m.apply(if on {
        Action::Flip(id.to_string())
    } else {
        Action::Pick {
            id: id.to_string(),
            value: Val::text(value),
        }
    });
}

/// What is recommended, with the first measured pack: 1.296 for the settings, 1.03 for the draw distance, and the
/// five mods with a figure, one times the other.
#[test]
fn all_figures_multiply() {
    let mut m = model(|_| {});
    assert_eq!(percent(&m), Some(76.18));
    let source = "Measured on one PC, the mods by CompLock. Yours can differ.";
    assert_eq!(
        listed(&mut m, "FPS"),
        ["About +76% against the plain game", source]
    );
    let own = "About +33% FPS by themselves, part of the total above";
    assert_eq!(listed(&mut m, "Config files"), [own]);
    // 1.7618 x 0.94, and not 76.18 less 6
    pick(&mut m, "see-far", "on");
    assert_eq!(percent(&m), Some(65.61));
    // x 0.96
    pick(&mut m, "shader", "high");
    assert_eq!(percent(&m), Some(58.98));
    // and / 1.03
    pick(&mut m, "farz", "off");
    assert_eq!(percent(&m), Some(54.35));
}

/// A control of the pack with a third position is a row of choices, each with its figure, and the total counts the
/// one that is picked.
#[test]
fn a_row_of_three_counts_what_is_picked() {
    let mut m = model(|s| {
        s["switches"][0]["choices"] = json!([
            {"id": "off", "label": "Pack", "tip": "as it is."},
            {"id": "fewer", "label": "Most FPS", "tip": "gone sooner."},
            {"id": "on", "label": "Game's own", "tip": "as in the game."}
        ]);
        s["rowFigures"]["see-far"] = json!({
            "fewer": {"fps": 3, "measured": false}, "on": {"fps": -6, "measured": false}
        });
    });
    let far: Vec<_> = labels(&mut m, Panel::Graphics)
        .into_iter()
        .filter(|(name, _)| name.starts_with("see-far"))
        .collect();
    assert_eq!(
        far,
        those(&[
            ("see-far fewer", "about +3% FPS"),
            ("see-far on", "about −6% FPS")
        ])
    );
    assert_eq!(percent(&m), Some(76.18));
    pick(&mut m, "see-far", "fewer");
    assert_eq!(percent(&m), Some(81.46));
    pick(&mut m, "see-far", "on");
    assert_eq!(percent(&m), Some(65.61));
}

/// The rows of the map say their figures themselves, so "Config files" leaves them out. Snow lies on the simple map
/// only.
#[test]
fn the_map_counts_but_not_as_config_files() {
    let mut m = model(|s| {
        s["rowFigures"] = json!({
            "snow": {"off": {"fps": 10, "measured": true}},
            "light": {"game": {"fps": -20, "measured": true}}
        });
    });
    let own = listed(&mut m, "Config files");
    pick(&mut m, "snow", "off");
    assert_eq!(percent(&m), Some(93.79));
    pick(&mut m, "light", "game");
    // 1.938 x 0.8 / 1.021: the mod for the light is out
    assert_eq!(percent(&m), Some(51.85));
    assert_eq!(listed(&mut m, "Config files"), own);
    pick(&mut m, "low", "off");
    // 1.5185 / 1.1 / 1.014
    assert_eq!(percent(&m), Some(36.14));
}

/// Without any figure there is no number. Only a pack that was measured can say that it makes no difference.
#[test]
fn only_a_measured_pack_makes_no_difference() {
    let none = |s: &mut Value| {
        bare(s);
        s["estimate"] = json!({"base": 0, "farz": 0, "ext": 0});
    };
    let mut m = model(none);
    assert_eq!(percent(&m), None);
    assert!(listed(&mut m, "FPS").is_empty());
    let mut m = model(|s| {
        none(s);
        s["measured"] = json!("On our PC.");
    });
    assert_eq!(percent(&m), Some(0.0));
    let same = "About the same as the plain game";
    assert_eq!(listed(&mut m, "FPS"), [same, "On our PC."]);
    // a pack that was measured but does not say how
    let mut m = model(|s| s["measured"] = json!(""));
    let old = "From CompLock's tests and our estimate for the settings, not measured on this PC";
    assert_eq!(listed(&mut m, "FPS")[1], old);
}

/// What stands beside Install counts from the game as it is now, the total from the plain game.
#[test]
fn the_figure_counts_from_the_game() {
    // the game has all but the particle limit: 1.7618 / 1.184
    let mut m = model(|s| s["fpsNow"] = json!(1.761_787 / 1.184 - 1.0));
    let tip = "Against your game as it is now. In all about +76% against the plain game";
    assert_eq!(beside(&m), ("about +18% FPS".into(), tip.into()));
    let source = "Measured on one PC, the mods by CompLock. Yours can differ.";
    assert_eq!(
        listed(&mut m, "FPS"),
        [
            "About +18% against your game as it is now",
            "About +76% against the plain game",
            source
        ]
    );

    // it has all of it: worked out by the engine, and off by what a sum in another order is off
    let mut m = model(|s| s["fpsNow"] = json!(0.761_787_3));
    assert_eq!(beside(&m), ("same FPS as now".into(), tip.into()));
    assert_eq!(listed(&mut m, "FPS")[0], "About the same as in your game now");
    pick(&mut m, "see-far", "on");
    let tip = "Against your game as it is now. In all about +66% against the plain game";
    assert_eq!(beside(&m), ("about −6% FPS".into(), tip.into()));

    // nothing of the pack is in the game
    let m = model(|s| s["fpsNow"] = Value::Null);
    let plain = "Against the plain game";
    assert_eq!(beside(&m), ("about +76% FPS".into(), plain.into()));
}

/// A pack whose settings were measured by themselves: "Config files" says that figure, the total stays the sum of
/// the estimate and the mods, and what is picked still moves the row.
#[test]
fn config_files_says_what_was_measured_by_itself() {
    let mut m = model(|setup| setup["config"] = json!(32.8));
    assert_eq!(percent(&m), Some(76.18));
    // 1.296 x 1.03 is what the pack's figures make of the settings: the row shows 32.8 in its place
    let own = "About +33% FPS by themselves, part of the total above";
    assert_eq!(listed(&mut m, "Config files"), [own]);

    // a total made of a smaller estimate, as overlapping mod figures need it, leaves the row where it was
    let mut m = model(|setup| {
        setup["config"] = json!(32.8);
        setup["estimate"]["base"] = json!(21.2);
    });
    assert_eq!(listed(&mut m, "Config files"), [own]);
    // and / 1.03
    pick(&mut m, "farz", "off");
    let without = "About +29% FPS by themselves, part of the total above";
    assert_eq!(listed(&mut m, "Config files"), [without]);
}

/// The line that says who measured stands over a list only where it holds for every figure in it.
#[test]
fn who_measured_is_not_said_over_another_tests_figure() {
    let line = "Measured on one PC. Yours can differ.";
    let with = |setup: &mut Value| {
        setup["measured"] = json!(line);
        setup["elsewhere"] = json!(["Brighter lighting"]);
    };
    let mut m = model(with);
    assert!(!listed(&mut m, "FPS").contains(&line.to_string()));
    pick(&mut m, "light", "game");
    assert!(listed(&mut m, "FPS").contains(&line.to_string()));
}
