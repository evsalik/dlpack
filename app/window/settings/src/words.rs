//! The rows that are only words: the links "Fine-tune" and "Less", a small heading, a note.

use dlpack_kit::gpui::{AnyElement, ElementId, div, prelude::*};
use dlpack_kit::{Key, Link, MID, Place, Touch, Type, col, spot, text, words as read, z};
use dlpack_model::Action;
use dlpack_model::view::{RowKey, RowView};

use crate::ROW;
use crate::row::{Draw, hint, id, part};

/// A row with a link is as high as any other; its words stand where a name stands.
const LINK: (f32, f32) = (42.0, 10.0);
/// A heading, and where its words are in it.
const PART: (f32, f32) = (32.0, 12.0);
/// What is free under a note.
const ASIDE_FOOT: f32 = 9.0;

impl Draw<'_> {
    pub fn link(&mut self, row: &RowView, words: &str) -> (f32, AnyElement) {
        let (height, top) = LINK;
        let send = self.send.clone();
        let action = match row.key {
            RowKey::Less => Action::Less,
            _ => Action::Fine,
        };
        let id = id(&row.key);
        let link = Link::new(part(&row.key, "link"), words.to_string())
            .ty(Type::BODY)
            .fade(self.fade)
            .on_click(move |_, window, cx| send(action.clone(), window, cx));
        let hint = hint(&row.hint);
        let link = match &hint {
            Some(hint) => link.hint(hint.clone()),
            None => link,
        };
        let key = Key::new(&id);
        let row = div()
            .id(id)
            .relative()
            .size_full()
            .child(div().absolute().left(z(0.0)).child(link).at(top))
            .touch_with_hint(key, hint, self.cx);
        (height, row.into_any_element())
    }

    pub fn part(&mut self, words: &str) -> (f32, AnyElement) {
        let (height, top) = PART;
        let id = ElementId::Name(format!("settings-part-{words}").into());
        let drawn = text(words.to_string(), Type::NOTE, self.fade.ink(col(MID)))
            .relative()
            .child(read(id, words.to_string()));
        (height, spot(0.0, top, drawn).into_any_element())
    }

    pub fn aside(&mut self, words: &str) -> (f32, AnyElement) {
        let lines = self.kit.wrap(self.window, words, Type::NOTE, ROW);
        let colour = self.fade.ink(col(MID));
        let height = Type::NOTE.line * lines.len() as f32 + ASIDE_FOOT;
        let drawn = lines.iter().enumerate().map(|(n, line)| {
            let line = text(line.clone(), Type::NOTE, colour);
            spot(0.0, n as f32 * Type::NOTE.line, line)
        });
        let id = ElementId::Name(format!("settings-aside-{words}").into());
        let drawn = div().relative().size_full().children(drawn);
        (
            height,
            drawn.child(read(id, words.to_string())).into_any_element(),
        )
    }
}
