//! `--pictures`: rows with an eye behind their name, as on the Map and Graphics pages.

use dlpack_kit::gpui::{Context, Render, Window, div, prelude::*, px, size};
use dlpack_kit::{
    Choice, ChoiceRow, Column, Eye, Kit, Note, PANEL, Plates, Slider, SliderRow, SwitchRow, col, root, z,
    zoom,
};

use crate::{Plays, Step};

const WIDTH: f32 = 560.0;
const PAD: f32 = 28.0;
const TOP: f32 = 14.0;

const NAMES: [&str; 4] = ["Lighting", "Low detail map", "Snow", "Field of view"];
const LIGHTS: [&str; 3] = ["Game default", "Brighter", "Project Sol"];
const SNOW: [&str; 3] = ["None", "On the ground", "Snow + falling"];
/// The field of view from 1.6 to 3 in steps of 0.05.
const STEPS: usize = 29;

pub struct Pictures {
    light: usize,
    low: bool,
    snow: usize,
    fov: usize,
    /// The row whose eye is open.
    open: Option<usize>,
}

impl Pictures {
    pub fn new() -> Self {
        Self {
            light: 1,
            low: true,
            snow: 1,
            fov: 16,
            open: None,
        }
    }

    fn waits(&self, row: usize) -> bool {
        row == 2 && !self.low
    }

    fn eye(&mut self, row: usize) {
        self.open = Some(row).filter(|row| self.open != Some(*row) && !self.waits(*row));
    }

    fn flip(&mut self) {
        self.low = !self.low;
        // a row that no longer counts shuts its picture
        self.open = self.open.filter(|row| !self.waits(*row));
    }
}

impl Plays for Pictures {
    fn play(&mut self, step: &Step) {
        match step {
            Step::Eye(row) => self.eye(row.saturating_sub(1)),
            Step::Flip(_) => self.flip(),
            Step::Pick(1, n) => self.light = n.saturating_sub(1).min(2),
            Step::Pick(3, n) => self.snow = n.saturating_sub(1).min(2),
            Step::Pick(4, n) => self.fov = n.saturating_sub(1).min(STEPS - 1),
            _ => {}
        }
    }
}

impl Render for Pictures {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        Kit::of(cx).frame(window);
        let eye = |row: usize, cx: &mut Context<Self>| {
            let pictures = cx.entity();
            Eye::new(("eye", row), format!("See {} in the game", NAMES[row]))
                .open(self.open == Some(row))
                .waiting(self.waits(row))
                .on_press(move |_, cx| {
                    pictures.update(cx, |this, cx| {
                        this.eye(row);
                        cx.notify();
                    });
                })
        };
        let light = Plates::new("light")
            .choices(LIGHTS.map(Choice::new))
            .picked(self.light)
            .recommended(Some(1))
            .on_pick(cx.listener(|this, n: &usize, _, cx| {
                this.light = *n;
                cx.notify();
            }));
        let snow = Plates::new("snow")
            .choices(SNOW.map(Choice::new))
            .picked(self.snow)
            .on_pick(cx.listener(|this, n: &usize, _, cx| {
                this.snow = *n;
                cx.notify();
            }));
        let fov =
            Slider::new("fov", STEPS)
                .at(self.fov)
                .on_slide(cx.listener(|this, place: &usize, _, cx| {
                    this.fov = *place;
                    cx.notify();
                }));
        let rows = Column::new()
            .row(
                ChoiceRow::HEIGHT,
                ChoiceRow::new("light-row", NAMES[0], light)
                    .after_name(eye(0, cx), Eye::WIDTH)
                    .note(Note::strong("New")),
            )
            .row(
                SwitchRow::FULL_HEIGHT,
                SwitchRow::new("low-row", NAMES[1])
                    .on(self.low)
                    .gain("+16% FPS")
                    .after_name(eye(1, cx), Eye::WIDTH)
                    .note(Note::plain("partly outdated"))
                    .on_flip(cx.listener(|this, _: &bool, _, cx| {
                        this.flip();
                        cx.notify();
                    })),
            )
            .row(
                ChoiceRow::HEIGHT,
                ChoiceRow::new("snow-row", NAMES[2], snow)
                    .waiting(self.waits(2))
                    .after_name(eye(2, cx), Eye::WIDTH),
            )
            .row(
                SliderRow::HEIGHT,
                SliderRow::new("fov-row", NAMES[3], fov)
                    .value(format!("{:.2}", 1.6 + 0.05 * self.fov as f32))
                    .after_name(eye(3, cx), Eye::WIDTH),
            );
        let height = TOP + rows.height() + TOP;
        let wanted = size(px((WIDTH * zoom()).round()), px((height * zoom()).round()));
        if window.viewport_size() != wanted {
            window.resize(wanted);
        }
        root(window, cx).size_full().relative().bg(col(PANEL)).child(
            div()
                .absolute()
                .left(z(PAD))
                .top(z(TOP))
                .w(z(WIDTH - 2.0 * PAD))
                .child(rows),
        )
    }
}
