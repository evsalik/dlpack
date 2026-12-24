//! A row that is a switch.

use dlpack_kit::gpui::{AnyElement, prelude::*};
use dlpack_kit::{Key, Switch, SwitchRow, Type, coming};
use dlpack_model::Action;
use dlpack_model::view::{RowKey, RowView, SwitchView};

use crate::row::{Draw, Measure, id, notes};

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
        let behind = self.behind_name(row, ring);
        let behind_room = behind.as_ref().map_or(0.0, |(_, width)| 4.0 + width);
        let room = beside_switch(row, view, &self.measure());
        let (name, hint) = self.name(row, behind_room, room);
        let mut switch = SwitchRow::new(id, name)
            .called(row.name.clone())
            .on(view.on)
            .waiting(row.waits)
            .fade(self.fade);
        if let Some(gain) = &view.gain {
            switch = switch.gain(gain.clone());
        }
        if let Some((behind, width)) = behind {
            switch = switch.after_name(behind, width);
        }
        for note in notes(&row.notes) {
            switch = switch.note(note);
        }
        if let Some(hint) = hint {
            switch = switch.hint(hint);
        }
        let Some(action) = flip(&row.key) else {
            return switch;
        };
        let send = self.send.clone();
        switch.on_flip(move |_, window, cx| send(action.clone(), window, cx))
    }
}

/// What a row has free beside its switch and its gain.
pub fn beside_switch(row: &RowView, view: &SwitchView, width: Measure) -> f32 {
    let gain = view.gain.as_ref().filter(|_| !row.half);
    let gain = gain.map_or(0.0, |words| 10.0 + width(words, Type::SMALL));
    let whole = if row.half {
        SwitchRow::HALF_WIDTH
    } else {
        SwitchRow::FULL_WIDTH
    };
    whole - Switch::WIDTH - gain
}

/// What a click on the switch of this row does.
fn flip(key: &RowKey) -> Option<Action> {
    Some(match key {
        RowKey::Setting(id) => Action::Flip(id.clone()),
        RowKey::Mod(name) => Action::Mod(name.clone()),
        RowKey::Skin(name) => Action::Skin(name.clone()),
        RowKey::Own(id) => Action::Own(id.clone()),
        RowKey::Fine | RowKey::Less | RowKey::SeeHead | RowKey::SolNote => return None,
    })
}
