//! What an install has changed: the big figure, which counts up as the screen comes, and the bars of what it is
//! made of, which grow one after another. When it changed nothing, words stand in the figure's place.

use std::rc::Rc;

use dlpack_kit::gpui::{App, IntoElement, RenderOnce, Window, div, prelude::*};
use dlpack_kit::motion::Bez;
use dlpack_kit::{
    ACCENT_INK, ARCHIVO_650_NARROW, Fade, INK, Key, Kit, MID, PANEL, Place, Type, col, figure, painted, said,
    spot, tall, text, words as read, z,
};
use dlpack_model::flow::text::plain;
use dlpack_model::flow::{BarView, GainView, Piece, Trend};

use crate::para::{Para, over};

const WIDTH: f32 = 504.0;
/// The column of the figure, and the bars beside it.
const LEFT: f32 = 172.0;
const BESIDE: f32 = 32.0;
const BARS: f32 = WIDTH - LEFT - BESIDE;
/// Above the bars when they stand under the words.
const BELOW: f32 = 8.0;
/// Above the figure and below the words under it.
const TOP: f32 = 6.0;
const FOOT: f32 = 4.0;
/// Above the words under the figure.
const UNDER: f32 = 8.0;
/// Between the figure's letters: the page had them 1 % of their size closer.
const CLOSER: f32 = -0.6;
/// Between two lines of the bars, and between their columns.
const LINE_GAP: f32 = 4.0;
const COLUMN_GAP: f32 = 12.0;
/// Between a name and the word behind it.
const WORD_GAP: f32 = 8.0;
const BAR: f32 = 6.0;

/// What stands in the figure's place, on two lines.
const STATEMENT: Type = Type {
    family: ARCHIVO_650_NARROW,
    size: 30.0,
    line: 32.0,
    ..Type::HEADING
};

/// A line of the bars.
const LINE: Type = Type {
    line: 20.0,
    ..Type::NOTE
};
const AMOUNT: Type = LINE.even();

/// The figure rises to its place, and counts.
const RISE: f32 = 6.0;
const RISE_MS: f64 = 300.0;
const COUNT_MS: f64 = 600.0;
/// The first bar waits a moment, each further one a little longer.
const GROW_AFTER: f64 = 150.0;
const GROW_NEXT: f64 = 40.0;
/// The sixth and all after it grow with the fifth after the first: a long list ends as soon as a short one.
const GROW_WAITS: usize = 5;
const GROW_MS: f64 = 500.0;

/// The figure `ms` after it began to count: from 10, or in tenths from 0.0, so that the sign behind it keeps its
/// place.
fn counted(end: &str, ms: f64) -> String {
    // Russian writes the figure with a comma
    let comma = end.contains(',');
    let Ok(to) = end.replace(',', ".").parse::<f64>() else {
        return end.into();
    };
    if ms >= COUNT_MS {
        return end.into();
    }
    let (from, tenths) = if to < 10.0 { (0.0, 1) } else { (10.0, 0) };
    let k = 1.0 - (1.0 - (ms / COUNT_MS).max(0.0)).powi(3);
    let said = format!("{:.tenths$}", from + (to - from) * k);
    if comma { said.replace('.', ",") } else { said }
}

/// How much of the bar in line `n` is there, 0 to 1.
fn grown(n: usize, ms: f64) -> f32 {
    let k = (ms - GROW_AFTER - n.min(GROW_WAITS) as f64 * GROW_NEXT) / GROW_MS;
    Bez::SOFT.at(k.clamp(0.0, 1.0)) as f32
}

/// How long the whole screen moves.
fn plays(lines: usize) -> f64 {
    (GROW_AFTER + lines.saturating_sub(1).min(GROW_WAITS) as f64 * GROW_NEXT + GROW_MS).max(COUNT_MS)
}

/// A line of the bars where it stands, `top` from the first one.
struct Line {
    name: Para,
    /// "updated" stands behind the name, or on the next line when the name fills this one.
    word: Option<(f32, f32)>,
    top: f32,
    height: f32,
}

/// Where things stand across.
struct Columns {
    /// The room of the words in the figure's place.
    said: f32,
    /// The bars and the source: from where, how wide, and whether under the words.
    x: f32,
    wide: f32,
    under: bool,
}

/// The figure has its column and the bars stand beside it. Words in its place go across, on one line, and the rest
/// comes under them.
fn columns(gain: &GainView) -> Columns {
    let under = gain.figure.is_empty();
    let (said, x, wide) = if under {
        (WIDTH, 0.0, WIDTH)
    } else {
        (LEFT, LEFT + BESIDE, BARS)
    };
    Columns { said, x, wide, under }
}

struct Layout {
    across: Columns,
    /// The words in place of the figure.
    statement: Para,
    /// The words under the figure and where they begin.
    words: (f32, Para),
    lines: Vec<Line>,
    /// The column of the names that have a bar, and the one of the figures.
    names: f32,
    amounts: f32,
    more: f32,
    source: Para,
    source_top: f32,
    bars_top: f32,
    height: f32,
}

