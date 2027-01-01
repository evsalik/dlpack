//! "Full list": everything an install puts into the game, first what it changes in there, then what stays. With
//! it the FPS of what is picked, and the finished screen (the page's `turns`, `installs`, `PANELS.full`, `total`,
//! `tally`, `gained`, `PANELS.done`, `finish`).

mod gain;

use super::memory;
use super::say::{flat, js_round, low, points};
use super::{Block, Copied, Link, LinkPiece, Piece, Say, SayKind, State, clean, turn_to};
use crate::action::{Cue, Effect};
use crate::model::Model;
use crate::pack::{Group, Topic};
use crate::picks::Picks;
use crate::val::Val;
use crate::view::Panel;
use dlpack_words::{t, tc, tf};
use std::collections::BTreeSet;

/// Texture resolution, filtering and shader detail: one line, the preset, while a preset covers them.
const PARTS: [&str; 3] = ["textures", "filter", "shader"];

/// What Install changes in the game, against what is in there now (the page's `turns`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Turns {
    /// Settings with other values: name, from, to, the row's id.
    pub from: Vec<(String, String, String, String)>,
    pub on: Vec<String>,
    pub off: Vec<String>,
    /// What the game does not have yet: name, and the choice it gets ("" for a switch).
    pub fresh: Vec<(String, String)>,
    /// Own mods that go to the backup.
    pub gone: Vec<String>,
    /// Every row and mod that is named in here: the lists of what stays leave them out.
    pub ids: BTreeSet<String>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Full {
    /// What the last install changed, for the finished screen.
    pub turned: Option<Turns>,
    /// The finished screen as it was written when it came up. It is not made anew while it stands: a pack that
    /// arrives meanwhile changes nothing on it.
    pub done: Vec<Block>,
    /// The last install started clean.
    pub cleaned: bool,
    /// "Show it" was pressed: what stays is listed under its heading, until the list is left.
    pub shown: bool,
}

impl Model {
    /// What Install changes. A setting that only counts with another one is part of that one. None on a first
    /// install: there everything is new.
    pub fn turns(&self) -> Option<Turns> {
        let was = self.was.as_ref()?;
        let (p, s) = (&self.pack, &self.s);
        let mut t = Turns {
            gone: self.skins_off(s),
            ..Turns::default()
        };
        let whole = p.preset_of(was) != "mix" && p.preset_of(s) != "mix";
        for d in &p.settings {
            let id = d.id.as_str();
            let covered = if whole {
                PARTS.contains(&id)
            } else {
                id == "preset"
            };
            if !p.usable(s, id) || covered {
                continue;
            }
            let now = p.label(s, id);
            if self.is_new(id) {
                if now != "Off" {
                    t.ids.insert(d.id.clone());
                    let choice = if d.toggle { String::new() } else { low(&now) };
                    t.fresh.push((d.name.clone(), choice));
                }
                continue;
            }
            let old = p.label(was, id);
            if !p.usable(was, id) || old == now {
                continue;
            }
            t.ids.insert(d.id.clone());
            if d.toggle {
                match p.value(s, id) {
                    Some(v) if v.is("on") => t.on.push(d.name.clone()),
                    Some(v) if v.is("off") => t.off.push(d.name.clone()),
                    _ => {}
                }
            } else {
                t.from.push((d.name.clone(), low(&old), low(&now), d.id.clone()));
            }
        }
        for m in p.mods.iter().filter(|m| p.as_choice(&m.name).is_none()) {
            let on = s.has(&m.name);
            if self.is_new(&m.name) {
                if on {
                    t.ids.insert(m.name.clone());
                    t.fresh.push((m.name.clone(), String::new()));
                }
            } else if on != was.has(&m.name) {
                t.ids.insert(m.name.clone());
                if on { &mut t.on } else { &mut t.off }.push(m.name.clone());
            }
        }
        if keeps_limit(was) && !keeps_limit(s) {
            t.off.push("Your FPS limit".to_string());
        }
        if keeps_scale(was) && !keeps_scale(s) {
            t.off.push("Your render scale".to_string());
        }
        Some(t)
    }

    /// The FPS of what is picked right now against the plain game, as a fraction and not rounded. It is the sum the
    /// engine makes of what is in the game, made of what Install will put in. None when nothing that is picked has a
    /// figure. Only a pack that was measured can say that it makes no difference.
    fn sum(&self) -> Option<f64> {
        self.sum_of(&self.s)
    }

