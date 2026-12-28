//! Breaking pieces of text into lines, as a browser breaks them.

use dlpack_kit::Type;

use crate::run::{Measure, Run, Sep, Style};

/// What cannot be broken: a word, a part of one behind a hyphen, or a whole link.
#[derive(Clone, Debug)]
struct Bit {
    words: String,
    style: Style,
    width: f32,
    /// The line may end before it.
    breaks: bool,
    /// A space stands before it, which goes when the line ends there.
    space: bool,
    /// Room before it that goes when the line ends there.
    gap: f32,
    /// Room before it that stays.
    margin: f32,
    /// Room that has to be free behind it on its line.
    after: f32,
    /// A line of its own begins with it.
    new_line: bool,
}

/// Collects pieces and breaks them into lines of `width`.
pub struct Flow<'a> {
    measure: &'a dyn Measure,
    width: f32,
    bits: Vec<Bit>,
    space: bool,
    gap: f32,
    margin: f32,
    may_break: bool,
    new_line: bool,
    /// Nothing breaks between two pieces while this is above 0.
    whole: usize,
}

impl<'a> Flow<'a> {
    pub fn new(measure: &'a dyn Measure, width: f32) -> Self {
        Flow {
            measure,
            width,
            bits: Vec::new(),
            space: false,
            gap: 0.0,
            margin: 0.0,
            may_break: false,
            new_line: false,
            whole: 0,
        }
    }

    /// What comes next stands on a line of its own.
    pub fn end_line(&mut self) {
        if !self.bits.is_empty() {
            self.new_line = true;
        }
        self.space = false;
        self.gap = 0.0;
        self.margin = 0.0;
    }

    /// Room before what comes next, which stays at the start of a line.
    pub fn margin(&mut self, room: f32) {
        self.margin += room;
    }

    /// Room before what comes next, where the line may end: then the room goes.
    pub fn gap(&mut self, room: f32) {
        if !self.bits.is_empty() && !self.new_line {
            self.gap += room;
            self.may_break = true;
        }
    }

    /// Room that has to be free behind the last piece.
    pub fn after(&mut self, room: f32) {
        if let Some(bit) = self.bits.last_mut() {
            bit.after = room;
        }
    }

    /// What `put` adds is never broken, except where the line may end before all of it.
    pub fn whole(&mut self, put: impl FnOnce(&mut Self)) {
        let first = self.bits.len();
        let may_break = self.space || self.may_break;
        self.whole += 1;
        put(self);
        self.whole -= 1;
        if let Some(bit) = self.bits.get_mut(first) {
            bit.breaks = may_break;
        }
    }

    /// Words with the spaces around them.
    pub fn words(&mut self, words: &str, style: Style) {
        let mut rest = words;
        while !rest.is_empty() {
            let word = rest.trim_start();
            self.space |= word.len() < rest.len();
            let end = word.find(char::is_whitespace).unwrap_or(word.len());
            for (i, part) in parts(&word[..end]).enumerate() {
                self.may_break |= i > 0;
                self.piece(part, style, 0.0);
            }
            rest = &word[end..];
        }
    }

    /// One thing that is never broken, at least `min_width` wide.
    pub fn piece(&mut self, words: &str, style: Style, min_width: f32) {
        if words.is_empty() {
            return;
        }
        self.bits.push(Bit {
            words: words.to_string(),
            style,
            width: self.measure.width(words, style.ty).max(min_width) + style.extra,
            breaks: (self.space || self.may_break) && self.whole == 0,
            space: std::mem::take(&mut self.space),
            gap: std::mem::take(&mut self.gap),
            margin: std::mem::take(&mut self.margin),
            after: 0.0,
            new_line: std::mem::take(&mut self.new_line),
        });
        self.may_break = false;
    }

    /// How wide everything is on one line.
    pub fn one_line(&self) -> f32 {
        let mut pen = Pen::default();
        for (i, b) in self.bits.iter().enumerate() {
            pen.put(self.measure, b, if i == 0 { 0.0 } else { self.before(b) });
        }
        pen.x
    }

    fn space(&self, ty: Type) -> f32 {
        self.measure.width("a a", ty) - 2.0 * self.measure.width("a", ty)
    }

    fn before(&self, b: &Bit) -> f32 {
        b.gap + b.margin + if b.space { self.space(b.style.ty) } else { 0.0 }
    }

