//! Replays a trace of the page against the model. A trace was written by the page itself, run under node with a
//! pretend engine (see README.md beside the traces): after every step it holds what the page showed, as the JSON
//! `MainView` serialises to, and what the page asked of the engine. The same steps go into the model here, and
//! both must agree word for word.
//!
//! A step's `acts` are written like this:
//! - an `Act` as its JSON: `"go"`, `{"link":"plan"}`, `{"installed":{"run":"$run","reply":{..},"setup":{..}}}`.
//!   `"$run"` and `"$look"` stand for the number the model's last effect carried.
//! - a click on the rows: `{"toggle":"full"}`, `{"pick":{"id":"light","value":"default"}}`, `{"flip":"low"}`,
//!   `{"mod":"HUD++"}`, `{"skin":"name"}`, `{"own":"fps"}`, `{"group":"qol"}`, `"groupall"`.
//! - `{"load":{"setup":{..},"picks":null}}`.
//!
//! Time is the trace's: before a step the clock is set to its `t`, and every `Effect::After` that is due by then
//! is handed back first, in its order.

#[path = "trace.rs"]
mod trace;

#[path = "as_page.rs"]
mod as_page;
use as_page::{about, as_page, shown, stood_empty};

use dlpack_model::action::Place;
use dlpack_model::flow::{Act, Link};
use dlpack_model::{Action, Effect, Model, Panel, Picks, Setup, Val, YOURS_MIP};
use serde_json::{Value, json};

pub struct Replay {
    pub model: Model,
    now: u64,
    /// (due, number, act)
    timers: Vec<(u64, u64, Act)>,
    count: u64,
    run: u64,
    look: u64,
}

impl Replay {
    fn new() -> Replay {
        Replay {
            model: Model::new(),
            now: 0,
            timers: Vec::new(),
            count: 0,
            run: 0,
            look: 0,
        }
    }

    /// Applies an action, keeps what is to happen later, and gives back the rest.
    pub fn apply(&mut self, action: Action) -> Vec<Effect> {
        let mut out = Vec::new();
        for fx in self.model.apply(action) {
            match fx {
                Effect::After { ms, act } => {
                    self.count += 1;
                    self.timers.push((self.now + u64::from(ms), self.count, *act));
                }
                other => {
                    match &other {
                        Effect::AwaitGame { run, .. }
                        | Effect::Install { run, .. }
                        | Effect::Undo { run }
                        | Effect::Remove { run, .. } => self.run = *run,
                        Effect::GoingBack { look } => self.look = *look,
                        _ => {}
                    }
                    out.push(other);
                }
            }
        }
        out
    }

    /// The page's "All on" and "All off", which the window no longer has: every mod of the open kind that stands
    /// otherwise is clicked, and what the last click asks for is what the page asked for at once.
    fn whole_kind(&mut self) -> Vec<Effect> {
        let m = &self.model;
        let mods = m.pack.mods.iter().filter(|x| x.group == m.ui.group);
        let names: Vec<String> = mods.map(|x| x.name.clone()).collect();
        let to = !names.iter().all(|n| m.s.has(n));
        let mut last = Vec::new();
        for name in names {
            if self.model.s.has(&name) != to {
                last = self.apply(Action::Mod(name));
            }
        }
        last
    }

    /// Moves the clock to `t`: what is due until then happens first.
    pub fn at(&mut self, t: u64) -> Vec<Effect> {
        let mut out = Vec::new();
        loop {
            let due = self
                .timers
                .iter()
                .enumerate()
                .filter(|(_, x)| x.0 <= t)
                .min_by_key(|(_, x)| (x.0, x.1))
                .map(|(i, _)| i);
            let Some(i) = due else { break };
            let (when, _, act) = self.timers.remove(i);
            self.now = self.now.max(when);
            self.apply(Action::Flow(Act::Clock(self.now)));
            out.extend(self.apply(Action::Flow(act)));
        }
        self.now = t;
        self.apply(Action::Flow(Act::Clock(t)));
        out
    }

    fn fill(&self, v: &mut Value) {
        match v {
            Value::String(s) if s == "$run" => *v = json!(self.run),
            Value::String(s) if s == "$look" => *v = json!(self.look),
            Value::Array(l) => l.iter_mut().for_each(|x| self.fill(x)),
            Value::Object(o) => o.values_mut().for_each(|x| self.fill(x)),
            _ => {}
        }
    }