    /// The same of any picks.
    pub(super) fn sum_of(&self, s: &Picks) -> Option<f64> {
        let sets = self.pack.config_fps(s, &[]);
        let figures = || self.pack.figures.iter().filter(|(name, _)| self.goes_in(s, name));
        if (sets == 0.0 || sets.is_nan()) && figures().next().is_none() && !self.pack.measured {
            return None;
        }
        Some(figures().fold(1.0 + sets / 100.0, |f, (_, v)| f * (1.0 + v / 100.0)) - 1.0)
    }

    /// What the pack gives in all, against the plain game: the small number.
    pub fn total(&self) -> Option<f64> {
        self.sum().map(four)
    }

    /// What Install would change against the game as it is now, as a fraction: the finished screen then shows this very
    /// number. With nothing of the pack in the game it counts from the plain game. None: there is no number anywhere.
    /// With nothing left of what had a figure it is a loss, not no number.
    pub fn change(&self) -> Option<f64> {
        let now = self.pack.fps_now.unwrap_or(0.0);
        match self.sum() {
            None if now == 0.0 => None,
            x => Some(four((1.0 + x.unwrap_or(0.0)) / (1.0 + now) - 1.0)),
        }
    }

    /// Whether an install of what is picked puts this mod into the game. The map's two and the voices are rows of
    /// their own.
    fn goes_in(&self, s: &Picks, name: &str) -> bool {
        let of = |id: &str| row_mod(self, id) == Some(name);
        if of("low") {
            s.is("low", "on")
        } else if of("light") {
            s.is("light", "brighter")
        } else if of("voice") {
            quieter(s)
        } else {
            s.has(name)
        }
    }

    /// How many mods an install of `s` puts into the game, the map's and the voices' among them (the page's
    /// `P.plan(s).count`).
    pub fn plan_count(&self, s: &Picks) -> usize {
        let on = self.pack.mods.iter().filter(|m| s.has(&m.name)).count();
        on + usize::from(s.is("low", "on")) + usize::from(s.is("light", "brighter")) + usize::from(quieter(s))
    }

    /// Whether the number stands behind the line under the heading, on every tab. Beside a pack that is switched off
    /// there is no room for it.
    pub fn counts(&self) -> bool {
        let taken = match self.first() {
            Some(first) => first.problem.is_some(),
            None => self.dropped().is_some(),
        };
        self.flow.state == State::Ready && !taken && self.change().is_some()
    }
}

/// "Keep your FPS limit" is on.
fn keeps_limit(x: &Picks) -> bool {
    x.own.get("fps").copied().unwrap_or(false)
}

/// "Keep your render scale" is on.
fn keeps_scale(x: &Picks) -> bool {
    x.own.get("scale").copied().unwrap_or(false)
}

/// The hero voices are turned down: their mod goes in.
fn quieter(s: &Picks) -> bool {
    s.get("voice").and_then(Val::num).is_some_and(|v| v < 100.0)
}

/// The mod behind a row (the page's `HOST.rowMod`).
fn row_mod<'a>(model: &'a Model, id: &str) -> Option<&'a str> {
    let p = &model.pack;
    p.by(id)
        .and_then(|d| d.mod_name.as_deref())
        .or(p.row_mod.get(id).map(String::as_str))
}

/// A share with four decimals, a half away from zero on both sides, as the engine rounds.
fn four(x: f64) -> f64 {
    let sign = if x > 0.0 {
        1.0
    } else if x < 0.0 {
        -1.0
    } else {
        x
    };
    sign * js_round(x.abs() * 10000.0) / 10000.0
}

/// The number at the right end of the line under the heading: what Install would change (the page's `tally`).
pub(crate) fn tally(model: &Model) -> Vec<Piece> {
    if !model.counts() {
        return Vec::new();
    }
    match model.change() {
        None => Vec::new(),
        Some(x) if !flat(x) => vec![
            Piece::text(t("about ")),
            Piece::Tick(points(x)),
            Piece::text(" FPS"),
        ],
        // that the FPS stay as they are now is not worth a word
        Some(_) if model.pack.fps_now.is_some() => Vec::new(),
        Some(_) => vec![Piece::text(t("about the same FPS"))],
    }
}

