//! Picks that are not in the game yet: kept for the next start and recalled there, set aside by "Use everything
//! recommended" and put back (the page's `unsaved`, `keep`, `recall`, `forget`, `merge`, `seeing`, `changesOf`,
//! `useRecommended`, `putBack`). A setup to share is in `memory/paste.rs`.

mod paste;
#[cfg(test)]
mod tests;

use super::say::{self, Labels};
use super::{Block, Link, Piece, Say, SayKind, State, clean};
use crate::action::{Cue, Effect, Focus};
use crate::model::Model;
use crate::pack::Setting;
use crate::picks::Picks;
use crate::val::Val;
use crate::view::Panel;
pub use paste::{Given, Pasted, Swap};
pub(crate) use paste::{copy_setup, leave, mine_back, offered, pasted, use_setup};
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;

/// What a typed field of view may be.
const FOV: (f64, f64) = (1.6, 3.0);
/// What a typed side of the picture may be.
const SIDE: (f64, f64) = (480.0, 16384.0);

/// What "Use everything recommended" has set aside: the picks as they were, and the setup right after it.
#[derive(Debug, Clone, PartialEq)]
pub struct Aside {
    pub mine: Picks,
    pub after: Picks,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Memory {
    pub aside: Option<Aside>,
    /// The setup that was pasted last, and what it took the place of.
    pub given: Option<Given>,
    pub swap: Option<Swap>,
    /// What was picked before the app restarted into this version.
    pub kept: Option<Picks>,
    /// The picks last handed to the engine to keep, so the same ones are not sent twice.
    pub sent: Option<Value>,
    /// Picks of the last start were looked at: what is left of them is sent in any case.
    pub resend: bool,
    /// The tab the paste panel was opened from.
    pub came_from: Option<Panel>,
    pub labels: Labels,
}

impl Model {
    /// The picks that are not in the game: what differs from the setup as it was read. None: nothing.
    pub fn unsaved(&self) -> Option<Value> {
        let (s, from) = (&self.s, self.full(&self.read));
        let mut out = Map::new();
        for (k, v) in &s.values {
            if k != clean::KEY && from.values.get(k) != Some(v) {
                out.insert(k.clone(), plain(v));
            }
        }
        let picked = s.mods.iter().filter(|(k, _)| !self.follows(k));
        differing(&mut out, "mods", picked, &from.mods);
        differing(&mut out, "see", &s.see, &from.see);
        differing(&mut out, "options", &s.options, &from.options);
        differing(&mut out, "skins", &s.skins, &from.skins);
        differing(&mut out, "own", &s.own, &from.own);
        // told from where the switch starts, not from the setup the window stands on
        if let Some(to) = self.flow.world.clean.as_ref().and_then(|c| c.moved(s)) {
            out.insert(clean::KEY.to_string(), json!(to));
        }
        (!out.is_empty()).then_some(Value::Object(out))
    }

    /// That switch goes with the resolution, nobody picked it.
    fn follows(&self, name: &str) -> bool {
        self.s.fresh
            && !self.s.touched.get(name).copied().unwrap_or(false)
            && self.pack.mod_named(name).is_some_and(|m| !m.at.is_empty())
    }

    /// "Use everything recommended" has set picks aside that can come back.
    pub fn was_picked(&self) -> bool {
        self.mine_again()
            .is_some_and(|mine| changes_of(self, &mine) != changes_of(self, &self.s))
    }

