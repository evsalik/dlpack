//! Picks that are not in the game yet: kept for the next start and recalled there, set aside by "Put everything
//! back" and brought back (the page's `unsaved`, `keep`, `recall`, `forget`, `merge`, `seeing`, `changesOf`,
//! `useRecommended`, `putBack`). A setup to share is in `memory/paste.rs`.

mod paste;
#[cfg(test)]
mod tests;

use super::say::{self, Labels};
use super::{Block, Link, LinkPiece, MineBar, Piece, Say, SayKind, State, clean};
use crate::action::{Cue, Effect, Focus};
use crate::model::Model;
use crate::pack::{Group, Pack, Setting, Topic};
use crate::picks::Picks;
use crate::val::Val;
use crate::view::{GraphicsPart, Panel, RowKey};
use dlpack_words::{t, tf};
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
            .is_some_and(|mine| changed(self, &mine) != changed(self, &self.s))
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
    let asking = model.flow.risk.is_some();
    if !asking && !matches!(model.flow.state, State::Ready | State::Failed | State::Done) {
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
        // a setting of their own that the picks do not know: as found
        for (k, v) in &now.own {
            x.own.entry(k.clone()).or_insert(*v);
        }
    }
    model.pack.settle_own(&mut x, model.flow.world.found.as_ref());
    x
}

/// The choice of a row that reads like `v` (the page's `opt`).
fn choice<'a>(d: &'a Setting, v: &Value) -> Option<&'a Val> {
    let v: Val = serde_json::from_value(v.clone()).ok()?;
    d.opts.iter().map(|o| &o.id).find(|id| id.same(&v))
}

/// A number of one's own that the row's stretch still takes.
fn own(d: &Setting, v: &Value) -> Option<Val> {
    let v: Val = serde_json::from_value(v.clone()).ok()?;
    d.exact.as_ref()?.accept(&v)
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
        if let Some(id) = row.and_then(|d| choice(d, v).cloned().or_else(|| own(d, v))) {
            out.set(k, id);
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
        choice(d, v).cloned().or_else(|| own(d, v)).map(|v| v.to_string())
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
    model.ui.tuned = None;
    model.pack.reset(&mut model.s);
    for k in &model.pack.skins {
        if let Some(on) = model.s.skins.get_mut(&k.name) {
            *on = k.recommended;
        }
    }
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
    blocks.iter().flat_map(|b| {
        let of = |p: &Piece| match p {
            Piece::Link(l) => Some(l.act),
            _ => None,
        };
        match b {
            Block::Say(s) => s.body.iter().filter_map(of).collect(),
            _ => Vec::new(),
        }
    })
}

/// "Full list" with "Only my changes" on: its two columns with only what is other than recommended, and the old
/// picks after "Use everything recommended".
pub(crate) fn plan(model: &Model) -> Vec<Block> {
    let mut out: Vec<Block> = switch(model, true).into_iter().collect();
    let now = changed(model, &model.s);
    let link = |act, label: &str| Block::Say(Say::new("", vec![Piece::Link(piece(act, label))]));
    for (n, place) in (0u16..).zip(PLACES) {
        let values: Vec<Piece> = here(model, &now, place)
            .map(|c| c.chip(cost(model, &c.target), mark(model, &c.target)))
            .collect();
        if !values.is_empty() {
            let way = piece(Link::Go(n), t("Take me there"));
            out.push(Block::Say(Say::new(t(place.title(&model.pack)), values).go(way)));
        }
    }
    if !now.is_empty() {
        out.push(link(Link::Reset, t("Use everything recommended")));
    }
    if let Some(aside) = model.flow.memory.aside.as_ref().filter(|_| model.was_picked()) {
        out.push(Block::Lead {
            text: t("Your old picks").to_string(),
            link: None,
        });
        let old = changed(model, &aside.mine);
        for place in PLACES {
            let values: Vec<Piece> = here(model, &old, place)
                .map(|c| c.chip(String::new(), None))
                .collect();
            if !values.is_empty() {
                out.push(Block::Say(
                    Say::new(t(place.title(&model.pack)), values).kind(SayKind::Past),
                ));
            }
        }
        out.push(link(Link::Undo, t("Put mine back")));
    }
    out
}

/// A category of the list, by the name it has there.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Place {
    Group(Group),
    Tab(Topic),
}

