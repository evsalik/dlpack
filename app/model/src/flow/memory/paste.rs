//! A setup to share: the picks as a line of text, and what a pasted one would change (the page's `copySetup`,
//! `pasted`, `leave`, `offered`, `between`, `differs`, `leftOut`, `useSetup`, `mineBack`). The text itself is
//! made and read by `dlpack-setup-code`.

use super::{Aside, FOV, links, swapped};
use crate::action::{Effect, Focus};
use crate::flow::say::{capital, low};
use crate::flow::{Block, Copied, Link, Piece, Say, SayKind, State, build};
use crate::model::Model;
use crate::pack::{Pack, Rec};
use crate::picks::Picks;
use crate::view::Panel;
use dlpack_setup_code::{self as code, Code, Problem};
use dlpack_words::{t, tf};

/// What a paste brought.
#[derive(Debug, Clone, PartialEq)]
pub enum Pasted {
    Setup(Code),
    /// The text holds no setup for this app.
    Not(Problem),
    /// Windows did not let the app at the clipboard. With Ctrl+V the player hands it over.
    Shut,
}

/// The setup that was pasted last.
#[derive(Debug, Clone, PartialEq)]
pub struct Given {
    pub what: Pasted,
    /// What using it has changed, as it was listed then.
    pub used: Option<Vec<Block>>,
}

/// What a used setup took the place of.
#[derive(Debug, Clone, PartialEq)]
pub struct Swap {
    /// The picks as they were before the first of several setups that were tried.
    pub mine: Picks,
    /// The rows and mods that are others since.
    pub ids: Vec<String>,
    pub aside: Option<Aside>,
    pub given: Given,
}

/// The preset's own rows: one line when both setups have a preset.
const PARTS: [&str; 3] = ["textures", "filter", "shader"];

/// Picks as the share code reads and changes them.
#[derive(Clone)]
struct Sheet<'a> {
    pack: &'a Pack,
    /// The picks at the start: a value of theirs may be no choice of the row.
    first: &'a Picks,
    s: Picks,
}

impl<'a> Sheet<'a> {
    fn new(model: &'a Model) -> Sheet<'a> {
        Sheet {
            pack: &model.pack,
            first: &model.s,
            s: model.s.clone(),
        }
    }
}

impl code::Setup for Sheet<'_> {
    fn value(&self, row: &str) -> String {
        self.pack.code_value(&self.s, row)
    }

    fn put(&mut self, row: &str, value: &str) {
        let choice = self
            .pack
            .by(row)
            .and_then(|d| d.opts.iter().find(|o| o.id.to_string() == value))
            .map(|o| o.id.clone());
        let before = || {
            self.pack
                .value(self.first, row)
                .filter(|v| v.to_string() == value)
        };
        match choice.or_else(before) {
            Some(v) => self.pack.put(&mut self.s, row, v),
            // the setup said nothing there, and so it does again
            None => {
                self.s.values.remove(row);
            }
        }
    }

    fn usable(&self, row: &str) -> bool {
        self.pack.usable(&self.s, row)
    }

    fn is_on(&self, name: &str) -> bool {
        self.s.has(name)
    }

    fn switch(&mut self, name: &str, on: bool) {
        self.s.mods.insert(name.to_string(), on);
    }

    fn fov(&self) -> f64 {
        self.s.fov()
    }

    fn set_fov(&mut self, fov: f64) {
        self.s.set("fov", fov);
    }

    fn place(&self, row: &str) -> Option<usize> {
        self.pack.code_place(&self.s, row)
    }

    fn put_place(&mut self, row: &str, place: usize) -> bool {
        self.pack.put_place(&mut self.s, row, place)
    }
}

/// What the picks would be with those of a code, and what of it this pack or this PC can't do.
struct Offer {
    next: Picks,
    kept: Vec<String>,
    unknown: usize,
    newer: bool,
    version: String,
    no_sol: bool,
}

fn offer(model: &Model, code: &Code) -> Offer {
    let code = renamed(&model.pack, code);
    let used = code::apply(&model.pack.for_code(), &Sheet::new(model), &code, FOV);
    // the app once had a row for Sol's version: a code that names it says nothing that is missing here
    let gone = code.rows.iter().any(|(hash, _)| *hash == code::name_of("solv"));
    Offer {
        next: used.next.s,
        kept: used.kept,
        unknown: used.unknown.saturating_sub(usize::from(gone)),
        newer: used.newer,
        version: used.version,
        no_sol: used.no_sol,
    }
}

