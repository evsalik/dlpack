//! The heading, the line under it and the big button in every state (the page's `words`, `subs`, `setup`,
//! `failure`, `paintGet`).

use super::{Problem, Words};
use crate::flow::{ButtonView, Copied, Link, Piece, State, back, engine, say};
use crate::model::Model;
use crate::view::Panel;
use dlpack_words::{t, tf};

/// The game loads none of the pack: the heading, and what an install does about it.
fn dropped(what: &str) -> (&'static str, &'static str) {
    match what {
        "mods" => ("The pack's mods are gone", "Install adds them."),
        _ => (
            "The pack is switched off",
            "Usual after a game update. Install puts it back.",
        ),
    }
}

pub(crate) fn words(model: &Model) -> Words {
    let start = &model.flow.start;
    if let Some(why) = &start.unreadable {
        return Words {
            heading: t(engine::UNREADABLE).into(),
            sub: said(&engine::why_shown(why), vec![details(model)]),
            button: ButtonView {
                hidden: true,
                ..ButtonView::default()
            },
        };
    }
    let first = model.first();
    let bad = first.and_then(|f| f.problem.as_ref());
    let again = if start.trying.is_some() {
        "Checking"
    } else {
        "Try again"
    };
    let (heading, sub, label) = match model.flow.state {
        State::Installing => {
            let bar = &start.bar;
            return Words {
                // a step is named by the engine, in English
                heading: t(&bar.heading).to_string(),
                sub: bar.sub.clone(),
                button: ButtonView {
                    label: bar.label.clone(),
                    share: bar.share,
                    ms: bar.ms,
                    ..ButtonView::default()
                },
            };
        }
        State::Ask if model.flow.risk.is_some() => return crate::flow::risk::words(model),
        State::Ask => return back::ask_words(model),
        State::Went => return back::went_words(model),
        State::Getting => {
            let (share, size) = first.map_or((0.0, 0), |f| (f.share, f.size));
            let about = if size > 0 {
                let mb = say::js_round(size as f64 / 1e6).max(1.0);
                tf!(", about {mb} MB", mb = mb)
            } else {
                String::new()
            };
            return Words {
                heading: t("Getting the mods").into(),
                sub: vec![Piece::text(tf!("Only the first time{about}.", about = about))],
                button: ButtonView {
                    label: say::percent(share),
                    share: Some(share),
                    ..ButtonView::default()
                },
            };
        }
        State::Nonet => match bad {
            Some(bad) => (t(&bad.title).to_string(), what(model, bad), again),
            None => (String::new(), Vec::new(), again),
        },
        State::Ready => match bad {
            Some(bad) => (t(&bad.title).to_string(), what(model, bad), again),
            None => (ready(model), subs(model), "Install"),
        },
        State::Done => {
            let title = if model.pack.practice {
                t("Practice install done")
            } else {
                t("Ready to play")
            };
            let pack = if start.has.is_empty() {
                &model.pack.pack
            } else {
                &start.has
            };
            let has = if start.brought.is_empty() {
                tf!("Your game now has pack {pack}", pack = pack)
            } else {
                tf!("Your game now has {what}", what = start.brought)
            };
            (title.into(), said(&has, Vec::new()), "Close")
        }
        State::Failed | State::Nope => {
            let title = if start.broke.title.is_empty() {
                t("Nothing was changed")
            } else {
                t(&start.broke.title)
            };
            (title.into(), failure(model), "Try again")
        }
        State::Lost => {
            let why = if start.wrong.is_empty() {
                t("In Steam: right-click Deadlock, Manage, Browse local files. That is the folder.")
            } else {
                t(&start.wrong)
            };
            (
                t("Deadlock not found").into(),
                said(why, Vec::new()),
                "Choose folder",
            )
        }
    };
    // right after an install the button rests; a game found with it all in it can have it put in again
    let again = !model.spent() && model.idle();
    let label = if again { "Install again" } else { label };
    Words {
        heading,
        sub,
        button: ButtonView {
            label: t(label).to_string(),
            inert: start.trying.is_some() || model.spent(),
            spent: model.spent(),
            again,
            ..ButtonView::default()
        },
    }
}

/// A sentence of the engine and what stands behind it. Line ends and double spaces in it count as one space.
fn said(text: &str, behind: Vec<Piece>) -> Vec<Piece> {
    let mut text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut out = Vec::new();
    if !text.is_empty() {
        if !behind.is_empty() {
            text.push(' ');
        }
        out.push(Piece::Text(text));
    }
    out.extend(behind);
    out
}

/// "Copy details". Not where nothing is wrong: no connection, another install running.
fn details(model: &Model) -> Piece {
    Piece::link(Link::Details, model.flow.copy_label(Copied::Details))
}

