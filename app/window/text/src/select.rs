//! Which words are marked, and what is copied of them. No window is needed for it.

use crate::run::{Measure, Run, Sep};

/// A place between two letters: which stretch of words, and the byte in it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Place {
    pub run: usize,
    pub byte: usize,
}

/// A stretch of words where it stands now.
#[derive(Clone, Debug, PartialEq)]
pub struct Seen {
    /// Its place in the panel, with the list of versions scrolled as it is.
    pub run: Run,
    /// The part of its height that can be pointed at, from top to bottom.
    pub from: f32,
    pub to: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum By {
    Letters,
    Words,
    /// Everything up to the next line that begins on its own.
    Sayings,
}

/// The marked words.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Selection {
    by: By,
    /// What the press marked: nothing yet, a word or a saying. It stays marked while the pointer goes on.
    first: (Place, Place),
    last: (Place, Place),
}

impl Selection {
    /// The pointer went down here for the nth time in a row.
    pub fn press(seen: &[Seen], at: Place, clicks: usize) -> Selection {
        let by = match clicks {
            0 | 1 => By::Letters,
            2 => By::Words,
            _ => By::Sayings,
        };
        let first = around(seen, at, by);
        Selection {
            by,
            first,
            last: first,
        }
    }

    pub fn all(seen: &[Seen]) -> Option<Selection> {
        let may = |s: &Seen| s.run.style.selectable;
        let (a, b) = (seen.iter().position(may)?, seen.iter().rposition(may)?);
        let start = Place { run: a, byte: 0 };
        let end = Place {
            run: b,
            byte: seen[b].run.words.len(),
        };
        Some(Selection {
            by: By::Letters,
            first: (start, start),
            last: (end, end),
        })
    }

    /// The pointer is here now and still held.
    pub fn drag(&mut self, seen: &[Seen], to: Place) {
        self.last = around(seen, to, self.by);
    }

    pub fn range(&self) -> (Place, Place) {
        (self.first.0.min(self.last.0), self.first.1.max(self.last.1))
    }

    pub fn is_empty(&self) -> bool {
        let (from, to) = self.range();
        from == to
    }

    /// The bytes that are marked of the nth stretch of words.
    pub fn marks(&self, nth: usize, run: &Run) -> Option<(usize, usize)> {
        let (from, to) = self.range();
        if !run.style.selectable || nth < from.run || nth > to.run {
            return None;
        }
        let a = if nth == from.run { from.byte } else { 0 };
        let b = if nth == to.run { to.byte } else { run.words.len() };
        (a < b).then_some((a, b))
    }

    /// The marked words as text.
    pub fn copy(&self, seen: &[Seen]) -> String {
        let mut out = String::new();
        // a stretch that is left out, such as a label, may have begun the line
        let mut sep = Sep::None;
        for (n, s) in seen.iter().enumerate() {
            sep = match (sep, s.run.sep) {
                (Sep::Line, _) | (_, Sep::Line) => Sep::Line,
                (Sep::Space, _) | (_, Sep::Space) => Sep::Space,
                _ => Sep::None,
            };
            let Some((a, b)) = self.marks(n, &s.run) else {
                continue;
            };
            if !out.is_empty() {
                out.push_str(match sep {
                    Sep::None => "",
                    Sep::Space => " ",
                    Sep::Line => NEW_LINE,
                });
            }
            out.push_str(&s.run.words[a..b]);
            sep = Sep::None;
        }
        out
    }
}

const NEW_LINE: &str = if cfg!(windows) { "\r\n" } else { "\n" };

fn around(seen: &[Seen], at: Place, by: By) -> (Place, Place) {
    let words = &seen[at.run].run.words;
    match by {
        By::Letters => (at, at),
        By::Words => {
            let (from, to) = word_at(words, at.byte);
            (Place { byte: from, ..at }, Place { byte: to, ..at })
        }
        By::Sayings => {
            let goes_on = |n: usize| seen[n].run.style.selectable && seen[n].run.sep != Sep::Line;
            let (mut a, mut b) = (at.run, at.run);
            while a > 0 && goes_on(a) && seen[a - 1].run.style.selectable {
                a -= 1;
            }
            while b + 1 < seen.len() && goes_on(b + 1) {
                b += 1;
            }
            let end = seen[b].run.words.len();
            (Place { run: a, byte: 0 }, Place { run: b, byte: end })
        }
    }
}

/// The word, the space or the sign at this byte.
fn word_at(words: &str, byte: usize) -> (usize, usize) {
    let kind = |c: char| match c {
        c if c.is_alphanumeric() || c == '_' || c == '\'' => 0,
        c if c.is_whitespace() => 1,
        _ => 2,
    };
    let Some(here) = words[byte..].chars().next().or_else(|| words.chars().next_back()) else {
        return (byte, byte);
    };
    // right behind a word the word is meant, not the space
    let here = match words[..byte].chars().next_back() {
        Some(before) if here.is_whitespace() => before,
        _ => here,
    };
    let is = |c: char| kind(c) == kind(here);
    let from = words[..byte].trim_end_matches(is).len();
    let to = words.len() - words[byte..].trim_start_matches(is).len();
    (from, to)
}

