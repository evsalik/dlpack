//! A row with a few words to choose from.

use dlpack_kit::gpui::{AnyElement, div, prelude::*};
use dlpack_kit::{Choice, ChoiceRow, Eye, Key, MID, Plates, Type, coming, spot, z};
use dlpack_kit::{col, text, words};
use dlpack_model::Action;
use dlpack_model::view::{ChoiceView, OptionView, RowKey, RowView};

use crate::ROW;
use crate::picture::behind_room;
use crate::row::{Draw, Measure, hint, id, name_room, notes, part};

/// An explanation that always stands there is this far below the row's top, clear of the plate,
/// and has this much free under it.
const ALWAYS_TOP: f32 = 40.0;
const ALWAYS_FOOT: f32 = 9.0;

impl Draw<'_> {
    pub fn choice(&mut self, row: &RowView, view: &ChoiceView) -> (f32, AnyElement) {
        let drawer = self.drawer(row, view);
        if let Some(drawer) = &drawer {
            self.has_drawer(row, drawer.open, drawer.room);
        }
        // with a drawer the row and what is under it share one light
        let unlit = drawer.is_some();
        let always = row.what.as_ref().filter(|what| what.always);
        let Some(what) = always else {
            let choice = self.choice_row(row, view).unlit(unlit);
            let tall = choice.tall();
            return match drawer {
                Some(drawer) => self.with_drawer(row, drawer, choice.into_any_element(), tall, tall),
                None => (tall, choice.into_any_element()),
            };
        };
        let lines = self.kit.wrap(self.window, &what.text, Type::NOTE, ROW);
        let choice = self.choice_row(row, view).unlit(unlit);
        // choices with a gain are higher than 32, and what is under them stands lower by that
        let row_tall = choice.tall();
        let under = drawer.as_ref().map_or(0.0, |drawer| drawer.room);
        let top = ALWAYS_TOP + row_tall - ChoiceRow::HEIGHT;
        let height = top + Type::NOTE.line * lines.len() as f32 + ALWAYS_FOOT;
        // the explanation stands under the drawer
        let top = top + under;
        let colour = self.fade.ink(col(MID));
        let said = lines.iter().enumerate().map(|(n, line)| {
            let line = text(line.clone(), Type::NOTE, colour);
            spot(0.0, top + n as f32 * Type::NOTE.line, line)
        });
        let read = div()
            .relative()
            .w(z(ROW))
            .h(z(Type::NOTE.line * lines.len() as f32))
            .child(words(part(&row.key, "always"), what.text.clone()));
        let both = div()
            .relative()
            .size_full()
            .child(choice.height(if unlit { row_tall } else { height }))
            .children(said)
            .child(spot(0.0, top, read));
        match drawer {
            Some(drawer) => self.with_drawer(row, drawer, both.into_any_element(), row_tall, height),
            None => (height, both.into_any_element()),
        }
    }

    /// The row without its explanation.
    pub fn choice_row(&mut self, row: &RowView, view: &ChoiceView) -> ChoiceRow {
        let at = |is: fn(&OptionView) -> bool| view.options.iter().position(is);
        let mut choices: Vec<Choice> = view.options.iter().map(choice).collect();
        let id = id(&row.key);
        let ring = coming(Key::new(&id), row.coming, false, self.fade, self.cx);
        let behind_room = behind_room(row, ring.as_ref().map(|(_, width)| *width));
        let crowded = crowd(row, view, &mut choices, behind_room, &self.measure());
        let arrow = view.tune.is_some();
        let room = beside_choices(&choices, arrow, &self.measure());
        let mut plates = Plates::new(plates_id(&row.key))
            .choices(choices)
            .picked(at(|o| o.picked))
            .recommended(at(|o| o.recommended))
            .in_game(at(|o| o.in_game));
        if let (RowKey::Setting(setting), Some(tune)) = (&row.key, &view.tune) {
            plates = plates.tuning(tune.open).on_tune(self.on_tune(row, tune, setting));
        }
        if let RowKey::Setting(id) = &row.key {
            let (send, id) = (self.send.clone(), id.clone());
            let values: Vec<_> = view.options.iter().map(|o| o.value.clone()).collect();
            plates = plates.on_pick(move |n: &usize, window, cx| {
                let (id, value) = (id.clone(), values[*n].clone());
                send(Action::Pick { id, value }, window, cx);
            });
        }
        let (name, mut hint) = self.name(row, behind_room, room);
        let eye = self.measure()(&name, Type::NAME) + 4.0 + Eye::WIDTH;
        let behind = self.behind_name(row, ring, Some(room - INTO - eye));
        if let Some(line) = crowded {
            // the figure that left the row is said below, and the foot keeps room for it
            self.cut.push(line.clone());
            hint = Some(line.into());
        }
        let mut choice = ChoiceRow::new(id, name, plates)
            .called(row.name.clone())
            .waiting(row.waits)
            .lit(row.lit)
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

/// So far a name may come into the first choice, whose words begin 12 px inside of it: closer than to a switch.
const INTO: f32 = 8.0;

/// What a row of choices has free beside them. `arrow`: the picked one has an arrow, the row has a drawer.
pub fn beside_choices(choices: &[Choice], arrow: bool, width: Measure) -> f32 {
    let arrow = if arrow { Plates::ARROW_ROOM } else { 0.0 };
    ROW - Plates::width_by(choices, width) - arrow + INTO
}

/// A row with a number of one's own in which the name, what is behind it and the choices do not fit: the
/// picked choice then loses its figure, and the line returned says it at the foot.
pub(crate) fn crowd(
    row: &RowView,
    view: &ChoiceView,
    choices: &mut [Choice],
    behind: f32,
    width: Measure,
) -> Option<String> {
    let line = view.tune.as_ref()?.crowded.as_ref()?.line();
    let room = name_room(row, behind, beside_choices(choices, true, width), width);
    if width(&row.name, Type::NAME) <= room {
        return None;
    }
    let (option, choice) = view.options.iter().zip(choices).find(|(o, _)| o.picked)?;
    choice.small = option.note.clone().map(Into::into);
    choice.hint = Some(line.clone().into());
    Some(line)
}

/// The words to choose from are one stop for the Tab key.
pub fn plates_id(key: &RowKey) -> dlpack_kit::gpui::ElementId {
    part(key, "pick")
}

pub fn choice(option: &OptionView) -> Choice {
    let mut choice = Choice::new(option.label.clone()).stock(option.stock);
    // a number of one's own changes under the hand: its plate is to keep its width
    if option.value.as_str().is_some_and(|value| value.starts_with('=')) {
        choice = choice.even();
    }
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
