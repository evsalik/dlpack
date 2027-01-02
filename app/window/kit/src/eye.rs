//! The eye behind a row's name, which opens the picture of a setting under the row.

use std::rc::Rc;

use gpui::{App, ElementId, IntoElement, RenderOnce, Role, SharedString, Window, div, prelude::*};

use crate::paint::{Brush, painted, stroke};
use crate::reader::Reader;
use crate::root::{Touch, ring, stop};
use crate::scale::{Place, tall, z};
use crate::state::{Key, Kit};
use crate::theme::{FILL, Fade, INK, MID, col, mix, thinned};

const LIT: u64 = 0xe701;
const CAN: u64 = 0xe702;

/// What cannot be pressed now is this strong, as a switch that waits.
const WAITS: f32 = 0.35;
/// The plate starts this far under the place a row gives to what is behind its name, and is this
/// high. What can be pressed is as high as the row.
const TOP: f32 = 3.0;
const HIGH: f32 = 28.0;
const RADIUS: f32 = 7.0;
/// What can be pressed reaches this far beside the plate.
const BESIDE: f32 = 6.0;
/// And it ends this far before something else there: a choice answers 1 px before its plate, and both are put on whole
/// pixels of the screen, each by itself.
const CLEAR: f32 = 4.0;
const ROW: f32 = 42.0;
/// From the row's top to what is behind its name.
const ROW_TOP: f32 = 5.0;

type Press = Rc<dyn Fn(&mut Window, &mut App)>;

/// An eye on a plate, for `.after_name(eye, Eye::WIDTH)` of a row. It keeps its press to itself: in
/// a row that is a switch it does not flip it. One Tab stop of its own.
#[derive(IntoElement)]
pub struct Eye {
    id: ElementId,
    label: SharedString,
    open: bool,
    waiting: bool,
    free: Option<f32>,
    fade: Fade,
    on_press: Option<Press>,
}

impl Eye {
    pub const WIDTH: f32 = 32.0;

    /// `label` is what a screen reader says: "See Lighting in the game".
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            open: false,
            waiting: false,
            free: None,
            fade: Fade::none(),
            on_press: None,
        }
    }
    /// What it opens is open: it is lit.
    pub fn open(mut self, open: bool) -> Self {
        self.open = open;
        self
    }
    /// Its row waits for another switch: dimmed, and not to be pressed.
    pub fn waiting(mut self, waiting: bool) -> Self {
        self.waiting = waiting;
        self
    }
    /// The plate of something else that is pressed begins this far behind its own. Less than 0: before its own ends.
    pub fn free(mut self, free: Option<f32>) -> Self {
        self.free = free;
        self
    }
    pub fn fade(mut self, fade: Fade) -> Self {
        self.fade = fade;
        self
    }
    pub fn on_press(mut self, f: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_press = Some(Rc::new(f));
        self
    }
}

/// The eye itself, 18 x 14 with its middle at `x`, `y`.
fn draw(b: &mut Brush, x: f32, y: f32, colour: gpui::Rgba) {
    let s = b.s;
    let (left, top) = (b.x + (x - 9.0) * s, b.y + (y - 7.0) * s);
    let p = |x: f32, y: f32| gpui::point(gpui::px(left + x * s), gpui::px(top + y * s));
    let mut lid = stroke(1.5 * s);
    lid.move_to(p(1.2, 7.0));
    lid.cubic_bezier_to(p(9.0, 1.8), p(3.0, 3.6), p(5.8, 1.8));
    lid.cubic_bezier_to(p(16.8, 7.0), p(12.2, 1.8), p(15.0, 3.6));
    lid.cubic_bezier_to(p(9.0, 12.2), p(15.0, 10.4), p(12.2, 12.2));
    lid.cubic_bezier_to(p(1.2, 7.0), p(5.8, 12.2), p(3.0, 10.4));
    lid.close();
    if let Ok(path) = lid.build() {
        b.window.paint_path(path, colour);
    }
    b.circle(x, y, 2.4, 1.5, colour);
}

impl RenderOnce for Eye {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let kit = Kit::of(cx);
        let key = Key::new(&self.id);
        let lit = self.open || (kit.hovered(key) && !self.waiting);
        let lit = kit.light(key.part(LIT), lit);
        let can = kit.fade(key.part(CAN), if self.waiting { WAITS } else { 1.0 });
        let fade = Fade {
            share: self.fade.share * can,
            ..self.fade
        };
        let icon = fade.ink(mix(col(MID), col(INK), lit));
        let plate = thinned(fade.ink(col(FILL)), lit);
        let picture = painted(move |b: &mut Brush| {
            b.boxed(0.0, 0.0, Eye::WIDTH, HIGH, RADIUS, plate);
            draw(b, Eye::WIDTH / 2.0, HIGH / 2.0, icon);
        });
        let plate = |inside: gpui::AnyElement| {
            div()
                .absolute()
                .left(z(BESIDE))
                .w(z(Eye::WIDTH))
                .h(tall(HIGH))
                .child(inside)
                .at(ROW_TOP + TOP)
        };
        let right = self.free.map_or(BESIDE, |free| BESIDE.min(free - CLEAR));
        let mut eye = div()
            .id(self.id)
            .role(Role::Button)
            .aria_label(self.label)
            .aria_disabled(self.waiting)
            .absolute()
            .left(z(-BESIDE))
            .w(z(BESIDE + Eye::WIDTH + right))
            .h(tall(ROW))
            .child(plate(picture.into_any_element()));
        if !self.waiting {
            let focus = stop(key, window, cx);
            if focus.ring {
                eye = eye.child(plate(ring(RADIUS, 2.0).into_any_element()));
            }
            let on_press = self.on_press;
            let by_reader = on_press.clone();
            eye = eye
                .track_focus(&focus.handle)
                .reached(&focus.handle)
                .opened_by_reader(Some(self.open), move |window, cx| {
                    if let Some(f) = &by_reader {
                        f(window, cx);
                    }
                })
                .cursor_pointer()
                // the row under it is not pressed with it
                .touch_alone(key, None, cx)
                .on_click(move |_, window, cx| {
                    cx.stop_propagation();
                    if let Some(f) = &on_press {
                        f(window, cx);
                    }
                });
        }
        div()
            .relative()
            .w(z(Eye::WIDTH))
            .h(z(32.0))
            .child(eye.at(-ROW_TOP))
    }
}
