//! The question before a marked value goes into the game: when it is asked, what stands in it, and what its
//! presses do.

use super::start::{self, CLOSE_QUIET, Words};
use super::{Block, ButtonView, Link, Piece, RiskRow, State, memory, turn_to};
use crate::action::{Cue, Effect, Focus};
use crate::model::Model;
use crate::pack::{Pack, Topic};
use crate::picks::Picks;
use crate::val::Val;
use crate::view::Panel;
use dlpack_words::{t, tf};

/// The question while it stands.
#[derive(Debug, Clone, PartialEq)]
pub struct Question {
    /// The panel and the state Install was pressed in: Cancel leads back there.
    pub from: Option<Panel>,
    pub at: State,
    /// The rows and mods it asks about, with the marked value each had when it opened. Fixed from then on.
    pub rows: Vec<(String, Val)>,
    /// "Install anyway" takes no press before this time, see [`CLOSE_QUIET`].
    pub quiet_until: u64,
}

/// Every row and mod, in the order of the tabs.
fn all(pack: &Pack) -> impl Iterator<Item = &str> {
    Topic::ALL.into_iter().flat_map(move |topic| {
        let rows = pack.settings.iter().filter(move |d| d.topic == topic);
        let mods = pack
            .mods
            .iter()
            .filter(move |m| m.tab == topic && pack.as_choice(&m.name).is_none());
        rows.map(|d| d.id.as_str()).chain(mods.map(|m| m.name.as_str()))
    })
}

/// The marked values that Install would newly put into the game and that nobody has agreed to.
fn unasked(model: &Model) -> Vec<(String, Val)> {
    let (p, s) = (&model.pack, &model.s);
    let new = |id: &str, now: &Val| {
        let agreed = model
            .flow
            .agreed
            .iter()
            .any(|(i, v)| i == id && p.covers(id, v, now));
        let inside = !s.fresh && p.held_in(&model.read, id).is_some_and(|v| p.covers(id, &v, now));
        !agreed && !inside
    };
    all(p)
        .filter_map(|id| {
            let now = p.held_in(s, id)?;
            (p.mark_of(id, &now).is_some() && new(id, &now)).then(|| (id.to_string(), now))
        })
        .collect()
}

/// Install was pressed. True: there is something to ask, and the question stands.
pub(crate) fn ask(model: &mut Model, fx: &mut Vec<Effect>) -> bool {
    let rows = unasked(model);
    if rows.is_empty() {
        return false;
    }
    let question = Question {
        from: model.ui.open,
        at: model.flow.state,
        rows,
        quiet_until: model.flow.now + CLOSE_QUIET,
    };
    turn_to(model, State::Ask, Some(Panel::Ask), fx);
    model.flow.risk = Some(question);
    fx.push(Effect::Cue(Cue::Heading));
    fx.push(Effect::Focus(Focus::Link(Link::Stay)));
    true
}

/// Whether a marked value of the question is still picked.
fn standing(model: &Model, q: &Question) -> bool {
    q.rows
        .iter()
        .any(|(id, _)| model.pack.mark(&model.s, id).is_some())
}

/// The big button: "Install anyway", or "Install" once nothing risky is left.
pub(crate) fn go(model: &mut Model, fx: &mut Vec<Effect>) {
    let now = model.flow.now;
    let Some(q) = model.flow.risk.clone() else {
        return;
    };
    if standing(model, &q) {
        if now < q.quiet_until {
            if let Some(q) = &mut model.flow.risk {
                q.quiet_until = now + CLOSE_QUIET;
            }
            return;
        }
        for (id, _) in &q.rows {
            if let Some(v) = model
                .pack
                .held_in(&model.s, id)
                .filter(|v| model.pack.mark_of(id, v).is_some())
            {
                model.flow.agreed.push((id.clone(), v));
            }
        }
    }
    model.flow.risk = None;
    model.flow.state = q.at;
    model.ui.open = q.from;
    start::install(model, fx);
}

/// "Cancel" and Escape: back to where Install was pressed, with the picks as they are now.
pub(crate) fn stay(model: &mut Model, fx: &mut Vec<Effect>) {
    let Some(q) = model.flow.risk.take() else {
        return;
    };
    turn_to(model, q.at, q.from, fx);
    fx.push(Effect::Cue(Cue::Heading));
    fx.push(Effect::Focus(Focus::Go));
}