/// For whoever points at that number: what it counts from, and what the pack gives in all. "" without a number.
pub(crate) fn tally_tip(model: &Model) -> String {
    // nothing to point at without a number
    if tally(model).is_empty() {
        return String::new();
    }
    if model.pack.fps_now.is_none() {
        return t("Compared with no pack").to_string();
    }
    let all = model.total().filter(|x| !flat(*x));
    let all = all.map_or_else(String::new, |x| {
        tf!(
            ". In all about {points} compared with no pack",
            points = points(x)
        )
    });
    tf!("Against your game as it is now{all}", all = all)
}

fn lead(text: &str) -> Block {
    Block::Lead {
        text: text.to_string(),
        link: None,
    }
}

/// The heading over what stays as it is, with "Show it" at its right end.
fn folded(text: &str, shown: bool) -> Block {
    Block::Lead {
        text: text.to_string(),
        link: Some(LinkPiece {
            label: t("Show it").to_string(),
            act: Link::Rest,
            // its arrow turns while the rest shows
            expanded: shown.then_some(true),
        }),
    }
}

/// "Show it": what stays is listed.
pub(crate) fn show(model: &mut Model) {
    if model.ui.open == Some(Panel::Full) {
        model.flow.full.shown = true;
    }
}

/// A label with names behind it, nothing for none.
fn names(model: &Model, out: &mut Vec<Block>, name: &str, l: &[String]) {
    if !l.is_empty() {
        let pieces = model.listed(&model.s, l, Piece::Text);
        out.push(Block::Say(Say::new(t(name), pieces)));
    }
}

/// A name in a list, with its warning word where its value is marked.
struct Listed {
    text: String,
    warning: Option<String>,
}

/// The names as one text, with commas, broken only where a warning word stands.
fn joined(l: Vec<Listed>, piece: fn(String) -> Piece) -> Vec<Piece> {
    let mut out = Vec::new();
    let mut text = String::new();
    for (n, x) in l.into_iter().enumerate() {
        if n > 0 {
            text.push_str(", ");
        }
        text.push_str(&x.text);
        if let Some(warning) = x.warning {
            out.push(piece(std::mem::take(&mut text)));
            out.push(Piece::Warn(warning));
        }
    }
    if !text.is_empty() {
        out.push(piece(text));
    }
    out
}

fn id_of(d: &crate::pack::Setting) -> &str {
    &d.id
}

impl Model {
    /// Names of rows and mods as one text, each with the warning word of what `s` picks for it.
    pub(super) fn listed(&self, s: &Picks, names: &[String], piece: fn(String) -> Piece) -> Vec<Piece> {
        let p = &self.pack;
        let l = names.iter().map(|name| {
            let id = p
                .settings
                .iter()
                .find(|d| &d.name == name)
                .map_or(name.as_str(), id_of);
            Listed {
                text: t(name).to_string(),
                warning: self.warning(s, id),
            }
        });
        joined(l.collect(), piece)
    }

    /// The question's list of what else the install changes, without the rows and mods in `skip`. None where there
    /// is nothing in the game to compare with.
    pub(super) fn also(&self, skip: &[&str]) -> Option<Vec<Block>> {
        let mut turns = self.turns()?;
        turns.from.retain(|x| !skip.contains(&x.3.as_str()));
        let named: Vec<&str> = skip
            .iter()
            .map(|id| self.pack.by(id).map_or(*id, |d| d.name.as_str()))
            .collect();
        for l in [&mut turns.on, &mut turns.off] {
            l.retain(|n| !named.contains(&n.as_str()));
        }
        turns.fresh.retain(|x| !named.contains(&x.0.as_str()));
        Some(installs(self, &mut turns))
    }
}

