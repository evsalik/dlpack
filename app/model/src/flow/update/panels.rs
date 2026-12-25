//! The versions panel, "What's new", and the news after an update.

use crate::flow::{Block, Copied, Link, LinkPiece, NewsView, Piece, Say, back, say};
use crate::model::Model;
use crate::setup::Entry;

/// Pieces in a row, neighbouring words as one.
fn joined(pieces: Vec<Piece>) -> Vec<Piece> {
    let mut out: Vec<Piece> = Vec::new();
    for p in pieces {
        match (out.last_mut(), p) {
            (_, Piece::Text(t)) if t.is_empty() => {}
            (Some(Piece::Text(before)), Piece::Text(t)) => before.push_str(&t),
            (_, p) => out.push(p),
        }
    }
    out
}

/// A version, which never breaks at its hyphen.
fn one(version: &str) -> Piece {
    Piece::One(joined(vec![Piece::text(version)]))
}

/// The line about updates: what the title bar says, in a full sentence.
pub(super) fn status(model: &Model) -> Vec<Piece> {
    let (up, seen) = (&model.flow.update.up, &model.flow.update.seen);
    let (pack, at) = (&model.pack, &up.at);
    let version = one(up.version.as_deref().unwrap_or(""));
    let share = say::percent(up.share.unwrap_or(0.0));
    let t = |t: &str| Piece::text(t);
    let mut line = match up.state.as_str() {
        "checking" => vec![t("Checking now.")],
        "current" if up.stale == Some(true) => vec![Piece::Text(if seen.is_empty() {
            "GitHub gave an older answer. Try again in five minutes.".to_string()
        } else {
            format!("GitHub gave an older answer. Last checked at {seen}.")
        })],
        "current" if pack.pack.is_empty() => {
            vec![Piece::Text(format!("No pack for this app yet, checked at {at}."))]
        }
        "current" => vec![
            t("Nothing newer than pack "),
            one(&pack.pack),
            Piece::Text(format!(", checked at {at}.")),
        ],
        "downloading" => match up.what.as_deref() {
            Some("mods") => vec![Piece::Text(format!("Downloading mods, {share}."))],
            what => vec![
                Piece::Text(format!("Downloading {} ", what.unwrap_or("pack"))),
                version,
                Piece::Text(format!(", {share}.")),
            ],
        },
        "offline" => vec![Piece::Text(format!(
            "No connection at {at}. The app works with the pack it has."
        ))],
        "closed" => vec![t(
            "The pack's page on GitHub is still private, so the app can't check yet. It works with the pack it has.",
        )],
        "restart" => vec![
            t("App "),
            version,
            t(" is downloaded and starts the next time you open the app. "),
            Piece::link(Link::Restart, "Restart now"),
        ],
        "pack" => vec![
            one(&model.arrival().0),
            Piece::Text(format!(" downloaded at {at}.")),
        ],
        "failed" => {
            // an engine's reason may hold line breaks; here it is one line
            let why = up.why.as_deref().unwrap_or("");
            let mut why = why.split_whitespace().collect::<Vec<_>>().join(" ");
            if !why.is_empty() {
                why.push(' ');
            }
            vec![
                Piece::Text(why),
                Piece::One(vec![
                    Piece::link(Link::Check, "Try again"),
                    Piece::link(Link::UpdateDetails, "Copy details"),
                ]),
            ]
        }
        _ => match model.first().filter(|_| model.flow.start.fetching) {
            Some(first) => vec![Piece::Text(format!(
                "Getting the mods, {}.",
                say::percent(first.share)
            ))],
            None => vec![t("Not checked yet.")],
        },
    };
    if model.newer() {
        if pack.pack != pack.pack_in_game {
            line.extend([
                t(" Your game has pack "),
                one(&pack.pack_in_game),
                t(" until you press Install."),
            ]);
        } else {
            line.push(t(" Not in your game until you press Install."));
        }
    }
    joined(line)
}

/// The status as it was said, its "Copy details" with the answer to a press on it.
fn said(model: &Model) -> Vec<Piece> {
    fn relabel(pieces: &mut [Piece], label: &str) {
        for p in pieces {
            match p {
                Piece::Link(l) if l.act == Link::UpdateDetails => l.label = label.to_string(),
                Piece::One(l) => relabel(l, label),
                _ => {}
            }
        }
    }
    let mut line = model.flow.update.status.clone();
    relabel(&mut line, model.flow.copy_label(Copied::UpdateDetails));
    line
}

const MONTHS: &str = "JanFebMarAprMayJunJulAugSepOctNovDec";

/// The day of the newest version that has one ("24 Dec"), counted in months of 31 days. None: none of them has.
fn day_of(list: &[Entry]) -> Option<f64> {
    list.iter().find_map(|Entry(_, _, day)| {
        let (number, rest) = day.split_once(' ')?;
        if number.is_empty() || !number.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        let word = |b: &u8| b.is_ascii_alphanumeric() || *b == b'_';
        let month = rest
            .get(..3)
            .filter(|m| m.bytes().collect::<Vec<_>>().iter().all(word))?;
        let at = MONTHS.find(month).map_or(-1.0, |i| i as f64);
        Some(at / 3.0 * 31.0 + number.parse::<f64>().ok()?)
    })
}

