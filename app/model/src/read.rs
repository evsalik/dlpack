//! The pack's rows over the window's own, and the setup as it is found in the game. Ported from the page's host.js
//! (`rows`, `load`, `offered`, `offer`), quirks included.

use crate::pack::{Estimate, Group, Mod, Opt, Pack, Rec, Setting, Topic};
use crate::picks::{Picks, YOURS_MIP};
use crate::setup::{ChoiceMod, ModInfo, Setup, SolColor, Switch};
use crate::val::Val;
use serde_json::Value;
use std::collections::BTreeMap;

impl Pack {
    /// The rows as the pack describes them, and the setup found in the game (None without a game folder).
    /// `version` is the app's own, for the title bar.
    pub fn read(setup: &Setup, version: &str) -> (Pack, Option<Picks>) {
        // every read starts again from the window's own rows: nothing of an earlier pack stays
        let design = Pack::built_in();
        let mut pack = design.clone();
        pack.describe(setup, &design);
        pack.skins = setup.skins.clone();
        pack.version = if setup.practice {
            format!("{version} · Practice")
        } else {
            version.to_string()
        };
        pack.practice = setup.practice;
        pack.pack = setup.pack.clone();
        pack.pack_in_game = setup.pack_in_game.clone();
        pack.newer = setup.newer;
        pack.sol_stale = setup.sol_stale;
        pack.path = setup.path.clone();
        pack.backup = setup.backup.clone();
        pack.fps_limit = setup.fps_limit.clone();
        pack.sol_colors = setup.sol_colors.clone();

        pack.offered(&design, "solv", &setup.sol_versions, |v| {
            made(v, v, &format!("Project Sol {v}."))
        });
        let colours = &setup.sol_colors;
        if !setup.sol_colors_about.is_empty() {
            // a pack that explains the row has words for players in it, before that the window's are better
            if let Some(at) = pack.at("solc") {
                pack.settings[at].opts = colours.iter().map(colour).collect();
            }
        } else {
            let ids: Vec<String> = colours.iter().map(|c| c.id.clone()).collect();
            pack.offered(&design, "solc", &ids, |v| {
                colours
                    .iter()
                    .find(|c| c.id == v)
                    .map_or_else(|| made(v, v, ""), colour)
            });
        }
        let mut sizes = Vec::new();
        if !setup.resolutions.is_empty() {
            sizes.push("keep".to_string());
            sizes.extend(setup.resolutions.iter().cloned());
            sizes.push("custom".to_string());
        }
        pack.offered(&design, "res", &sizes, |v| made(v, &v.replacen('x', "×", 1), ""));
        if !setup.sol
            && let Some(at) = pack.at("light")
        {
            pack.settings[at].opts.retain(|o| !o.id.is("sol"));
        }

        // the page failed on a found game without picks: here it reads as no game
        let Some(mut picks) = setup.choices.clone().filter(|_| setup.found) else {
            return (pack, None);
        };
        if picks.is("textures", "yours") {
            picks.set("textures", YOURS_MIP);
        }
        for id in ["textures", "filter", "shader", "farz"] {
            pack.offer(id, picks.get(id), setup.yours.get(id).map(String::as_str));
        }
        // lines of the player's own are neither off nor on: such a switch is a row of choices until one is picked
        for at in 0..pack.settings.len() {
            let d = &pack.settings[at];
            let yours = |see: &String| picks.see.get(see).is_some_and(|v| v == "yours");
            if d.see.as_ref().is_some_and(yours) {
                let id = d.id.clone();
                pack.offer(&id, Some(&Val::text("yours")), None);
                pack.settings[at].toggle = false;
            }
        }
        (pack, Some(picks))
    }

    /// Where the row is that the page had under this id. Of two rows with one id that was the later one.
    fn at(&self, id: &str) -> Option<usize> {
        self.settings.iter().rposition(|d| d.id == id)
    }

    /// The pack's own choices, under the window's names and explanations where it has them.
    fn offered(&mut self, design: &Pack, id: &str, ids: &[String], make: impl Fn(&str) -> Opt) {
        let (Some(at), false) = (self.at(id), ids.is_empty()) else {
            return;
        };
        let own = design.by(id).map_or(&[][..], |d| &d.opts);
        self.settings[at].opts = ids
            .iter()
            .map(|v| {
                let known = own.iter().find(|o| o.id.to_string() == *v);
                known.cloned().unwrap_or_else(|| make(v))
            })
            .collect();
    }