/// The categories in the order of "Full list".
const PLACES: [Place; 9] = [
    Place::Group(Group::Fps),
    Place::Group(Group::Fix),
    Place::Group(Group::Qol),
    Place::Group(Group::Extras),
    Place::Tab(Topic::Map),
    Place::Tab(Topic::Graphics),
    Place::Tab(Topic::Network),
    Place::Tab(Topic::Sound),
    Place::Tab(Topic::Yours),
];

impl Place {
    fn title(self, pack: &Pack) -> &'static str {
        match self {
            Place::Group(g) => g.title(),
            Place::Tab(t) => pack.title(t),
        }
    }
}

/// The category a change stands in.
fn place(model: &Model, target: &Target) -> Place {
    let of = |tab: Topic, group: Option<Group>| match (tab, group) {
        (Topic::Mods, Some(g)) => Place::Group(g),
        _ => Place::Tab(tab),
    };
    match target {
        Target::Row(id) => model
            .pack
            .by(id)
            .map_or(Place::Tab(Topic::Graphics), |d| of(d.topic, d.group)),
        Target::Mod(name, _) => model
            .pack
            .mod_named(name)
            .map_or(Place::Tab(Topic::Yours), |m| of(m.tab, Some(m.group))),
        Target::Skins(_) => Place::Tab(Topic::Yours),
    }
}

fn here<'a>(model: &'a Model, all: &'a [Change], at: Place) -> impl Iterator<Item = &'a Change> {
    all.iter().filter(move |c| place(model, &c.target) == at)
}

/// Where "Take me there" goes.
pub(crate) struct There {
    pub panel: Panel,
    pub group: Option<Group>,
    /// A row whose choices can take the keyboard.
    pub row: Option<String>,
    /// The part of Graphics its row is in.
    pub part: Option<GraphicsPart>,
    /// The rows of everything that is changed there.
    pub changed: Vec<RowKey>,
}

/// The way to the nth category. None: nothing is changed there.
pub(crate) fn there(model: &Model, n: u16) -> Option<There> {
    let at = *PLACES.get(usize::from(n))?;
    let now = changed(model, &model.s);
    let first = here(model, &now, at).next()?;
    let row = match &first.target {
        Target::Row(id) => model.pack.by(id).filter(|d| !d.toggle).map(|d| d.id.clone()),
        _ => None,
    };
    let (panel, group) = match at {
        Place::Group(g) => (Panel::Mods, Some(g)),
        Place::Tab(Topic::Map) => (Panel::Map, None),
        Place::Tab(Topic::Graphics) => (Panel::Graphics, None),
        Place::Tab(Topic::Network) => (Panel::Network, None),
        Place::Tab(Topic::Sound) => (Panel::Sound, None),
        Place::Tab(Topic::Mods) => (Panel::Mods, None),
        Place::Tab(Topic::Yours) => (Panel::Yours, None),
    };
    let part = (panel == Panel::Graphics).then(|| match &first.target {
        Target::Row(id) => model.part_of(id),
        _ => GraphicsPart::Main,
    });
    let changed = here(model, &now, at).flat_map(|c| c.target.rows()).collect();
    Some(There {
        panel,
        group,
        row,
        part,
        changed,
    })
}

/// The switch over "Full list". None while there is nothing it could show alone.
pub(crate) fn switch(model: &Model, on: bool) -> Option<Block> {
    if nothing_changed(model) {
        return None;
    }
    let text = if !on {
        t("Everything an install puts into the game")
    } else if changed(model, &model.s).is_empty() {
        t("Everything is as recommended")
    } else {
        t("Everything else is as recommended")
    };
    Some(Block::Mine(MineBar {
        text: text.to_string(),
        label: t("Only my changes").to_string(),
        on,
    }))
}