    /// The lines as runs of words that look alike, the first line at `top`, each `line` high and starting at
    /// `left`. Returns how many lines there are.
    pub fn lay(&self, left: f32, top: f32, line: Type, out: &mut Vec<Run>) -> usize {
        let mut lay = Lay {
            left,
            top,
            line,
            n: 0,
            pen: Pen::default(),
            sep: Sep::None,
            out,
            measure: self.measure,
        };
        let mut i = 0;
        while i < self.bits.len() {
            // the piece and all that hangs on it
            let mut end = i + 1;
            while end < self.bits.len() && !self.bits[end].breaks && !self.bits[end].new_line {
                end += 1;
            }
            let chunk = &self.bits[i..end];
            let mut ahead = lay.pen.clone();
            for bit in chunk {
                ahead.put(self.measure, bit, self.before(bit));
            }
            let reach = ahead.x + chunk[end - i - 1].after;
            if chunk[0].new_line {
                lay.next_line(Sep::Line);
            } else if !lay.pen.empty() && reach > self.width + 0.01 {
                lay.next_line(if chunk[0].space { Sep::Space } else { Sep::None });
            }
            for bit in chunk {
                let before = if lay.pen.empty() {
                    bit.margin
                } else {
                    self.before(bit)
                };
                let mut ahead = lay.pen.clone();
                ahead.put(self.measure, bit, before);
                if ahead.x <= self.width + 0.01 || bit.style.link.is_some() {
                    lay.put(bit, before);
                } else {
                    self.cut(bit, before, &mut lay);
                }
            }
            i = end;
        }
        if self.bits.is_empty() { 0 } else { lay.n + 1 }
    }

    /// A word that is wider than a line: as many letters on each line as fit.
    fn cut(&self, bit: &Bit, before: f32, lay: &mut Lay) {
        let mut before = before;
        let mut rest = bit.words.as_str();
        while !rest.is_empty() {
            let free = self.width - lay.pen.x - before;
            let fits = |end: usize| self.measure.width(&rest[..end], bit.style.ty) <= free + 0.01;
            let mut end = 0;
            for (at, c) in rest.char_indices() {
                let to = at + c.len_utf8();
                if !fits(to) && !(at == 0 && lay.pen.empty()) {
                    break;
                }
                end = to;
            }
            if end > 0 {
                let words = &rest[..end];
                let part = Bit {
                    words: words.to_string(),
                    width: self.measure.width(words, bit.style.ty),
                    ..bit.clone()
                };
                lay.put(&part, before);
                rest = &rest[end..];
            }
            if !rest.is_empty() {
                lay.next_line(Sep::None);
            }
            before = 0.0;
        }
    }
}

/// Moves the lines of one block apart where a plate is in one of them: 6 px between words and a plate, 8 between
/// two plates. `runs` are the block's, laid out from `top` with lines `line` high. Returns how much higher it got.
pub fn open_lines(runs: &mut [Run], top: f32, line: f32) -> f32 {
    let row = |y: f32| ((y - top) / line).round().max(0.0) as usize;
    let lines = runs.iter().map(|r| row(r.y) + 1).max().unwrap_or(0);
    let mut plates = vec![false; lines];
    for r in runs.iter().filter(|r| r.style.plate) {
        plates[row(r.y)] = true;
    }
    let mut room = vec![0.0; lines];
    for n in 1..lines {
        room[n] = room[n - 1]
            + match (plates[n - 1], plates[n]) {
                (true, true) => 8.0,
                (true, false) | (false, true) => 6.0,
                (false, false) => 0.0,
            };
    }
    for r in runs {
        r.y += room[row(r.y)];
    }
    room.last().copied().unwrap_or(0.0)
}

/// A word at the places where a line may end inside it: behind a hyphen.
fn parts(word: &str) -> impl Iterator<Item = &str> {
    let mut from = 0;
    let mut cuts: Vec<usize> = Vec::new();
    for (at, _) in word.match_indices('-') {
        if at > 0 && at + 1 < word.len() {
            cuts.push(at + 1);
        }
    }
    cuts.push(word.len());
    cuts.into_iter().map(move |to| {
        let part = &word[from..to];
        from = to;
        part
    })
}

/// How far a line is written.
#[derive(Clone, Default)]
struct Pen {
    x: f32,
    /// The last words that look alike, and where they begin. They are measured as one text: letters stand closer
    /// to some spaces than a word and a space measured apart would say.
    run: Option<(f32, String, Style)>,
}

impl Pen {
    fn empty(&self) -> bool {
        self.run.is_none()
    }

    /// Writes a piece behind the others. True if it goes on with the words before it.
    fn put(&mut self, measure: &dyn Measure, bit: &Bit, before: f32) -> bool {
        let plain = bit.gap == 0.0 && bit.margin == 0.0 && bit.style.link.is_none();
        if let Some((from, words, style)) = &mut self.run
            && plain
            && *style == bit.style
        {
            if bit.space {
                words.push(' ');
            }
            words.push_str(&bit.words);
            self.x = *from + measure.width(words, style.ty);
            return true;
        }
        self.x += before;
        self.run = Some((self.x, bit.words.clone(), bit.style));
        self.x += bit.width;
        false
    }
}

struct Lay<'a> {
    left: f32,
    top: f32,
    line: Type,
    n: usize,
    pen: Pen,
    sep: Sep,
    out: &'a mut Vec<Run>,
    measure: &'a dyn Measure,
}