    /// A value the window has no choice for ("as you have it") gets one of its own, so it can be shown and kept.
    fn offer(&mut self, id: &str, value: Option<&Val>, raw: Option<&str>) {
        let (Some(at), Some(value)) = (self.at(id), value.filter(|v| !v.is(""))) else {
            return;
        };
        let d = &mut self.settings[at];
        if d.opts.iter().any(|o| o.id.same(value)) {
            return;
        }
        let mut label = match raw {
            None | Some("own") => "Yours".to_string(),
            Some(raw) => raw.to_string(),
        };
        if id == "filter" && !label.is_empty() && label.bytes().all(|b| b.is_ascii_digit()) {
            label.push('x');
        }
        if label != "Yours" {
            label = format!("Yours: {label}");
        }
        let tip = if d.see.is_some() {
            "as you have it now."
        } else {
            "As you have it now."
        };
        d.opts.push(Opt {
            id: value.clone(),
            label,
            tip: tip.to_string(),
            fps: None,
        });
    }

    /// The rows as the pack describes them. Without a description (an older pack) the window's stand.
    fn describe(&mut self, r: &Setup, design: &Pack) {
        // what the pack hides for FPS, a switch each, behind the draw distance
        let behind = self.settings.iter().position(|d| d.id == "farz");
        let behind = behind.map_or(0, |at| at + 1);
        self.settings
            .splice(behind..behind, r.switches.iter().map(switch));

        self.mods = r.mods.iter().map(|m| listed(m, design, &r.old)).collect();

        // a row's start as what is recommended there, where the pack gave it as a range
        let mut ranges = BTreeMap::new();
        for c in &r.choice_mods {
            let (at, whole) = self.choice(c);
            ranges.insert(at, whole);
        }
        let start = |d: &Setting, at: usize| ranges.get(&at).cloned().unwrap_or(Rec::Is(d.start.clone()));

        let (low, light) = (&r.map_mods.low, &r.map_mods.light);
        // what the pack gives no figure for counts nothing, as in gain.rs
        let figure = |k: &str| r.estimate.get(k).and_then(Value::as_f64).unwrap_or(0.0);
        self.estimate = Estimate {
            base: figure("base"),
            farz: figure("farz"),
            ext: figure("ext"),
        };
        self.figures = r.figures.clone();
        if !low.name.is_empty() {
            self.row_mod.insert("low".to_string(), low.name.clone());
        }
        if !light.name.is_empty() {
            self.row_mod.insert("light".to_string(), light.name.clone());
        }
        if let Some(at) = self.at("light") {
            let d = &mut self.settings[at];
            for o in d.opts.iter_mut().filter(|o| o.id.is("brighter")) {
                if !light.about.is_empty() {
                    o.tip = light.about.clone();
                }
                let fps = plain(&light.fps);
                if !fps.is_empty() {
                    o.fps = Some(fps);
                }
            }
            if light.recommended == Some(true) {
                d.rec = start(d, at);
            }
        }
        let old = self.row_mod.get("low").is_some_and(|name| r.old.contains(name));
        if let Some(at) = self.at("low") {
            let d = &mut self.settings[at];
            if !low.fps.is_empty() {
                d.fps = Some(plain(&low.fps));
            }
            d.more = some(&low.about);
            d.old = old;
            if low.recommended == Some(true) {
                d.rec = start(d, at);
            }
        }
        // the rows that are no mod: nothing recommended, or a range where the value is a number. Anything else is
        // for a later app
        for (id, x) in r.rows.as_object().into_iter().flatten() {
            let Some(at) = self.at(id).filter(|_| design.by(id).is_some()) else {
                continue;
            };
            let to = match x {
                Value::Object(_) => x.get("recommended"),
                // `false` in the place of the row's description counted like "recommended": false
                Value::Bool(false) => Some(x),
                _ => None,
            };
            match to {
                Some(Value::Bool(false)) => self.settings[at].rec = Rec::None,
                Some(Value::Array(to)) if id == "fov" => {
                    if let [Value::Number(from), Value::Number(to)] = &to[..]
                        && let (Some(from), Some(to)) = (from.as_f64(), to.as_f64())
                        && from < to
                    {
                        self.settings[at].rec = Rec::Range(from, to);
                    }
                }
                _ => {}
            }
        }
        if !r.sol_colors_about.is_empty()
            && let Some(at) = self.at("solc")
        {
            self.settings[at].about = r.sol_colors_about.clone();
        }
    }