/// What Install changes, line by line. Nothing when the game already has all of it. The mods a newer pack
/// updates are named in `t` from here on.
fn installs(model: &Model, turns: &mut Turns) -> Vec<Block> {
    let (s, was) = (&model.s, model.was.as_ref());
    let waits = model.first().is_none() && model.newer();
    let news: Vec<_> = model
        .flow
        .world
        .whats_new
        .iter()
        .filter(|m| waits && was.is_some_and(|w| w.mods.contains_key(&m.name)) && s.has(&m.name))
        .collect();
    turns.ids.extend(news.iter().map(|m| m.name.clone()));
    let mut out = Vec::new();
    let many = turns.from.len() > 5;
    let some: Vec<Piece> = turns
        .from
        .iter()
        .map(|(name, a, b, id)| {
            let mut pieces = vec![
                Piece::text(tf!("{name} from {a} to ", name = t(name), a = t(a))),
                Piece::strong(t(b)),
            ];
            pieces.extend(model.warning(s, id).map(Piece::Warn));
            Piece::Chip(super::Chip {
                line: !many,
                from: many,
                pieces,
            })
        })
        .collect();
    if !some.is_empty() {
        out.push(Block::Say(Say::new(t("Settings"), some)));
    }
    let fresh: Vec<String> = turns
        .fresh
        .iter()
        .map(|(name, choice)| match choice.as_str() {
            "" => t(name).to_string(),
            _ => format!("{} {}", t(name), t(choice)),
        })
        .collect();
    names(model, &mut out, "New", &fresh);
    names(model, &mut out, "On", &turns.on);
    names(model, &mut out, "Off", &turns.off);
    // a newer pack that changed none of the mods in this game is named itself
    // ... unless it is the pack the game has and what it changed is switched off: then nothing is updated (the
    // page named the pack all the same)
    let in_game = |name: &String| was.is_some_and(|w| w.mods.contains_key(name));
    let off = model.pack.pack == model.pack.pack_in_game
        && model.flow.world.whats_new.iter().any(|m| in_game(&m.name));
    let updated = if !news.is_empty() || !waits || off {
        news.iter()
            .map(|m| format!("{} v{}", t(&m.name), m.version))
            .collect()
    } else {
        vec![tf!("Pack {pack}", pack = model.pack.pack)]
    };
    names(model, &mut out, "Updated", &updated);
    names(model, &mut out, "To the backup", &turns.gone);
    out
}

/// A label's first letter small, for behind a name in brackets.
fn small(label: &str) -> String {
    let mut c = label.chars();
    match c.next() {
        Some(first) => first.to_lowercase().collect::<String>() + c.as_str(),
        None => String::new(),
    }
}