impl Lay<'_> {
    fn next_line(&mut self, sep: Sep) {
        self.n += 1;
        self.pen = Pen::default();
        self.sep = sep;
    }

    fn put(&mut self, bit: &Bit, before: f32) {
        let first = self.pen.empty();
        let goes_on = self.pen.put(self.measure, bit, before);
        let Some((from, words, style)) = &self.pen.run else {
            return;
        };
        if goes_on && let Some(run) = self.out.last_mut() {
            run.words.clone_from(words);
            run.width = self.pen.x - from;
            return;
        }
        let sep = if !first {
            let apart = bit.space || before > 0.0;
            if apart { Sep::Space } else { Sep::None }
        } else if self.n == 0 {
            Sep::Line
        } else {
            self.sep
        };
        self.out.push(Run {
            x: self.left + from,
            y: self.top + self.n as f32 * self.line.line + self.line.baseline() - style.ty.baseline(),
            width: bit.width,
            words: words.clone(),
            style: *style,
            sep,
            block: 0,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::run::Ink;

    /// Every character 6 px wide.
    struct Six;
    impl Measure for Six {
        fn width(&self, words: &str, _: Type) -> f32 {
            words.chars().count() as f32 * 6.0
        }
    }

    const STYLE: Style = Style {
        ty: Type::NOTE,
        ink: Ink::Ink,
        link: None,
        extra: 0.0,
        plate: false,
        selectable: true,
    };

    fn lines(width: f32, put: impl FnOnce(&mut Flow)) -> Vec<String> {
        let mut flow = Flow::new(&Six, width);
        put(&mut flow);
        let mut runs = Vec::new();
        let n = flow.lay(0.0, 0.0, Type::NOTE, &mut runs);
        let mut out = vec![String::new(); n];
        for r in runs {
            let line = &mut out[(r.y / Type::NOTE.line).round() as usize];
            if !line.is_empty() {
                line.push('|');
            }
            line.push_str(&r.words);
        }
        out
    }

    #[test]
    fn words_go_to_the_next_line_and_break_behind_hyphens() {
        let said = lines(60.0, |f| f.words("one two three four", STYLE));
        assert_eq!(said, ["one two", "three four"]);
        // as Chrome does: 6.7.0- | beta.3, but never before a minus or behind the last hyphen
        assert_eq!(
            lines(40.0, |f| f.words("6.7.0-beta.3 -5 a-", STYLE)),
            ["6.7.0-", "beta.3", "-5 a-"]
        );
    }

    #[test]
    fn a_piece_that_belongs_together_moves_as_one() {
        let said = lines(96.0, |f| {
            f.words("pack ", STYLE);
            f.whole(|f| f.words("6.5.0-beta.10", STYLE));
            f.words(", so", STYLE);
        });
        assert_eq!(said, ["pack", "6.5.0-beta.10,", "so"]);
    }

    #[test]
    fn a_word_wider_than_the_line_is_cut() {
        assert_eq!(
            lines(30.0, |f| f.words("a incomprehensible", STYLE)),
            ["a", "incom", "prehe", "nsibl", "e"]
        );
    }

    #[test]
    fn room_between_two_things_goes_at_the_end_of_a_line() {
        let mut other = STYLE;
        other.ink = Ink::Mid;
        let put = |f: &mut Flow| {
            f.piece("abc", STYLE, 0.0);
            f.after(18.0);
            f.gap(20.0);
            f.piece("def", other, 0.0);
            f.after(18.0);
        };
        assert_eq!(lines(80.0, put), ["abc|def"]);
        // 18 + 20 + 18 px fit, but not with the 18 px behind the second one
        assert_eq!(lines(70.0, put), ["abc", "def"]);
    }

    /// A space takes 5 px beside a word, but 6 by itself, as with kerning.
    struct Close;
    impl Measure for Close {
        fn width(&self, words: &str, ty: Type) -> f32 {
            let inner = words.trim().matches(' ').count() as f32;
            Six.width(words, ty) - if words == "a a" { 0.0 } else { inner }
        }
    }

    #[test]
    fn a_line_is_measured_as_one_text() {
        let mut flow = Flow::new(&Close, 45.0);
        flow.words("ab cd ef", STYLE);
        let mut runs = Vec::new();
        assert_eq!(flow.lay(0.0, 0.0, Type::NOTE, &mut runs), 2);
        assert_eq!(flow.one_line(), 46.0);
        flow.width = 46.0;
        runs.clear();
        assert_eq!(flow.lay(0.0, 0.0, Type::NOTE, &mut runs), 1);
        assert_eq!((runs[0].words.as_str(), runs[0].width), ("ab cd ef", 46.0));
    }

    #[test]
    fn nothing_makes_no_line() {
        assert_eq!(lines(60.0, |f| f.words(" ", STYLE)), [""; 0]);
    }
}
