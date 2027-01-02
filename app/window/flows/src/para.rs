//! A few pieces of small text, set into lines: the words beside the big figure and the facts at the foot of a panel.

use dlpack_kit::gpui::{AnyElement, Rgba, Window, div, prelude::*};
use dlpack_kit::{ARCHIVO_500, Kit, Link as KitLink, Place, Placed, Type, Words, spot, text, words, z};
use dlpack_model::Action;
use dlpack_model::flow::{Act, LinkPiece, Look, Piece};
use dlpack_text::{kit_look, link_id};

use crate::button::OnAction;
use crate::lines::{Run, Word, opened, set};

/// How much further apart two lines stand when a plate is in one of them, and when in both.
const PLATE_LINE: f32 = 6.0;
const PLATE_LINES: f32 = 8.0;
/// Between two plates, and between words and a plate.
const BESIDE_PLATE: f32 = 8.0;
const AFTER_WORDS: f32 = 14.0;

enum Kind {
    Words,
    Strong,
    Link(LinkPiece),
}

/// Pieces of text in one size, and where each of them stands.
pub(crate) struct Para {
    ty: Type,
    kinds: Vec<Kind>,
    lines: Vec<Vec<Run>>,
    /// How far each of them stands below where lines of one height would put it.
    down: Vec<f32>,
    /// The lines the text itself asked for.
    asked: Vec<usize>,
}

fn style(ty: Type, kind: &Kind) -> Type {
    match kind {
        Kind::Strong => Type {
            family: ARCHIVO_500,
            ..ty
        },
        _ => ty,
    }
}

/// The pieces as words, one list for each line the text itself asks for.
fn words_of(pieces: &[Piece], kinds: &mut Vec<Kind>) -> Vec<Vec<Word>> {
    let mut lines = vec![Vec::new()];
    let mut space = false;
    for piece in pieces {
        let part = kinds.len();
        let words = lines.last_mut().expect("there is always a line");
        let (kind, said) = match piece {
            Piece::Break => {
                lines.push(Vec::new());
                space = false;
                continue;
            }
            Piece::Link(link) => {
                let extra = kit_look(link.look()).extra();
                words.push(Word {
                    space,
                    extra,
                    ..Word::new(part, link.label.clone())
                });
                kinds.push(Kind::Link(link.clone()));
                space = false;
                continue;
            }
            Piece::One(l) | Piece::Line(l) => {
                let mut inner = words_of(l, kinds);
                if let Some(first) = inner[0].first_mut() {
                    first.space = space;
                }
                words.append(&mut inner.remove(0));
                lines.append(&mut inner);
                space = false;
                continue;
            }
            Piece::Chip(c) => {
                let mut inner = words_of(&c.pieces, kinds);
                words.append(&mut inner.remove(0));
                lines.append(&mut inner);
                continue;
            }
            Piece::Strong(t) => (Kind::Strong, t),
            Piece::Text(t) | Piece::Soft(t) | Piece::Tick(t) | Piece::Day(t) | Piece::Warn(t) => {
                (Kind::Words, t)
            }
        };
        space |= said.starts_with(char::is_whitespace);
        for (n, word) in said.split_whitespace().enumerate() {
            words.push(Word {
                space: space || n > 0,
                ..Word::new(part, word)
            });
        }
        space = said.ends_with(char::is_whitespace);
        kinds.push(kind);
    }
    for line in &mut lines {
        keep_apart(kinds, line);
    }
    lines
}

/// A plate keeps its own distance from what stands beside it.
fn keep_apart(kinds: &[Kind], words: &mut [Word]) {
    let plate = |part: usize| matches!(&kinds[part], Kind::Link(l) if matches!(l.look(), Look::Does(_)));
    for i in 1..words.len() {
        let (before, part) = (words[i - 1].part, words[i].part);
        if before == part || !(plate(before) || plate(part)) {
            continue;
        }
        words[i].lead = if plate(before) && plate(part) {
            BESIDE_PLATE
        } else {
            AFTER_WORDS
        };
        words[i].space = false;
    }
}

/// What a screen reader reads for the box at this place and of this size.
pub(crate) fn over((x, y): (f32, f32), (width, height): (f32, f32), words: Words) -> Placed {
    let whole = div().relative().w(z(width)).h(z(height)).child(words);
    spot(x, y, whole)
}

impl Para {
    pub fn new(kit: &Kit, window: &Window, pieces: &[Piece], ty: Type, width: f32) -> Para {
        Para::measured(pieces, ty, width, |t, ty| kit.width(window, t, ty))
    }

