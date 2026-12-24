//! The page's runs (`full-*` in `tests/traces`) against this area alone. The clicks on the rows, the reading of
//! the pack's rows and the steps of an install belong to other parts of the crate: here they are done by hand, in
//! the few lines a run needs, so that the full list, the FPS total and the finished screen are held against the
//! page word for word whatever those parts do. `tests/runs.rs` replays the same runs through the whole model.

use super::*;
use crate::action::Action;
use crate::flow::{Act, News, Reply};
use crate::pack::{Estimate, Mod, Opt, Pack, Rec, Setting};
use crate::setup::Setup;
use serde_json::{Value, json};

/// The pack's rows and what is known of this PC, as the page's host.js puts them on `P`.
fn read(model: &mut Model, setup: &Setup) {
    let mut p = Pack::built_in();
    let text = |v: &Value| v.as_str().unwrap_or("").to_string();
    // the switches for what the pack hides stand behind the draw distance
    let far = p.settings.iter().position(|d| d.id == "farz").unwrap_or(0);
    for (i, x) in setup.switches.iter().enumerate() {
        let row = Setting {
            id: format!("see-{}", x.id),
            topic: Topic::Graphics,
            name: x.name.clone(),
            mod_name: None,
            group: None,
            only: None,
            start: Val::text("off"),
            rec: Rec::Is(Val::text("off")),
            see: Some(x.id.clone()),
            cost: x.fps.unwrap_or(0.0),
            ..p.by("low").expect("a switch").clone()
        };
        p.settings.insert(far + 1 + i, row);
    }
    p.mods = setup
        .mods
        .iter()
        .map(|m| Mod {
            name: m.name.clone(),
            group: Group::of(&m.group),
            tip: m.tip.clone(),
            fps: m.fps.clone(),
            old: false,
            tab: m.tab.as_deref().and_then(Topic::of).unwrap_or(Topic::Mods),
            about: m.about.clone(),
            start: m.start,
            rec: m.recommended,
            at: m.at.clone(),
        })
        .collect();
    for c in &setup.choice_mods {
        let opts = c.options.iter().map(|o| Opt {
            id: Val::Text(text(&o["id"])),
            label: text(&o["label"]),
            tip: String::new(),
            fps: None,
        });
        let row = Setting {
            id: c.id.clone(),
            topic: Topic::of(&c.tab).unwrap_or(Topic::Mods),
            group: Some(Group::of(&c.group)),
            mod_name: Some(c.mod_name.clone()),
            name: c.name.clone(),
            start: Val::Text(text(&c.rec)),
            rec: Rec::Is(Val::Text(text(&c.rec))),
            opts: opts.collect(),
            generic: true,
            ..p.by("flash").expect("a choice").clone()
        };
        p.settings.push(row);
    }
    for (id, m) in [("low", &setup.map_mods.low), ("light", &setup.map_mods.light)] {
        if !m.name.is_empty() {
            p.row_mod.insert(id.to_string(), m.name.clone());
        }
    }
    let share = |k: &str| setup.estimate[k].as_f64().unwrap_or(0.0);
    p.estimate = Estimate {
        base: share("base"),
        farz: share("farz"),
        ext: share("ext"),
    };
    p.figures = setup.figures.clone();
    p.skins = setup.skins.clone();
    p.fps_limit = setup.fps_limit.clone();
    p.pack = setup.pack.clone();
    p.pack_in_game = setup.pack_in_game.clone();
    p.newer = setup.newer;
    p.backup = setup.backup.clone();
    model.pack = p;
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
    json!({ "state": main["state"], "total": main["total"], "tabs": main["tabs"], "panel": main["panel"] })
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
    for (n, step) in trace["steps"].as_array().expect("steps").iter().enumerate() {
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
                    let gone = model.skins_off(&model.s);
                    installed(&mut model, reply, setup);
                    // the window has waited for the bar to fill by now
                    let mut fx = Vec::new();
                    finish(&mut model, gone, &mut fx);
                    assert!(fx.contains(&Effect::Cue(Cue::Finished)), "{name}: {fx:?}");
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

/// A first install of a pack without any figure: nothing is known of the FPS, so no number is said. The page said
/// "+0%" and "About this much more FPS than the plain game".
#[test]
fn a_first_install_without_figures_has_no_number() {
    let mut m = Model::new();
    m.flow.world.gain = Some(crate::flow::Gain {
        first: true,
        ..Default::default()
    });
    let gone = m.skins_off(&m.s);
    finish(&mut m, gone, &mut Vec::new());
    let gain = done(&m).into_iter().find_map(|b| match b {
        Block::Gain(g) => Some(g),
        _ => None,
    });
    let gain = gain.expect("the gain");
    assert_eq!((gain.sign.as_str(), gain.figure.as_str()), ("", ""));
    assert_eq!(gain.words, []);
    assert_eq!(gain.beside, [Piece::strong("FPS is as before")]);
}
