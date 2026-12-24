//! The finished screen's figure and bars (the page's `gained`).
//!
//! The figures are the pack's, never a measurement of this PC: the pack also says whose they are. A mod without a
//! figure gets no number. Mustard is only what this install has added: a loss, and a total that
//! stayed as it was, are white.

use super::{PARTS, row_mod};
use crate::flow::engine::{Gain, GainRow};
use crate::flow::say::{FLAT, pct, points};
use crate::flow::{BarView, GainView, Piece, Trend};
use crate::model::Model;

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
    if let Some(t) = &model.flow.full.turned {
        let from = |(n, a, b, id): &(String, String, String, String)| {
            (n.clone(), format!("from {a} to {b}"), row_mod(model, id))
        };
        more.extend(t.from.iter().map(from));
        for (l, word) in [
            (&t.on, "on"),
            (&t.off, "off"),
            (&t.fresh, "new"),
            (&t.gone, "in the backup"),
        ] {
            more.extend(l.iter().map(|n| (n.clone(), word.to_string(), None)));
        }
    }
    let same = g.change.abs() < FLAT;
    let whole = g.first || same;
    let (sign, figure) = pct(if whole { g.total } else { g.change });
    let low = some(if whole { g.total_low } else { g.change_low });
    let what = if model.flow.start.brought.is_empty() {
        "install"
    } else {
        "update"
    };

    // the lines with a figure. A changed setting whose figure is too small to show says what it changed to
    let list = parts(model, g);
    let fps: Vec<Row> = list
        .iter()
        .filter(|r| !g.first || some(r.avg).is_some())
        .map(|r| {
            let settings = r.how == "settings";
            let word = if !settings {
                r.how.clone()
            } else if r.avg.unwrap_or(0.0).abs() >= FLAT {
                String::new()
            } else {
                let said = more.iter().find(|x| x.0 == r.name);
                said.map_or_else(|| "changed".to_string(), |x| x.1.clone())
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
    let rows: Vec<Row> = fps.into_iter().take(with_figure).chain(rest).take(room).collect();

    // a first install of a pack without any figure: nothing is known, so no number is said (the page wrote "+0%"
    // and "About this much more FPS than the plain game")
    let unknown = g.first && same && !model.pack.measured;
    let (sign, figure) = if unknown {
        ("", String::new())
    } else {
        (sign, figure)
    };
    let mut words = if unknown {
        Vec::new()
    } else if whole {
        vec![Piece::text("About this much more FPS than the plain game")]
    } else {
        vec![Piece::text(format!("FPS from this {what}"))]
    };
    if let Some(low) = low {
        words.push(Piece::Break);
        words.push(Piece::text(format!("1% low about {}", points(low))));
    }
    let beside = if same {
        vec![Piece::strong("FPS is as before")]
    } else if whole {
        Vec::new()
    } else {
        vec![
            Piece::strong(format!("About {}", points(g.total))),
            Piece::Break,
            Piece::text("against the plain game"),
        ]
    };
    let left = (all > rows.len()).then(|| format!("and {} more", all - rows.len()));
    let bars = rows
        .into_iter()
        .map(|r| {
            let avg = r.avg.filter(|a| a.abs() >= FLAT);
            BarView {
                name: r.name,
                word: Some(r.word).filter(|w| !g.first && !w.is_empty()),
                share: avg.map(|a| a.abs() / most),
                figure: avg.map(|a| format!("{}{}", if r.settings { "about " } else { "" }, points(a))),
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
        source: model.pack.source.clone(),
    }
}
