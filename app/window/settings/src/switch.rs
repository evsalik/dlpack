//! A row that is a switch.

use std::borrow::Cow;

use dlpack_kit::gpui::{AnyElement, SharedString, prelude::*};
use dlpack_kit::{Key, Link, NameBox, Switch, SwitchRow, Type, coming};
use dlpack_model::Action;
use dlpack_model::view::{Control, RowKey, RowView, SwitchView};
use dlpack_words::{t, tf};

use crate::picture::{behind_width, drawn_eye};
use crate::row::{Draw, Measure, id, name_room, notes, part, shown_room};

impl Draw<'_> {
    pub fn switch(&mut self, row: &RowView, view: &SwitchView) -> (f32, AnyElement) {
        let mut switch = self.switch_row(row, view);
        let mut height = SwitchRow::FULL_HEIGHT;
        if let Some(what) = row.what.as_ref().filter(|what| what.always) {
            let width = SwitchRow::text_width(SwitchRow::FULL_WIDTH);
            let lines = self.kit.wrap(self.window, &what.text, Type::NOTE, width);
            height += SwitchRow::room(lines.len());
            switch = switch.explanation(lines, 1.0);
        }
        (height, switch.into_any_element())
    }

    /// The row without its explanation and at full width.
    pub fn switch_row(&mut self, row: &RowView, view: &SwitchView) -> SwitchRow {
        let id = id(&row.key);
        let ring = coming(Key::new(&id), row.coming, row.half, self.fade, self.cx);
        let behind = self.behind_name(row, ring);
        let behind_room = behind.as_ref().map_or(0.0, |(_, width)| 4.0 + width);
        let room = beside_switch(row, view, &self.measure());
        let (name, hint) = self.name(row, behind_room, room);
        let shown = name.clone();
        let mut switch = SwitchRow::new(id, name)
            .called(row.name.clone())
            .on(view.on)
            .waiting(row.waits)
            .lit(row.lit)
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
        if let Some(open) = row.rename {
            let room = shown_room(row, behind_room, room, &self.measure());
            switch = switch.in_place_of_name(self.own_name(row, view.on, open, shown, room));
        }
        let Some(action) = flip(&row.key) else {
            return switch;
        };
        let send = self.send.clone();
        switch.on_flip(move |_, window, cx| send(action.clone(), window, cx))
    }
}

/// Free between a name that was cut and the switch of an own mod.
pub(crate) const NAME_FREE: f32 = 16.0;

impl Draw<'_> {
    /// The name of an own mod: pressed it becomes a box to type another in.
    fn own_name(&mut self, row: &RowView, on: bool, open: bool, name: SharedString, room: f32) -> AnyElement {
        let RowKey::Skin(key) = &row.key else {
            unreachable!("only an own mod can be renamed")
        };
        if !open {
            let (send, key) = (self.send.clone(), key.clone());
            return Link::new(part(&row.key, "name"), name)
                .ty(Type::NAME)
                .name_of_row(on)
                .called(tf!("{name}, rename", name = row.name))
                .fade(self.fade)
                .on_click(move |_, window, cx| send(Action::Rename(key.clone()), window, cx))
                .into_any_element();
        }
        let (typing, done, left) = (self.send.clone(), self.send.clone(), self.send.clone());
        let key = key.clone();
        NameBox::new(part(&row.key, "box"), row.name.clone(), room)
            .hint(t("Enter keeps it. Leave it empty for the name that was found."))
            .fade(self.fade)
            .on_type(move |text, window, cx| typing(Action::Typing(text.to_string()), window, cx))
            .on_done(move |text, window, cx| {
                let text = text.to_string();
                done(
                    Action::Renamed {
                        key: key.clone(),
                        text,
                    },
                    window,
                    cx,
                )
            })
            .on_left(move |window, cx| left(Action::RenameLeft, window, cx))
            .into_any_element()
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

/// Whether the whole name of a half row's switch fits into its half. `ring` is the width of the ring behind
/// the name of a mod that is on its way.
fn fits_half(row: &RowView, view: &SwitchView, ring: Option<f32>, width: Measure) -> bool {
    let behind = match drawn_eye(row) {
        Some(_) => Some(behind_width(row.waits, ring.unwrap_or(0.0))),
        None => ring,
    };
    let behind = behind.map_or(0.0, |wide| 4.0 + wide);
    let room = name_room(row, behind, beside_switch(row, view, width), width);
    width(&row.name, Type::NAME) <= room
}

/// The row as the list lays it out: a half one whose name would be cut takes a whole line to itself.
pub(crate) fn laid<'a>(row: &'a RowView, ring: Option<f32>, width: Measure) -> Cow<'a, RowView> {
    match &row.control {
        Control::Switch(view) if row.half && !fits_half(row, view, ring, width) => {
            let mut whole = row.clone();
            whole.half = false;
            Cow::Owned(whole)
        }
        _ => Cow::Borrowed(row),
    }
}

/// What a click on the switch of this row does.
fn flip(key: &RowKey) -> Option<Action> {
    Some(match key {
        RowKey::Setting(id) => Action::Flip(id.clone()),
        RowKey::Mod(name) => Action::Mod(name.clone()),
        RowKey::Skin(name) => Action::Skin(name.clone()),
        RowKey::Own(id) => Action::Own(id.clone()),
        RowKey::SolNote => return None,
    })
}
