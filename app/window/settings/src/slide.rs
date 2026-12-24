//! The rows with a slider.

use dlpack_kit::gpui::{AnyElement, prelude::*};
use dlpack_kit::{Best, Key, Slider, SliderRow, coming};
use dlpack_model::Action;
use dlpack_model::view::{Marks, RowKey, RowView, SliderView};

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
        let row = self.slider_row(row, slider).value(view.text.clone());
        (SliderRow::HEIGHT, row.into_any_element())
    }

    fn slider_row(&mut self, row: &RowView, slider: Slider) -> SliderRow {
        let id = id(&row.key);
        let ring = coming(Key::new(&id), row.coming, false, self.fade, self.cx);
        let mut slider = SliderRow::new(id, row.name.clone(), slider).fade(self.fade);
        if let Some((ring, width)) = ring {
            slider = slider.after_name(ring, width);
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
