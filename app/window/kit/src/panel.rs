//! Something that opens and shuts gently under a row: the picture of a setting.

use gpui::{
    AnyElement, App, ElementId, IntoElement, RenderOnce, Rgba, Window, div, linear_color_stop,
    linear_gradient, prelude::*,
};

use crate::motion::Reveal;
use crate::scale::{Place, tall, z};
use crate::state::{Key, Kit};
use crate::theme::{PANEL, col};

/// A panel that opens and shuts by the same spring as the explanations of "What they do":
/// uncovered from its top under a soft edge, what is below it moves with it, turned round half
/// way it goes on from where it is, and after a key it is simply there. Never a jump.
///
/// It takes its parent's width and, fully open, `height`. Its content is built by a function
/// that is told where the opening stands, so that it can fade with it.
#[derive(IntoElement)]
pub struct GentlePanel {
    id: ElementId,
    open: bool,
    height: f32,
    behind: Rgba,
    content: Option<Box<dyn FnOnce(Reveal) -> AnyElement>>,
}

impl GentlePanel {
    pub fn new(id: impl Into<ElementId>, height: f32) -> Self {
        Self {
            id: id.into(),
            open: false,
            height,
            behind: col(PANEL),
            content: None,
        }
    }
    pub fn open(mut self, open: bool) -> Self {
        self.open = open;
        self
    }
    /// The flat colour around it, which its soft edge fades into. The panel's grey unless said.
    pub fn behind(mut self, behind: u32) -> Self {
        self.behind = col(behind);
        self
    }
    /// What is in it. `reveal.alpha` is how much it is there: draw text and pictures with it.
    pub fn content<E: IntoElement>(mut self, build: impl FnOnce(Reveal) -> E + 'static) -> Self {
        self.content = Some(Box::new(move |reveal| build(reveal).into_any_element()));
        self
    }

    /// How much height the panel known by `id` takes now, for the height of the window. The
    /// same call as the panel itself makes: it also sends it on its way when `open` changed.
    pub fn room(kit: &Kit, id: &ElementId, open: bool, height: f32) -> f32 {
        kit.gentle(Key::new(id), open).reveal(height as f64).room as f32
    }

    /// How fast that grows, in px a second: a window that follows may ask a little ahead.
    pub fn growth(kit: &Kit, id: &ElementId, open: bool, height: f32) -> f32 {
        kit.gentle(Key::new(id), open).growth(height as f64) as f32
    }
}

impl RenderOnce for GentlePanel {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let kit = Kit::of(cx);
        let gentle = kit.gentle(Key::new(&self.id), self.open);
        let mut panel = div().id(self.id).relative().flex_none().w_full();
        if !gentle.shows() {
            return panel.h(z(0.0));
        }
        let now = gentle.reveal(self.height as f64);
        panel = panel.h(z(now.room as f32)).overflow_hidden();
        if let Some(build) = self.content {
            panel = panel.child(
                div()
                    .absolute()
                    .left(z(0.0))
                    .w_full()
                    .h(tall(self.height))
                    .child(build(now))
                    .at(now.shift as f32),
            );
        }
        if now.soft > 0.0 {
            let mut clear = self.behind;
            clear.a = 0.0;
            panel = panel.child(
                div()
                    .absolute()
                    .left(z(0.0))
                    .bottom(z(0.0))
                    .w_full()
                    .h(z((now.soft as f32).min(now.room as f32)))
                    .bg(linear_gradient(
                        180.0,
                        linear_color_stop(clear, 0.0),
                        linear_color_stop(self.behind, 1.0),
                    )),
            );
        }
        panel
    }
}
