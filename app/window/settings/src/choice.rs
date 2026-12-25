//! A row with a few words to choose from.

use dlpack_kit::gpui::{AnyElement, div, prelude::*};
use dlpack_kit::{Choice, ChoiceRow, Key, MID, Plates, Type, coming, spot, z};
use dlpack_kit::{col, text, words};
use dlpack_model::Action;
use dlpack_model::view::{ChoiceView, OptionView, RowKey, RowView};

use crate::ROW;
use crate::row::{Draw, Measure, hint, id, notes, part};

/// An explanation that always stands there is this far below the row's top, clear of the plate,
/// and has this much free under it.
const ALWAYS_TOP: f32 = 40.0;
const ALWAYS_FOOT: f32 = 9.0;

impl Draw<'_> {
    pub fn choice(&mut self, row: &RowView, view: &ChoiceView) -> (f32, AnyElement) {
        let always = row.what.as_ref().filter(|what| what.always);
        let Some(what) = always else {
            let choice = self.choice_row(row, view);
            return (choice.tall(), choice.into_any_element());
        };
        let lines = self.kit.wrap(self.window, &what.text, Type::NOTE, ROW);
        let choice = self.choice_row(row, view);
        // choices with a gain are higher than 32, and what is under them stands lower by that
        let top = ALWAYS_TOP + choice.tall() - ChoiceRow::HEIGHT;
        let height = top + Type::NOTE.line * lines.len() as f32 + ALWAYS_FOOT;
        let colour = self.fade.ink(col(MID));
        let said = lines.iter().enumerate().map(|(n, line)| {
            let line = text(line.clone(), Type::NOTE, colour);
            spot(0.0, top + n as f32 * Type::NOTE.line, line)
        });
        let read = div()
            .relative()
            .w(z(ROW))
            .h(z(Type::NOTE.line * lines.len() as f32))
            .child(words(("always", 0usize), what.text.clone()));
        let both = div()
            .relative()
            .size_full()
            .child(choice.height(height))
            .children(said)
            .child(spot(0.0, top, read));
        (height, both.into_any_element())
    }

    /// The row without its explanation.
    pub fn choice_row(&mut self, row: &RowView, view: &ChoiceView) -> ChoiceRow {
        let at = |is: fn(&OptionView) -> bool| view.options.iter().position(is);
        let choices: Vec<Choice> = view.options.iter().map(choice).collect();
        let room = beside_choices(&choices, &self.measure());
        let mut plates = Plates::new(plates_id(&row.key))
            .choices(choices)
            .picked(at(|o| o.picked))
            .recommended(at(|o| o.recommended))
            .in_game(at(|o| o.in_game));
        if let RowKey::Setting(id) = &row.key {
            let (send, id) = (self.send.clone(), id.clone());
            let values: Vec<_> = view.options.iter().map(|o| o.value.clone()).collect();
            plates = plates.on_pick(move |n: &usize, window, cx| {
                let (id, value) = (id.clone(), values[*n].clone());
                send(Action::Pick { id, value }, window, cx);
            });
        }
        let id = id(&row.key);
        let ring = coming(Key::new(&id), row.coming, false, self.fade, self.cx);
        let behind = self.behind_name(row, ring);
        let behind_room = behind.as_ref().map_or(0.0, |(_, width)| 4.0 + width);
        let (name, hint) = self.name(row, behind_room, room);
        let mut choice = ChoiceRow::new(id, name, plates)
            .called(row.name.clone())
            .waiting(row.waits)
            .fade(self.fade);
        if let Some((behind, width)) = behind {
            choice = choice.after_name(behind, width);
        }
        for note in notes(&row.notes) {
            choice = choice.note(note);
        }
        if let Some(hint) = hint {
            choice = choice.hint(hint);
        }
        choice
    }
}

/// What a row of choices has free beside them. They have 12 px free inside them, so a name may come closer
/// than to a switch.
pub fn beside_choices(choices: &[Choice], width: Measure) -> f32 {
    ROW - Plates::width_by(choices, width) + 8.0
}

/// The words to choose from are one stop for the Tab key.
pub fn plates_id(key: &RowKey) -> dlpack_kit::gpui::ElementId {
    part(key, "pick")
}

pub fn choice(option: &OptionView) -> Choice {
    let mut choice = Choice::new(option.label.clone()).stock(option.stock);
    let small: Vec<&str> = [&option.note, &option.gain]
        .into_iter()
        .flatten()
        .map(String::as_str)
        .collect();
    if !small.is_empty() {
        choice = choice.small(small.join(" "));
    }
    if !option.described.is_empty() {
        choice = choice.described(option.described.clone());
    }
    match hint(&option.hint) {
        Some(hint) => choice.hint(hint),
        None => choice,
    }
}
