//! The FPS figures at the rows: all of them come from the pack. `measured-1080.json` is the engine's answer with
//! pack 6.7.1, the first one with measured figures.

use dlpack_model::view::{Control, RowKey};
use dlpack_model::{Action, Group, Model, Panel};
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
        ("preset qual", "about -9% FPS"),
        ("textures 0", "-2% FPS"),
        ("filter a16", "-1.2% FPS"),
        // the pack says nothing of the middle one, so the window's own stands
        ("shader med", "about -2% FPS"),
        ("shader high", "about -6% FPS"),
        ("farz 6000", "about +4.5% FPS"),
        ("see-far", "-6% FPS"),
        ("see-heroes", "no FPS cost"),
        ("see-effects", "no FPS cost"),
        ("see-glow", "no FPS cost"),
    ];
    assert_eq!(labels(&mut m, Panel::Graphics), those(&graphics));
    let map = [
        ("light game", "-2% FPS"),
        ("light brighter", "+2.1% FPS"),
        ("low", "+1.4% FPS"),
        ("snow off", "+1.5% FPS"),
        ("hide", "-1.1% FPS"),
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
        ("filter a16", "about -1% FPS"),
        ("shader med", "about -2% FPS"),
        ("shader high", "about -4% FPS"),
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