/// The place nearest to the pointer. `on_words`: only where words that can be marked are under it.
pub fn place_at(seen: &[Seen], measure: &dyn Measure, x: f32, y: f32, on_words: bool) -> Option<Place> {
    let far = |v: f32, from: f32, to: f32| (from - v).max(v - to).max(0.0);
    let mut best: Option<(f32, f32, usize)> = None;
    for (n, s) in seen.iter().enumerate() {
        if !s.run.style.selectable || s.to <= s.from {
            continue;
        }
        let down = far(y, s.from, s.to);
        let across = far(x, s.run.x, s.run.x + s.run.width);
        if best.is_none_or(|(d, a, _)| (down, across) < (d, a)) {
            best = Some((down, across, n));
        }
    }
    let (down, across, run) = best?;
    if on_words && (down > 0.0 || across > 2.0) {
        return None;
    }
    let r = &seen[run].run;
    let mut nearest = (f32::MAX, 0);
    let ends = r.words.char_indices().map(|(at, _)| at).chain([r.words.len()]);
    for byte in ends {
        let off = (r.x + measure.width(&r.words[..byte], r.style.ty) - x).abs();
        if off < nearest.0 {
            nearest = (off, byte);
        }
    }
    Some(Place { run, byte: nearest.1 })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::run::{Ink, Style};
    use dlpack_kit::Type;

    /// Every character 6 px wide.
    struct Six;
    impl Measure for Six {
        fn width(&self, words: &str, _: Type) -> f32 {
            words.chars().count() as f32 * 6.0
        }
    }

    fn seen(words: &str, x: f32, y: f32, sep: Sep, selectable: bool) -> Seen {
        let style = Style {
            ty: Type::NOTE,
            ink: Ink::Ink,
            link: None,
            extra: 0.0,
            plate: false,
            selectable,
        };
        let run = Run {
            x,
            y,
            width: words.chars().count() as f32 * 6.0,
            words: words.to_string(),
            style,
            sep,
            block: 0,
        };
        Seen {
            run,
            from: y,
            to: y + 18.0,
        }
    }

    /// Two rows: "Off" with "HUD++, the gun" and, broken, "sounds"; "Path" with "A:\x".
    fn rows() -> Vec<Seen> {
        vec![
            seen("Off", 0.0, 0.0, Sep::Line, false),
            seen("HUD++, the gun", 120.0, 0.0, Sep::Line, true),
            seen("sounds", 120.0, 18.0, Sep::Space, true),
            seen("Path", 0.0, 36.0, Sep::Line, false),
            seen("A:\\x", 120.0, 36.0, Sep::Line, true),
        ]
    }

    #[test]
    fn a_press_finds_the_nearest_letter() {
        let rows = rows();
        let at = |x, y, on| place_at(&rows, &Six, x, y, on).map(|p| (p.run, p.byte));
        assert_eq!(at(120.0 + 6.0 * 3.0 + 2.0, 5.0, true), Some((1, 3)));
        // labels cannot be marked, but a pointer that is held may go anywhere
        assert_eq!(at(5.0, 5.0, true), None);
        assert_eq!(at(5.0, 5.0, false), Some((1, 0)));
        assert_eq!(at(500.0, 500.0, false), Some((4, 4)));
    }

    #[test]
    fn copied_lines_are_whole_again() {
        let rows = rows();
        let mut s = Selection::press(&rows, Place { run: 1, byte: 7 }, 1);
        assert!(s.is_empty());
        s.drag(&rows, Place { run: 2, byte: 6 });
        assert_eq!(s.copy(&rows), "the gun sounds");
        s.drag(&rows, Place { run: 4, byte: 2 });
        assert_eq!(s.copy(&rows), format!("the gun sounds{NEW_LINE}A:"));
        s.drag(&rows, Place { run: 1, byte: 0 });
        assert_eq!(s.copy(&rows), "HUD++, ");
        let all = Selection::all(&rows).expect("words");
        assert_eq!(all.copy(&rows), format!("HUD++, the gun sounds{NEW_LINE}A:\\x"));
    }

    #[test]
    fn two_presses_mark_a_word_and_three_a_saying() {
        let rows = rows();
        let word = Selection::press(&rows, Place { run: 1, byte: 8 }, 2);
        assert_eq!(word.copy(&rows), "the");
        let behind = Selection::press(&rows, Place { run: 1, byte: 10 }, 2);
        assert_eq!(behind.copy(&rows), "the");
        let end = Selection::press(&rows, Place { run: 1, byte: 14 }, 2);
        assert_eq!(end.copy(&rows), "gun");
        let mut back = word;
        back.drag(&rows, Place { run: 1, byte: 1 });
        assert_eq!(back.copy(&rows), "HUD++, the");
        let saying = Selection::press(&rows, Place { run: 2, byte: 1 }, 3);
        assert_eq!(saying.copy(&rows), "HUD++, the gun sounds");
    }
}