fn name_width(kit: &Kit, window: &Window, bar: &BarView) -> f32 {
    let word = bar.word.as_ref();
    let word = word.map_or(0.0, |w| WORD_GAP + kit.width(window, w, LINE));
    kit.width(window, &bar.name, LINE) + word
}

/// "FPS is as before", all in the letters of the figure.
fn statement(gain: &GainView) -> Vec<Piece> {
    if gain.figure.is_empty() {
        vec![Piece::text(plain(&gain.beside))]
    } else {
        Vec::new()
    }
}

impl Layout {
    fn of(kit: &Kit, window: &Window, gain: &GainView) -> Layout {
        let mut y = TOP;
        let across = columns(gain);
        let statement = Para::new(kit, window, &statement(gain), STATEMENT, across.said);
        y += if gain.figure.is_empty() {
            statement.height()
        } else {
            Type::FIGURE.line
        };
        let words = Para::new(kit, window, &gain.words, Type::NOTE, LEFT);
        if words.height() > 0.0 {
            y += UNDER;
        }
        let words = (y, words);
        y += words.1.height();
        let left = y + FOOT;

        let with_bar = || gain.bars.iter().filter(|b| b.share.is_some());
        let amounts = with_bar()
            .filter_map(|b| b.figure.as_ref())
            .map(|f| kit.width(window, f, AMOUNT))
            .fold(0.0, f32::max);
        let names = with_bar()
            .map(|b| name_width(kit, window, b))
            .fold(0.0, f32::max)
            .min(across.wide - amounts - 2.0 * COLUMN_GAP);
        let mut lines = Vec::new();
        let mut top = 0.0;
        for bar in &gain.bars {
            let room = if bar.share.is_some() { names } else { across.wide };
            let name = Para::new(kit, window, &[Piece::text(&bar.name)], LINE, room + 0.1);
            let mut height = name.height().max(LINE.line);
            let word = bar.word.as_ref().map(|w| {
                let x = name.width() + WORD_GAP;
                if height <= LINE.line && x + kit.width(window, w, LINE) <= room + 0.1 {
                    (x, 0.0)
                } else {
                    height += LINE.line;
                    (0.0, height - LINE.line)
                }
            });
            lines.push(Line {
                name,
                word,
                top,
                height,
            });
            top += height + LINE_GAP;
        }
        let more = top;
        if gain.more.is_some() {
            top += LINE.line + LINE_GAP;
        }
        let source = Para::new(kit, window, &[Piece::text(&gain.source)], LINE, across.wide);
        let source_top = top;
        let bars = (top + source.height()).max(LINE_GAP);
        let (bars_top, height) = if across.under {
            (left + BELOW, left + BELOW + bars)
        } else {
            let height = left.max(bars);
            ((height - bars) / 2.0, height)
        };
        Layout {
            across,
            statement,
            words,
            lines,
            names,
            amounts,
            more,
            source,
            source_top,
            bars_top,
            height,
        }
    }
}

/// The figure and the bars, 504 px wide.
#[derive(IntoElement)]
pub(crate) struct Gain {
    gain: Rc<GainView>,
    turn: u64,
}

impl Gain {
    pub fn new(gain: Rc<GainView>) -> Self {
        Self { gain, turn: 0 }
    }

    /// How often an install was finished (`Cues::finished`): each time the figure counts and the bars grow.
    /// The good part is seen once: coming back to the screen shows it as it is.
    pub fn finished(mut self, turn: u64) -> Self {
        self.turn = turn;
        self
    }

    pub fn height(kit: &Kit, window: &Window, gain: &GainView) -> f32 {
        Layout::of(kit, window, gain).height
    }
}

impl RenderOnce for Gain {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let kit = Kit::of(cx);
        let gain = self.gain;
        let at = Layout::of(&kit, window, &gain);
        let since = kit.since_turn(Key::from("finished"), self.turn);
        let since = since.filter(|ms| *ms < plays(gain.bars.len()));
        if since.is_some() {
            window.request_animation_frame();
        }
        let ms = since.unwrap_or(f64::INFINITY);
        let (ink, mid) = (col(INK), col(MID));
        let mut all = div().relative().flex_none().w(z(WIDTH)).h(z(at.height));