    fn measured(pieces: &[Piece], ty: Type, width: f32, measure: impl Fn(&str, Type) -> f32) -> Para {
        let mut kinds = Vec::new();
        let words = words_of(pieces, &mut kinds);
        let wide = |part: usize, t: &str| {
            let of = style(ty, &kinds[part]);
            match &kinds[part] {
                Kind::Link(link) => measure(t, KitLink::words_type(kit_look(link.look()), of)),
                _ => measure(t, of),
            }
        };
        let (mut lines, mut asked) = (Vec::new(), Vec::new());
        if !words.iter().all(Vec::is_empty) {
            for line in &words {
                asked.push(lines.len());
                lines.extend(set(line, width, wide));
            }
        }
        let plate = |part: usize| matches!(&kinds[part], Kind::Link(l) if matches!(l.look(), Look::Does(_)));
        let down = opened(&lines, plate, PLATE_LINE, PLATE_LINES);
        Para {
            ty,
            kinds,
            lines,
            down,
            asked,
        }
    }

    pub fn height(&self) -> f32 {
        self.lines.len() as f32 * self.ty.line + self.down.last().copied().unwrap_or(0.0)
    }

    pub fn width(&self) -> f32 {
        let ends = self.lines.iter().filter_map(|l| l.last()).map(|r| r.x + r.w);
        ends.fold(0.0, f32::max)
    }

    /// The words for a screen reader, at `x`, `y` as in [`Para::draw`]: what stands between two links, or on
    /// a line the text asked for, is one piece.
    /// The links are read by themselves.
    pub fn read(&self, id: usize, x: f32, y: f32) -> impl Iterator<Item = AnyElement> + use<> {
        let mut pieces = vec![String::new()];
        let runs = self.lines.iter().enumerate();
        let runs = runs.flat_map(|(n, line)| line.iter().enumerate().map(move |(i, run)| (n, i, run)));
        for (n, i, run) in runs {
            if i == 0 && self.asked.contains(&n) {
                pieces.push(String::new());
            }
            if matches!(self.kinds[run.part], Kind::Link(_)) {
                pieces.push(String::new());
                continue;
            }
            let piece = pieces.last_mut().expect("there is always one");
            if !piece.is_empty() {
                piece.push(' ');
            }
            *piece += &run.text;
        }
        let (width, height) = (self.width(), self.height());
        pieces.into_iter().enumerate().map(move |(n, piece)| {
            over((x, y), (width, height), words(("para", id << 8 | n), piece)).into_any_element()
        })
    }

    /// The text with its first line at `x`, `y`: `plain` for words, `strong` for what stands out.
    pub fn draw(&self, x: f32, y: f32, plain: Rgba, strong: Rgba, on: Option<&OnAction>) -> Vec<AnyElement> {
        let mut out = Vec::new();
        let top = |i: usize| y + i as f32 * self.ty.line + self.down[i];
        let has_link = |line: &Vec<Run>| {
            line.iter()
                .any(|run| matches!(self.kinds[run.part], Kind::Link(_)))
        };
        let tops: Vec<f32> = (0..self.lines.len())
            .filter(|i| has_link(&self.lines[*i]))
            .map(top)
            .collect();
        for (i, line) in self.lines.iter().enumerate() {
            for run in line {
                let kind = &self.kinds[run.part];
                let ty = style(self.ty, kind);
                let place = div().left(z(x + run.x));
                let one = match kind {
                    Kind::Words => place.child(text(run.text.clone(), ty, plain)),
                    Kind::Strong => place.child(text(run.text.clone(), ty, strong)),
                    Kind::Link(piece) => {
                        let act = piece.act;
                        let mut link = KitLink::new(link_id(act), run.text.clone())
                            .look(kit_look(piece.look()))
                            .ty(ty)
                            .among(top(i), &tops)
                            .opens(piece.expanded);
                        if let Some(on) = on.cloned() {
                            link = link
                                .on_click(move |_, window, cx| on(&Action::Flow(Act::Link(act)), window, cx));
                        }
                        place.child(link)
                    }
                };
                out.push(one.at(top(i)).into_any_element());
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use dlpack_model::flow::Link;

    fn lines(pieces: &[Piece], width: f32) -> Vec<Vec<String>> {
        let para = Para::measured(pieces, Type::NOTE, width, |t, _| t.chars().count() as f32 * 6.0);
        let texts = |l: &Vec<Run>| l.iter().map(|r| r.text.clone()).collect();
        para.lines.iter().map(texts).collect()
    }

    #[test]
    fn a_break_begins_a_line() {
        let low = [
            Piece::text("FPS from this install"),
            Piece::Break,
            Piece::text("1% low +3%"),
        ];
        assert_eq!(lines(&low, 200.0), [["FPS from this install"], ["1% low +3%"]]);
        assert_eq!(lines(&low, 80.0).len(), 3);
    }

    #[test]
    fn a_note_goes_on_with_its_link() {
        let said = [
            Piece::text("One file was in use. "),
            Piece::link(Link::Backup, "Open backup"),
        ];
        assert_eq!(lines(&said, 900.0).len(), 1);
        // a link is never broken
        assert_eq!(lines(&said, 200.0), [["One file was in use."], ["Open backup"]]);
    }

    #[test]
    fn nothing_takes_no_room() {
        assert!(lines(&[], 100.0).is_empty());
        assert!(lines(&[Piece::text("")], 100.0).is_empty());
    }
}
