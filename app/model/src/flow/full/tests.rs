//! The page's runs (`full-*` in `tests/traces`) against this area alone. The clicks on the rows and the steps of an
//! install belong to other parts of the crate: here they are done by hand, in the few lines a run needs, so that the full list, the FPS total and the finished screen are held against the
//! page word for word whatever those parts do. `tests/runs.rs` replays the same runs through the whole model.

use crate::flow::as_page::as_page;

use super::*;
use crate::action::Action;
use crate::flow::{Act, News, Reply};
use crate::pack::Pack;
use crate::setup::Setup;
use serde_json::{Value, json};

/// The pack's rows and what is known of this PC.
fn read(model: &mut Model, setup: &Setup) {
    model.pack = Pack::read(setup, "").0;
    model.flow.world.whats_new = setup.whats_new.clone();
    model.flow.world.notes.clear();
}

/// One click on a row, as the page's click handler does it.
fn click(model: &mut Model, k: &str, x: &Value) {
    let name = x.as_str().unwrap_or("");
    let turn = |on: Option<&bool>| !on.copied().unwrap_or(false);
    let Model { pack, s, .. } = model;
    match k {
        "pick" => {
            let value: Val = serde_json::from_value(x["value"].clone()).expect("a value");
            pack.put(s, x["id"].as_str().expect("a row"), value);
        }
        "flip" => {
            let on = pack.value(s, name).is_some_and(|v| v.is("on"));
            pack.put(s, name, Val::text(if on { "off" } else { "on" }));
        }
        "mod" => {
            let on = turn(s.mods.get(name));
            s.mods.insert(name.to_string(), on);
            s.touched.insert(name.to_string(), true);
        }
        "skin" => {
            let on = turn(s.skins.get(name));
            s.skins.insert(name.to_string(), on);
        }
        "own" => {
            let on = turn(s.own.get(name));
            s.own.insert(name.to_string(), on);
        }
        _ => panic!("{k} is no click on a row"),
    }
    pack.follow(s);
}

/// An install has worked: its answer, and the game as it was read again, None when that failed.
fn installed(model: &mut Model, reply: Reply, setup: Option<Setup>) {
    if let Some(setup) = &setup {
        read(model, setup);
        // the own mods that are left may be named differently than before
        model.s.skins = setup.skins.iter().map(|k| (k.name.clone(), true)).collect();
    }
    model.flow.world.gain = reply.gain;
    model.flow.world.notes = reply.notes;
}

/// What this area shows, as JSON.
fn seen(model: &Model) -> Value {
    let main = serde_json::to_value(crate::flow::view(model)).expect("a view");
    let mut seen = json!({ "state": main["state"], "total": main["total"], "tabs": main["tabs"], "panel": main["panel"] });
    as_page(&mut seen, &|name| {
        model.pack.settings.iter().any(|d| d.name == name)
    });
    seen
}

/// Lengths of bars are compared as the page can be read: to a billionth.
fn rounded(v: &mut Value) {
    match v {
        Value::Array(l) => l.iter_mut().for_each(rounded),
        Value::Object(o) => o.values_mut().for_each(rounded),
        Value::Number(n) if n.is_f64() => *v = json!((n.as_f64().unwrap_or(0.0) * 1e9).round() / 1e9),
        Value::Number(n) => *v = json!(n.as_f64().unwrap_or(0.0)),
        _ => {}
    }
}