    /// A mod that is a row of choices: over the window's own row of that id, or as a new row at the end. Says
    /// where the row is, and what recommending its start means.
    fn choice(&mut self, c: &ChoiceMod) -> (usize, Rec) {
        // the voice volume is a number everywhere
        let num = c.id == "voice";
        let start = if num {
            Val::Num(number(Some(&c.rec)))
        } else {
            match &c.rec {
                Value::String(t) => Val::text(t),
                Value::Number(n) => Val::Num(n.as_f64().unwrap_or(f64::NAN)),
                other => Val::Text(text(Some(other))),
            }
        };
        // a list of two numbers was a range to the page, whatever the row
        let whole = match &c.rec {
            Value::Array(pair) if !num => match &pair[..] {
                [Value::Number(from), Value::Number(to)] => {
                    Rec::Range(from.as_f64().unwrap_or(f64::NAN), to.as_f64().unwrap_or(f64::NAN))
                }
                _ => Rec::Is(start.clone()),
            },
            _ => Rec::Is(start.clone()),
        };
        // the page failed on an option that is null: here it is left out
        let options = c.options.iter().filter(|o| !o.is_null());
        let opts = options
            .map(|o| Opt {
                id: if num {
                    Val::Num(number(o.get("id")))
                } else {
                    Val::Text(plain(&text(o.get("id"))))
                },
                label: plain(&text(o.get("label"))),
                tip: o
                    .get("tip")
                    .filter(|t| truthy(t))
                    .map_or_else(String::new, |t| text(Some(t))),
                fps: o.get("fps").filter(|f| truthy(f)).map(|f| plain(&text(Some(f)))),
            })
            .collect();
        let at = self.at(&c.id).unwrap_or_else(|| {
            self.settings.push(Setting {
                generic: true,
                group: Some(Group::Qol),
                mod_name: Some(c.mod_name.clone()),
                ..blank(plain(&c.id), Topic::Mods)
            });
            self.settings.len() - 1
        });
        let d = &mut self.settings[at];
        d.name = plain(&c.name);
        d.about = c.about.clone();
        d.more = some(&c.more);
        d.rec = if c.recommended { whole.clone() } else { Rec::None };
        d.start = start;
        d.opts = opts;
        // a tab the window does not know leaves the row where it is
        d.topic = Topic::of(&c.tab).unwrap_or(d.topic);
        if !c.group.is_empty() {
            d.group = Some(Group::of(&c.group));
        }
        if d.mod_name.as_ref().is_some_and(|name| !name.is_empty()) {
            // a row the pack added uses the name as it is, for any other row an empty name is none
            d.mod_name = Some(c.mod_name.clone()).filter(|name| d.generic || !name.is_empty());
        } else {
            self.row_mod.insert(c.id.clone(), c.mod_name.clone());
        }
        (at, whole)
    }
}

/// A row with nothing in it yet.
fn blank(id: String, topic: Topic) -> Setting {
    Setting {
        id,
        topic,
        group: None,
        mod_name: None,
        name: String::new(),
        about: String::new(),
        more: None,
        start: Val::text(""),
        rec: Rec::None,
        opts: Vec::new(),
        only: None,
        needs: None,
        toggle: false,
        old: false,
        fine: false,
        explained: false,
        generic: false,
        see: None,
        cost: 0.0,
        fps: None,
    }
}

/// A choice the window has no words for.
fn made(id: &str, label: &str, tip: &str) -> Opt {
    Opt {
        id: Val::text(id),
        label: label.to_string(),
        tip: tip.to_string(),
        fps: None,
    }
}

/// A Sol colour in the pack's words. Without a tip its name is the tip.
fn colour(c: &SolColor) -> Opt {
    let tip = if c.tip.is_empty() {
        format!("{}.", c.name)
    } else {
        c.tip.clone()
    };
    made(&c.id, &c.name, &tip)
}

/// The row of a switch for something the pack hides.
fn switch(x: &Switch) -> Setting {
    let cost = x.fps.filter(|n| *n != 0.0 && !n.is_nan());
    Setting {
        name: plain(&x.name),
        about: x.tip.clone(),
        start: Val::text("off"),
        rec: Rec::Is(Val::text("off")),
        opts: vec![made("off", "Off", &x.off), made("on", "On", &x.on)],
        toggle: true,
        // the page asked "is there one" of the id: an empty one made no switch of the row
        see: some(&x.id),
        cost: cost.unwrap_or(0.0),
        fps: cost.map(|n| format!("{}{}%", if n > 0.0 { "+" } else { "" }, digits(n))),
        ..blank(format!("see-{}", plain(&x.id)), Topic::Graphics)
    }
}

