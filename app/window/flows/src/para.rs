//! A few pieces of small text, set into lines: the words beside the big figure and the facts at the foot of a panel.

use dlpack_kit::gpui::{AnyElement, ElementId, Rgba, Window, div, prelude::*};
use dlpack_kit::{ARCHIVO_500, Kit, Link as KitLink, Type, text, z};
use dlpack_model::Action;
use dlpack_model::flow::{Act, Link, Piece};

use crate::button::OnAction;
use crate::lines::{Run, Word, set};

enum Kind {
    Words,
    Strong,
    Link(Link),
}

/// Pieces of text in one size, and where each of them stands.
pub(crate) struct Para {
    ty: Type,
    kinds: Vec<Kind>,
    lines: Vec<Vec<Run>>,
}

/// The id of a link in a panel. Another one than in the head: "Undo this install" can stand in both.
pub(crate) fn link_id(link: Link) -> ElementId {
    ("panel-link", link as usize).into()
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
                words.push(Word {
                    space,
                    ..Word::new(part, link.label.clone())
                });
                kinds.push(Kind::Link(link.act));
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
            Piece::Text(t) | Piece::Soft(t) | Piece::Tick(t) | Piece::Day(t) => (Kind::Words, t),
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
    lines
}

impl Para {
    pub fn new(kit: &Kit, window: &Window, pieces: &[Piece], ty: Type, width: f32) -> Para {
        Para::measured(pieces, ty, width, |t, ty| kit.width(window, t, ty))
    }

    fn measured(pieces: &[Piece], ty: Type, width: f32, measure: impl Fn(&str, Type) -> f32) -> Para {
        let mut kinds = Vec::new();
        let words = words_of(pieces, &mut kinds);
        let wide = |part: usize, t: &str| measure(t, style(ty, &kinds[part]));
        let lines = if words.iter().all(Vec::is_empty) {
            Vec::new()
        } else {
            words.iter().flat_map(|l| set(l, width, wide)).collect()
        };
        Para { ty, kinds, lines }
    }

    pub fn height(&self) -> f32 {
        self.lines.len() as f32 * self.ty.line
    }

    pub fn width(&self) -> f32 {
        let ends = self.lines.iter().filter_map(|l| l.last()).map(|r| r.x + r.w);
        ends.fold(0.0, f32::max)
    }

    /// The text with its first line at `x`, `y`: `plain` for words, `strong` for what stands out.
    pub fn draw(&self, x: f32, y: f32, plain: Rgba, strong: Rgba, on: Option<&OnAction>) -> Vec<AnyElement> {
        let mut out = Vec::new();
        for (i, line) in self.lines.iter().enumerate() {
            for run in line {
                let kind = &self.kinds[run.part];
                let ty = style(self.ty, kind);
                let place = div().absolute().left(z(x + run.x)).top(z(y + i as f32 * ty.line));
                let one = match kind {
                    Kind::Words => place.child(text(run.text.clone(), ty, plain)),
                    Kind::Strong => place.child(text(run.text.clone(), ty, strong)),
                    Kind::Link(act) => {
                        let mut link = KitLink::new(link_id(*act), run.text.clone()).ty(ty);
                        if let Some(on) = on.cloned() {
                            let act = *act;
                            link = link
                                .on_click(move |_, window, cx| on(&Action::Flow(Act::Link(act)), window, cx));
                        }
                        place.child(link)
                    }
                };
                out.push(one.into_any_element());
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
            Piece::link(Link::Backup, "Your old files are in the backup"),
        ];
        assert_eq!(lines(&said, 900.0).len(), 1);
        // a link is never broken
        assert_eq!(
            lines(&said, 200.0),
            [["One file was in use."], ["Your old files are in the backup"]]
        );
    }

    #[test]
    fn nothing_takes_no_room() {
        assert!(lines(&[], 100.0).is_empty());
        assert!(lines(&[Piece::text("")], 100.0).is_empty());
    }
}