    fn action(&self, mut v: Value) -> Action {
        self.fill(&mut v);
        let panel = |x: &Value| -> Panel { serde_json::from_value(x.clone()).expect("a panel") };
        let text = |x: &Value| x.as_str().expect("a name").to_string();
        if let Some(o) = v.as_object().filter(|o| o.len() == 1) {
            let (k, x) = o.iter().next().expect("one key");
            match k.as_str() {
                // from the changes to "Full list": the tab is lit for them already, so the page's click on it is
                // the switch here
                "toggle" if panel(x) == Panel::Full && self.model.ui.open == Some(Panel::Plan) => {
                    return Action::Flow(Act::Link(Link::Only));
                }
                "toggle" => return Action::Toggle(panel(x)),
                "pick" => {
                    let value: Val = serde_json::from_value(x["value"].clone()).expect("a value");
                    return Action::Pick {
                        id: text(&x["id"]),
                        value,
                    };
                }
                "flip" => return Action::Flip(text(x)),
                "mod" => return Action::Mod(text(x)),
                "skin" => return Action::Skin(text(x)),
                "own" => return Action::Own(text(x)),
                "group" => return Action::Group(serde_json::from_value(x.clone()).expect("a group")),
                "load" => {
                    let setup: Setup = serde_json::from_value(x["setup"].clone()).expect("a setup");
                    let picks: Option<Picks> = serde_json::from_value(x["picks"].clone()).expect("picks");
                    return Action::Load {
                        setup: Box::new(setup),
                        picks: picks.map(Box::new),
                    };
                }
                _ => {}
            }
        }
        let act: Act = serde_json::from_value(v.clone()).unwrap_or_else(|e| panic!("{v} is no action: {e}"));
        Action::Flow(act)
    }
}

/// What the page's `s` and the model's picks both say, without the keys only one of them writes when they are
/// empty.
fn picks(mut v: Value) -> Value {
    if let Some(o) = v.as_object_mut() {
        for k in ["touched", "dropped"] {
            let empty = match o.get(k) {
                None | Some(Value::Null) => true,
                Some(Value::String(s)) => s.is_empty(),
                Some(Value::Object(m)) => m.is_empty(),
                _ => false,
            };
            if empty {
                o.remove(k);
            }
        }
    }
    v
}

/// An effect as the page's call of host.js: its name and what it was given.
fn call(fx: &Effect) -> Option<Value> {
    let c = |name: &str, args: Value| Some(json!({ "name": name, "args": args }));
    let p = |x: &Picks| picks(serde_json::to_value(x).expect("picks"));
    match fx {
        Effect::Keep(x) => c("keep", json!([x])),
        Effect::Fetch => c("fetch", json!([])),
        Effect::Check { asked } => c("check", json!([asked])),
        Effect::Restart(x) => c("restart", json!([p(x)])),
        Effect::Seen => c("seen", json!([])),
        Effect::AwaitGame { seen, .. } => c("gameClosed", json!([seen])),
        Effect::StopWaiting { .. } => c("stopWaiting", json!([])),
        Effect::Install { picks, .. } => {
            // the page handed host.js its own picks, and host.js wrote them the engine's way
            let mut x = (**picks).clone();
            if x.word("textures") == "yours" {
                x.set("textures", YOURS_MIP);
            }
            c("install", json!([p(&x)]))
        }
        Effect::Undo { .. } => c("undo", json!([])),
        Effect::Remove { own, .. } => c("remove", json!([own])),
        Effect::GoingBack { .. } => c("goingBack", json!([])),
        Effect::Clean(names) => c("cleanBackups", json!([names])),
        Effect::UsePack(_) => c("usePack", json!([])),
        Effect::SteamCheck => c("steamCheck", json!([])),
        Effect::Close => c("close", json!([])),
        Effect::Open(Place::Backup) => c("open", json!(["backup"])),
        Effect::Open(Place::Log) => c("open", json!(["log"])),
        Effect::ChooseFolder => c("chooseFolder", json!([])),
        Effect::SetStartMenu(on) => c("startMenu", json!([on])),
        Effect::Copy { text, .. } => c("copy", json!([text])),
        Effect::Details { said, .. } => c("details", json!([said])),
        Effect::ReadClipboard => c("pasted", json!([])),
        _ => None,
    }
}