    /// Every line of the list as it stood when it was set aside. What was picked meanwhile in other rows stays.
    fn mine_again(&self) -> Option<Picks> {
        let aside = self.flow.memory.aside.as_ref()?;
        Some(merge(self, &aside.mine, &aside.after, &self.s))
    }
}

/// A value as the page's JSON has it: 4, not 4.0.
fn plain(v: &Val) -> Value {
    match v {
        Val::Num(n) if n.fract() == 0.0 && n.abs() < 1e15 => json!(*n as i64),
        Val::Num(n) => json!(n),
        Val::Text(t) => json!(t),
    }
}

fn differing<'a, T: PartialEq + Clone + Into<Value> + 'a>(
    out: &mut Map<String, Value>,
    key: &str,
    now: impl IntoIterator<Item = (&'a String, &'a T)>,
    from: &BTreeMap<String, T>,
) {
    let l: Map<String, Value> = now
        .into_iter()
        .filter(|(k, v)| from.get(*k) != Some(*v))
        .map(|(k, v)| (k.clone(), v.clone().into()))
        .collect();
    if !l.is_empty() {
        out.insert(key.to_string(), Value::Object(l));
    }
}

/// After every action: hands the unsaved picks to the engine when they changed (the page's `keep`).
pub(crate) fn keep(model: &mut Model, fx: &mut Vec<Effect>) {
    // what a "Copy" link says lasts as long as its panel stays open
    if model.ui.open != Some(Panel::Full) {
        model.flow.memory.labels.setup = None;
    }
    model.pack.follow(&mut model.s);
    if !matches!(model.flow.state, State::Ready | State::Failed | State::Done) {
        return;
    }
    let x = model.unsaved();
    if x.is_none() {
        model.last = false;
    }
    let memory = &mut model.flow.memory;
    if memory.resend || memory.sent != x {
        memory.resend = false;
        memory.sent = x.clone();
        // the page kept them while it drew, before it asked the engine for anything that follows from the action
        fx.insert(0, Effect::Keep(x));
    }
}

/// The setup `found` in full, with what was picked meanwhile: every pick of `mine` that differs from `before` (the
/// page's `merge`).
pub(crate) fn merge(model: &Model, mine: &Picks, before: &Picks, found: &Picks) -> Picks {
    fn over<T: PartialEq + Clone>(
        out: &mut BTreeMap<String, T>,
        mine: &BTreeMap<String, T>,
        before: &BTreeMap<String, T>,
    ) {
        for (k, v) in mine {
            if before.get(k) != Some(v) {
                out.insert(k.clone(), v.clone());
            }
        }
    }
    let mut out = model.full(found);
    over(&mut out.values, &mine.values, &before.values);
    over(&mut out.mods, &mine.mods, &before.mods);
    over(&mut out.see, &mine.see, &before.see);
    over(&mut out.options, &mine.options, &before.options);
    over(&mut out.skins, &mine.skins, &before.skins);
    over(&mut out.own, &mine.own, &before.own);
    over(&mut out.touched, &mine.touched, &before.touched);
    clean::settle(model, &mut out);
    out
}

/// Picks from an app before this one: a switch it did not know stands as it is in the game, its row for the map
/// extents is gone (the page's `seeing`).
pub(crate) fn seeing(model: &Model, x: &Picks) -> Picks {
    let mut x = x.clone();
    x.rename(&model.pack.renamed);
    x.values.remove("ext");
    if let Some(now) = &model.flow.world.found {
        x.dropped = x
            .dropped
            .filter(|d| !d.is_empty())
            .or_else(|| now.dropped.clone());
        for (k, v) in &now.see {
            x.see.entry(k.clone()).or_insert_with(|| v.clone());
        }
        // a mod of the player's own that came since: as found
        for (k, v) in &now.skins {
            x.skins.entry(k.clone()).or_insert(*v);
        }
    }
    x
}

/// The choice of a row that reads like `v` (the page's `opt`).
fn choice<'a>(d: &'a Setting, v: &Value) -> Option<&'a Val> {
    let v: Val = serde_json::from_value(v.clone()).ok()?;
    d.opts.iter().map(|o| &o.id).find(|id| id.same(&v))
}

/// The entries of `last[key]` that pass. Nothing where there is no such list.
fn some<T>(last: &Value, key: &str, ok: impl Fn(&str, &Value) -> Option<T>) -> BTreeMap<String, T> {
    let Some(l) = last.get(key).and_then(Value::as_object) else {
        return BTreeMap::new();
    };
    l.iter()
        .filter_map(|(k, v)| Some((k.clone(), ok(k, v)?)))
        .collect()
}

/// Brings the picks of the last start back, as far as they can still be picked.
pub(crate) fn recall(model: &mut Model) {
    let Some(last) = model.flow.world.last.clone() else {
        return;
    };
    model.flow.memory.resend = true;
    // the switch first: the other picks are laid on the setup it stands for
    let word = last.get(clean::KEY).and_then(Value::as_str).unwrap_or("");
    if clean::stand_on(model, word) {
        let found = model
            .flow
            .world
            .found
            .clone()
            .unwrap_or_else(|| model.pack.empty());
        model.take(found);
    }
    let (pack, s) = (&model.pack, &model.s);
    let mut out = Picks::default();
    for (k, v) in last.as_object().into_iter().flatten() {
        let row = pack.by(k).filter(|d| !d.generic && d.see.is_none());
        if let Some(id) = row.and_then(|d| choice(d, v)) {
            out.set(k, id.clone());
            continue;
        }
        let range = match k.as_str() {
            "fov" => FOV,
            "cw" | "ch" => SIDE,
            _ => continue,
        };
        let Ok(v) = serde_json::from_value::<Val>(v.clone()) else {
            continue;
        };
        if let Some(n) = v.num().filter(|n| *n >= range.0 && *n <= range.1) {
            out.set(k, if k == "fov" { Val::Num(n) } else { v });
        }
    }
    out.mods = some(&last, "mods", |k, v| {
        v.as_bool().filter(|_| s.mods.contains_key(k))
    });
    // an own mod is known by its name here, and another one may have that name now
    let file = |name: &str| {
        last.get("files")
            .and_then(|f| f.get(name))
            .and_then(Value::as_str)
    };
    out.skins = some(&last, "skins", |k, v| {
        let same = pack
            .skins
            .iter()
            .any(|x| x.name == k && file(k) == Some(x.file.as_str()));
        v.as_bool().filter(|_| same && s.skins.contains_key(k))
    });
    out.own = some(&last, "own", |k, v| v.as_bool().filter(|_| s.own.contains_key(k)));
    out.options = some(&last, "options", |k, v| {
        pack.settings
            .iter()
            .filter(|d| d.generic && d.mod_name.as_deref() == Some(k))
            .find_map(|d| choice(d, v))
            .map(Val::to_string)
    });
    out.see = some(&last, "see", |k, v| {
        let d = pack.by(&format!("see-{k}")).filter(|_| s.see.contains_key(k))?;
        choice(d, v).map(Val::to_string)
    });
    out.touched = out.mods.keys().map(|k| (k.clone(), true)).collect();
    let s = merge(model, &out, &Picks::default(), &model.s);
    model.s = s;
    model.last = model.unsaved().is_some();
}