fn run(name: &str) {
    let trace = crate::flow::trace::trace(name);
    let mut model = Model::new();
    let setup: Setup = serde_json::from_value(trace["world"]["setup"].clone()).expect("a setup");
    read(&mut model, &setup);
    model.take(setup.choices.clone().expect("the game's setup"));
    let mut gone = None;
    for (n, step) in trace["steps"].as_array().expect("steps").iter().enumerate() {
        // the bar has stood full since the step before
        if let Some(gone) = gone.take() {
            let mut fx = Vec::new();
            finish(&mut model, gone, &mut fx);
            assert!(fx.contains(&Effect::Cue(Cue::Finished)), "{name}: {fx:?}");
        }
        for act in step["acts"].as_array().expect("acts") {
            if act == "go" {
                let update = model.newer() && model.pack.pack == model.pack.pack_in_game;
                model.flow.start.brought = if update { model.arrival().0 } else { String::new() };
                turn_to(&mut model, State::Installing, None, &mut Vec::new());
                continue;
            }
            let (k, x) = act.as_object().and_then(|o| o.iter().next()).expect("an action");
            match k.as_str() {
                "toggle" => {
                    let panel: Panel = serde_json::from_value(x.clone()).expect("a panel");
                    model.apply(Action::Toggle(panel));
                }
                "gameclosed" | "step" => {}
                "installed" => {
                    let reply = serde_json::from_value(x["reply"].clone()).expect("a reply");
                    let setup = serde_json::from_value(x["setup"].clone()).expect("a setup");
                    gone = Some(model.skins_off(&model.s));
                    installed(&mut model, reply, setup);
                }
                "link" | "copied" => {
                    let act: Act = serde_json::from_value(act.clone()).expect("an act");
                    model.apply(Action::Flow(act));
                }
                _ => click(&mut model, k, x),
            }
        }
        let main = &step["main"];
        let page = json!({ "state": main["state"], "total": main["total"], "tabs": main["tabs"], "panel": main["panel"] });
        let (mut page, mut shown) = (page, seen(&model));
        rounded(&mut page);
        rounded(&mut shown);
        let what = step["note"].as_str().unwrap_or("");
        assert_eq!(
            shown, page,
            "{name}, step {n} ({what}): left the model, right the page"
        );
    }
}

