//! What an install has brought: the big figure, which counts up as the screen comes, and the bars of what it is
//! made of, which grow one after another.

use std::rc::Rc;

use dlpack_kit::gpui::{App, IntoElement, RenderOnce, Window, div, prelude::*};
use dlpack_kit::motion::Bez;
use dlpack_kit::{
    Fade, GOLD, INK, Key, Kit, MID, PANEL, Place, Type, col, figure, painted, said, spot, tall, text,
    words as read, z,
};
use dlpack_model::flow::{BarView, GainView, Piece, Trend};

use crate::para::{Para, over};

const WIDTH: f32 = 504.0;
/// The column of the figure, and the bars beside it.
const LEFT: f32 = 172.0;
const BESIDE: f32 = 32.0;
const BARS: f32 = WIDTH - LEFT - BESIDE;
/// Above the figure and below the words under it.
const TOP: f32 = 6.0;
const FOOT: f32 = 4.0;
/// Above each paragraph under the figure.
const UNDER: f32 = 8.0;
/// Between the figure's letters: the page had them 1 % of their size closer.
const CLOSER: f32 = -0.6;
/// Between two lines of the bars, and between their columns.
const LINE_GAP: f32 = 4.0;
const COLUMN_GAP: f32 = 12.0;
/// Between a name and the word behind it.
const WORD_GAP: f32 = 8.0;
const BAR: f32 = 6.0;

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
const GROW_MS: f64 = 500.0;

/// The figure `ms` after it began to count: from 10, or in tenths from 0.0, so that the sign behind it keeps its
/// place.
fn counted(end: &str, ms: f64) -> String {
    let Ok(to) = end.parse::<f64>() else {
        return end.into();
    };
    if ms >= COUNT_MS {
        return end.into();
    }
    let (from, tenths) = if to < 10.0 { (0.0, 1) } else { (10.0, 0) };
    let k = 1.0 - (1.0 - (ms / COUNT_MS).max(0.0)).powi(3);
    format!("{:.tenths$}", from + (to - from) * k)
}

/// How much of the bar in line `n` is there, 0 to 1.
fn grown(n: usize, ms: f64) -> f32 {
    let k = (ms - GROW_AFTER - n as f64 * GROW_NEXT) / GROW_MS;
    Bez::SOFT.at(k.clamp(0.0, 1.0)) as f32
}

/// How long the whole screen moves.
fn plays(lines: usize) -> f64 {
    (GROW_AFTER + lines.saturating_sub(1) as f64 * GROW_NEXT + GROW_MS).max(COUNT_MS)
}

/// A line of the bars where it stands, `top` from the first one.
struct Line {
    name: Para,
    /// "updated" stands behind the name, or on the next line when the name fills this one.
    word: Option<(f32, f32)>,
    top: f32,
    height: f32,
}

struct Layout {
    /// The paragraphs under the figure and where they begin.
    words: Vec<(f32, Para)>,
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

impl Layout {
    fn of(kit: &Kit, window: &Window, gain: &GainView) -> Layout {
        let mut y = TOP;
        if !gain.figure.is_empty() {
            y += Type::FIGURE.line;
        }
        let mut words = Vec::new();
        for pieces in [&gain.words, &gain.beside] {
            let para = Para::new(kit, window, pieces, Type::NOTE, LEFT);
            if para.height() > 0.0 {
                y += UNDER;
                let height = para.height();
                words.push((y, para));
                y += height;
            }
        }
        let left = y + FOOT;

        let with_bar = || gain.bars.iter().filter(|b| b.share.is_some());
        let amounts = with_bar()
            .filter_map(|b| b.figure.as_ref())
            .map(|f| kit.width(window, f, AMOUNT))
            .fold(0.0, f32::max);
        let names = with_bar()
            .map(|b| name_width(kit, window, b))
            .fold(0.0, f32::max)
            .min(BARS - amounts - 2.0 * COLUMN_GAP);
        let mut lines = Vec::new();
        let mut top = 0.0;
        for bar in &gain.bars {
            let room = if bar.share.is_some() { names } else { BARS };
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
        let source = Para::new(kit, window, &[Piece::text(&gain.source)], LINE, BARS);
        let source_top = top;
        let bars = (top + source.height()).max(LINE_GAP);
        let height = left.max(bars);
        Layout {
            words,
            lines,
            names,
            amounts,
            more,
            source,
            source_top,
            bars_top: (height - bars) / 2.0,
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

        if !gain.figure.is_empty() {
            // nothing new to count
            let number = if gain.trend == Trend::Same {
                gain.figure.clone()
            } else {
                counted(&gain.figure, ms)
            };
            let there = Bez::OUT.at((ms / RISE_MS).min(1.0)) as f32;
            let colour = if gain.trend == Trend::More { col(GOLD) } else { ink };
            let words = format!("{}{number}%", gain.sign);
            // the number it counts to, not every one on the way
            let whole = read("gain-figure", format!("{}{}%", gain.sign, gain.figure));
            all = all.child(over((0.0, TOP), (LEFT, Type::FIGURE.line), whole));
            all = all.child(spot(
                0.0,
                TOP + (1.0 - there) * RISE,
                figure(&words, Type::FIGURE, Fade::new(there, PANEL).ink(colour), CLOSER),
            ));
        }
        for (n, (y, para)) in at.words.iter().enumerate() {
            all = all
                .children(para.read(n, 0.0, *y))
                .children(para.draw(0.0, *y, mid, ink, None));
        }

        let x = LEFT + BESIDE;
        let room = BARS - at.names - at.amounts - 2.0 * COLUMN_GAP;
        for (n, (bar, line)) in gain.bars.iter().zip(&at.lines).enumerate() {
            let y = at.bars_top + line.top;
            let whole = said([
                bar.name.as_str(),
                bar.word.as_deref().unwrap_or_default(),
                bar.figure.as_deref().unwrap_or_default(),
            ]);
            let whole = read(("gain-bar", n), whole);
            all = all.child(over((x, y), (BARS, line.height), whole));
            all = all.children(line.name.draw(x, y, ink, ink, None));
            if let Some((word, (dx, dy))) = bar.word.as_ref().zip(line.word) {
                all = all.child(spot(x + dx, y + dy, text(word.clone(), LINE, mid)));
            }
            let Some(share) = bar.share else { continue };
            let long = room * share as f32 * grown(n, ms);
            let middle = y + line.height / 2.0;
            let colour = if bar.less { ink } else { col(GOLD) };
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
                all = all.child(spot(x + BARS - w, middle - LINE.line / 2.0, amount));
            }
        }
        if let Some(more) = &gain.more {
            let y = at.bars_top + at.more;
            let whole = read("gain-more", more.clone());
            all = all.child(over((x, y), (BARS, LINE.line), whole));
            all = all.child(spot(x, y, text(more.clone(), LINE, mid)));
        }
        let source_top = at.bars_top + at.source_top;
        all = all.children(at.source.read(at.words.len(), x, source_top));
        all.children(at.source.draw(x, source_top, mid, ink, None))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
        assert_eq!(grown(2, 230.0), 0.0);
        assert!(grown(2, 240.0) > 0.0);
        assert_eq!(grown(5, plays(6)), 1.0);
        assert_eq!(grown(0, f64::INFINITY), 1.0);
        assert_eq!(plays(1), 650.0);
        assert_eq!(plays(0), 650.0);
    }
}
