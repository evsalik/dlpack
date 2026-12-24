//! "Full list": everything an install puts into the game, first what it changes in there, then what stays. With
//! it the FPS of what is picked, and the finished screen (the page's `turns`, `installs`, `PANELS.full`, `total`,
//! `tally`, `gained`, `PANELS.done`, `finish`).

mod gain;

use super::say::{flat, js_round, kinds, low, points};
use super::{Block, Copied, Link, Piece, Say, SayKind, State, turn_to};
use crate::action::{Cue, Effect};
use crate::model::Model;
use crate::pack::{Group, Topic};
use crate::picks::Picks;
use crate::val::Val;
use crate::view::Panel;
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
    /// What the game does not have yet.
    pub fresh: Vec<String>,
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
}

impl Model {
    /// Something this player's pack did not have when it was last installed: its row says "New". `id` is a row's
    /// id or a mod's name.
    pub fn is_new(&self, id: &str) -> bool {
        let Some(was) = &self.was else { return false };
        match self.pack.by(id) {
            None => !was.mods.contains_key(id),
            Some(d) if d.see.is_some() => false,
            Some(d) => match &d.mod_name {
                Some(name) => !was.mods.contains_key(name),
                None => d.only.is_none() && id != "preset" && !was.values.contains_key(id),
            },
        }
    }

    /// The choice of a row that is in the game now, as its id reads. None for a row the game has nothing of.
    pub fn in_game(&self, id: &str) -> Option<String> {
        let was = self.was.as_ref()?;
        if self.pack.by(id).is_none() || self.is_new(id) || !self.pack.usable(was, id) {
            return None;
        }
        Some(
            self.pack
                .value(was, id)
                .map_or_else(|| "undefined".to_string(), |v| v.to_string()),
        )
    }

    /// The own mods that are switched off, those without a name of their own counted by kind (the page's
    /// `skinsOff`).
    pub fn skins_off(&self, x: &Picks) -> Vec<String> {
        let off: Vec<&String> = x.skins.iter().filter(|(_, on)| !**on).map(|(k, _)| k).collect();
        kinds(&off)
    }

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
                    t.fresh.push(if d.toggle {
                        d.name.clone()
                    } else {
                        format!("{} {}", d.name, low(&now))
                    });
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
                    t.fresh.push(m.name.clone());
                }
            } else if on != was.has(&m.name) {
                t.ids.insert(m.name.clone());
                if on { &mut t.on } else { &mut t.off }.push(m.name.clone());
            }
        }
        if keeps_limit(was) && !keeps_limit(s) {
            t.off.push("Your FPS limit".to_string());
        }
        Some(t)
    }

    /// The FPS of what is picked right now against the plain game, as a fraction. It is the sum the engine makes
    /// of what is in the game, made of what Install will put in: the finished screen then shows this very number.
    /// None when nothing that is picked has a figure: then there is no number anywhere.
    pub fn total(&self) -> Option<f64> {
        let sets = self.pack.config_fps(&self.s);
        let figures = || self.pack.figures.iter().filter(|(name, _)| self.goes_in(name));
        if (sets == 0.0 || sets.is_nan()) && figures().next().is_none() {
            return None;
        }
        let x = figures().fold(1.0 + sets / 100.0, |f, (_, v)| f * (1.0 + v / 100.0)) - 1.0;
        // four decimals, a half away from zero on both sides
        let sign = if x > 0.0 {
            1.0
        } else if x < 0.0 {
            -1.0
        } else {
            x
        };
        Some(sign * js_round(x.abs() * 10000.0) / 10000.0)
    }

    /// Whether an install of what is picked puts this mod into the game. The map's two and the voices are rows of
    /// their own.
    fn goes_in(&self, name: &str) -> bool {
        let s = &self.s;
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

    /// Whether the line under the heading has room for that number. Beside "What's new" and a pack that is
    /// switched off there is none.
    pub fn counts(&self) -> bool {
        let taken = match self.first() {
            Some(first) => first.problem.is_some(),
            None => self.newer() || self.dropped().is_some(),
        };
        self.flow.state == State::Ready && !taken && self.total().is_some()
    }
}