/// The setup with what is recommended in the row or for the mod `id`. None where nothing is.
fn recommended(model: &Model, id: &str) -> Option<Picks> {
    let p = &model.pack;
    let mut s = model.s.clone();
    match p.by(id) {
        Some(d) => p.reset_row(&mut s, d),
        None => {
            let m = p.mod_named(id)?;
            let on = p.advice(&s, m).or(Pack::optional(m).then_some(false))?;
            s.mods.insert(id.to_string(), on);
            s.touched.insert(id.to_string(), true);
        }
    }
    p.mark(&s, id).is_none().then_some(s).filter(|s| *s != model.s)
}

/// The setup with the marked value back.
fn marked(model: &Model, id: &str, v: &Val) -> Picks {
    let mut s = model.s.clone();
    if model.pack.by(id).is_some() {
        model.pack.put(&mut s, id, v.clone());
    } else {
        s.mods.insert(id.to_string(), v.is("on"));
        s.touched.insert(id.to_string(), true);
    }
    s
}

/// The plate of a row: the recommended value, or the marked one again.
pub(crate) fn flip(model: &mut Model, n: u16, fx: &mut Vec<Effect>) {
    let Some((id, v)) = model
        .flow
        .risk
        .as_ref()
        .and_then(|q| q.rows.get(usize::from(n)))
        .cloned()
    else {
        return;
    };
    let to = if model.pack.mark(&model.s, &id).is_some() {
        recommended(model, &id)
    } else {
        Some(marked(model, &id, &v))
    };
    let Some(to) = to else { return };
    model.s = to;
    fx.push(Effect::Cue(Cue::Swapped));
    fx.push(Effect::Focus(Focus::Link(Link::Rec(n))));
}

/// What a value reads as: the choice's label, or On and Off.
fn label(model: &Model, s: &Picks, id: &str) -> String {
    if model.pack.by(id).is_some() {
        return t(&model.pack.label(s, id)).to_string();
    }
    t(if s.has(id) { "On" } else { "Off" }).to_string()
}

fn row(model: &Model, n: u16, id: &str, v: &Val) -> RiskRow {
    let p = &model.pack;
    let name = p.by(id).map_or(id, |d| d.name.as_str());
    let base = RiskRow {
        n,
        name: t(name).to_string(),
        value: label(model, &model.s, id),
        ..RiskRow::default()
    };
    match p.mark(&model.s, id) {
        Some(mark) => RiskRow {
            fps: memory::figure(model, id),
            word: t(&mark.word).to_string(),
            text: t(&mark.tip).to_string(),
            plate: recommended(model, id)
                .map_or_else(String::new, |s| tf!("Use {value}", value = label(model, &s, id))),
            ..base
        },
        None => RiskRow {
            word: t("As recommended").to_string(),
            // not shown, but it keeps the row's height
            text: p
                .mark_of(id, v)
                .map_or_else(String::new, |m| t(&m.tip).to_string()),
            plate: tf!("Back to {value}", value = label(model, &marked(model, id, v), id)),
            calm: true,
            ..base
        },
    }
}

pub(crate) fn words(model: &Model) -> Words {
    let lit = model.flow.risk.as_ref().is_some_and(|q| standing(model, q));
    // nothing left to do but to put it all in again: grey, as on the settings
    let again = !lit && model.holds_all();
    let (heading, line, label) = if lit {
        (
            t("Install it like this?"),
            t("Highly not recommended"),
            t("Install anyway"),
        )
    } else {
        let label = if again { t("Install again") } else { t("Install") };
        (t("Ready to install"), t("Nothing risky left"), label)
    };
    Words {
        heading: heading.to_string(),
        sub: vec![
            Piece::text(format!("{line} ")),
            Piece::link(Link::Stay, t("Cancel")),
        ],
        button: ButtonView {
            label: label.to_string(),
            again,
            installs: !lit && !again,
            ..ButtonView::default()
        },
    }
}

/// The marked values, then what else the install changes.
pub(crate) fn blocks(model: &Model) -> Vec<Block> {
    let Some(q) = &model.flow.risk else {
        return Vec::new();
    };
    let mut out: Vec<Block> = (0u16..)
        .zip(&q.rows)
        .map(|(n, (id, v))| Block::Risk(row(model, n, id, v)))
        .collect();
    let skip: Vec<&str> = q.rows.iter().map(|(id, _)| id.as_str()).collect();
    let (heading, rest) = match model.also(&skip) {
        Some(rest) => (t("This install also changes"), rest),
        None => (t("Also other than recommended"), memory::others(model, &skip)),
    };
    if !rest.is_empty() {
        out.push(Block::Lead {
            text: heading.to_string(),
            link: None,
        });
        out.extend(rest);
    }
    out
}