        let there = Bez::OUT.at((ms / RISE_MS).min(1.0)) as f32;
        let top = TOP + (1.0 - there) * RISE;
        let rising = Fade::new(there, PANEL);
        // the number it counts to, not every one on the way
        let (whole, high) = if gain.figure.is_empty() {
            (plain(&gain.beside), at.statement.height())
        } else {
            (format!("{}{}%", gain.sign, gain.figure), Type::FIGURE.line)
        };
        all = all.child(over(
            (0.0, TOP),
            (at.across.said, high),
            read("gain-figure", whole),
        ));
        if gain.figure.is_empty() {
            all = all.children(
                at.statement
                    .draw(0.0, top, rising.ink(ink), rising.ink(ink), None),
            );
        } else {
            let number = counted(&gain.figure, ms);
            let colour = if gain.trend == Trend::More {
                col(ACCENT_INK)
            } else {
                ink
            };
            let words = format!("{}{number}%", gain.sign);
            let number = figure(&words, Type::FIGURE, rising.ink(colour), CLOSER);
            all = all.child(spot(0.0, top, number));
        }
        let (y, words) = &at.words;
        all = all
            .children(words.read(0, 0.0, *y))
            .children(words.draw(0.0, *y, mid, ink, None));

        let (x, wide) = (at.across.x, at.across.wide);
        let room = wide - at.names - at.amounts - 2.0 * COLUMN_GAP;
        for (n, (bar, line)) in gain.bars.iter().zip(&at.lines).enumerate() {
            let y = at.bars_top + line.top;
            let whole = said([
                bar.name.as_str(),
                bar.word.as_deref().unwrap_or_default(),
                bar.figure.as_deref().unwrap_or_default(),
            ]);
            let whole = read(("gain-bar", n), whole);
            all = all.child(over((x, y), (wide, line.height), whole));
            all = all.children(line.name.draw(x, y, ink, ink, None));
            if let Some((word, (dx, dy))) = bar.word.as_ref().zip(line.word) {
                all = all.child(spot(x + dx, y + dy, text(word.clone(), LINE, mid)));
            }
            let Some(share) = bar.share else { continue };
            let long = room * share as f32 * grown(n, ms);
            let middle = y + line.height / 2.0;
            let colour = if bar.less { ink } else { col(ACCENT_INK) };
            all = all.child(
                div()
                    .left(z(x + at.names + COLUMN_GAP))
                    .w(z(room.max(0.0)))
                    .h(tall(BAR))
                    .child(painted(move |b| b.rounded(0.0, 0.0, long, BAR, BAR / 2.0, colour)).size_full())
                    .at(middle - BAR / 2.0),
            );
            if let Some(amount) = &bar.figure {
                let w = kit.width(window, amount, AMOUNT);
                let amount = text(amount.clone(), AMOUNT, ink);
                all = all.child(spot(x + wide - w, middle - LINE.line / 2.0, amount));
            }
        }
        if let Some(more) = &gain.more {
            let y = at.bars_top + at.more;
            let whole = read("gain-more", more.clone());
            all = all.child(over((x, y), (wide, LINE.line), whole));
            all = all.child(spot(x, y, text(more.clone(), LINE, mid)));
        }
        let source_top = at.bars_top + at.source_top;
        all = all.children(at.source.read(1, x, source_top));
        all.children(at.source.draw(x, source_top, mid, ink, None))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_in_the_figures_place_go_across_and_the_rest_below() {
        let none = GainView::default();
        let c = columns(&none);
        assert_eq!((c.said, c.x, c.wide, c.under), (WIDTH, 0.0, WIDTH, true));
        let some = GainView {
            figure: "52".into(),
            ..GainView::default()
        };
        let c = columns(&some);
        assert_eq!((c.said, c.x, c.wide, c.under), (LEFT, LEFT + BESIDE, BARS, false));
    }

    #[test]
    fn the_figure_counts_from_ten_or_in_tenths() {
        assert_eq!(counted("52", 0.0), "10");
        assert_eq!(counted("52", 300.0), "47");
        assert_eq!(counted("52", 600.0), "52");
        assert_eq!(counted("7.3", 0.0), "0.0");
        assert_eq!(counted("7.3", 300.0), "6.4");
        // as many characters all the way, so the sign behind it stands still
        for ms in 0..=60 {
            assert_eq!(counted("52", f64::from(ms) * 10.0).len(), 2);
            assert_eq!(counted("7.3", f64::from(ms) * 10.0).len(), 3);
        }
        assert_eq!(counted("", 0.0), "");
        assert_eq!(counted("4.2", f64::INFINITY), "4.2");
    }

    #[test]
    fn the_bars_grow_one_after_another() {
        assert_eq!(grown(0, 150.0), 0.0);
        assert!(grown(0, 200.0) > grown(1, 200.0));
        // fifteen lines are over by 0.85 s
        assert_eq!(plays(15), 850.0);
        assert_eq!(grown(14, 850.0), 1.0);
        assert_eq!(grown(2, 230.0), 0.0);
        assert!(grown(2, 240.0) > 0.0);
        assert_eq!(grown(5, plays(6)), 1.0);
        assert_eq!(grown(0, f64::INFINITY), 1.0);
        assert_eq!(plays(1), 650.0);
        assert_eq!(plays(0), 650.0);
    }
}