/// "Keep your FPS limit" is on.
fn keeps_limit(x: &Picks) -> bool {
    x.own.get("fps").copied().unwrap_or(false)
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

/// The number at the right end of the line under the heading (the page's `tally`).
pub(crate) fn tally(model: &Model) -> Vec<Piece> {
    if !model.counts() {
        return Vec::new();
    }
    match model.total() {
        None => Vec::new(),
        Some(x) if flat(x) => vec![Piece::text("about the same FPS")],
        Some(x) => vec![Piece::text("about "), Piece::Tick(points(x)), Piece::text(" FPS")],
    }
}

fn lead(text: &str) -> Block {
    Block::Lead {
        text: text.to_string(),
        link: None,
    }
}

/// A label with names behind it, nothing for none.
fn names(out: &mut Vec<Block>, name: &str, l: &[String]) {
    if !l.is_empty() {
        out.push(Block::Say(Say::text(name, l.join(", "))));
    }
}

/// What Install changes, line by line. Nothing when the game already has all of it. The mods a newer pack
/// updates are named in `t` from here on.
fn installs(model: &Model, t: &mut Turns) -> Vec<Block> {
    let (s, was) = (&model.s, model.was.as_ref());
    let waits = model.first().is_none() && model.newer();
    let news: Vec<_> = model
        .flow
        .world
        .whats_new
        .iter()
        .filter(|m| waits && was.is_some_and(|w| w.mods.contains_key(&m.name)) && s.has(&m.name))
        .collect();
    t.ids.extend(news.iter().map(|m| m.name.clone()));
    let mut out = Vec::new();
    let many = t.from.len() > 5;
    let some: Vec<Piece> = t
        .from
        .iter()
        .map(|(name, a, b, _)| {
            Piece::Chip(super::Chip {
                line: !many,
                from: many,
                pieces: vec![Piece::text(format!("{name} from {a} to ")), Piece::strong(b)],
            })
        })
        .collect();
    if !some.is_empty() {
        out.push(Block::Say(Say::new("Settings", some)));
    }
    names(&mut out, "New", &t.fresh);
    names(&mut out, "On", &t.on);
    names(&mut out, "Off", &t.off);
    // a newer pack that changed none of the mods in this game is named itself
    let updated = if !news.is_empty() || !waits {
        news.iter()
            .map(|m| format!("{} v{}", m.name, m.version))
            .collect()
    } else {
        vec![format!("Pack {}", model.pack.pack)]
    };
    names(&mut out, "Updated", &updated);
    names(&mut out, "To the backup", &t.gone);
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
/// tabs. Nothing stands in both.
pub(crate) fn full(model: &Model) -> Vec<Block> {
    let (p, s, was) = (&model.pack, &model.s, model.was.as_ref());
    let mut t = model.turns();
    let changes = t.as_mut().map(|t| installs(model, t)).unwrap_or_default();
    let here = |id: &str| t.as_ref().is_none_or(|t| !t.ids.contains(id));
    // the mods of a tab that are in: those that are a choice with what is picked, then the switches
    let mods = |tab: Topic, g: Option<Group>| -> String {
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
            .map(|d| format!("{} ({})", d.name, small(&p.label(s, &d.id))));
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
            .map(|m| m.name.clone());
        choices.chain(switches).collect::<Vec<_>>().join(", ")
    };
    let sets = |tab: Topic| -> Vec<Piece> {
        let mix = p.preset_of(s) == "mix";
        let mut l: Vec<(String, String)> = p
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
                (
                    d.name.clone(),
                    p.label(s, &d.id) + if kept { ", kept" } else { "" },
                )
            })
            .collect();
        if tab == Topic::Graphics && s.hz != 0 {
            let kept = if was.is_some() { "" } else { ", kept" };
            l.insert(
                l.len().min(1),
                ("Refresh rate".to_string(), format!("{} Hz{kept}", s.hz)),
            );
        }
        if tab == Topic::Graphics && keeps_limit(s) {
            let limit = p.fps_limit.clone().filter(|x| !x.is_empty());
            l.push((
                "Your FPS limit".to_string(),
                limit.unwrap_or_else(|| "240".to_string()),
            ));
        }
        let mut out: Vec<Piece> = l
            .into_iter()
            .map(|(a, b)| Piece::chip(vec![Piece::text(format!("{a} ")), Piece::Strong(b)]))
            .collect();
        let m = mods(tab, None);
        if !m.is_empty() {
            out.push(Piece::row(vec![Piece::Strong(m)]));
        }
        out
    };
    let line = |out: &mut Vec<Block>, name: &str, text: String| {
        if !text.is_empty() {
            out.push(Block::Say(Say::text(name, text)));
        }
    };

    let mut out = Vec::new();
    out.extend(total_line(model));
    if was.is_some() {
        if changes.is_empty() {
            out.push(lead("Your game already has all of this"));
        } else {
            out.push(lead("This install changes"));
            out.extend(changes);
            out.push(lead("The rest stays as it is"));
        }
    }
    for g in Group::ALL {
        line(&mut out, g.title(), mods(Topic::Mods, Some(g)));
    }
    for tab in [Topic::Map, Topic::Graphics, Topic::Sound] {
        let body = sets(tab);
        if !body.is_empty() {
            out.push(Block::Say(Say::new(tab.title(), body)));
        }
    }
    let kept: Vec<&String> = p
        .skins
        .iter()
        .map(|k| &k.name)
        .filter(|k| s.skins.get(*k) == Some(&true))
        .collect();
    line(&mut out, "Your mods", kinds(&kept).join(", "));
    if was.is_none() {
        line(&mut out, "To the backup", model.skins_off(s).join(", "));
    }
    out.extend(own_share(model));
    let folder = (!p.backup.is_empty()).then(|| Piece::text(&p.backup));
    out.push(Block::Say(Say::new("Backup", folder.into_iter().collect())));
    let mut share = vec![
        Piece::link(Link::Copy, model.flow.copy_label(Copied::Setup)),
        Piece::link(Link::Paste, "Paste setup"),
    ];
    if model.flow.memory.swap.is_some() {
        share.push(Piece::link(Link::Mine, "Put mine back"));
    }
    out.push(Block::Say(Say::new("Share", share).kind(SayKind::Pair)));
    out
}