/// Everything an install puts into the game: first what it changes in there, then what stays, sorted like the
/// tabs. Nothing stands in both. With the pack in the game, what stays waits behind "Show it".
pub(crate) fn full(model: &Model) -> Vec<Block> {
    let (p, s, was) = (&model.pack, &model.s, model.was.as_ref());
    let mut turns = model.turns();
    let changes = turns.as_mut().map(|x| installs(model, x)).unwrap_or_default();
    let here = |id: &str| turns.as_ref().is_none_or(|x| !x.ids.contains(id));
    // the mods of a tab that are in: those that are a choice with what is picked, then the switches
    let mods = |tab: Topic, g: Option<Group>| -> Vec<Listed> {
        let choices = p
            .settings
            .iter()
            .filter(|d| {
                d.mod_name.is_some()
                    && d.topic == tab
                    && (g.is_none() || d.group == g)
                    && here(&d.id)
                    && p.value(s, &d.id) != d.opts.first().map(|o| o.id.clone())
            })
            .map(|d| Listed {
                text: format!("{} ({})", t(&d.name), small(t(&p.label(s, &d.id)))),
                warning: model.warning(s, &d.id),
            });
        let switches = p
            .mods
            .iter()
            .filter(|m| {
                m.tab == tab
                    && g.is_none_or(|g| m.group == g)
                    && p.as_choice(&m.name).is_none()
                    && s.has(&m.name)
                    && here(&m.name)
            })
            .map(|m| Listed {
                text: t(&m.name).to_string(),
                warning: model.warning(s, &m.name),
            });
        // the rows that are no mod and stand among a kind of them
        let others = p
            .settings
            .iter()
            .filter(|d| {
                g.is_some()
                    && d.mod_name.is_none()
                    && d.topic == tab
                    && d.group == g
                    && here(&d.id)
                    && p.value(s, &d.id).is_some_and(|v| v.is("on"))
            })
            .map(|d| Listed {
                text: t(&d.name).to_string(),
                warning: model.warning(s, &d.id),
            });
        choices.chain(switches).chain(others).collect()
    };
    let sets = |tab: Topic| -> Vec<Piece> {
        let mix = p.preset_of(s) == "mix";
        let mut l: Vec<(String, String, Option<String>)> = p
            .settings
            .iter()
            .filter(|d| {
                let id = d.id.as_str();
                d.mod_name.is_none()
                    && d.topic == tab
                    && p.usable(s, id)
                    && here(id)
                    && !(d.toggle && p.value(s, id).is_some_and(|v| v.is("off")))
                    && (if mix { id != "preset" } else { !PARTS.contains(&id) })
            })
            .map(|d| {
                let kept = d.id == "res" && was.is_none() && s.is("res", "keep");
                let label = t(&p.label(s, &d.id)).to_string();
                let label = if kept {
                    tf!("{value}, kept", value = label)
                } else {
                    label
                };
                (t(&d.name).to_string(), label, model.warning(s, id_of(d)))
            })
            .collect();
        if tab == Topic::Graphics && s.hz != 0 {
            let hz = tf!("{hz} Hz", hz = s.hz);
            let hz = if was.is_some() {
                hz
            } else {
                tf!("{value}, kept", value = hz)
            };
            l.insert(l.len().min(1), (t("Refresh rate").to_string(), hz, None));
        }
        if tab == Topic::Graphics && keeps_limit(s) {
            let limit = p.fps_limit.clone().filter(|x| !x.is_empty());
            l.push((
                t("Your FPS limit").to_string(),
                limit.unwrap_or_else(|| "240".to_string()),
                None,
            ));
        }
        if tab == Topic::Graphics
            && keeps_scale(s)
            && let Some(percent) = p.render_scale
        {
            l.push((t("Your render scale").to_string(), format!("{percent}%"), None));
        }
        let mut out: Vec<Piece> = l
            .into_iter()
            .map(|(a, b, warning)| {
                let mut pieces = vec![Piece::text(format!("{a} ")), Piece::Strong(b)];
                pieces.extend(warning.map(Piece::Warn));
                Piece::chip(pieces)
            })
            .collect();
        let m = mods(tab, None);
        if !m.is_empty() {
            out.push(Piece::row(joined(m, Piece::Strong)));
        }
        out
    };
    let line = |out: &mut Vec<Block>, name: &str, text: String| {
        if !text.is_empty() {
            out.push(Block::Say(Say::text(name, text)));
        }
    };
    let listed = |out: &mut Vec<Block>, name: &str, l: Vec<Listed>| {
        if !l.is_empty() {
            out.push(Block::Say(Say::new(name, joined(l, Piece::Text))));
        }
    };

    let mut out = Vec::new();
    out.extend(memory::switch(model, false));
    out.extend(total_line(model));
    let shown = model.flow.full.shown;
    if was.is_some() {
        if changes.is_empty() {
            out.push(folded(t("Your game already has all of this"), shown));
        } else {
            out.push(lead(t("This install changes")));
            out.extend(changes);
            out.push(folded(t("The rest stays as it is"), shown));
        }
        if !shown {
            out.push(share(model));
            return out;
        }
    }
    for g in Group::ALL {
        listed(&mut out, t(g.title()), mods(Topic::Mods, Some(g)));
    }
    for tab in [Topic::Map, Topic::Graphics, Topic::Network, Topic::Sound] {
        let body = sets(tab);
        if !body.is_empty() {
            out.push(Block::Say(Say::new(t(p.title(tab)), body)));
        }
    }
    let kept: Vec<&String> = p
        .skins
        .iter()
        .map(|k| &k.name)
        .filter(|k| s.skins.get(*k) == Some(&true))
        .collect();
    line(&mut out, t("Your mods"), model.skin_names(&kept).join(", "));
    if was.is_none() {
        line(&mut out, t("To the backup"), model.skins_off(s).join(", "));
    }
    if s.fresh && model.flow.world.clean.is_some() {
        let said = if s.is(clean::KEY, "on") {
            t("Goes to the backup")
        } else {
            t("Your own commands and values stay")
        };
        line(&mut out, t("Old config"), said.to_string());
    }
    out.push(share(model));
    out
}

/// The last line of the list: the setup as a code, to give away or take.
fn share(model: &Model) -> Block {
    let mut share = vec![
        Piece::link(Link::Copy, model.flow.copy_label(Copied::Setup)),
        Piece::link(Link::Paste, t("Paste setup")),
    ];
    if model.flow.memory.swap.is_some() {
        share.push(Piece::link(Link::Mine, t("Put mine back")));
    }
    Block::Say(Say::new(t("Share"), share).kind(SayKind::Pair))
}