/// A mod of the pack's list. A pack that says which tab a mod is in also says its group and its text; for any
/// other the window's own for that name count.
fn listed(m: &ModInfo, design: &Pack, old: &[String]) -> Mod {
    let own = design.mod_named(&m.name).filter(|_| m.tab.is_none());
    Mod {
        name: m.name.clone(),
        group: own.map_or_else(|| Group::of(&m.group), |d| d.group),
        tip: own.map_or_else(|| m.tip.clone(), |d| d.tip.clone()),
        fps: plain(&m.fps),
        old: old.contains(&m.name),
        tab: m.tab.as_deref().and_then(Topic::of).unwrap_or(Topic::Mods),
        about: m.about.clone(),
        start: m.start,
        rec: m.recommended,
        at: m.at.clone(),
    }
}

/// Text from the pack went into the page's HTML: it loses what could begin markup there.
fn plain(t: &str) -> String {
    t.chars().filter(|c| !matches!(c, '<' | '>' | '"')).collect()
}

/// None for an empty text: the page asked "is there one".
fn some(t: &str) -> Option<String> {
    Some(t.to_string()).filter(|t| !t.is_empty())
}

/// Whether JavaScript takes the value for true.
fn truthy(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64().is_some_and(|n| n != 0.0 && !n.is_nan()),
        Value::String(t) => !t.is_empty(),
        Value::Array(_) | Value::Object(_) => true,
    }
}

/// A number as JavaScript writes it: 4 for 4.0, 1e+21, 1e-7.
fn digits(n: f64) -> String {
    if n.is_nan() {
        "NaN".to_string()
    } else if n.is_infinite() {
        if n > 0.0 { "Infinity" } else { "-Infinity" }.to_string()
    } else if n == 0.0 {
        "0".to_string()
    } else if n.abs() >= 1e21 || n.abs() < 1e-6 {
        let short = format!("{n:e}");
        if short.contains("e-") {
            short
        } else {
            short.replacen('e', "e+", 1)
        }
    } else {
        format!("{n}")
    }
}

/// A value of the pack as text, as JavaScript's `String()` makes one. None is a key that is not there.
fn text(v: Option<&Value>) -> String {
    match v {
        None => "undefined".to_string(),
        Some(Value::Null) => "null".to_string(),
        Some(Value::Bool(b)) => b.to_string(),
        Some(Value::Number(n)) => digits(n.as_f64().unwrap_or(f64::NAN)),
        Some(Value::String(t)) => t.clone(),
        Some(Value::Array(list)) => {
            let part = |v: &Value| match v {
                Value::Null => String::new(),
                v => text(Some(v)),
            };
            list.iter().map(part).collect::<Vec<_>>().join(",")
        }
        Some(Value::Object(_)) => "[object Object]".to_string(),
    }
}

/// A value of the pack as a number, as JavaScript's `+x` makes one.
fn number(v: Option<&Value>) -> f64 {
    match v {
        None => f64::NAN,
        Some(Value::Null) => 0.0,
        Some(Value::Bool(b)) => f64::from(u8::from(*b)),
        Some(Value::Number(n)) => n.as_f64().unwrap_or(f64::NAN),
        Some(Value::String(t)) => number_of(t),
        Some(v) => number_of(&text(Some(v))),
    }
}

/// A text as a number: "" is 0, "0x1f" is 31, anything that is no number is NaN.
fn number_of(t: &str) -> f64 {
    // what JavaScript trims is not quite what Rust calls white space
    let space = |c: char| c == '\u{feff}' || (c.is_whitespace() && c != '\u{85}');
    let t = t.trim_matches(space);
    if t.is_empty() {
        return 0.0;
    }
    for (radix, marks) in [(16, ["0x", "0X"]), (8, ["0o", "0O"]), (2, ["0b", "0B"])] {
        if let Some(rest) = marks.iter().find_map(|m| t.strip_prefix(m)) {
            let figures: Option<Vec<u32>> = rest.chars().map(|c| c.to_digit(radix)).collect();
            return match figures {
                Some(figures) if !figures.is_empty() => figures
                    .iter()
                    .fold(0.0, |n, d| n * f64::from(radix) + f64::from(*d)),
                _ => f64::NAN,
            };
        }
    }
    let (sign, rest) = match t.strip_prefix('-') {
        Some(rest) => (-1.0, rest),
        None => (1.0, t.strip_prefix('+').unwrap_or(t)),
    };
    if rest == "Infinity" {
        return sign * f64::INFINITY;
    }
    // Rust also reads "inf" and "nan", and a second sign
    let first = rest
        .chars()
        .next()
        .is_some_and(|c| c.is_ascii_digit() || c == '.');
    let known = rest.chars().all(|c| c.is_ascii_digit() || ".eE+-".contains(c));
    if first && known {
        rest.parse().map_or(f64::NAN, |n: f64| sign * n)
    } else {
        f64::NAN
    }
}