/// The first line of "Full list": the FPS of all of it.
fn total_line(model: &Model) -> Option<Block> {
    let x = model.total()?;
    let pieces = if flat(x) {
        vec![Piece::text("About the same as the plain game")]
    } else {
        vec![
            Piece::text("About "),
            Piece::Strong(points(x)),
            Piece::text(" against the plain game"),
        ]
    };
    Some(Block::Say(Say::new("FPS", vec![Piece::row(pieces)])))
}

/// Further down, the part of that number no switch shows: what the config files give by themselves.
fn own_share(model: &Model) -> Option<Block> {
    let x = model.pack.config_fps(&model.s) / 100.0;
    if x == 0.0 || x.is_nan() {
        return None;
    }
    let text = format!("About {} FPS by themselves, part of the total above", points(x));
    Some(Block::Say(Say::new(
        "Config files",
        vec![Piece::row(vec![Piece::text(text)])],
    )))
}

/// The finished screen: what this install changed for the FPS, and what the pack gives in all. `undone` stands in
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
            vec![Piece::text(said)]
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
    let mut facts = vec![vec![Piece::text(format!(
        "{} mods in place",
        model.plan_count(s)
    ))]];
    let k = s.skins.values().filter(|on| **on).count();
    if k > 0 {
        let many = if k > 1 { "s" } else { "" };
        facts.push(vec![Piece::text(format!("Your {k} own mod{many} kept"))]);
    }
    out.push(Block::Facts {
        parts: facts,
        end: false,
    });
    // what the install wants the player to know stands before the way to the backup
    let backup = Piece::link(Link::Backup, "Your old files are in the backup");
    let said = if world.notes.is_empty() {
        vec![backup]
    } else {
        vec![Piece::text(format!("{} ", world.notes.join(" "))), backup]
    };
    out.push(Block::Facts {
        parts: vec![
            said,
            vec![Piece::link(Link::Back, "Undo this install")],
            vec![Piece::link(Link::Again, "Change something")],
        ],
        end: true,
    });
    out
}

/// The finished screen is opened: it is written now, and "Undo this install" is a link again.
pub(crate) fn built(model: &mut Model) {
    model.flow.back.undone = None;
    model.flow.full.done = done_now(model);
}

/// An install worked: what is picked is in the game now (the page's `finish`). The engine's gain and notes are
/// in `world` by now.
pub(crate) fn finish(model: &mut Model, fx: &mut Vec<Effect>) {
    model.flow.full.turned = model.turns();
    let now = model.pack.label(&model.s, "res");
    let s = &mut model.s;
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
    turn_to(model, State::Done, Some(Panel::Done), fx);
    fx.push(Effect::Cue(Cue::Heading));
    fx.push(Effect::Cue(Cue::Finished));
}

#[cfg(test)]
mod tests;
