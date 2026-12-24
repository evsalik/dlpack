//! What typing does to one line of text: the text, where the caret is, what is selected, and
//! what an input method has not settled yet. Nothing here knows of windows.
//!
//! Positions are bytes and always between two characters. The boxes of this window hold numbers,
//! so a character is a `char` here; an accent that comes as a second one is stepped over alone.

use std::ops::Range;

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Edit {
    text: String,
    /// Where the selection began.
    anchor: usize,
    /// Where the caret is.
    caret: usize,
    /// What an input method is still composing.
    marked: Option<Range<usize>>,
}

impl Edit {
    /// `text` with all of it selected.
    pub fn new(text: &str) -> Self {
        Self {
            text: text.to_string(),
            anchor: 0,
            caret: text.len(),
            marked: None,
        }
    }
    pub fn text(&self) -> &str {
        &self.text
    }
    pub fn caret(&self) -> usize {
        self.caret
    }
    pub fn selected(&self) -> Range<usize> {
        self.anchor.min(self.caret)..self.anchor.max(self.caret)
    }
    pub fn selected_text(&self) -> &str {
        &self.text[self.selected()]
    }
    pub fn marked(&self) -> Option<Range<usize>> {
        self.marked.clone()
    }
    pub fn reversed(&self) -> bool {
        self.caret < self.anchor
    }

    fn before(&self, at: usize) -> usize {
        self.text[..at].char_indices().next_back().map_or(0, |(i, _)| i)
    }
    fn after(&self, at: usize) -> usize {
        self.text[at..].chars().next().map_or(at, |c| at + c.len_utf8())
    }
    /// The nearest place between two characters at or before `at`.
    fn between(&self, at: usize) -> usize {
        self.text.floor_char_boundary(at)
    }

    /// The caret goes to `at`; with `select` the selection reaches there.
    pub fn go(&mut self, at: usize, select: bool) {
        self.caret = self.between(at);
        if !select {
            self.anchor = self.caret;
        }
    }
    pub fn select(&mut self, range: Range<usize>) {
        self.anchor = self.between(range.start);
        self.caret = self.between(range.end);
    }
    pub fn select_all(&mut self) {
        self.select(0..self.text.len());
    }
    pub fn left(&mut self, select: bool) {
        let range = self.selected();
        let to = if select || range.is_empty() {
            self.before(self.caret)
        } else {
            range.start
        };
        self.go(to, select);
    }
    pub fn right(&mut self, select: bool) {
        let range = self.selected();
        let to = if select || range.is_empty() {
            self.after(self.caret)
        } else {
            range.end
        };
        self.go(to, select);
    }

    /// `new` in the place of `range`, else of what is being composed, else of the selection. The
    /// caret stands behind it. Says whether the text is another one now.
    pub fn put(&mut self, range: Option<Range<usize>>, new: &str) -> bool {
        let range = range.or(self.marked.take()).unwrap_or_else(|| self.selected());
        let range = self.between(range.start)..self.between(range.end);
        let new: String = new.chars().filter(|c| !c.is_control()).collect();
        let changed = self.text[range.clone()] != new;
        self.text.replace_range(range.clone(), &new);
        self.marked = None;
        self.go(range.start + new.len(), false);
        changed
    }
    /// The same for text an input method is still composing: it stays marked, and the input
    /// method says what is selected in it.
    pub fn compose(
        &mut self,
        range: Option<Range<usize>>,
        new: &str,
        selected: Option<Range<usize>>,
    ) -> bool {
        let changed = self.put(range, new);
        let end = self.caret;
        // without control characters it can be shorter than `new`
        let start = end
            - new
                .chars()
                .filter(|c| !c.is_control())
                .map(char::len_utf8)
                .sum::<usize>();
        self.marked = (start < end).then_some(start..end);
        if let Some(inner) = selected {
            let put = &self.text[start..end];
            let (from, to) = (
                start + from_utf16(put, inner.start),
                start + from_utf16(put, inner.end),
            );
            self.select(from..to);
        }
        changed
    }
    pub fn settle(&mut self) {
        self.marked = None;
    }
    pub fn backspace(&mut self) -> bool {
        if self.selected().is_empty() {
            self.anchor = self.before(self.caret);
        }
        self.put(Some(self.selected()), "")
    }
    pub fn delete(&mut self) -> bool {
        if self.selected().is_empty() {
            self.anchor = self.after(self.caret);
        }
        self.put(Some(self.selected()), "")
    }

