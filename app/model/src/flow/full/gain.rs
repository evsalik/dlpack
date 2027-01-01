//! The finished screen's figure and bars (the page's `gained`).
//!
//! The figures are the pack's, never a measurement of this PC: the pack also says whose they are. A mod without a
//! figure gets no number. The big figure is always what this install changed; the total against the plain game is a
//! small line further down (`against`), and only on a first install the two are the same. In the accent is only what the
//! install has added: a loss, and the words for no change, are white.

use super::{PARTS, row_mod};
use crate::flow::engine::{Gain, GainRow};
use crate::flow::say::{FLAT, flat, pct, points};
use crate::flow::{BarView, GainView, Piece, Trend};
use crate::model::Model;
use dlpack_words::{t, tf};

/// A line under the figure: a name, the word behind it, and its own part of the change.
struct Row {
    name: String,
    word: String,
    avg: Option<f64>,
    /// Not a single mod's figure: "about".
    settings: bool,
}

/// A figure that is there and not 0.
fn some(x: Option<f64>) -> Option<f64> {
    x.filter(|x| *x != 0.0 && !x.is_nan())
}

/// The lines of the change. The engine tells the parts of a preset apart; when the preset was changed, they are one
/// line.
fn parts(model: &Model, g: &Gain) -> Vec<GainRow> {
    let turned = model.flow.full.turned.as_ref();
    let name = |id: &str| model.pack.by(id).map(|d| d.name.as_str());
    let Some(preset) =
        name("preset").filter(|_| turned.is_some_and(|t| t.from.iter().any(|x| x.3 == "preset")))
    else {
        return g.rows.clone();
    };
    let part = |r: &&GainRow| PARTS.iter().any(|id| name(id) == Some(r.name.as_str()));
    let (own, mut rows): (Vec<_>, Vec<_>) = g.rows.iter().cloned().partition(|r| part(&r));
    if own.is_empty() {
        return rows;
    }
    let size = |r: &GainRow| r.avg.unwrap_or(0.0);
    rows.push(GainRow {
        name: preset.to_string(),
        how: "settings".to_string(),
        avg: Some(own.iter().fold(1.0, |f, r| f * (1.0 + size(r))) - 1.0),
    });
    rows.sort_by(|a, b| size(b).abs().total_cmp(&size(a).abs()));
    rows
}

pub(super) fn gained(model: &Model, g: &Gain) -> GainView {
    // what the install changed as the full list named it: the name, the word behind it, and for a setting the mod
    // it belongs to
    let mut more: Vec<(String, String, Option<&str>)> = Vec::new();
    if let Some(turns) = &model.flow.full.turned {
        let from = |(n, a, b, id): &(String, String, String, String)| {
            let said = tf!("from {a} to {b}", a = t(a), b = t(b));
            (n.clone(), said, row_mod(model, id))
        };
        more.extend(turns.from.iter().map(from));
        let named = |l: &[String], word: &str| -> Vec<(String, String, Option<&str>)> {
            l.iter().map(|n| (n.clone(), word.to_string(), None)).collect()
        };
        more.extend(named(&turns.on, t("on")));
        more.extend(named(&turns.off, t("off")));
        more.extend(turns.fresh.iter().map(|(name, choice)| {
            let name = match choice.as_str() {
                "" => name.clone(),
                _ => format!("{name} {choice}"),
            };
            (name, t("new").to_string(), None)
        }));
        more.extend(named(&turns.gone, t("in the backup")));
    }

    // the lines with a figure. A changed setting whose figure is too small to show says what it changed to
    let list = parts(model, g);
    let fps: Vec<Row> = list
        .iter()
        .filter(|r| !g.first || some(r.avg).is_some())
        .map(|r| {
            let settings = r.how == "settings";
            let word = if !settings {
                t(&r.how).to_string()
            } else if r.avg.unwrap_or(0.0).abs() >= FLAT {
                String::new()
            } else {
                let said = more.iter().find(|x| x.0 == r.name);
                said.map_or_else(|| t("changed").to_string(), |x| x.1.clone())
            };
            Row {
                name: r.name.clone(),
                word,
                avg: r.avg,
                settings,
            }
        })
        .collect();
    let rest: Vec<Row> = more
        .iter()
        .filter(|x| !list.iter().any(|r| r.name == x.0 || Some(r.name.as_str()) == x.2))
        .map(|(name, word, _)| Row {
            name: name.clone(),
            word: word.clone(),
            avg: None,
            settings: false,
        })
        .collect();
    // six lines at most. What has nothing to do with the FPS gets two of them, more when there is room
    let all = fps.len() + rest.len();
    let room: usize = if all > 6 { 5 } else { 6 };
    let most = fps
        .iter()
        .map(|r| r.avg.unwrap_or(0.0).abs())
        .fold(0.15, f64::max);
    let with_figure = room.saturating_sub(rest.len()).max(room - 2);
    // the line under the list says who measured: not said over a figure it doesn't speak of
    let other = fps.iter().any(|r| model.pack.elsewhere.contains(&r.name));
    let rows: Vec<Row> = fps.into_iter().take(with_figure).chain(rest).take(room).collect();

    // nothing changed: words in place of the figure
    let same = flat(g.change);
    let (sign, figure) = if same { ("", String::new()) } else { pct(g.change) };
    let mut words = Vec::new();
    let mut beside = Vec::new();
    if same {
        beside.push(Piece::strong(t("FPS is as before")));
    } else {
        words.push(Piece::text(if g.first {
            t("About this much more FPS than without the pack")
        } else if model.flow.start.brought.is_empty() {
            t("FPS from this install")
        } else {
            t("FPS from this update")
        }));
        if let Some(low) = some(if g.first { g.total_low } else { g.change_low }) {
            words.push(Piece::Break);
            words.push(Piece::text(tf!("Slowest moments {points}", points = points(low))));
        }
    }
    let left = (all > rows.len()).then(|| tf!("and {n} more", n = all - rows.len()));
    let bars = rows
        .into_iter()
        .map(|r| {
            let avg = r.avg.filter(|a| a.abs() >= FLAT);
            BarView {
                name: t(&r.name).to_string(),
                word: Some(r.word).filter(|w| !g.first && !w.is_empty()),
                share: avg.map(|a| a.abs() / most),
                figure: avg.map(|a| format!("{}{}", if r.settings { t("about ") } else { "" }, points(a))),
                less: r.avg.is_some_and(|a| a < 0.0),
            }
        })
        .collect();
    GainView {
        trend: if same {
            Trend::Same
        } else if g.change < 0.0 {
            Trend::Less
        } else {
            Trend::More
        },
        sign: sign.to_string(),
        figure,
        words,
        beside,
        bars,
        more: left,
        source: if other {
            String::new()
        } else {
            t(&model.pack.source).to_string()
        },
    }
}

/// Whether the finished screen promises more FPS, by either of its figures.
pub(super) fn more(g: &Gain) -> bool {
    [g.change, g.total].into_iter().any(|x| !flat(x) && x > 0.0)
}

/// What the pack gives in all. Not said where the big figure is that very number, nor where there is nothing to say.
pub(super) fn against(g: &Gain) -> Option<String> {
    let (still, none) = (flat(g.change), flat(g.total));
    if g.first && !still || still && none {
        return None;
    }
    let said = if none {
        t("About the same FPS compared with no pack").to_string()
    } else {
        tf!(
            "About {points} FPS compared with no pack",
            points = points(g.total)
        )
    };
    let low = some(g.total_low).map_or_else(String::new, |low| {
        tf!(", slowest moments {points}", points = points(low))
    });
    Some(said + &low)
}