/// A code names a mod by a hash of its name, and the row of a mod with choices by one of "opt:" and the name. A
/// code from before the pack renamed a mod says the old ones.
fn renamed(pack: &Pack, code: &Code) -> Code {
    let mut code = code.clone();
    for (was, now) in &pack.renamed {
        for (hash, _) in &mut code.mods {
            if *hash == code::name_of(was) {
                *hash = code::name_of(now);
            }
        }
        for (hash, _) in &mut code.rows {
            if *hash == code::name_of(&format!("opt:{was}")) {
                *hash = code::name_of(&format!("opt:{now}"));
            }
        }
    }
    was_a_switch(pack, &mut code);
    code
}

/// A code from before the pack made a mod's switch a row of choices says only on or off. On is what the switch
/// installed, the choice the pack recommends.
fn was_a_switch(pack: &Pack, code: &mut Code) {
    for d in &pack.settings {
        let (Some(name), Rec::Is(on)) = (d.mod_name.as_deref().filter(|n| !n.is_empty()), &d.rec) else {
            continue;
        };
        let (mod_, row) = (code::name_of(name), code::name_of(&d.id));
        let Some(i) = code.mods.iter().position(|(hash, _)| *hash == mod_) else {
            continue;
        };
        let (_, was_on) = code.mods.remove(i);
        if !code.rows.iter().any(|(hash, _)| *hash == row) {
            let pick = if was_on { on.to_string() } else { "off".into() };
            code.rows.push((row, code::value_of(&pick)));
        }
    }
}

pub(crate) fn copy_setup(model: &mut Model, fx: &mut Vec<Effect>) {
    fx.push(Effect::Copy {
        what: Copied::Setup,
        text: code::write(&model.pack.for_code(), &Sheet::new(model), FOV),
    });
}

/// The panels that have a tab of their own.
fn tab(open: Option<Panel>) -> Option<Panel> {
    open.filter(|p| *p == Panel::Full || Panel::TABS.contains(p))
}

pub(crate) fn pasted(model: &mut Model, text: Option<String>, fx: &mut Vec<Effect>) {
    if matches!(
        model.flow.state,
        State::Getting | State::Nonet | State::Lost | State::Installing | State::Ask
    ) {
        return;
    }
    if model.ui.open != Some(Panel::Paste) {
        model.flow.memory.came_from = tab(model.ui.open);
    }
    let what = match text.as_deref().map(code::read) {
        None => Pasted::Shut,
        Some(Ok(code)) => Pasted::Setup(code),
        Some(Err(problem)) => Pasted::Not(problem),
    };
    model.flow.memory.given = Some(Given { what, used: None });
    model.flow.update.older = false;
    model.flow.full.shown = false;
    model.flow.state = State::Ready;
    build(model, Some(Panel::Paste), fx);
    if let Some(first) = links(&offered(model)).next() {
        fx.push(Effect::Focus(Focus::Link(first)));
    }
}

/// "Leave it", "Close", Escape: back to the tab the paste came from.
pub(crate) fn leave(model: &mut Model, fx: &mut Vec<Effect>) {
    let to = model.flow.memory.came_from;
    build(model, to, fx);
    match to {
        Some(Panel::Full) => fx.push(Effect::Focus(Focus::Link(Link::Paste))),
        Some(t) => fx.push(Effect::Focus(Focus::Tab(t))),
        None => {}
    }
}

fn pair(links: Vec<Piece>) -> Block {
    Block::Say(Say::new("", links).kind(SayKind::Pair))
}

fn lead(text: &str) -> Block {
    Block::Lead {
        text: text.into(),
        link: None,
    }
}

