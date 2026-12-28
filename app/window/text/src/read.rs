//! The blocks as a screen reader reads them: what belongs together is one piece, however many lines and colours
//! it is drawn in.

use dlpack_kit::gpui::{Div, div, prelude::*};
use dlpack_kit::{words, z};

use crate::run::{Ink, Run, Sep};

/// Things of a list on one line stand 18 px apart, a value 8 px from its name and words 4 px from each other.
const LIST_GAP: f32 = 12.0;

/// Words that are read in one go, and their box. Links are not among them: they are read as what they are.
#[derive(Debug, PartialEq)]
pub(crate) struct Read {
    /// The number of its first run: there it is read.
    pub first: usize,
    words: String,
    left: f32,
    top: f32,
    right: f32,
    bottom: f32,
}

/// Whether the next thing of a list begins here: "Lighting Brighter   Snow On the ground". On the screen the gap
/// says so, or at the end of a line that a name in grey follows a value in white.
fn next_in_list(before: &Run, run: &Run) -> bool {
    if run.y == before.y {
        run.x - before.x - before.width > LIST_GAP
    } else {
        before.style.ink == Ink::Ink && run.style.ink == Ink::Mid
    }
}

/// What is read of these runs. A new line of the text itself begins a new piece, as a link does.
pub(crate) fn read(runs: &[Run]) -> Vec<Read> {
    let mut all: Vec<Read> = Vec::new();
    // whether the run before belongs to the last piece
    let mut goes_on = false;
    for (n, run) in runs.iter().enumerate() {
        if run.style.link.is_some() {
            goes_on = false;
            continue;
        }
        let (right, bottom) = (run.x + run.width, run.y + run.style.ty.line);
        match all.last_mut() {
            Some(last) if goes_on && run.sep != Sep::Line && runs[last.first].block == run.block => {
                last.words.push_str(match run.sep {
                    Sep::Space if next_in_list(&runs[n - 1], run) => ", ",
                    Sep::Space => " ",
                    _ => "",
                });
                last.words += &run.words;
                (last.left, last.top) = (last.left.min(run.x), last.top.min(run.y));
                (last.right, last.bottom) = (last.right.max(right), last.bottom.max(bottom));
            }
            _ => all.push(Read {
                first: n,
                words: run.words.clone(),
                left: run.x,
                top: run.y,
                right,
                bottom,
            }),
        }
        goes_on = true;
    }
    all
}

impl Read {
    /// For the screen reader only: nothing is drawn. `name` keeps it apart from other texts of the panel.
    pub fn place(self, name: &'static str, right: f32, down: f32) -> Div {
        div()
            .absolute()
            .left(z(self.left + right))
            .top(z(self.top + down))
            .w(z(self.right - self.left))
            .h(z(self.bottom - self.top))
            .child(words((name, self.first), self.words.trim().to_string()))
    }
}

#[cfg(test)]
mod tests {
    use dlpack_kit::Type;

    use super::*;
    use crate::run::{Ink, Style};

    fn run(words: &str, (x, y): (f32, f32), sep: Sep, link: Option<usize>) -> Run {
        let style = Style {
            ty: Type::NOTE,
            ink: Ink::Mid,
            link,
            extra: 0.0,
            plate: false,
            selectable: false,
        };
        let (words, width) = (words.to_string(), 50.0);
        let block = 0;
        Run {
            x,
            y,
            width,
            words,
            style,
            sep,
            block,
        }
    }

    #[test]
    fn a_sentence_is_one_piece_and_a_link_is_none() {
        let runs = [
            run("Shadows", (0.0, 0.0), Sep::None, None),
            run("from low", (54.0, 0.0), Sep::Space, None),
            run("to high", (0.0, 18.0), Sep::Space, None),
            run("Undo", (60.0, 18.0), Sep::Space, Some(0)),
            run("after it", (0.0, 36.0), Sep::Space, None),
            run("Water", (0.0, 54.0), Sep::Line, None),
        ];
        let all = read(&runs);
        let said: Vec<_> = all.iter().map(|r| (r.first, r.words.as_str())).collect();
        assert_eq!(
            said,
            [(0, "Shadows from low to high"), (4, "after it"), (5, "Water")]
        );
        assert_eq!((all[0].left, all[0].right, all[0].bottom), (0.0, 104.0, 36.0));
    }

    #[test]
    fn a_list_is_read_with_pauses() {
        let ink = |mut run: Run| {
            run.style.ink = Ink::Ink;
            run
        };
        let runs = [
            run("Lighting", (0.0, 0.0), Sep::None, None),
            ink(run("Brighter", (54.0, 0.0), Sep::Space, None)),
            run("Snow", (120.0, 0.0), Sep::Space, None),
            ink(run("On the", (174.0, 0.0), Sep::Space, None)),
            ink(run("ground", (0.0, 18.0), Sep::Space, None)),
            run("Hideout fix", (0.0, 36.0), Sep::Space, None),
        ];
        assert_eq!(
            read(&runs)[0].words,
            "Lighting Brighter, Snow On the ground, Hideout fix"
        );
    }
}