/// Two lists, each newest first, as one by the day they came out, the first of them first on the same day. A day
/// has no year: of two days the later one is less than half a year ahead. A version without a day counts as old
/// as the next one in its list.
fn by_day<'a>(mut a: &'a [Entry], mut b: &'a [Entry]) -> Vec<(&'static str, &'a Entry)> {
    let mut out = Vec::with_capacity(a.len() + b.len());
    while let ([x, rest_a @ ..], [y, rest_b @ ..]) = (a, b) {
        let older = match (day_of(a), day_of(b)) {
            (Some(p), Some(q)) => (p - q + 558.0) % 372.0 < 186.0,
            _ => false,
        };
        if older {
            out.push(("Pack", y));
            b = rest_b;
        } else {
            out.push(("App", x));
            a = rest_a;
        }
    }
    out.extend(a.iter().map(|x| ("App", x)));
    out.extend(b.iter().map(|x| ("Pack", x)));
    out
}

fn version((name, Entry(version, lines, _)): (&str, &Entry)) -> Say {
    Say {
        mark: Some(version.clone()),
        ..Say::new(
            name,
            lines
                .iter()
                .map(|t| Piece::row(vec![Piece::strong(t.as_str())]))
                .collect(),
        )
    }
}

/// The newest app and the newest pack, and whether there are earlier ones. After "Earlier versions": all of them,
/// the two newest still on top.
pub(super) fn versions(model: &Model) -> (Vec<Say>, bool) {
    let world = &model.flow.world;
    let (app, pack) = (&world.about.app_news[..], &world.changelog[..]);
    let top = [("App", app.first()), ("Pack", pack.first())];
    let mut rows: Vec<Say> = top
        .into_iter()
        .filter_map(|(name, x)| Some(version((name, x?))))
        .collect();
    let rest = by_day(app.get(1..).unwrap_or(&[]), pack.get(1..).unwrap_or(&[]));
    if model.flow.update.older {
        rows.extend(rest.into_iter().map(version));
        (rows, false)
    } else {
        (rows, !rest.is_empty())
    }
}

/// The versions after `v`, at least the newest one.
fn since<'a>(list: &'a [Entry], v: &str) -> &'a [Entry] {
    let n = list.iter().position(|x| x.0 == v).unwrap_or(0).max(1);
    list.get(..n).unwrap_or(list)
}

fn link(act: Link, label: &str) -> LinkPiece {
    LinkPiece {
        label: label.to_string(),
        act,
        expanded: None,
    }
}

/// The versions panel.
pub(crate) fn about(model: &Model) -> Vec<Block> {
    let (update, world) = (&model.flow.update, &model.flow.world);
    let mut out = vec![
        Block::Say(Say::new("Updates", said(model))),
        Block::Log {
            scrolls: update.older,
            rows: update.log.clone(),
            more: update.more.then(|| LinkPiece {
                // its arrow turns while the older versions show
                expanded: update.older.then_some(true),
                ..link(Link::Older, "Earlier versions")
            }),
        },
    ];
    if !model.pack.path.is_empty() {
        let mut body = vec![Piece::text(model.pack.path.as_str())];
        let wrong = &model.flow.start.wrong;
        if !wrong.is_empty() {
            body.push(Piece::row(vec![Piece::text(wrong.as_str())]));
        }
        body.push(Piece::link(Link::Folder, "Change"));
        out.push(Block::Say(Say::new("Game folder", body)));
    }
    if let Some(menu) = &world.start_menu {
        let (words, act) = if menu == "in" {
            ("Deadlock Pack is in there.", "Remove")
        } else {
            ("Deadlock Pack is not in there.", "Add it")
        };
        let words = update.menu_said.as_deref().unwrap_or(words);
        out.push(Block::Say(Say::new(
            "Start menu",
            vec![Piece::text(words), Piece::link(Link::Menu, act)],
        )));
    }
    if world.about.language {
        // each language is named in its own words
        let (now, other) = match dlpack_words::lang() {
            dlpack_words::Lang::En => ("English", "Русский"),
            dlpack_words::Lang::Ru => ("Русский", "English"),
        };
        out.push(Block::Say(Say::new(
            dlpack_words::t("Language"),
            vec![Piece::text(now), Piece::link(Link::Language, other)],
        )));
    }
    out.extend(back::ways(model));
    out
}

/// Once, on the first start after the app has updated itself: everything new since the version it came from.
pub(crate) fn news(model: &Model) -> Vec<Block> {
    let about = &model.flow.world.about;
    let lead = Block::Lead {
        text: format!("The app is now {}", model.pack.version),
        link: Some(link(Link::Shut, "Close")),
    };
    let lines = since(&about.app_news, &about.updated_from)
        .iter()
        .flat_map(|x| x.1.iter().cloned().map(Block::Item));
    std::iter::once(lead).chain(lines).collect()
}

/// "What's new": only what the next install brings, each mod that changed with its version and its own lines. The
/// pack's own changelog follows when its version is new.
pub(crate) fn changes(model: &Model) -> Vec<Block> {
    let (pack, world) = (&model.pack, &model.flow.world);
    let in_game = |name: &str| model.was.as_ref().is_some_and(|was| was.mods.contains_key(name));
    let mut out: Vec<Block> = world
        .whats_new
        .iter()
        .map(|m| {
            Block::News(NewsView {
                name: m.name.clone(),
                version: format!("v{}", m.version),
                new: !in_game(&m.name) && pack.mods.iter().any(|x| x.name == m.name),
                lines: m.lines.clone(),
            })
        })
        .collect();
    if pack.pack != pack.pack_in_game || world.whats_new.is_empty() {
        out.extend(
            since(&world.changelog, &pack.pack_in_game)
                .iter()
                .map(|Entry(version, lines, _)| {
                    Block::News(NewsView {
                        name: "Pack".to_string(),
                        version: version.clone(),
                        new: false,
                        lines: lines.clone(),
                    })
                }),
        );
    }
    out
}
