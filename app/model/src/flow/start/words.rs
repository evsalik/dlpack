//! The heading, the line under it and the big button in every state (the page's `words`, `subs`, `setup`,
//! `failure`, `paintGet`).

use super::{Problem, Words};
use crate::flow::{ButtonView, Copied, Link, Piece, State, back, engine, say};
use crate::model::Model;
use crate::view::Panel;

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
            heading: engine::UNREADABLE.into(),
            sub: said(why, vec![details(model)]),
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
                heading: bar.heading.clone(),
                sub: bar.sub.clone(),
                button: ButtonView {
                    label: bar.label.clone(),
                    share: bar.share,
                    ms: bar.ms,
                    ..ButtonView::default()
                },
            };
        }
        State::Ask => return back::ask_words(model),
        State::Went => return back::went_words(model),
        State::Getting => {
            let (share, size) = first.map_or((0.0, 0), |f| (f.share, f.size));
            let about = if size > 0 {
                let mb = say::js_round(size as f64 / 1e6).max(1.0);
                format!(", about {mb} MB")
            } else {
                String::new()
            };
            return Words {
                heading: "Getting the mods".into(),
                sub: vec![Piece::text(format!("Only the first time{about}."))],
                button: ButtonView {
                    label: say::percent(share),
                    share: Some(share),
                    ..ButtonView::default()
                },
            };
        }
        State::Nonet => match bad {
            Some(bad) => (bad.title.clone(), what(model, bad), again),
            None => (String::new(), Vec::new(), again),
        },
        State::Ready => match bad {
            Some(bad) => (bad.title.clone(), what(model, bad), again),
            None => (ready(model), subs(model), "Install"),
        },
        State::Done => {
            let title = if model.pack.practice {
                "Practice install done"
            } else {
                "Ready to play"
            };
            let pack = if start.has.is_empty() {
                &model.pack.pack
            } else {
                &start.has
            };
            let has = if start.brought.is_empty() {
                format!("Your game now has pack {pack}")
            } else {
                format!("Your game now has {}", start.brought)
            };
            (title.into(), said(&has, Vec::new()), "Close")
        }
        State::Failed | State::Nope => {
            let title = if start.broke.title.is_empty() {
                "Nothing was changed"
            } else {
                &start.broke.title
            };
            (title.into(), failure(model), "Try again")
        }
        State::Lost => {
            let why = if start.wrong.is_empty() {
                "In Steam: right-click Deadlock, Manage, Browse local files. That is the folder."
            } else {
                &start.wrong
            };
            (
                "Deadlock not found".into(),
                said(why, Vec::new()),
                "Choose folder",
            )
        }
    };
    Words {
        heading,
        sub,
        button: ButtonView {
            label: label.into(),
            inert: start.trying.is_some() || model.spent(),
            spent: model.spent(),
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
    said(&bad.text, behind)
}

/// What went wrong with an install, an undo or a removal, and what helps.
fn failure(model: &Model) -> Vec<Piece> {
    let broke = &model.flow.start.broke;
    let mut help = Vec::new();
    if broke.undo {
        help.push(Piece::link(Link::Back, "Undo this install"));
    } else if broke.mixed {
        help.push(Piece::link(Link::Backup, "Open backup"));
    } else if !broke.nolog {
        help.push(Piece::link(Link::Log, "Open log"));
    }
    if broke.fault {
        help.push(details(model));
    }
    said(&broke.why, vec![Piece::One(help)])
}

/// The heading when Install is there.
fn ready(model: &Model) -> String {
    if model.s.fresh {
        "Ready to install".into()
    } else if let Some(what) = off(model) {
        dropped(what).0.into()
    } else if model.first().is_none() && model.newer() {
        let (what, is) = model.arrival();
        format!("{what} {is} ready")
    } else if model.last {
        "Your last picks are back".into()
    } else {
        "The pack is in your game".into()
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
        out.push(opens(Panel::Changes, Link::Changes, "What's new".into()));
    }
    if let Some(what) = off(model) {
        out.push(Piece::text(dropped(what).1));
    }
    if model.last {
        let short = model.s.fresh || off(model).is_some() || model.newer();
        let label = if short { "Drop last picks" } else { "Drop them" };
        out.push(Piece::link(Link::Forget, label));
    }
    let figure = model.counts();
    if figure && out.len() > 1 {
        return out;
    }
    let short = out.len() > 1 || figure && !out.is_empty();
    let n = changes(model);
    if n > 0 || model.was_picked() {
        let more = if short { "" } else { " from recommended" };
        let label = format!("{}{more}", say::count(n, "change"));
        out.push(opens(Panel::Plan, Link::Plan, label));
    } else if !short && off(model).is_none() {
        // with nothing to show it is plain text, not a link
        let mods = model.plan_count(&model.s);
        let own = |on: bool| model.s.skins.values().filter(|kept| **kept == on).count();
        let words = match (own(true), own(false)) {
            (0, 0) => format!("{mods} mods, recommended settings"),
            (1, 0) => format!("{mods} mods, and 1 of your own stays"),
            (k, 0) => format!("{mods} mods, and {k} of your own stay"),
            (_, 1) => format!("{mods} mods, 1 of your own is left out"),
            (_, g) => format!("{mods} mods, {g} of your own are left out"),
        };
        out.push(Piece::text(words));
    }
    out
}
