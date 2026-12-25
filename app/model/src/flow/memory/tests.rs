//! The page's own runs (`memory-*` in `tests/traces`) against this area alone. Every step of these traces also holds
//! the page's picks after it (`s`), so the picks, what is kept, the lists of picks and of a pasted setup, and which
//! panel is open are compared here step by step. Reading the pack, the clicks on rows and the start are done by the
//! few lines below, in the place of the code that owns them; `tests/runs.rs` replays the whole window.

use crate::flow::as_page::{as_page, stood_empty};

use super::*;
use crate::action::Action;
use crate::flow::Act;
use crate::pack::{Opt, Pack, Rec};
use crate::setup::Setup;

struct Run {
    name: String,
    model: Model,
    keeps: Vec<Value>,
    others: Vec<Value>,
}

/// The rows only this pack has, and the values it has no step for; the setup in the game with the window's word for
/// such a mip bias.
fn own_rows(pack: &mut Pack, setup: &Setup) -> Option<Picks> {
    let row = |id: &str, name: &str, opts: Vec<Opt>| Setting {
        id: id.into(),
        name: name.into(),
        start: "off".into(),
        rec: Rec::Is("off".into()),
        opts,
        only: None,
        needs: None,
        mod_name: None,
        ..pack.by("farz").expect("a row").clone()
    };
    let opt = |id: Val, label: &str| Opt {
        id,
        label: label.into(),
        tip: String::new(),
        fps: None,
        cost: None,
        measured: false,
    };
    let mut c = setup.choices.clone()?;
    let mut switches = Vec::new();
    for x in &setup.switches {
        let mut d = row(
            &format!("see-{}", x.id),
            &x.name,
            vec![opt("off".into(), "Off"), opt("on".into(), "On")],
        );
        d.see = Some(x.id.clone());
        d.toggle = true;
        if c.see.get(&x.id).is_some_and(|v| v == "yours") {
            d.opts.push(opt("yours".into(), "Yours"));
            d.toggle = false;
        }
        switches.push(d);
    }
    let mut choices = Vec::new();
    for x in &setup.choice_mods {
        let l = x.options.iter();
        let l = l.map(|o| {
            opt(
                o["id"].as_str().into_iter().collect::<String>().into(),
                o["label"].as_str().unwrap_or(""),
            )
        });
        let mut d = row(&x.id, &x.name, l.collect());
        d.generic = true;
        d.mod_name = Some(x.mod_name.clone());
        choices.push(d);
    }
    let after = pack
        .settings
        .iter()
        .position(|d| d.id == "farz")
        .map_or(0, |i| i + 1);
    pack.settings.splice(after..after, switches);
    pack.settings.extend(choices);
    if c.is("textures", "yours") {
        c.set("textures", crate::picks::YOURS_MIP);
    }
    for (id, sign) in [("textures", ""), ("filter", "x")] {
        let (Some(raw), Some(v)) = (setup.yours.get(id), c.get(id)) else {
            continue;
        };
        let new = opt(v.clone(), &format!("Yours: {raw}{sign}"));
        pack.by_mut(id).expect("a row").opts.push(new);
    }
    Some(c)
}

/// The rows as far as the traces change them, and the page's `begin`.
fn begin(name: &str, world: &Value) -> Run {
    let mut model = Model::new();
    if world["setup"].is_null() {
        model.flow.state = State::Getting;
    } else {
        let setup: Setup = serde_json::from_value(world["setup"].clone()).expect("a setup");
        let pack = &mut model.pack;
        pack.pack = setup.pack.clone();
        pack.pack_in_game = setup.pack_in_game.clone();
        pack.skins = setup.skins.clone();
        pack.fps_limit = setup.fps_limit.clone();
        for m in &setup.mods {
            if let Some(own) = pack.mods.iter_mut().find(|x| x.name == m.name) {
                own.rec = m.recommended;
            }
        }
        if !setup.sol
            && let Some(light) = pack.by_mut("light")
        {
            light.opts.retain(|o| !o.id.is("sol"));
        }
        let found = own_rows(pack, &setup).filter(|_| setup.found);
        model.flow.world.found = found.clone();
        model.flow.world.last = setup.last_picks.clone();
        model.flow.state = if found.is_some() {
            State::Ready
        } else {
            State::Lost
        };
        let x = found.clone().unwrap_or_else(|| model.pack.empty());
        model.take(x);
        let picks: Option<Picks> = serde_json::from_value(world["about"]["picks"].clone()).expect("picks");
        if let Some(kept) = picks {
            model.s = model.full(&seeing(&model, &kept));
        } else if found.is_some() {
            recall(&mut model);
        }
    }
    let mut run = Run {
        name: name.into(),
        model,
        keeps: Vec::new(),
        others: Vec::new(),
    };
    run.does(Action::Flow(Act::Clock(0)));
    run
}

