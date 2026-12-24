//! `--fields`: sliders and the boxes one types into, as on the Graphics and Sound pages. A window of
//! its own, because the Mods page has none of them.

use dlpack_kit::gpui::{Context, Render, Window, div, prelude::*, px, size};
use dlpack_kit::{
    Best, Column, Fade, FootLine, Key, Kit, Mark, NumberBox, NumberPair, PANEL, Slider, SliderRow, col,
    coming, root, z, zoom,
};

const WIDTH: f32 = 560.0;
const PAD: f32 = 28.0;
const TOP: f32 = 14.0;

/// The steps of the voices, and of the field of view: 1.6 to 3 in 28 steps of 0.05.
const VOICES: [&str; 4] = ["25%", "50%", "75%", "100%"];
const FOV: (f32, f32, usize) = (1.6, 3.0, 29);

pub struct Fields {
    voice: usize,
    fov: f32,
    size: [String; 2],
}

impl Fields {
    pub fn new() -> Self {
        Self {
            voice: 1,
            fov: 1.8,
            size: ["1920".into(), "1080".into()],
        }
    }
}

fn share(fov: f32) -> f32 {
    (fov - FOV.0) / (FOV.1 - FOV.0)
}

impl Render for Fields {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let kit = Kit::of(cx);
        kit.frame(window);
        let voices = Slider::new("voices", VOICES.len())
            .at(self.voice)
            .best(Some(Best::At(1.0)))
            .in_game((self.voice != 1).then_some(1.0 / 3.0))
            .on_slide(cx.listener(|this, place: &usize, _, cx| {
                this.voice = *place;
                cx.notify();
            }));
        let fov = Slider::new("fov", FOV.2)
            .share(share(self.fov))
            .best(Some(Best::Range(share(1.9), share(2.5))))
            .in_game((self.fov != 1.8).then(|| share(1.8)))
            .on_slide(cx.listener(|this, place: &usize, _, cx| {
                this.fov = ((FOV.0 + 0.05 * *place as f32) * 100.0).round() / 100.0;
                cx.notify();
            }));
        // a typed number may stand between two places of the slider; one that is out of reach is
        // forgotten, and the box shows the old one again
        let typed = NumberBox::new("fov-box", format!("{}", self.fov)).on_done(cx.listener(
            |this, text: &str, _, cx| {
                if let Ok(v) = text.replace(',', ".").parse::<f32>()
                    && (FOV.0..=FOV.1).contains(&v)
                {
                    this.fov = v;
                }
                cx.notify();
            },
        ));
        let side = |n: usize| {
            NumberBox::new(("size", n), self.size[n].clone())
                .hint("The picture size the game runs at.")
                .on_done(cx.listener(move |this, text: &str, _, cx| {
                    if text.parse::<u32>().is_ok() {
                        this.size[n] = text.to_string();
                    }
                    cx.notify();
                }))
        };
        let pair = div()
            .absolute()
            .right(z(0.0))
            .top(z(4.0))
            .child(NumberPair::new(side(0), side(1)));
        let said = format!("{} is what is picked now. Higher shows more.", self.fov);
        let mut voices = SliderRow::new("voices-row", "Hero voices", voices).value(VOICES[self.voice]);
        // still on its way until all of it is there
        if let Some((ring, width)) = coming(
            Key::from("voices"),
            self.voice + 1 < VOICES.len(),
            false,
            Fade::none(),
            cx,
        ) {
            voices = voices.after_name(ring, width);
        }
        let rows = Column::new()
            .row(
                SliderRow::HEIGHT,
                voices.hint("Voice lines and pain sounds. Pings stay as they are."),
            )
            .row(
                SliderRow::HEIGHT,
                SliderRow::new("fov-row", "Field of view", fov)
                    .end(typed, NumberBox::WIDTH)
                    .hint(said),
            )
            .row(44.0, div().relative().w(z(SliderRow::WIDTH)).child(pair));
        let foot = 32.0;
        let height = TOP + rows.height() + foot;
        let wanted = size(px((WIDTH * zoom()).round()), px((height * zoom()).round()));
        if window.viewport_size() != wanted {
            window.resize(wanted);
        }
        let foot_line = FootLine::new(foot)
            .key(Mark::Dot, "Recommended")
            .key(Mark::Ball, "In your game now");
        root(window, cx)
            .size_full()
            .relative()
            .bg(col(PANEL))
            .on_hover({
                let kit = kit.clone();
                move |on: &bool, window, _| {
                    if !*on {
                        kit.clear_hint();
                        window.refresh();
                    }
                }
            })
            .child(
                div()
                    .absolute()
                    .left(z(PAD))
                    .top(z(TOP))
                    .w(z(WIDTH - 2.0 * PAD))
                    .child(Column::new().row(rows.height(), rows).row(foot, foot_line)),
            )
    }
}