/// The first lines of "Full list": what Install changes for the FPS, then the total, quieter, then whose figures they
/// are. With nothing of the pack in the game the two are one.
fn total_line(model: &Model) -> Option<Block> {
    let x = model.change()?;
    let about = |lead: &str, rest: [Piece; 2]| {
        let [a, b] = rest;
        Piece::row(vec![Piece::text(lead), a, b])
    };
    let now = model.pack.fps_now.is_some();
    let mut rows = Vec::new();
    if now {
        rows.push(if flat(x) {
            about(
                tc("same-now", "About "),
                [
                    Piece::strong(tc("same-now", "the same")),
                    Piece::text(tc("same-now", " as in your game now")),
                ],
            )
        } else {
            about(
                t("About "),
                [
                    Piece::Strong(points(x)),
                    Piece::text(t(" against your game as it is now")),
                ],
            )
        });
    }
    match model.total() {
        None => {}
        Some(x) if !now && !flat(x) => {
            rows.push(about(
                t("About "),
                [Piece::Strong(points(x)), Piece::text(t(" compared with no pack"))],
            ));
        }
        Some(x) => {
            let text = if flat(x) {
                t("About the same as without the pack").to_string()
            } else {
                tf!("About {points} compared with no pack", points = points(x))
            };
            rows.push(Piece::row(vec![Piece::text(text)]));
        }
    }
    if !model
        .pack
        .elsewhere
        .iter()
        .any(|name| model.goes_in(&model.s, name))
    {
        rows.push(Piece::row(vec![Piece::text(t(&model.pack.source))]));
    }
    Some(Block::Say(Say::new("FPS", rows)))
}

/// The finished screen: what this install changed for the FPS, big, and what the pack gives in all, small. `undone` stands in
/// place of "Undo this install" once that turned out impossible.
pub(crate) fn done(model: &Model) -> Vec<Block> {
    let mut blocks = model.flow.full.done.clone();
    if let (Some(said), Some(Block::Facts { parts, end: true })) =
        (&model.flow.back.undone, blocks.last_mut())
        && let Some(part) = parts.get_mut(1)
    {
        *part = if said.is_empty() {
            Vec::new()
        } else {
            vec![Piece::text(t(said))]
        };
    }
    blocks
}

/// The finished screen as it is written when it comes up (the page's `PANELS.done`).
fn done_now(model: &Model) -> Vec<Block> {
    let (s, world) = (&model.s, &model.flow.world);
    let mut out = Vec::new();
    if let Some(g) = &world.gain {
        out.push(Block::Gain(gain::gained(model, g)));
    }
    let mut facts = vec![vec![Piece::text(tf!(
        "{n} mods in place",
        n = model.plan_count(s)
    ))]];
    let k = s.skins.values().filter(|on| **on).count();
    if k > 0 {
        let said = if k > 1 {
            tf!("Your {k} own mods kept", k = k)
        } else {
            tf!("Your {k} own mod kept", k = k)
        };
        facts.push(vec![Piece::text(said)]);
    }
    if model.flow.full.cleaned {
        facts.push(vec![Piece::text(t("Old config taken out"))]);
    }
    let against = world.gain.as_ref().and_then(gain::against);
    facts.extend(against.map(|text| vec![Piece::text(text)]));
    out.push(Block::Facts {
        parts: facts,
        end: false,
    });
    if s.has("Flat HP bars") {
        out.push(said_once(
            t("Start Deadlock as usual. An HP number over every enemy hero shows that it works.").to_string(),
        ));
    }
    let more = world.gain.as_ref().is_some_and(gain::more);
    out.extend(held_back(model).filter(|_| more).map(said_once));
    // what the install wants the player to know stands on a line of its own above the ways on
    if !world.notes.is_empty() {
        out.push(Block::Facts {
            parts: vec![vec![Piece::text(
                world.notes.iter().map(|n| t(n)).collect::<Vec<_>>().join(" "),
            )]],
            end: false,
        });
    }
    out.push(Block::Facts {
        parts: vec![
            vec![Piece::link(Link::Again, t("Change something"))],
            vec![Piece::link(Link::Back, t("Undo this install"))],
            vec![Piece::link(Link::Backup, t("Open backup"))],
        ],
        end: true,
    });
    out
}

/// A line of its own on the finished screen.
fn said_once(text: String) -> Block {
    Block::Facts {
        parts: vec![vec![Piece::text(text)]],
        end: false,
    }
}