    /// Windows counts text in UTF-16.
    pub fn in_utf16(&self, range: &Range<usize>) -> Range<usize> {
        let count = |at: usize| self.text[..self.between(at)].encode_utf16().count();
        count(range.start)..count(range.end)
    }
    pub fn in_bytes(&self, range: &Range<usize>) -> Range<usize> {
        from_utf16(&self.text, range.start)..from_utf16(&self.text, range.end)
    }
}

/// The byte where the `at`th UTF-16 unit of `text` begins; its end when there are fewer.
fn from_utf16(text: &str, at: usize) -> usize {
    let mut units = 0;
    for (i, c) in text.char_indices() {
        if units >= at {
            return i;
        }
        units += c.len_utf16();
    }
    text.len()
}

/// How far a line `line` wide is moved left in a box `room` wide so that the caret at `caret`
/// can be seen, when it was moved by `was` before. A line that fits stands in the middle: then
/// the answer is negative.
pub(crate) fn scrolled(line: f32, room: f32, caret: f32, was: f32) -> f32 {
    if line <= room {
        return (line - room) / 2.0;
    }
    let least = (caret - room).max(0.0);
    was.clamp(least, caret.min(line - room).max(least))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn typing_replaces_what_is_selected() {
        let mut e = Edit::new("1920");
        assert_eq!(e.selected_text(), "1920");
        assert!(e.put(None, "2"));
        assert!(e.put(None, "560"));
        assert_eq!((e.text(), e.caret()), ("2560", 4));
        // the same text once more changes nothing
        e.select_all();
        assert!(!e.put(None, "2560"));
        // a line break of a pasted text is left out
        e.select_all();
        e.put(None, "14\r\n40\t");
        assert_eq!(e.text(), "1440");
    }

    #[test]
    fn keys_move_select_and_erase() {
        let mut e = Edit::new("1.85");
        e.left(false);
        assert_eq!(e.caret(), 0, "from a selection to its near end");
        e.right(false);
        e.right(true);
        e.right(true);
        assert_eq!(e.selected_text(), ".8");
        e.left(true);
        assert_eq!(e.selected_text(), ".");
        assert!(e.backspace());
        assert_eq!(e.text(), "185");
        assert!(e.delete());
        assert_eq!(e.text(), "15");
        e.go(0, false);
        assert!(!e.backspace(), "nothing before the caret");
        e.go(99, false);
        assert!(!e.delete(), "nothing behind it");
        e.go(1, false);
        e.go(0, true);
        assert!(e.reversed());
        assert_eq!(e.selected(), 0..1);
    }

    #[test]
    fn an_input_method_composes_and_settles() {
        let mut e = Edit::new("ab");
        e.go(1, false);
        // it sends the whole of what it has at every step
        e.compose(None, "に", Some(1..1));
        e.compose(None, "にほ", Some(0..1));
        assert_eq!(e.text(), "aにほb");
        assert_eq!(e.marked(), Some(1..7));
        assert_eq!(e.selected_text(), "に");
        assert!(e.put(None, "日本"));
        assert_eq!((e.text(), e.marked()), ("a日本b", None));
        assert_eq!(e.caret(), 7);
        // and can take it all back
        e.compose(None, "x", None);
        e.compose(None, "", None);
        assert_eq!((e.text(), e.marked()), ("a日本b", None));
    }

    #[test]
    fn windows_counts_in_utf16() {
        let e = Edit::new("a日😀b");
        assert_eq!(e.in_utf16(&(1..8)), 1..4);
        assert_eq!(e.in_bytes(&(1..4)), 1..8);
        assert_eq!(e.in_bytes(&(4..99)), 8..9);
        // half of a pair, and a place inside a character, do not break it
        assert_eq!(e.in_bytes(&(3..3)), 8..8);
        assert_eq!(e.in_utf16(&(2..2)), 1..1);
    }

    #[test]
    fn a_long_text_follows_its_caret() {
        assert_eq!(scrolled(30.0, 50.0, 30.0, 0.0), -10.0);
        assert_eq!(scrolled(80.0, 50.0, 80.0, 0.0), 30.0);
        // moving back inside what is seen moves nothing
        assert_eq!(scrolled(80.0, 50.0, 40.0, 30.0), 30.0);
        assert_eq!(scrolled(80.0, 50.0, 10.0, 30.0), 10.0);
        assert_eq!(scrolled(80.0, 50.0, 0.0, 10.0), 0.0);
    }
}