macro_rules! runs {
    ($($test:ident $trace:literal)*) => { $( #[test] fn $test() { run($trace); } )* };
}
runs! {
    bare "full-bare"
    same "full-same"
    first_install "full-fresh"
    first_install_without_figures "full-fresh-plain"
    new_rows_and_mods "full-new"
    updated_mods "full-updated-mods"
    updated_pack "full-updated-pack"
    updated_mod_is_off "full-updated-off"
    own_mods_and_limit "full-own"
    own_limit_without_a_number "full-own-240"
    changes_both_ways "full-changes"
    more_than_five_settings "full-many"
    preset "full-preset"
    preset_against_a_mix "full-preset-mix"
    total_follows_the_picks "full-total"
    total_of_nothing "full-flat"
    total_below_the_game "full-less"
    only_an_estimate "full-estimate"
    rows_of_the_pack "full-rows"
    dropped "full-dropped"
    done_first "full-done-first"
    done_change "full-done-change"
    done_loss "full-done-loss"
    done_same "full-done-same"
    done_same_with_rows "full-done-same-rows"
    done_unread "full-done-unread"
    done_without_figures "full-done-plain"
    done_update "full-done-update"
    done_measured "full-done-measured"
    done_preset "full-done-preset"
    done_mix "full-done-mix"
    measured_nothing "full-measured-nothing"
    done_new "full-done-new"
    done_many_rows "full-done-rows"
}

/// "Copied" and "Put mine back" stand in the last line. The words of the first come from the model's answer.
#[test]
fn share_line() {
    let share = |m: &Model| match full(m).pop() {
        Some(Block::Say(s)) => crate::flow::text::plain(&s.body),
        other => panic!("{other:?}"),
    };
    let mut m = Model::new();
    // what the link answers lasts as long as its panel is open
    m.ui.open = Some(crate::Panel::Full);
    assert_eq!(share(&m), "Copy setup Paste setup");
    let what = Copied::Setup;
    m.apply(Action::Flow(Act::Copied { what, ok: true }));
    assert_eq!(share(&m), "Copied Paste setup");
    m.flow.memory.swap = Some(crate::flow::memory::Swap {
        mine: m.s.clone(),
        ids: Vec::new(),
        aside: None,
        given: crate::flow::memory::Given {
            what: crate::flow::memory::Pasted::Shut,
            used: None,
        },
    });
    assert_eq!(share(&m), "Copied Paste setup Put mine back");
}

/// Why an undo is impossible takes the place of its link, until the screen comes up again. A pack that arrives
/// meanwhile changes nothing on the screen.
#[test]
fn finished_screen_stands() {
    let mut m = Model::new();
    let gone = m.skins_off(&m.s);
    finish(&mut m, gone, &mut Vec::new());
    let before = done(&m);
    m.flow.world.whats_new = vec![News::default()];
    m.pack.mods.clear();
    assert_eq!(done(&m), before);
    m.flow.back.undone = Some("This can't be undone.".into());
    let Some(Block::Facts { parts, .. }) = done(&m).pop() else {
        panic!("no last line")
    };
    assert_eq!(parts[1], [Piece::text("This can't be undone.")]);
    turn_to(&mut m, State::Done, Some(Panel::Done), &mut Vec::new());
    assert_eq!(m.flow.back.undone, None);
}

/// What an install leaves behind: what was picked is in the game.
#[test]
fn finish_takes_the_picks_over() {
    let mut m = Model::new();
    m.s.dropped = Some("mods".into());
    m.s.set("res", "custom");
    m.s.set("cw", "1440");
    m.s.set("ch", "1080");
    m.s.skins = [("Lash skin".to_string(), true), ("Souls".to_string(), false)].into();
    m.last = true;
    let gone = m.skins_off(&m.s);
    finish(&mut m, gone, &mut Vec::new());
    assert_eq!(
        (m.s.fresh, m.s.dropped.clone(), m.s.now.as_str()),
        (false, None, "1440×1080")
    );
    assert!(m.s.is("res", "keep"));
    assert_eq!(m.s.skins.keys().collect::<Vec<_>>(), ["Lash skin"]);
    assert_eq!((m.was.as_ref(), &m.read, m.last), (Some(&m.s), &m.s, false));
    assert_eq!(m.turns(), Some(Turns::default()));
}

/// Row marks: the choice that is in the game, and none for a row it has nothing of.
#[test]
fn choice_in_the_game() {
    let mut m = Model::new();
    assert_eq!((m.in_game("light"), m.is_new("light")), (None, false));
    let mut was = m.s.clone();
    was.fresh = false;
    was.values.remove("hide");
    was.mods.remove("HUD++");
    m.take(was);
    let of = |id: &str| m.in_game(id);
    assert_eq!(of("light").as_deref(), Some("brighter"));
    assert_eq!(of("textures").as_deref(), Some("4"));
    assert_eq!(of("fov").as_deref(), Some("2.4"));
    assert_eq!(of("preset").as_deref(), Some("comp"));
    assert_eq!(of("solv"), None);
    assert_eq!((of("hide"), m.is_new("hide")), (None, true));
    assert!(m.is_new("HUD++") && !m.is_new("Particle Pruning") && !m.is_new("solv") && !m.is_new("preset"));
}

/// The finished screen's figure and bars after an install that changed so much.
fn gained(m: &mut Model, gain: crate::flow::Gain) -> crate::flow::GainView {
    m.flow.world.gain = Some(gain);
    let gone = m.skins_off(&m.s);
    finish(m, gone, &mut Vec::new());
    let gain = done(m).into_iter().find_map(|b| match b {
        Block::Gain(g) => Some(g),
        _ => None,
    });
    gain.expect("the gain")
}

/// The rows of an engine's answer: name, how, and the row's own part.
fn rows(list: &[(&str, &str, Option<f64>)]) -> Vec<crate::flow::GainRow> {
    let row = |(name, how, avg): &(&str, &str, Option<f64>)| crate::flow::GainRow {
        name: name.to_string(),
        how: how.to_string(),
        avg: *avg,
    };
    list.iter().map(row).collect()
}

/// The bars as they read: "Preset from competitive to balanced", "about -1%".
fn bars(g: &crate::flow::GainView) -> Vec<(String, String)> {
    let word = |b: &crate::flow::BarView| b.word.as_ref().map_or_else(String::new, |w| format!(" {w}"));
    let bar = |b: &crate::flow::BarView| (b.name.clone() + &word(b), b.figure.clone().unwrap_or_default());
    g.bars.iter().map(bar).collect()
}

/// The first install of the first measured pack, with what is recommended.
#[test]
fn the_first_install_of_a_measured_pack() {
    let mut m = Model::new();
    let setup: Setup =
        serde_json::from_str(include_str!("../../../tests/setups/measured-1080.json")).unwrap();
    read(&mut m, &setup);
    let g = gained(
        &mut m,
        crate::flow::Gain {
            first: true,
            change: 0.7618,
            total: 0.7618,
            change_low: None,
            total_low: Some(0.541),
            rows: rows(&[
                ("Settings", "settings", Some(0.3335)),
                ("Sound update cap", "on", Some(0.097)),
                ("HUD++", "on", Some(0.079)),
                ("Flat HP bars", "on", None),
            ]),
        },
    );
    assert_eq!((g.sign.as_str(), g.figure.as_str()), ("+", "76"));
    let words = [
        Piece::text("About this much more FPS than the plain game"),
        Piece::Break,
        Piece::text("1% low about +54%"),
    ];
    assert_eq!(g.words, words);
    let expected = [
        ("Settings", "about +33%"),
        ("Sound update cap", "+9.7%"),
        ("HUD++", "+7.9%"),
    ];
    assert_eq!(bars(&g), expected.map(|(a, b)| (a.to_string(), b.to_string())));
    assert_eq!(Some(&g.source), setup.measured.as_ref());
    assert_ne!(g.source, Model::new().pack.source);
}

/// A list that holds a figure from somewhere else than the line under it says has no such line.
#[test]
fn a_list_with_another_tests_figure_does_not_say_who_measured() {
    let mut m = Model::new();
    let mut setup: Setup =
        serde_json::from_str(include_str!("../../../tests/setups/measured-1080.json")).unwrap();
    setup.elsewhere = vec!["Brighter lighting".to_string()];
    read(&mut m, &setup);
    let install = |name: &str| crate::flow::Gain {
        first: true,
        change: 0.5,
        total: 0.5,
        change_low: None,
        total_low: None,
        rows: rows(&[("Settings", "settings", Some(0.33)), (name, "on", Some(0.02))]),
    };
    assert_eq!(gained(&mut m, install("Brighter lighting")).source, "");
    assert_eq!(
        Some(&gained(&mut m, install("HUD++")).source),
        setup.measured.as_ref()
    );
}

/// A preset is one row, though the engine tells its three parts apart.
#[test]
fn a_changed_preset_is_one_row() {
    let of = |own: bool| {
        let mut m = Model::new();
        let mut was = m.s.clone();
        was.fresh = false;
        m.take(was);
        let Model { pack, s, .. } = &mut m;
        pack.put(s, "preset", Val::text("qual"));
        if own {
            pack.put(s, "filter", Val::text("a8"));
        }
        gained(
            &mut m,
            crate::flow::Gain {
                change: -0.0785,
                total: 0.5,
                rows: rows(&[
                    ("Shader detail", "settings", Some(-0.06)),
                    ("HUD++", "on", Some(0.03)),
                    ("Texture resolution (mip bias)", "settings", Some(-0.02)),
                    ("Filtering", "settings", None),
                ]),
                ..Default::default()
            },
        )
    };
    let g = of(false);
    let expected = [("Preset", "about \u{2212}7.9%"), ("HUD++ on", "+3%")];
    assert_eq!(bars(&g), expected.map(|(a, b)| (a.to_string(), b.to_string())));
    // the longest bar is the preset's
    assert_eq!(
        g.bars[0].share.map(|x| (x * 1e6).round()),
        Some((0.0788f64 / 0.15 * 1e6).round())
    );
    // somebody's own mix is no preset: every part has its row
    let names: Vec<String> = of(true).bars.into_iter().map(|b| b.name).collect();
    assert_eq!(names[..2], ["Shader detail", "HUD++"]);
    assert!(!names.contains(&"Preset".to_string()));
}

/// The big figure is what the install changed. With no change there is none, on a first install as on any other: words
/// stand in its place.
#[test]
fn no_change_has_no_number() {
    for (first, measured) in [(true, false), (true, true), (false, true)] {
        let mut m = Model::new();
        m.pack.measured = measured;
        let gain = crate::flow::Gain {
            first,
            total: if first { 0.0 } else { 0.5 },
            total_low: Some(0.3),
            ..Default::default()
        };
        let gain = gained(&mut m, gain);
        assert_eq!((gain.sign.as_str(), gain.figure.as_str()), ("", ""));
        assert_eq!(gain.words, []);
        assert_eq!(gain.beside, [Piece::strong("FPS is as before")]);
    }
}

/// What the pack gives in all is said once: not under the figure that is this very number, and not when nothing was
/// and is gained.
#[test]
fn the_total_is_said_once() {
    for (first, change, total, low, said) in [
        (true, 0.76, 0.76, Some(0.54), None),
        (true, 0.0, 0.0, None, None),
        (false, 0.0, 0.0002, None, None),
        (
            false,
            0.184,
            0.7618,
            Some(0.5412),
            Some("About +76% FPS against the plain game, 1% low +54%"),
        ),
        (
            false,
            0.0,
            0.5,
            None,
            Some("About +50% FPS against the plain game"),
        ),
        (
            false,
            -0.07,
            0.0,
            Some(0.0),
            Some("About the same FPS as the plain game"),
        ),
    ] {
        let gain = crate::flow::Gain {
            first,
            change,
            total,
            total_low: low,
            ..Default::default()
        };
        assert_eq!(gain::against(&gain).as_deref(), said, "{change} {total}");
    }
}