/// The page's calls in a form that can be compared: an install's and a restart's picks without their empty keys,
/// and no `minimise`, which is the window's own.
fn asked(fx: &Value) -> Vec<Value> {
    fx.as_array()
        .expect("a list of calls")
        .iter()
        .filter(|x| x["name"] != "minimise")
        .map(|x| {
            let mut x = x.clone();
            if (x["name"] == "install" || x["name"] == "restart") && x["args"][0].is_object() {
                x["args"][0] = picks(x["args"][0].take());
            }
            if x["name"] == "check" && x["args"].as_array().is_some_and(Vec::is_empty) {
                x["args"] = json!([false]);
            }
            x
        })
        .collect()
}

/// What of the view the page can show: how long the bar takes is not on the page.
fn seen(model: &Model) -> Value {
    let mut main = serde_json::to_value(shown(model).view().main).expect("a view");
    main["button"].as_object_mut().expect("a button").remove("ms");
    as_page(&mut main, &|name| about(model, name));
    main
}

/// Where two JSON values first differ, as a path and both sides.
fn differ(path: &str, a: &Value, b: &Value) -> Option<String> {
    match (a, b) {
        (Value::Object(x), Value::Object(y)) => {
            for k in x.keys().chain(y.keys().filter(|k| !x.contains_key(*k))) {
                let (l, r) = (x.get(k).unwrap_or(&Value::Null), y.get(k).unwrap_or(&Value::Null));
                if let Some(d) = differ(&format!("{path}.{k}"), l, r) {
                    return Some(d);
                }
            }
            None
        }
        (Value::Array(x), Value::Array(y)) => {
            for i in 0..x.len().max(y.len()) {
                let (l, r) = (x.get(i).unwrap_or(&Value::Null), y.get(i).unwrap_or(&Value::Null));
                if let Some(d) = differ(&format!("{path}[{i}]"), l, r) {
                    return Some(d);
                }
            }
            None
        }
        (Value::Number(x), Value::Number(y))
            if (x.as_f64().unwrap_or(0.0) - y.as_f64().unwrap_or(0.0)).abs() < 1e-9 =>
        {
            None
        }
        _ if a == b => None,
        _ => Some(format!("{path}\n   page:  {a}\n   model: {b}")),
    }
}

/// Runs the trace with this name. Panics at the first step where the model shows or asks for something else than
/// the page did.
pub fn replay(name: &str) -> Replay {
    let trace = trace::trace(name);
    let world = &trace["world"];
    let mut r = Replay::new();
    r.at(0);
    r.apply(Action::Flow(Act::Year(
        world["year"].as_i64().unwrap_or(2026) as i32
    )));
    // the start, in the page's order: what the app is, the setup, the Start menu
    let about = serde_json::from_value(world["about"].clone()).expect("about");
    r.apply(Action::Flow(Act::About(about)));
    if world["setup"].is_null() {
        r.apply(Action::Flow(Act::Empty));
    } else {
        let load = json!({ "load": { "setup": world["setup"], "picks": world["about"]["picks"] } });
        let action = r.action(load);
        r.apply(action);
    }
    let menu = world["startMenu"].as_str().map(str::to_string);
    r.apply(Action::Flow(Act::StartMenu {
        state: menu,
        refused: false,
    }));

    for (n, step) in trace["steps"].as_array().expect("steps").iter().enumerate() {
        let note = step["note"].as_str().unwrap_or("");
        let mut fx = r.at(step["t"].as_u64().expect("a time"));
        for act in step["acts"].as_array().expect("acts") {
            // the page offered the same picks again after an install; the window greys Install out then
            if act == "reinstall" {
                r.model.flow.start.installed = None;
                continue;
            }
            if act == "groupall" {
                fx.extend(r.whole_kind());
                continue;
            }
            let action = r.action(act.clone());
            fx.extend(r.apply(action));
        }
        if stood_empty(&step["main"]) {
            assert_eq!(
                r.model.ui.open,
                Some(Panel::Full),
                "{name}, step {n} ({note}): the whole list"
            );
            r.model.ui.open = Some(Panel::Plan);
        }
        let (page, model) = (&step["main"], seen(&r.model));
        if let Some(d) = differ("main", page, &model) {
            panic!("{name}, step {n} ({note}): the model shows something else at {d}");
        }
        if n > 0 {
            let calls: Vec<Value> = fx.iter().filter_map(call).collect();
            let wanted = asked(&step["fx"]);
            if let Some(d) = differ("fx", &Value::Array(wanted), &Value::Array(calls)) {
                panic!("{name}, step {n} ({note}): the model asks for something else at {d}");
            }
        }
    }
    r
}
