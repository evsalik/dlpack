//! `--pictures`: rows with an eye behind their name, as on the Map and Graphics pages, and the picture
//! each of them opens. All states: a choice against what is in the game, a switch, a choice without a
//! picture (Snow, "Yours"), the field of view in one picture, pictures that have not come yet (`late`).

use std::collections::HashMap;
use std::sync::Arc;

use dlpack_kit::gpui::{Context, ElementId, Render, RenderImage, Window, div, prelude::*, px, size};
use dlpack_kit::{
    Choice, ChoiceRow, Column, Eye, GamePicture, GentlePanel, Key, Kit, Note, PANEL, Plates, Side, Slider,
    SliderRow, SwitchRow, col, root, z, zoom,
};

use crate::scene::{Look, picture};
use crate::{Plays, Step};

const WIDTH: f32 = 560.0;
const PAD: f32 = 28.0;
const TOP: f32 = 14.0;

const NAMES: [&str; 4] = ["Lighting", "Low detail map", "Snow", "Field of view"];
const LIGHTS: [&str; 3] = ["Game default", "Brighter", "Project Sol"];
const SNOW: [&str; 4] = ["None", "On the ground", "Falling", "Yours"];
/// The field of view from 1.6 to 3 in steps of 0.05.
const STEPS: usize = 29;
/// Above and below a picture.
const OVER: f32 = 5.0;
const UNDER: f32 = 10.0;

pub struct Pictures {
    light: usize,
    low: bool,
    snow: usize,
    fov: usize,
    /// The row whose eye is open.
    open: Option<usize>,
    /// The row whose picture shuts because another one opens.
    gives_way: Option<usize>,
    /// The pictures are still being read.
    late: bool,
    drawn: HashMap<(Look, u32, u32), Arc<RenderImage>>,
}

fn panel(row: usize) -> ElementId {
    ("panel", row).into()
}

impl Pictures {
    pub fn new() -> Self {
        Self {
            light: 1,
            low: true,
            snow: 1,
            fov: 16,
            open: None,
            gives_way: None,
            late: false,
            drawn: HashMap::new(),
        }
    }

    fn waits(&self, row: usize) -> bool {
        row == 2 && !self.low
    }

    fn eye(&mut self, row: usize) {
        let open = Some(row).filter(|row| self.open != Some(*row) && !self.waits(*row));
        self.gives_way = self.open.filter(|_| open.is_some());
        self.open = open;
    }

    fn flip(&mut self) {
        self.low = !self.low;
        // a row that no longer counts shuts its picture
        self.open = self.open.filter(|row| !self.waits(*row));
    }

    /// A scene in the pixels of this window's screen, `large` times as large as the frame.
    fn scene(&mut self, look: Look, large: f32, window: &Window) -> Option<Arc<RenderImage>> {
        let on_screen = |v: f32| (v * zoom() * window.scale_factor()).round() as u32;
        let (w, h) = (
            on_screen(GamePicture::WIDTH * large),
            on_screen(GamePicture::height(window) * large),
        );
        let scene = self.drawn.entry((look, w, h));
        let scene = scene.or_insert_with(|| picture(look, w, h)).clone();
        (!self.late).then_some(scene)
    }

    /// The panel under a row. It is there in every picture, also shut, so that it opens gently.
    fn panel(&mut self, row: usize, shows: bool, window: &Window) -> GentlePanel {
        let height = OVER + GamePicture::height(window) + UNDER;
        let shut = GentlePanel::new(panel(row), height).open(self.open == Some(row));
        if !shows {
            return shut;
        }
        let id = ("picture", row);
        let name = format!("{}, before and after", NAMES[row]);
        let picture = match row {
            0 => {
                let looks = [Look::Night, Look::Bright, Look::Warm];
                let now = Side::new(self.scene(looks[0], 1.0, window), format!("Now: {}", LIGHTS[0]));
                let pick = if self.light == 0 { 1 } else { self.light };
                GamePicture::new(id, name, now)
                    .against(Side::new(self.scene(looks[pick], 1.0, window), LIGHTS[pick]))
            }
            1 => GamePicture::new(id, name, Side::new(self.scene(Look::Bright, 1.0, window), "Off"))
                .against(Side::new(self.scene(Look::Plain, 1.0, window), "Now: On")),
            2 => {
                let looks = [Look::Bright, Look::Snow, Look::Falling];
                let now = Side::new(self.scene(looks[1], 1.0, window), format!("Now: {}", SNOW[1]));
                let shown = GamePicture::new(id, name, now);
                match self.snow {
                    3 => shown.beside(format!("No picture of {}", SNOW[3])),
                    pick => {
                        let pick = if pick == 1 { 2 } else { pick };
                        shown.against(Side::new(self.scene(looks[pick], 1.0, window), SNOW[pick]))
                    }
                }
            }
            _ => {
                let fov = 1.6 + 0.05 * self.fov as f32;
                let words = format!("{}", (fov * 100.0).round() / 100.0);
                let widest = self.scene(Look::Bright, 3.0 / 1.6, window);
                GamePicture::new(id, NAMES[row], Side::new(widest, words)).closer(3.0 / fov)
            }
        };
        shut.content(move |reveal| {
            let inside = div().pt(z(OVER));
            inside.child(picture.alpha(reveal.alpha as f32))
        })
    }
}

impl Plays for Pictures {
    fn play(&mut self, step: &Step) {
        match step {
            Step::Eye(row) => self.eye(row.saturating_sub(1)),
            Step::Flip(_) => self.flip(),
            Step::Late => self.late = !self.late,
            Step::Pick(1, n) => self.light = n.saturating_sub(1).min(2),
            Step::Pick(3, n) => self.snow = n.saturating_sub(1).min(3),
            Step::Pick(4, n) => self.fov = n.saturating_sub(1).min(STEPS - 1),
            _ => {}
        }
    }
}

impl Render for Pictures {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let kit = Kit::of(cx);
        kit.frame(window);
        if let Some(row) = self.gives_way.take() {
            kit.make_room(Key::new(&panel(row)));
        }
        let tall = OVER + GamePicture::height(window) + UNDER;
        let room = [0, 1, 2, 3].map(|row| GentlePanel::room(&kit, &panel(row), self.open == Some(row), tall));
        let [light_panel, low_panel, snow_panel, fov_panel] =
            [0, 1, 2, 3].map(|row| self.panel(row, room[row] > 0.0, window));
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
            .row(room[0], light_panel)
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
            .row(room[1], low_panel)
            .row(
                ChoiceRow::HEIGHT,
                ChoiceRow::new("snow-row", NAMES[2], snow)
                    .waiting(self.waits(2))
                    .after_name(eye(2, cx), Eye::WIDTH),
            )
            .row(room[2], snow_panel)
            .row(
                SliderRow::HEIGHT,
                SliderRow::new("fov-row", NAMES[3], fov)
                    .value(format!("{:.2}", 1.6 + 0.05 * self.fov as f32))
                    .after_name(eye(3, cx), Eye::WIDTH),
            )
            .row(room[3], fov_panel);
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