impl Run {
    fn does(&mut self, action: Action) {
        for fx in self.model.apply(action) {
            match fx {
                Effect::Keep(x) => self.keeps.push(json!(x)),
                Effect::Copy { text, .. } => self.others.push(json!(["copy", text])),
                Effect::ReadClipboard => self.others.push(json!(["pasted"])),
                _ => {}
            }
        }
    }

    fn act(&mut self, act: &Value) {
        let m = &mut self.model;
        let text = |v: &Value| v.as_str().expect("a name").to_string();
        if act == "groupall" {
            let group: Vec<String> = m
                .pack
                .mods
                .iter()
                .filter(|x| x.group == m.ui.group)
                .map(|x| x.name.clone())
                .collect();
            let to = !group.iter().all(|n| m.s.has(n));
            for n in group {
                m.s.mods.insert(n.clone(), to);
                m.s.touched.insert(n, true);
            }
        } else if let Some(p) = act.get("pick") {
            let v: Val = serde_json::from_value(p["value"].clone()).expect("a value");
            m.pack.put(&mut m.s, &text(&p["id"]), v);
        } else if let Some(id) = act.get("flip").map(text) {
            let on = m.pack.value(&m.s, &id).is_some_and(|v| v.is("on"));
            m.pack.put(&mut m.s, &id, if on { "off" } else { "on" }.into());
        } else if let Some(n) = act.get("mod").map(text) {
            let on = !m.s.has(&n);
            m.s.mods.insert(n.clone(), on);
            m.s.touched.insert(n, true);
        } else if let Some(n) = act.get("skin").map(text) {
            let on = m.s.skins.get_mut(&n).expect("an own mod");
            *on = !*on;
        } else if let Some(n) = act.get("own").map(text) {
            let on = m.s.own.get_mut(&n).expect("an own setting");
            *on = !*on;
        } else if let Some(t) = act.get("toggle") {
            let t = serde_json::from_value(t.clone()).expect("a panel");
            // as in `tests/parity/replay.rs`: the page's click on "Full list" over the changes is the switch here
            if t == Panel::Full && m.ui.open == Some(Panel::Plan) {
                return self.does(Action::Flow(Act::Link(crate::flow::Link::Only)));
            }
            return self.does(Action::Toggle(t));
        } else {
            let act: Act = serde_json::from_value(act.clone()).expect("an act");
            return self.does(Action::Flow(act));
        }
        self.does(Action::Flow(Act::Clock(0)));
    }