/// Why the player may not see the gain: VSync or an FPS limit of their own, both of which an install keeps.
fn held_back(model: &Model) -> Option<String> {
    let p = &model.pack;
    let kept = model.s.own.get("fps") == Some(&true);
    let limit = p.fps_limit.as_deref().filter(|l| kept && !l.is_empty());
    match (p.vsync, limit) {
        (true, Some(limit)) => Some(tf!(
            "VSync and your FPS limit of {limit} are on, so the gain may not show.",
            limit = limit
        )),
        (true, None) => Some(
            "VSync is on, so the gain may not show. For more FPS, switch it off in the game's Video settings."
                .to_string(),
        ),
        (false, Some(limit)) => Some(format!(
            "Your FPS limit of {limit} is kept, so the gain may not show above it."
        )),
        (false, None) => None,
    }
}

impl Model {
    /// All that an install puts into the game, as it is picked now: each row as it reads, each mod, the player's
    /// own mods and settings.
    fn in_install(&self) -> Vec<String> {
        self.in_install_of(&self.s)
    }

    /// The same of any picks.
    fn in_install_of(&self, s: &Picks) -> Vec<String> {
        let p = &self.pack;
        let rows = p.settings.iter().filter(|d| p.usable(s, &d.id));
        let mut out: Vec<String> = rows.map(|d| format!("{} {}", d.id, p.label(s, &d.id))).collect();
        out.extend(p.mods.iter().map(|m| format!("{} {}", m.name, s.has(&m.name))));
        out.extend(s.skins.iter().map(|(name, on)| format!("{name} {on}")));
        out.extend(s.own.iter().map(|(name, on)| format!("{name} {on}")));
        out
    }

    /// Install would change nothing: what is picked is what the last install here has put in, and no newer pack
    /// waits.
    pub(crate) fn spent(&self) -> bool {
        self.flow.state == State::Ready
            && self.first().is_none()
            && !self.newer()
            && self.dropped().is_none()
            && self.flow.start.installed.as_ref() == Some(&self.in_install())
    }

    /// The game has the pack with all that is picked, and nothing newer waits: there is nothing to do, though
    /// Install may still be pressed, to put it all in again.
    pub(crate) fn idle(&self) -> bool {
        self.flow.state == State::Ready && self.holds_all()
    }

    /// The same in any state.
    pub(super) fn holds_all(&self) -> bool {
        let same = |was: &Picks| self.in_install_of(was) == self.in_install();
        // a row or mod the game has never had is not in it, whatever it was read as
        let brings =
            |t: Turns| !(t.from.is_empty() && t.on.is_empty() && t.off.is_empty() && t.fresh.is_empty());
        self.first().is_none()
            && !self.s.fresh
            && !self.last
            && !self.newer()
            && self.dropped().is_none()
            && self.was.as_ref().is_some_and(same)
            && !self.turns().is_some_and(brings)
    }
}

/// The finished screen is opened: it is written now, and "Undo this install" is a link again.
pub(crate) fn built(model: &mut Model) {
    model.flow.back.undone = None;
    model.flow.full.done = done_now(model);
}

/// An install worked: what is picked is in the game now (the page's `finish`). The engine's gain and notes are
/// in `world` by now. `gone`: the own mods it moved to the backup. The page asked for them after it had read the
/// own mods anew, and so never named one on the finished screen.
pub(crate) fn finish(model: &mut Model, gone: Vec<String>, fx: &mut Vec<Effect>) {
    model.flow.full.turned = model.turns().map(|t| Turns { gone, ..t });
    let now = model.pack.label(&model.s, "res");
    // only a first install starts clean, and the switch is gone with it
    model.flow.full.cleaned = model.s.fresh && model.s.is(clean::KEY, "on");
    model.flow.world.clean = None;
    let s = &mut model.s;
    s.values.remove(clean::KEY);
    s.fresh = false;
    s.dropped = None;
    s.now = now;
    s.set("res", "keep");
    // an own mod that was switched off is in the backup: it is no mod of this game any more
    s.skins.retain(|_, on| *on);
    model.was = Some(s.clone());
    model.read = s.clone();
    model.last = false;
    model.flow.memory.aside = None;
    model.flow.memory.swap = None;
    model.flow.start.installed = Some(model.in_install());
    turn_to(model, State::Done, Some(Panel::Done), fx);
    fx.push(Effect::Cue(Cue::Heading));
    fx.push(Effect::Cue(Cue::Finished));
}

#[cfg(test)]
mod tests;