/// Nothing differs from what is recommended, and no old picks wait to come back.
pub(crate) fn nothing_changed(model: &Model) -> bool {
    changed(model, &model.s).is_empty() && !model.was_picked()
}

fn piece(act: Link, label: &str) -> LinkPiece {
    LinkPiece {
        label: label.to_string(),
        act,
        expanded: None,
    }
}

/// What one line of the changes stands for.
#[derive(Debug, Clone, PartialEq)]
enum Target {
    /// A row, by its id.
    Row(String),
    /// A mod that is a switch, and what is recommended.
    Mod(String, bool),
    /// Own mods switched other than recommended: those that go to the backup, one or all of one kind, or one kept.
    Skins(Vec<String>),
}

impl Target {
    fn rows(&self) -> Vec<RowKey> {
        match self {
            Target::Row(id) => vec![RowKey::Setting(id.clone())],
            Target::Mod(name, _) => vec![RowKey::Mod(name.clone())],
            Target::Skins(keys) => keys.iter().cloned().map(RowKey::Skin).collect(),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
struct Change {
    target: Target,
    name: String,
    now: String,
}

impl Change {
    /// A value of the list: the name, what is picked, and what that costs.
    fn chip(&self, fps: String, warn: Option<String>) -> Piece {
        let name = match self.target {
            // an own mod may have no name but what is in it
            Target::Skins(_) => say::file_name(&self.name),
            _ => t(&self.name).to_string(),
        };
        let mut pieces = vec![Piece::text(format!("{name} ")), Piece::strong(t(&self.now))];
        if !fps.is_empty() {
            pieces.push(Piece::Soft(fps));
        }
        pieces.extend(warn.map(Piece::Warn));
        Piece::chip(pieces)
    }
}

/// The warning word behind a change, where the pack marks its value.
fn mark(model: &Model, target: &Target) -> Option<String> {
    let id = match target {
        Target::Row(id) => id,
        Target::Mod(name, _) => name,
        Target::Skins(_) => return None,
    };
    model.warning(&model.s, id)
}

/// The values that are other than recommended, category by category, but for the rows and mods in `skip`.
pub(crate) fn others(model: &Model, skip: &[&str]) -> Vec<Block> {
    let now = changed(model, &model.s);
    let kept = |c: &&Change| match &c.target {
        Target::Row(id) => !skip.contains(&id.as_str()),
        Target::Mod(name, _) => !skip.contains(&name.as_str()),
        Target::Skins(_) => true,
    };
    let mut out = Vec::new();
    for place in PLACES {
        let values: Vec<Piece> = here(model, &now, place)
            .filter(kept)
            .map(|c| c.chip(cost(model, &c.target), mark(model, &c.target)))
            .collect();
        if !values.is_empty() {
            out.push(Block::Say(Say::new(t(place.title(&model.pack)), values)));
        }
    }
    out
}

/// What the value picked in a row or for a mod costs or gives against the recommended one, "+6% FPS".
pub(crate) fn figure(model: &Model, id: &str) -> String {
    let target = match model.pack.by(id) {
        Some(_) => Target::Row(id.to_string()),
        None => Target::Mod(id.to_string(), false),
    };
    cost(model, &target)
}

/// What `x` has other than recommended, one by one: the rows, the mods that are off, the own mods that go, the
/// mods that are on (the page's `changesOf`).
fn changed(model: &Model, x: &Picks) -> Vec<Change> {
    let pack = &model.pack;
    let change = |target, name: &str, now: &str| Change {
        target,
        name: name.to_string(),
        now: now.to_string(),
    };
    let mut out: Vec<Change> = pack
        .changes(x)
        .into_iter()
        .map(|id| {
            let name = pack.by(&id).map_or("", |d| &d.name);
            let now = pack.label(x, &id);
            change(Target::Row(id.clone()), name, &now)
        })
        .collect();
    out.extend(
        pack.off(x)
            .iter()
            .map(|m| change(Target::Mod(m.name.clone(), true), &m.name, "Off")),
    );
    // only an own mod switched other than recommended is a change
    let own = |on: bool| -> Vec<&String> {
        x.skins
            .iter()
            .filter(|(name, kept)| **kept == on && recommended(model, name) != on)
            .map(|(name, _)| name)
            .collect()
    };
    // one with a name of its own stands alone, the others are counted by kind
    let titled = |key: &String| {
        let known = model.pack.skins.iter().find(|k| &k.name == key);
        known.is_some_and(|k| !k.title.is_empty())
    };
    let (named, plain): (Vec<&String>, Vec<&String>) = own(false).into_iter().partition(|k| titled(k));
    out.extend(named.into_iter().map(|key| {
        let target = Target::Skins(vec![key.clone()]);
        change(target, model.skin_shown(key), "Off")
    }));
    out.extend(
        say::kinds(&plain)
            .into_iter()
            .zip(say::kind_members(&plain))
            .map(|(name, all)| change(Target::Skins(all), &name, "Off")),
    );
    out.extend(
        pack.added(x)
            .iter()
            .map(|m| change(Target::Mod(m.name.clone(), false), &m.name, "On")),
    );
    out.extend(own(true).into_iter().map(|key| {
        let target = Target::Skins(vec![key.clone()]);
        change(target, model.skin_shown(key), "On")
    }));
    out
}

/// Whether an own mod is recommended to stay on. One the pack says nothing of is.
fn recommended(model: &Model, name: &str) -> bool {
    let skin = model.pack.skins.iter().find(|k| k.name == name);
    skin.is_none_or(|k| k.recommended)
}

/// `s` with one change taken back.
fn revert(model: &Model, s: &mut Picks, target: &Target) {
    let pack = &model.pack;
    match target {
        Target::Row(id) => {
            if let Some(d) = pack.by(id) {
                pack.reset_row(s, d);
            }
        }
        Target::Mod(name, on) => {
            s.mods.insert(name.clone(), *on);
        }
        Target::Skins(names) => {
            for name in names {
                s.skins.insert(name.clone(), recommended(model, name));
            }
        }
    }
    pack.follow(s);
}

/// What a change costs: how far the FPS of what is picked is from that with it taken back. "about" where the figure
/// is not one mod's own: a preset is three rows, and "~" in the pack marks an estimate.
fn cost(model: &Model, target: &Target) -> String {
    let mut back = model.s.clone();
    revert(model, &mut back, target);
    let of = |s: &Picks| 1.0 + model.sum_of(s).unwrap_or(0.0);
    let x = of(&model.s) / of(&back) - 1.0;
    if say::flat(x) || !x.is_finite() {
        return own_figure(model, target);
    }
    let pack = &model.pack;
    let estimate = |fps: Option<&str>| fps.is_some_and(|f| f.starts_with('~'));
    let of_mod = |name: &str| estimate(pack.mod_named(name).map(|m| m.fps.as_str()));
    let about = match target {
        Target::Row(id) => {
            id == "preset"
                || pack
                    .own_at(&model.s, id)
                    .is_some_and(|(_, n)| pack.by(id).and_then(|d| pack.line(d, n)).is_some_and(|l| !l.1))
                || pack.by(id).is_some_and(|d| {
                    estimate(d.fps.as_deref())
                        || d.opts.iter().any(|o| estimate(o.fps.as_deref()))
                        || d.mod_name.as_deref().is_some_and(of_mod)
                })
        }
        Target::Mod(name, _) => of_mod(name),
        Target::Skins(_) => false,
    };
    if about {
        tf!("about {points} FPS", points = say::points(x))
    } else {
        format!("{} FPS", say::points(x))
    }
}

/// An estimate the total does not count ("~+1%"): the mod's own figure, as its row shows it, the other way round
/// for one that is off.
fn own_figure(model: &Model, target: &Target) -> String {
    let Target::Mod(name, recommended) = target else {
        return String::new();
    };
    let Some(figure) = model.pack.mod_named(name).and_then(|m| m.fps.strip_prefix("~+")) else {
        return String::new();
    };
    let sign = if *recommended { "\u{2212}" } else { "+" };
    let points = format!("{sign}{}", say::decimals(figure.to_string()));
    tf!("about {points} FPS", points = points)
}