    /// Everything of this area that the page showed or asked for in this step.
    fn compare(&mut self, n: usize, step: &Value) {
        if stood_empty(&step["main"]) {
            assert_eq!(
                self.model.ui.open,
                Some(Panel::Full),
                "{}, step {n}: the whole list",
                self.name
            );
            self.model.ui.open = Some(Panel::Plan);
        }
        let m = &self.model;
        let at = format!("{}, step {n} ({})", self.name, step["note"]);
        let main = &step["main"];
        assert_eq!(json!(m.ui.open), step["open"], "{at}: the open panel");
        assert_eq!(json!(m.flow.state), main["state"], "{at}: the state");
        let mut page: Picks = serde_json::from_value(step["s"].clone()).expect("the page's picks");
        page.dropped = page.dropped.filter(|d| !d.is_empty());
        assert_eq!(m.s, page, "{at}: the picks");
        if matches!(m.ui.open, Some(Panel::Plan | Panel::Paste)) {
            let mut seen = json!({ "panel": m.view().main.panel });
            as_page(&mut seen, &|name| m.pack.settings.iter().any(|d| d.name == name));
            assert_eq!(seen["panel"], main["panel"], "{at}: the panel");
        }
        let sub = main["sub"].to_string();
        if m.flow.state == State::Ready {
            assert_eq!(m.last, sub.contains("\"forget\""), "{at}: the last picks");
            if !m.last {
                let link = !changed(m, &m.s).is_empty() || m.was_picked();
                assert_eq!(link, sub.contains("\"plan\""), "{at}: the way to the list");
            }
        }
        if n > 0 {
            let asked = step["fx"].as_array().expect("calls");
            let keeps: Vec<&Value> = asked
                .iter()
                .filter(|x| x["name"] == "keep")
                .map(|x| &x["args"][0])
                .collect();
            assert_eq!(self.keeps.iter().collect::<Vec<_>>(), keeps, "{at}: what is kept");
            let others: Vec<Value> = asked
                .iter()
                .filter_map(|x| match x["name"].as_str() {
                    Some("copy") => Some(json!(["copy", x["args"][0]])),
                    Some("pasted") => Some(json!(["pasted"])),
                    _ => None,
                })
                .collect();
            assert_eq!(self.others, others, "{at}: the clipboard");
            self.keeps.clear();
        }
        self.others.clear();
    }
}

fn trace(name: &str) -> Value {
    crate::flow::trace::trace(&format!("memory-{name}"))
}

fn play(name: &str) -> Run {
    let trace = trace(name);
    let mut run = begin(name, &trace["world"]);
    let steps = trace["steps"].as_array().expect("steps");
    // the trace begins after the page's first drawing. What it kept there reaches the engine 400 ms later, in the
    // first step that only waits
    let asked = steps
        .get(1)
        .filter(|s| s["acts"].as_array().is_some_and(Vec::is_empty))
        .and_then(|s| s["kept"][0].get("picks"))
        .cloned()
        .map(|mut kept| {
            if let Some(o) = kept.as_object_mut() {
                o.remove("files");
            }
            kept
        });
    let kept: Vec<Value> = asked.into_iter().collect();
    assert_eq!(run.keeps, kept, "{name}: what is kept at the start");
    run.keeps.clear();
    for (n, step) in steps.iter().enumerate() {
        for act in step["acts"].as_array().expect("acts") {
            // an install is the start's: here only the state it leads to counts
            if act == "go" || act.get("gameclosed").is_some() || act.get("installed").is_some() {
                run.model.flow.state =
                    serde_json::from_value(step["main"]["state"].clone()).expect("a state");
            } else {
                run.act(act);
            }
        }
        run.compare(n, step);
    }
    run
}

