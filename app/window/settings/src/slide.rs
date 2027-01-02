//! The rows with a slider: the voices, and the field of view with its box.

use dlpack_kit::gpui::{AnyElement, div, prelude::*};
use dlpack_kit::{Best, Key, NumberBox, Slider, SliderRow, coming};
use dlpack_model::Action;
use dlpack_model::view::{EntryView, FovView, Marks, NoteKind, RowKey, RowView, SliderView};

use crate::row::{Draw, hint, id, notes, part};

impl Draw<'_> {
    pub fn slider(&mut self, row: &RowView, view: &SliderView) -> (f32, AnyElement) {
        let mut slider = marked(Slider::new(part(&row.key, "slide"), view.steps), &view.marks).at(view.at);
        if let RowKey::Setting(id) = &row.key {
            let (send, id) = (self.send.clone(), id.clone());
            slider = slider.on_slide(move |step: &usize, window, cx| {
                let (id, step) = (id.clone(), *step);
                send(Action::Slide { id, step }, window, cx);
            });
        }
        let drawn = match (&row.key, &view.entry) {
            (RowKey::Setting(id), Some(entry)) => {
                let slider = slider.value(view.text.clone());
                self.entered(row, id, view, entry, slider)
            }
            _ => self.slider_row(row, slider, None).value(view.text.clone()),
        };
        (SliderRow::HEIGHT, drawn.into_any_element())
    }

    /// A slider with its value in a box to type in, where the pack has finer steps.
    fn entered(
        &mut self,
        row: &RowView,
        id: &str,
        view: &SliderView,
        entry: &EntryView,
        slider: Slider,
    ) -> SliderRow {
        let (typing, typed, id) = (self.send.clone(), self.send.clone(), id.to_string());
        let mut number = NumberBox::new(part(&row.key, "box"), view.text.clone())
            .escape_reverts()
            .called(row.name.clone())
            .fade(self.fade)
            .on_type(move |_, window, cx| typing(Action::FovTyping, window, cx))
            .on_done(move |text, window, cx| {
                let (id, text) = (id.clone(), text.to_string());
                typed(Action::ExactTyped { id, text }, window, cx);
            });
        if let Some(hint) = hint(&row.hint) {
            number = number.hint(hint);
        }
        if let Some(refused) = &entry.refused {
            number = number.described(refused.clone());
        }
        let words = self.behind_refusal(row, entry.refused.as_deref());
        self.slider_row(row, slider, words).end(number, NumberBox::WIDTH)
    }

    /// Why a typed number was not taken, as it stands behind the name of a slider's row.
    fn behind_refusal(&mut self, row: &RowView, words: Option<&str>) -> Option<(AnyElement, f32)> {
        let words = self.refusal(Key::new(&part(&row.key, "refused")), words);
        words.map(|(words, width)| {
            let words = div().pt(dlpack_kit::z(5.0)).pl(dlpack_kit::z(8.0)).child(words);
            (words.into_any_element(), width + 8.0)
        })
    }

    pub fn fov(&mut self, row: &RowView, view: &FovView) -> (f32, AnyElement) {
        let places = ((view.max - view.min) / view.step).round() as usize + 1;
        let send = self.send.clone();
        let (min, step) = (view.min, view.step);
        let slider = marked(Slider::new(part(&row.key, "slide"), places), &view.marks)
            .share(view.share as f32)
            .ends(view.min, view.max)
            .value(view.text.clone())
            .on_slide(move |place: &usize, window, cx| {
                // a step of 0.05 is none a computer can add up: 1.6500000000000001
                let value = ((min + step * *place as f64) * 100.0).round() / 100.0;
                send(Action::Fov(value), window, cx);
            });
        let slider = match &view.described {
            Some(words) => slider.described(words.clone()),
            None => slider,
        };
        let refused = row.notes.iter().find(|n| n.kind == NoteKind::Limits);
        let (typing, typed) = (self.send.clone(), self.send.clone());
        let is_refused = refused.is_some();
        let mut number = NumberBox::new(part(&row.key, "box"), view.text.clone())
            .called(row.name.clone())
            .fade(self.fade)
            .on_type(move |_, window, cx| {
                if is_refused {
                    typing(Action::FovTyping, window, cx);
                }
            })
            .on_done(move |text, window, cx| typed(Action::FovTyped(text.to_string()), window, cx));
        if let Some(hint) = hint(&row.hint) {
            number = number.hint(hint);
        }
        if let Some(refused) = refused {
            number = number.described(refused.text.clone());
        }
        // the words behind the name, or none: they need no room of their own
        let words = self.behind_refusal(row, refused.map(|n| n.text.as_str()));
        let slider = self.slider_row(row, slider, words).end(number, NumberBox::WIDTH);
        (SliderRow::HEIGHT, slider.into_any_element())
    }

    /// `words` stand behind the name and take the place of the ring.
    fn slider_row(&mut self, row: &RowView, slider: Slider, words: Option<(AnyElement, f32)>) -> SliderRow {
        let id = id(&row.key);
        let ring = coming(Key::new(&id), row.coming, false, self.fade, self.cx);
        let behind = self.behind_name(row, words.or(ring));
        let mut slider = SliderRow::new(id, row.name.clone(), slider)
            .lit(row.lit)
            .fade(self.fade);
        if let Some((behind, width)) = behind {
            slider = slider.after_name(behind, width);
        }
        for note in notes(&row.notes) {
            slider = slider.note(note);
        }
        match hint(&row.hint) {
            Some(hint) => slider.hint(hint),
            None => slider,
        }
    }
}

fn marked(slider: Slider, marks: &Marks) -> Slider {
    let best = marks.best.as_ref().map(|best| match best.to {
        Some(to) => Best::Range(best.from as f32, to as f32),
        // the slider itself hides the dot under its knob
        None => Best::At(best.from as f32),
    });
    slider.best(best).in_game(marks.ring.map(|at| at as f32))
}