/// "Drop them": the setup as it was read.
pub(crate) fn forget(model: &mut Model, fx: &mut Vec<Effect>) {
    let starts = model.flow.world.clean.as_ref().map(clean::Flip::starts);
    if starts.is_some_and(|word| clean::stand_on(model, word)) {
        let found = model
            .flow
            .world
            .found
            .clone()
            .unwrap_or_else(|| model.pack.empty());
        model.take(found);
    }
    model.s = model.full(&model.read);
    model.flow.memory.aside = None;
    // a shared setup that was in use went with the picks: it is offered anew, and "mine" is what is there now
    // (the page went on saying "Picked. Now press Install")
    if let Some(swap) = model.flow.memory.swap.take() {
        model.flow.memory.given = Some(Given {
            used: None,
            ..swap.given
        });
    }
    model.last = false;
    fx.push(Effect::Cue(Cue::Heading));
    fx.push(Effect::Focus(Focus::Go));
}

/// "Use everything recommended" keeps what was picked, own mods too, so it can come back.
pub(crate) fn use_recommended(model: &mut Model, fx: &mut Vec<Effect>) {
    let mine = match &model.flow.memory.aside {
        Some(aside) => merge(model, &model.s, &aside.after, &aside.mine),
        None => model.s.clone(),
    };
    model.pack.reset(&mut model.s);
    model.s.skins.values_mut().for_each(|on| *on = true);
    let after = model.s.clone();
    model.flow.memory.aside = Some(Aside { mine, after });
    swapped(model, Link::Undo, fx);
}

pub(crate) fn put_back(model: &mut Model, fx: &mut Vec<Effect>) {
    let Some(mine) = model.mine_again() else { return };
    model.s = mine;
    model.flow.memory.aside = None;
    swapped(model, Link::Reset, fx);
}

/// The list stays where it is: its lines change their colour, the link under them its words.
fn swapped(model: &Model, act: Link, fx: &mut Vec<Effect>) {
    let blocks = match model.ui.open {
        Some(Panel::Plan) => plan(model),
        Some(Panel::Paste) => offered(model),
        _ => return,
    };
    if links(&blocks).any(|l| l == act) {
        fx.push(Effect::Cue(Cue::Swapped));
        fx.push(Effect::Focus(Focus::Link(act)));
    }
}

/// The links of a list, top to bottom.
fn links(blocks: &[Block]) -> impl Iterator<Item = Link> {
    let bodies = blocks.iter().filter_map(|b| match b {
        Block::Say(s) => Some(&s.body),
        _ => None,
    });
    bodies.flatten().filter_map(|p| match p {
        Piece::Link(l) => Some(l.act),
        _ => None,
    })
}

/// Only what differs from the recommended setup, and the way back to it.
pub(crate) fn plan(model: &Model) -> Vec<Block> {
    let list = |x: &Picks, name: &str, link: Piece, kind: SayKind| {
        let mut body = changes_of(model, x);
        (!body.is_empty()).then(|| {
            body.push(link);
            Block::Say(Say::new(name, body).kind(kind))
        })
    };
    let reset = Piece::link(Link::Reset, "Use everything recommended");
    let mut out: Vec<Block> = list(&model.s, "Your picks", reset, SayKind::Plain)
        .into_iter()
        .collect();
    if let Some(aside) = model.flow.memory.aside.as_ref().filter(|_| model.was_picked()) {
        let undo = Piece::link(Link::Undo, "Put mine back");
        out.extend(list(&aside.mine, "Your old picks", undo, SayKind::Past));
    }
    out
}

/// What `x` has other than recommended, line by line (the page's `changesOf`).
fn changes_of(model: &Model, x: &Picks) -> Vec<Piece> {
    let pack = &model.pack;
    let mut out: Vec<Piece> = pack
        .changes(x)
        .iter()
        .map(|id| {
            Piece::row(vec![
                Piece::text(format!("{} ", pack.by(id).map_or("", |d| &d.name))),
                Piece::strong(pack.label(x, id)),
                Piece::text(", recommended "),
                Piece::strong(pack.rec_label(id)),
            ])
        })
        .collect();
    let mut names = |word: &str, l: Vec<String>| {
        if !l.is_empty() {
            out.push(Piece::row(vec![Piece::text(word), Piece::strong(l.join(", "))]));
        }
    };
    let mut off: Vec<String> = pack.off(x).iter().map(|m| m.name.clone()).collect();
    let skins: Vec<&String> = x.skins.iter().filter(|(_, on)| !**on).map(|(k, _)| k).collect();
    off.extend(say::kinds(&skins));
    names("Off ", off);
    names("On ", pack.added(x).iter().map(|m| m.name.clone()).collect());
    out
}
