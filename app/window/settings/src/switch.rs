//! A row that is a switch.

use dlpack_kit::gpui::{AnyElement, prelude::*};
use dlpack_kit::{Key, SwitchRow, coming};
use dlpack_model::Action;
use dlpack_model::view::{RowKey, RowView, SwitchView};

use crate::row::{Draw, hint, id, notes};

impl Draw<'_> {
    pub fn switch(&mut self, row: &RowView, view: &SwitchView) -> (f32, AnyElement) {
        (
            SwitchRow::FULL_HEIGHT,
            self.switch_row(row, view).into_any_element(),
        )
    }

    /// The row without its explanation and at full width.
    pub fn switch_row(&mut self, row: &RowView, view: &SwitchView) -> SwitchRow {
        let id = id(&row.key);
        let ring = coming(Key::new(&id), row.coming, row.half, self.fade, self.cx);
        let mut switch = SwitchRow::new(id, row.name.clone())
            .on(view.on)
            .waiting(row.waits)
            .fade(self.fade);
        if let Some(gain) = &view.gain {
            switch = switch.gain(gain.clone());
        }
        if let Some((ring, width)) = ring {
            switch = switch.after_name(ring, width);
        }
        for note in notes(&row.notes) {
            switch = switch.note(note);
        }
        if let Some(hint) = hint(&row.hint) {
            switch = switch.hint(hint);
        }
        let Some(action) = flip(&row.key) else {
            return switch;
        };
        let send = self.send.clone();
        switch.on_flip(move |_, window, cx| send(action.clone(), window, cx))
    }
}

/// What a click on the switch of this row does.
fn flip(key: &RowKey) -> Option<Action> {
    Some(match key {
        RowKey::Setting(id) => Action::Flip(id.clone()),
        RowKey::Mod(name) => Action::Mod(name.clone()),
        RowKey::Skin(name) => Action::Skin(name.clone()),
        RowKey::Own(id) => Action::Own(id.clone()),
        RowKey::Fine | RowKey::SeeHead | RowKey::SolNote => return None,
    })
}