/// What went wrong with the first download.
fn what(model: &Model, bad: &Problem) -> Vec<Piece> {
    let behind = if bad.fault {
        vec![details(model)]
    } else {
        Vec::new()
    };
    said(&shown(&bad.text), behind)
}

/// What went wrong with an install, an undo or a removal, and what helps.
fn failure(model: &Model) -> Vec<Piece> {
    let broke = &model.flow.start.broke;
    let mut help = Vec::new();
    if broke.undo {
        help.push(Piece::link(Link::Back, t("Undo this install")));
    } else if broke.mixed {
        help.push(Piece::link(Link::Backup, t("Open backup")));
    } else if !broke.nolog {
        help.push(Piece::link(Link::Log, t("Open log")));
    }
    if broke.fault {
        help.push(details(model));
    }
    said(&shown(&broke.why), vec![Piece::One(help)])
}

/// What went wrong, as the window shows it. It is kept in English, and two of the sentences are made of parts.
fn shown(why: &str) -> String {
    if let Some(text) = why.strip_suffix(" Your game was not changed.") {
        return tf!("{why} Your game was not changed.", why = shown(text));
    }
    if let Some(n) = why.strip_suffix(" mods are still missing.") {
        return tf!("{n} mods are still missing.", n = n);
    }
    engine::why_shown(why)
}

/// The heading when Install is there.
fn ready(model: &Model) -> String {
    if model.s.fresh {
        t("Ready to install").into()
    } else if let Some(what) = off(model) {
        t(dropped(what).0).into()
    } else if model.first().is_none() && model.newer() {
        model.arrives().ready()
    } else if model.last {
        t("Your last picks are back").into()
    } else {
        t("The pack is in your game").into()
    }
}

/// Why the game loads none of the pack, when it does not.
fn off(model: &Model) -> Option<&str> {
    model.dropped()
}

/// How many things differ from the recommended setup, over all tabs: rows, mods, own mods that go.
pub(crate) fn changes(model: &Model) -> usize {
    let (pack, s) = (&model.pack, &model.s);
    let (off, on) = model.skins_changed(s);
    pack.changes(s).len() + pack.off(s).len() + pack.added(s).len() + off.len() + on.len()
}

/// The line under the heading when Install is there. It stays one line: next to two other things, the FPS among them,
/// the changes are only counted, and next to the FPS and two links they are left out. Words that are no link make room,
/// too.
fn subs(model: &Model) -> Vec<Piece> {
    let newer = model.first().is_none() && model.newer();
    let opens = |panel: Panel, act: Link, label: String| match Piece::link(act, label) {
        Piece::Link(mut l) => {
            l.expanded = Some(model.ui.open == Some(panel));
            Piece::Link(l)
        }
        other => other,
    };
    let mut out = Vec::new();
    if newer {
        out.push(opens(Panel::Changes, Link::Changes, t("What's new").into()));
    }
    if let Some(what) = off(model) {
        out.push(Piece::text(t(dropped(what).1)));
    }
    if model.last {
        let short = model.s.fresh || off(model).is_some() || model.newer();
        let label = if short {
            t("Drop last picks")
        } else {
            t("Drop them")
        };
        out.push(Piece::link(Link::Forget, label));
    }
    let figure = model.counts();
    if figure && out.len() > 1 {
        return out;
    }
    let short = out.len() > 1 || figure && !out.is_empty();
    let n = changes(model);
    if n > 0 || model.was_picked() {
        // one template for one and one for more: the English forms do not follow the Russian rule
        let label = match (short, n == 1) {
            (true, true) => tf!("{n} change", n = n),
            (true, false) => tf!("{n} changes", n = n),
            (false, true) => tf!("{n} change from recommended", n = n),
            (false, false) => tf!("{n} changes from recommended", n = n),
        };
        out.push(opens(Panel::Plan, Link::Plan, label));
    } else if !short && off(model).is_none() {
        // with nothing to show it is plain text, not a link
        let mods = model.plan_count(&model.s);
        let own = |on: bool| model.s.skins.values().filter(|kept| **kept == on).count();
        let words = match (own(true), own(false)) {
            (0, 0) => tf!("{mods} mods, recommended settings", mods = mods),
            (1, 0) => tf!("{mods} mods, and 1 of your own stays", mods = mods),
            (k, 0) => tf!("{mods} mods, and {k} of your own stay", mods = mods, k = k),
            (_, 1) => tf!("{mods} mods, 1 of your own is left out", mods = mods),
            (_, g) => tf!("{mods} mods, {g} of your own are left out", mods = mods, g = g),
        };
        out.push(Piece::text(words));
    }
    out
}