macro_rules! runs {
    ($($test:ident: $name:literal,)*) => { $(#[test] fn $test() { play($name); })* };
}
runs! {
    keep_pick: "keep-pick",
    keep_run: "keep-run",
    keep_mods: "keep-mods",
    keep_own: "keep-own",
    keep_follows: "keep-follows",
    last_all: "last-all",
    last_stale: "last-stale",
    last_gone: "last-gone",
    last_skin: "last-skin",
    last_fresh: "last-fresh",
    last_touched: "last-touched",
    kept_restart: "kept-restart",
    plan_list: "plan",
    plan_mix: "plan-mix",
    plan_pack: "plan-pack",
    plan_between: "plan-between",
    copy: "copy",
    copy_own: "copy-own",
    paste_problems: "paste-problems",
    paste_use: "paste-use",
    paste_mix: "paste-mix",
    paste_same: "paste-same",
    paste_rest: "paste-rest",
    paste_sol: "paste-sol",
    paste_sol_here: "paste-sol-here",
    paste_nosol: "paste-nosol",
    paste_kept: "paste-kept",
    paste_skins: "paste-skins",
    paste_twice: "paste-twice",
    paste_aside: "paste-aside",
    paste_full: "paste-full",
    paste_from: "paste-from",
    paste_lost: "paste-lost",
    paste_getting: "paste-getting",
    paste_pick: "paste-pick",
    paste_installing: "paste-installing",
    rows_last: "rows-last",
    rows_kept: "rows-kept",
    rows_paste: "rows-paste",
    rows_less: "rows-less",
    last_undone: "last-undone",
    last_aside: "last-aside",
    forget_aside: "forget-aside",
    plan_byhand: "plan-byhand",
    paste_odd: "paste-odd",
    paste_sol_back: "paste-sol-back",
    paste_aside_twice: "paste-aside-twice",
}

/// The states in which the page's `pasted` does nothing, and those that give way to the settings.
#[test]
fn where_a_paste_counts() {
    use State::*;
    for state in [Getting, Nonet, Lost, Installing, Ask] {
        let mut m = Model::new();
        m.flow.state = state;
        let fx = m.apply(Action::Flow(Act::Paste(None)));
        assert!(fx.is_empty() && m.ui.open.is_none(), "{state:?}");
        assert_eq!((m.flow.state, m.flow.memory.given), (state, None));
    }
    for state in [Ready, Done, Failed, Went, Nope] {
        let mut m = Model::new();
        m.flow.state = state;
        m.apply(Action::Flow(Act::Paste(None)));
        assert_eq!(
            (m.flow.state, m.ui.open),
            (Ready, Some(Panel::Paste)),
            "{state:?}"
        );
    }
}

/// The page kept only while the settings, a failure or the finished screen are there.
#[test]
fn when_picks_are_kept() {
    use State::*;
    for state in [
        Getting, Nonet, Ready, Lost, Installing, Done, Failed, Ask, Went, Nope,
    ] {
        let mut m = Model::new();
        m.flow.state = state;
        m.last = true;
        m.s.set("textures", 2.0);
        m.s.set("fov", 2.45);
        let fx = m.apply(Action::Flow(Act::Clock(1)));
        if matches!(state, Ready | Failed | Done) {
            let [Effect::Keep(Some(x))] = &fx[..] else {
                panic!("{state:?}: {fx:?}")
            };
            assert_eq!(x.to_string(), r#"{"fov":2.45,"textures":2}"#);
        } else {
            assert!(fx.is_empty(), "{state:?}");
        }
        assert!(m.last, "{state:?}");
        assert!(
            m.apply(Action::Flow(Act::Clock(2))).is_empty(),
            "the same picks go once"
        );
    }
}

/// "Copied" goes with its panel: the page wrote the panel anew, with the link's own words.
#[test]
fn a_label_lasts_as_long_as_its_panel() {
    use crate::flow::Copied;
    let mut m = Model::new();
    m.apply(Action::Toggle(Panel::Full));
    let copied = Act::Copied {
        what: Copied::Setup,
        ok: true,
    };
    m.apply(Action::Flow(copied));
    assert_eq!(m.flow.copy_label(Copied::Setup), "Copied");
    m.apply(Action::Toggle(Panel::Map));
    m.apply(Action::Toggle(Panel::Full));
    assert_eq!(m.flow.copy_label(Copied::Setup), "Copy setup");
}

/// What the setup or the last picks hold may be anything.
#[test]
fn odd_picks_are_left_out() {
    let mut m = Model::new();
    for last in [
        json!(null),
        json!(7),
        json!([1]),
        json!({ "mods": 3, "see": [], "skins": { "a": true }, "files": 1, "fov": null, "cw": {}, "light": true }),
    ] {
        m.flow.world.last = Some(last);
        recall(&mut m);
        assert_eq!((m.unsaved(), m.last), (None, false));
    }
}

/// Picks kept over a restart know nothing of a mod of the player's that came since.
#[test]
fn a_mod_the_kept_picks_do_not_know_starts_as_found() {
    let mut m = Model::new();
    m.flow.world.found = Some(Picks {
        skins: [("HUD, 3 files".to_string(), true)].into(),
        ..Picks::default()
    });
    assert_eq!(
        seeing(&m, &Picks::default()).skins.get("HUD, 3 files"),
        Some(&true)
    );
}