/// What a pasted setup would change.
pub(crate) fn offered(model: &Model) -> Vec<Block> {
    let Some(given) = &model.flow.memory.given else {
        return Vec::new();
    };
    let problem = |text: &str, again: bool| {
        let mut body = vec![Piece::text(text)];
        if again {
            body.push(Piece::link(Link::Paste, t("Try again")));
        }
        vec![Block::Say(Say::new(t("Paste setup"), body))]
    };
    let code = match &given.what {
        Pasted::Setup(code) => code,
        Pasted::Not(Problem::Missing) => {
            return problem(
                t("There is no setup in the clipboard. Copy the line your friend sent, then try again."),
                true,
            );
        }
        Pasted::Not(Problem::Broken) => {
            return problem(t("This setup is incomplete. Copy the whole line again."), true);
        }
        Pasted::Not(Problem::Newer) => {
            return problem(t("This setup is from a newer app. Update the app first."), false);
        }
        Pasted::Shut => return problem(t("Press Ctrl+V to paste the setup."), false),
    };
    if let Some(used) = &given.used {
        let mut out = vec![lead(t("Picked. Now press Install"))];
        out.extend(used.iter().cloned());
        out.push(pair(vec![Piece::link(Link::Mine, t("Put mine back"))]));
        return out;
    }
    let x = offer(model, code);
    let diff = between(&model.pack, &model.s, &x.next);
    if !diff.ids.is_empty() {
        let mut out = vec![lead(t("This setup changes"))];
        out.extend(differs(model, &diff, &x));
        out.push(pair(vec![
            Piece::link(Link::Use, t("Use this setup")),
            Piece::link(Link::Leave, t("Leave it")),
        ]));
        return out;
    }
    let close = Piece::link(Link::Leave, t("Close"));
    match left_out(model, &x) {
        Some(out) => vec![
            Block::Say(Say::text(
                t("Paste setup"),
                t("You already have the rest of this setup picked."),
            )),
            out,
            pair(vec![close]),
        ],
        None => vec![Block::Say(Say::new(
            t("Paste setup"),
            vec![Piece::text(t("You already have this setup picked.")), close],
        ))],
    }
}

/// The picks of one setup that are others in another one.
#[derive(Default)]
struct Between {
    /// Name, from, to, the row's id.
    from: Vec<(String, String, String, String)>,
    on: Vec<String>,
    off: Vec<String>,
    /// Every row and mod that differs, also those that have no line of their own.
    ids: Vec<String>,
}

/// Texture resolution, filtering and shader detail are one line when both have a preset.
fn between(pack: &Pack, a: &Picks, b: &Picks) -> Between {
    let mut t = Between::default();
    let whole = pack.preset_of(a) != "mix" && pack.preset_of(b) != "mix";
    for d in &pack.settings {
        let id = d.id.as_str();
        let (old, now) = (pack.label(a, id), pack.label(b, id));
        if old == now {
            continue;
        }
        if id != "preset" {
            t.ids.push(id.to_string());
        }
        let covered = if whole {
            PARTS.contains(&id)
        } else {
            id == "preset"
        };
        if covered {
            continue;
        }
        if d.toggle {
            let on = pack.value(b, id).is_some_and(|v| v.is("on"));
            if on { &mut t.on } else { &mut t.off }.push(d.name.clone());
        } else {
            t.from
                .push((d.name.clone(), low(&old), low(&now), id.to_string()));
        }
    }
    for m in &pack.mods {
        if pack.as_choice(&m.name).is_none() && a.has(&m.name) != b.has(&m.name) {
            t.ids.push(m.name.clone());
            if b.has(&m.name) { &mut t.on } else { &mut t.off }.push(m.name.clone());
        }
    }
    t
}

