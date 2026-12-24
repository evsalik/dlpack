//! The eye behind the name of a row.

use dlpack_kit::gpui::{AnyElement, ElementId, div, prelude::*};
use dlpack_kit::{Eye, Fade, Key, z};
use dlpack_model::Action;
use dlpack_model::view::{RowKey, RowView};

use crate::row::{Draw, part};

/// Between two things behind a name.
const GAP: f32 = 4.0;

/// Whether an eye is there is remembered beside its id.
const THERE: u64 = 0x5e02;

fn eye_id(key: &RowKey) -> ElementId {
    part(key, "eye")
}

impl Draw<'_> {
    /// What stands right behind the name of a row: its eye, then `other`.
    pub fn behind_name(
        &mut self,
        row: &RowView,
        other: Option<(AnyElement, f32)>,
    ) -> Option<(AnyElement, f32)> {
        let Some(eye) = self.eye(row) else { return other };
        let at = |left: f32| div().absolute().left(z(left)).top(z(0.0));
        let both = div().relative().h(z(32.0));
        let (width, both) = match other {
            Some((other, wide)) => {
                let left = Eye::WIDTH + GAP;
                (
                    left + wide,
                    both.child(at(left).w(z(wide)).h(z(32.0)).child(other)),
                )
            }
            None => (Eye::WIDTH, both),
        };
        let both = both.w(z(width)).child(at(0.0).child(eye));
        Some((both.into_any_element(), width))
    }

    fn eye(&mut self, row: &RowView) -> Option<Eye> {
        let id = eye_id(&row.key);
        // asked for without an eye too: one that comes while its row is there fades in
        let there = if row.eye.is_some() { 1.0 } else { 0.0 };
        let there = self.kit.fade(Key::new(&id).part(THERE), there);
        let open = row.eye.filter(|_| !row.half)?;
        let (send, key) = (self.send.clone(), row.key.clone());
        let fade = Fade {
            share: self.fade.share * there,
            ..self.fade
        };
        let eye = Eye::new(id, format!("See {} in the game", row.name))
            .open(open)
            .waiting(row.waits)
            .fade(fade)
            .on_press(move |window, cx| send(Action::Peek(key.clone()), window, cx));
        Some(eye)
    }
}
