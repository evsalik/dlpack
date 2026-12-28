//! Names that are too long for their row. The pack's own fit; a player's own mod can be called
//! anything.

use dlpack_kit::Type;
use dlpack_kit::gpui::SharedString;

use crate::row::Draw;

impl Draw<'_> {
    /// `name`, or as much of it as fits into `room` with an ellipsis, and whether it was cut.
    pub fn fitting(&mut self, name: &str, room: f32) -> (SharedString, bool) {
        let short = cut(name, room, |words| self.kit.width(self.window, words, Type::NAME));
        match short {
            Some(short) => (short.into(), true),
            None => (name.to_string().into(), false),
        }
    }
}

/// The longest beginning of `name` that is no wider than `room` with an ellipsis behind it. None
/// if all of it fits.
pub(crate) fn cut(name: &str, room: f32, width_of: impl Fn(&str) -> f32) -> Option<String> {
    if width_of(name) <= room {
        return None;
    }
    let ends: Vec<usize> = name.char_indices().map(|(i, _)| i).collect();
    let short = |end: usize| format!("{}…", name[..end].trim_end());
    let fits = ends.partition_point(|end| width_of(&short(*end)) <= room);
    Some(short(ends[fits.saturating_sub(1)]))
}

#[cfg(test)]
mod tests {
    use super::cut;

    #[test]
    fn a_name_is_cut_only_when_it_has_to_be() {
        let width = |words: &str| words.chars().count() as f32;
        assert_eq!(cut("Ivy skin", 8.0, width), None);
        assert_eq!(cut("Ivy skin", 7.0, width).as_deref(), Some("Ivy sk…"));
        // no space before the ellipsis
        assert_eq!(cut("Ivy skin", 5.0, width).as_deref(), Some("Ivy…"));
        assert_eq!(cut("Скин Плюща", 5.0, width).as_deref(), Some("Скин…"));
        assert_eq!(cut("Ivy", 0.0, width).as_deref(), Some("…"));
    }
}