fn differs(model: &Model, diff: &Between, x: &Offer) -> Vec<Block> {
    let mut out = Vec::new();
    let sol_here = model.was.as_ref().is_some_and(|w| w.is("light", "sol"));
    if !diff.from.is_empty() {
        let line = |(name, a, b, id): &(String, String, String, String)| {
            let mut l = vec![
                Piece::text(tf!("{name} from {a} to ", name = t(name), a = t(a))),
                Piece::strong(t(b)),
            ];
            l.extend(model.warning(&x.next, id).map(Piece::Warn));
            if id == "light" && x.next.is("light", "sol") && !sol_here {
                l.push(Piece::text(t(", a download of 1 GB")));
            }
            Piece::row(l)
        };
        out.push(Block::Say(Say::new(
            t("Settings"),
            diff.from.iter().map(line).collect(),
        )));
    }
    for (word, l) in [("On", &diff.on), ("Off", &diff.off)] {
        if !l.is_empty() {
            let pieces = model.listed(&x.next, l, Piece::Text);
            out.push(Block::Say(Say::new(t(word), pieces)));
        }
    }
    out.extend(left_out(model, x));
    let mut own = if x.kept.len() > 4 {
        vec![tf!("{n} picks that are not in this setup", n = x.kept.len())]
    } else {
        x.kept.iter().map(|k| t(k).to_string()).collect()
    };
    own.extend([t("resolution"), t("processor type"), t("IAD keybind")].map(String::from));
    let shaped = model.pack.mods.iter().filter(|m| !m.at.is_empty());
    own.extend(shaped.map(|m| t(&m.name).to_string()));
    if model.s.own.contains_key("fps") {
        own.push(t("FPS limit").into());
    }
    if model.s.own.contains_key("scale") {
        own.push(t("render scale").into());
    }
    if !model.pack.skins.is_empty() {
        own.push(t("your own mods").into());
    }
    let stays = Piece::row(vec![Piece::text(capital(&own.join(", ")))]);
    out.push(Block::Say(Say::new(t("Stays as it is"), vec![stays])));
    out
}

/// What this pack or this PC can't do.
fn left_out(model: &Model, x: &Offer) -> Option<Block> {
    let mut l = Vec::new();
    if x.unknown > 0 {
        let (n, version, yours) = (x.unknown, &x.version, &model.pack.pack);
        l.push(match (x.newer, n > 1) {
            (true, true) => tf!(
                "{n} picks from the newer pack {version}. Yours is {yours}.",
                n = n,
                version = version,
                yours = yours
            ),
            (true, false) => tf!(
                "{n} pick from the newer pack {version}. Yours is {yours}.",
                n = n,
                version = version,
                yours = yours
            ),
            (false, true) => tf!("{n} picks your pack doesn't have.", n = n),
            (false, false) => tf!("{n} pick your pack doesn't have.", n = n),
        });
    }
    if x.no_sol {
        l.push(t("Project Sol can't be picked on this PC right now.").into());
    }
    (!l.is_empty()).then(|| Block::Say(Say::text(t("Left out"), l.join(" "))))
}

/// Gives `x` the picks `ids` of `to`.
fn put_all(pack: &Pack, x: &mut Picks, to: &Picks, ids: &[String]) {
    for id in ids {
        if pack.by(id).is_some() {
            if let Some(v) = pack.value(to, id) {
                pack.put(x, id, v);
            }
        } else if x.mods.contains_key(id) {
            x.mods.insert(id.clone(), to.has(id));
        }
    }
}

/// "Put mine back" gives back every pick the setup has changed, as it was before the first of several that were
/// tried. The rest stays as it is by then.
pub(crate) fn use_setup(model: &mut Model, fx: &mut Vec<Effect>) {
    let Some(mut given) = model.flow.memory.given.clone() else {
        return;
    };
    let Pasted::Setup(code) = &given.what else { return };
    let x = offer(model, code);
    given.used = Some(differs(model, &between(&model.pack, &model.s, &x.next), &x));
    let mut mine = model.s.clone();
    let memory = &mut model.flow.memory;
    let aside = match memory.swap.take() {
        Some(swap) => {
            put_all(&model.pack, &mut mine, &swap.mine, &swap.ids);
            swap.aside
        }
        None => memory.aside.take(),
    };
    memory.swap = Some(Swap {
        ids: between(&model.pack, &mine, &x.next).ids,
        mine,
        aside,
        given: given.clone(),
    });
    memory.given = Some(given);
    memory.aside = None;
    model.s = x.next;
    swapped(model, Link::Mine, fx);
}

pub(crate) fn mine_back(model: &mut Model, fx: &mut Vec<Effect>) {
    let Some(swap) = model.flow.memory.swap.take() else {
        return;
    };
    put_all(&model.pack, &mut model.s, &swap.mine, &swap.ids);
    model.flow.memory.aside = swap.aside;
    model.flow.memory.given = Some(Given {
        used: None,
        ..swap.given
    });
    if model.ui.open != Some(Panel::Paste) {
        model.flow.memory.came_from = model.ui.open;
        build(model, Some(Panel::Paste), fx);
    }
    swapped(model, Link::Use, fx);
}
