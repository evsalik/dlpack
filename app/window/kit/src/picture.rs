//! The picture of a setting: the game before and after, parted by a line one drags.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::Arc;

use dlpack_words::tf;
use gpui::{
    AnyElement, App, Bounds, ContentMask, CursorStyle, DispatchPhase, Div, ElementId, FocusHandle,
    IntoElement, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels, RenderImage, RenderOnce,
    Rgba, Role, SharedString, Stateful, Window, canvas, div, point, prelude::*, px, size,
};

use crate::motion::{Bez, FADE_MS};
use crate::paint::{Brush, painted, stroke};
use crate::places::{self, Places};
use crate::reader::{Move, Reader};
use crate::root::{Stop, ring, stop};
use crate::scale::{z, zoom};
use crate::state::{Key, Kit};
use crate::text::{ARCHIVO_500, Type, text};
use crate::theme::{BASE, INK, WELL, col, col_a, thinned};

const LEFT: u64 = 0x91c1;
const RIGHT: u64 = 0x91c2;
const PAIR: u64 = 0x91c3;
const START: u64 = 0x91c4;

const RADIUS: f32 = 9.0;
/// The line and the ring round its handle.
const LINE: u32 = 0xe8e8e8;
const LINE_WIDE: f32 = 2.0;
/// Half the handle, without its ring.
const HANDLE: f32 = 18.0;
/// Where the line starts when nothing else is said.
const MIDDLE: f32 = 0.5;
/// What an arrow key moves the line by.
const STEP: f32 = 0.05;
/// A label: how far from the edges, and how strong the black behind it is.
const EDGE: f32 = 8.0;
const LABEL: u32 = 0x141414;
const LABEL_ALPHA: f32 = 0.85;
const LABEL_TYPE: Type = Type {
    family: ARCHIVO_500,
    size: 13.0,
    line: 20.0,
    even_figures: false,
};

/// One side of a picture: what the game looks like there, and the words on it.
#[derive(Clone)]
pub struct Side {
    /// `None` while it is still being read: the frame is dark there, and it fades in when it comes.
    pub picture: Option<Arc<RenderImage>>,
    pub words: SharedString,
}

impl Side {
    pub fn new(picture: Option<Arc<RenderImage>>, words: impl Into<SharedString>) -> Self {
        Self {
            picture,
            words: words.into(),
        }
    }
}

/// The game as a setting makes it look, 504 wide and 16:9, for a [`crate::GentlePanel`] under the
/// setting's row.
///
/// With [`GamePicture::against`] it has two sides and a line between them that follows the pointer
/// and the arrow keys: until it is moved it stands where [`GamePicture::start`] says, else in the
/// middle. Without, it is one picture that answers nothing. Another picture on a side fades in over
/// the one before; a line that was moved stays.
#[derive(IntoElement)]
pub struct GamePicture {
    id: ElementId,
    name: SharedString,
    left: Side,
    right: Option<Side>,
    beside: Option<SharedString>,
    closer: f32,
    alpha: f32,
    places: Option<Places>,
    start: f32,
}

impl GamePicture {
    pub const WIDTH: f32 = 504.0;

    /// `name` is what a screen reader calls it: "Lighting, before and after".
    pub fn new(id: impl Into<ElementId>, name: impl Into<SharedString>, left: Side) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            left,
            right: None,
            beside: None,
            closer: 1.0,
            alpha: 1.0,
            places: None,
            start: MIDDLE,
        }
    }
    /// Where the line stands as long as nobody has moved it, in percent from the left. None: in the
    /// middle. When this changes, such a line glides there as the places' plate does.
    pub fn start(mut self, percent: Option<u8>) -> Self {
        self.start = percent.map_or(MIDDLE, |p| tidy(f32::from(p) / 100.0));
        self
    }
    /// The places the same setting can be seen at, as words in the upper left corner: `open` is the one
    /// shown, `on_pick` is told the number of another one. Give every place the same `id`: the line stays
    /// where it is.
    pub fn places(
        mut self,
        names: impl IntoIterator<Item = impl Into<SharedString>>,
        open: usize,
        on_pick: impl Fn(usize, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.places = Some(Places {
            names: names.into_iter().map(Into::into).collect(),
            open,
            on_pick: Rc::new(on_pick),
        });
        self
    }
    /// Which place's name of the picture `id` the pointer is on.
    pub fn pointed_place(kit: &Kit, id: &ElementId, count: usize) -> Option<usize> {
        (0..count).find(|n| kit.hovered(places::name_key(id, *n)))
    }
    /// What it is compared with: right of the line.
    pub fn against(mut self, right: Side) -> Self {
        self.right = Some(right);
        self
    }
    /// Words in the right corner of one picture that has no other side: "No picture of 3".
    pub fn beside(mut self, words: impl Into<SharedString>) -> Self {
        self.beside = Some(words.into());
        self
    }
    /// The picture is this many times as large as the frame, in width and in height, and shows its
    /// middle: a smaller field of view is cut out of the widest one.
    pub fn closer(mut self, closer: f32) -> Self {
        self.closer = closer.max(1.0);
        self
    }
    /// How much it is there: `reveal.alpha` of the panel it is in.
    pub fn alpha(mut self, alpha: f32) -> Self {
        self.alpha = alpha.clamp(0.0, 1.0);
        self
    }

    /// Its height in px of the design: 283.5, made whole on this window's screen.
    pub fn height(window: &Window) -> f32 {
        whole_height(zoom(), window.scale_factor())
    }
}

/// What it remembers while it is drawn.
struct Memory {
    /// Where the player has put the line, 0 at the left edge and 1 at the right one.
    moved: Cell<Option<f32>>,
    /// Where it belongs while that is nowhere.
    start: Cell<f32>,
    halves: RefCell<[Half; 2]>,
    /// Where a press is the plate of places' and not the line's.
    plate: Rc<Cell<Option<Bounds<Pixels>>>>,
}

impl Memory {
    /// Where the line is, or is on its way to.
    fn line(&self) -> f32 {
        self.moved.get().unwrap_or(self.start.get())
    }
}

/// One side's pictures, the newest on top, with how much each is there.
#[derive(Default)]
struct Half(Vec<(Arc<RenderImage>, f32)>);

impl Half {
    /// What is to be painted when `picture` is the one to show and is `share` there. While it is
    /// missing the one before stays.
    fn layers(&mut self, picture: Option<&Arc<RenderImage>>, share: f32) -> Vec<(Arc<RenderImage>, f32)> {
        if let Some(picture) = picture
            && self.0.last().is_none_or(|(top, _)| top != picture)
        {
            self.0.push((picture.clone(), share));
        }
        if let Some(top) = self.0.last_mut() {
            top.1 = share;
        }
        // nothing shows through what is fully there
        if let Some(covers) = self.0.iter().rposition(|(_, share)| *share >= 1.0) {
            self.0.drain(..covers);
        }
        self.0.clone()
    }
}

/// The height of the frame in px of the design, so that it is a whole number of screen pixels.
fn whole_height(zoom: f32, scale: f32) -> f32 {
    let screen = zoom * scale;
    (GamePicture::WIDTH * 9.0 / 16.0 * screen).round() / screen
}

/// Where the line is, in window pixels: on the edge between two screen pixels.
fn cut_at(left: f32, width: f32, share: f32, scale: f32) -> f32 {
    ((left + width * share) * scale).round() / scale
}

/// Both sides of the thin line, `wide` pixels of the screen, around the cut. At either end of the picture it
/// stays inside the frame as a whole: half of it would be cut off there.
fn line_at(cut: f32, left: f32, width: f32, wide: f32, scale: f32) -> (f32, f32) {
    let wide = wide / scale;
    let x = cut - (wide * scale / 2.0).floor() / scale;
    let x = x.min(left + width - wide).max(left);
    (x, x + wide)
}

/// Which share of the frame is left of `x`.
fn share_at(x: f32, left: f32, width: f32) -> f32 {
    ((x - left) / width).clamp(0.0, 1.0)
}

/// Where a key brings the line.
fn share_after(key: &str, share: f32) -> Option<f32> {
    let to = match key {
        "left" => share - STEP,
        "right" => share + STEP,
        "home" => 0.0,
        "end" => 1.0,
        _ => return None,
    };
    Some(tidy(to))
}

/// A share of the frame, without the dust of adding twentieths.
fn tidy(share: f32) -> f32 {
    (share.clamp(0.0, 1.0) * 1000.0).round() / 1000.0
}

/// How far the frame's round corner cuts into its height at `x` from its left edge.
fn corner(x: f32, width: f32, radius: f32) -> f32 {
    let from_edge = x.min(width - x).clamp(0.0, radius);
    let in_from = radius - from_edge;
    radius - (radius * radius - in_from * in_from).sqrt()
}

fn area(x0: f32, y0: f32, x1: f32, y1: f32) -> Bounds<Pixels> {
    Bounds::new(point(px(x0), px(y0)), size(px(x1 - x0), px(y1 - y0)))
}

/// Where a picture is that is `closer` times as large as the frame and shows its middle there.
fn around(frame: Bounds<Pixels>, closer: f32) -> Bounds<Pixels> {
    let whole = size(frame.size.width * closer, frame.size.height * closer);
    Bounds::centered_at(frame.center(), whole)
}

/// The part of the frame a picture is seen in.
#[derive(Clone, Copy)]
enum Part {
    All,
    /// Left of the line, or right of it.
    Left(f32),
    Right(f32),
}

/// One picture in the frame. Both sides have the frame's own bounds and are cut at the line by a
/// mask, so a house edge runs through the line without a step.
fn layer(picture: Arc<RenderImage>, alpha: f32, closer: f32, part: Part) -> AnyElement {
    let picture = painted(move |b: &mut Brush| {
        let (x0, x1) = (b.x, b.x + b.w);
        let seen = match part {
            Part::All => (x0, x1),
            Part::Left(share) => (x0, cut_at(x0, b.w, share, b.f)),
            Part::Right(share) => (cut_at(x0, b.w, share, b.f), x1),
        };
        if seen.1 <= seen.0 {
            return;
        }
        let frame = area(x0, b.y, x1, b.y + b.h);
        let whole = around(frame, closer);
        let mask = ContentMask {
            bounds: area(seen.0, b.y, seen.1, b.y + b.h),
        };
        let radius = px(RADIUS * b.s).into();
        b.window.with_content_mask(Some(mask), |window| {
            // a picture the graphics card has no room for is not there; the frame stays dark
            let _ = window.paint_image(frame, whole, radius, picture, 0, false);
        });
    });
    div()
        .absolute()
        .size_full()
        .opacity(alpha)
        .child(picture)
        .into_any_element()
}

/// The line and its handle.
fn line(b: &mut Brush, share: f32, alpha: f32) {
    let (white, s) = (thinned(col(LINE), alpha), b.s);
    let cut = cut_at(b.x, b.w, share, b.f);
    let (x0, x1) = line_at(cut, b.x, b.w, (LINE_WIDE * s * b.f).round().max(1.0), b.f);
    let frame = area(b.x, b.y, b.x + b.w, b.y + b.h);
    let short = corner((x0 - b.x).min(b.w - (x1 - b.x)), b.w, RADIUS * s);
    let middle = (cut - b.x, b.h / 2.0);
    b.window
        .with_content_mask(Some(ContentMask { bounds: frame }), |window| {
            window.paint_quad(gpui::fill(area(x0, b.y + short, x1, b.y + b.h - short), white));
            let mut b = Brush { window, ..*b };
            let (x, y) = (middle.0 / s, middle.1 / s);
            let (dark, r) = (thinned(col_a(BASE, 0.92), alpha), HANDLE);
            b.rounded(x - r, y - r, x + r, y + r, r, dark);
            b.circle(x, y, r + 1.0, 2.0, white);
            for way in [-1.0, 1.0] {
                let p = |dx: f32, dy: f32| point(px(b.x + (x + way * dx) * s), px(b.y + (y + dy) * s));
                let mut arrow = stroke(1.5 * s);
                arrow.move_to(p(3.0, -3.5));
                arrow.line_to(p(6.5, 0.0));
                arrow.line_to(p(3.0, 3.5));
                if let Ok(path) = arrow.build() {
                    b.window.paint_path(path, white);
                }
            }
        });
}

/// The words in a lower corner.
fn label(words: SharedString, most: f32, alpha: f32) -> gpui::Div {
    let ink = |c: Rgba| thinned(c, alpha);
    div()
        .absolute()
        .bottom(z(EDGE))
        .max_w(z(most))
        .px(z(8.0))
        .py(z(2.0))
        .rounded(z(6.0))
        .bg(ink(col_a(LABEL, LABEL_ALPHA)))
        .child(text(words, LABEL_TYPE, ink(col(INK))).truncate())
}

impl RenderOnce for GamePicture {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let kit = Kit::of(cx);
        let key = Key::new(&self.id);
        let memory = window.use_keyed_state(self.id.clone(), cx, |_, _| {
            Rc::new(Memory {
                moved: Cell::default(),
                start: Cell::new(MIDDLE),
                halves: RefCell::default(),
                plate: Rc::default(),
            })
        });
        let memory = memory.read(cx).clone();
        let height = GamePicture::height(window);
        let alpha = self.alpha;
        memory.start.set(self.start);
        // the start follows as the places' plate does; asked in px, which its bounce is measured in
        let at = self.start * Self::WIDTH;
        let (l, r) = kit.strip(key.part(START), at, at);
        let share = memory.moved.get().unwrap_or((l + r) / 2.0 / Self::WIDTH);

        let pair = if self.right.is_some() { 1.0 } else { 0.0 };
        let pair = kit.fade_keys(key.part(PAIR), pair);
        let mut halves = memory.halves.borrow_mut();
        let mut layers = |half: usize, part: u64, picture: Option<&Arc<RenderImage>>| {
            let half = &mut halves[half];
            let top = picture.or(half.0.last().map(|(top, _)| top));
            let what = top.map_or(0, |top| top.id.0 as u64 + 1);
            let ms = kit.since_change(key.part(part), what);
            let there = ms.map_or(1.0, |ms| Bez::EASE.at((ms / FADE_MS).min(1.0)) as f32);
            half.layers(picture, there)
        };
        let left = layers(0, LEFT, self.left.picture.as_ref());
        let right = self.right.as_ref().and_then(|side| side.picture.as_ref());
        let mut right = layers(1, RIGHT, right);
        if pair <= 0.0 {
            right.clear();
            halves[1] = Half::default();
        }
        drop(halves);

        // while the other side comes or goes, this one lies under all of it
        let under = if pair < 1.0 { Part::All } else { Part::Left(share) };
        let closer = self.closer;
        // before the line's own stop: Tab comes to the places first
        let plate = match self.places {
            Some(places) => {
                let covered = memory.plate.clone();
                let id = &self.id;
                Some(places::plate(key, id, places, alpha, covered, window, cx))
            }
            None => {
                memory.plate.set(None);
                None
            }
        };
        let mut frame =
            div()
                .id(self.id.clone())
                .relative()
                .flex_none()
                .w(z(Self::WIDTH))
                .h(z(height))
                .child(painted(move |b: &mut Brush| {
                    let (w, h) = (b.w / b.s, b.h / b.s);
                    b.boxed(0.0, 0.0, w, h, RADIUS, thinned(col(WELL), alpha));
                }))
                .children(
                    left.into_iter()
                        .map(|(picture, there)| layer(picture, there * alpha, closer, under)),
                )
                .children(right.into_iter().map(|(picture, there)| {
                    layer(picture, there * alpha * pair, closer, Part::Right(share))
                }));
        if pair > 0.0 {
            frame = frame.child(painted(move |b: &mut Brush| line(b, share, alpha * pair)));
        }

        let both = self.right.is_some() || self.beside.is_some();
        let most = Self::WIDTH / if both { 2.0 } else { 1.0 } - if both { 14.0 } else { 16.0 };
        let left = self.left.words;
        frame = frame.child(label(left.clone(), most, alpha).left(z(EDGE)));
        let Some(right) = self.right else {
            if let Some(words) = self.beside {
                frame = frame.child(label(words, most, alpha).right(z(EDGE)));
            }
            return frame
                .children(plate)
                .role(Role::Image)
                .aria_label(SharedString::from(format!("{} {left}", self.name)));
        };
        let right = right.words;
        frame = frame.child(label(right.clone(), most, alpha).right(z(EDGE)));

        let focus = stop(key, window, cx);
        // with places, a layer over them is the slider: Tab comes to what is before it in the window first
        let Some(plate) = plate else {
            return slider(frame, self.name, (left, right), key, memory, focus)
                .cursor(CursorStyle::ResizeLeftRight);
        };
        let over = div().id("line").absolute().left(z(0.0)).top(z(0.0)).size_full();
        frame
            .cursor(CursorStyle::ResizeLeftRight)
            .child(plate)
            .child(slider(over, self.name, (left, right), key, memory, focus))
    }
}

/// Makes `on` the line's slider: its stop for Tab, its keys, what a screen reader is told of it, and the
/// listener to the pointer.
fn slider(
    mut on: Stateful<Div>,
    name: SharedString,
    (left, right): (SharedString, SharedString),
    key: Key,
    memory: Rc<Memory>,
    focus: Stop,
) -> Stateful<Div> {
    if focus.ring {
        on = on.child(ring(RADIUS, -2.0));
    }
    let share = memory.line();
    let by_reader = memory.clone();
    // a test drags the line by this name
    crate::boxes::spotted(on, key)
        .role(Role::Slider)
        .reached(&focus.handle)
        .moved_by_reader(move |to, _, _| {
            let share = match to {
                Move::By(steps) => by_reader.line() + steps as f32 * STEP,
                Move::To(value) => value as f32 / 100.0,
            };
            by_reader.moved.set(Some(tidy(share)));
        })
        .aria_label(name)
        .aria_min_numeric_value(0.0)
        .aria_max_numeric_value(100.0)
        .aria_numeric_value_step(f64::from(STEP * 100.0))
        .aria_numeric_value(f64::from((share * 100.0).round()))
        // Windows has a slider say this and not its number
        .aria_value(SharedString::from(tf!(
            "{percent}%, {left} left, {right} right",
            percent = (share * 100.0).round(),
            left = left,
            right = right
        )))
        .track_focus(&focus.handle)
        .child(pointer(key, memory.clone(), focus.handle))
        .on_key_down(move |ev, window, cx| {
            if ev.keystroke.modifiers.modified() {
                return;
            }
            if let Some(to) = share_after(&ev.keystroke.key, memory.line()) {
                cx.stop_propagation();
                memory.moved.set(Some(to));
                window.refresh();
            }
        })
}

/// Listens to the pointer: a press brings the line there, and it follows until the button is let
/// go, also beside the picture.
fn pointer(key: Key, memory: Rc<Memory>, focus: FocusHandle) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |bounds: Bounds<Pixels>, _, window, cx| {
            let kit = Kit::of(cx);
            // while its panel opens only the uncovered part can be pressed
            let there = bounds.intersect(&window.content_mask().bounds);
            let line = memory.clone();
            let go = move |x: Pixels, window: &mut Window| {
                let to = share_at(
                    f32::from(x),
                    f32::from(bounds.left()),
                    f32::from(bounds.size.width),
                );
                if line.moved.replace(Some(to)) != Some(to) {
                    window.refresh();
                }
            };
            window.on_mouse_event({
                let (kit, go) = (kit.clone(), go.clone());
                let memory = memory.clone();
                move |ev: &MouseDownEvent, phase, window, cx| {
                    let on_plate = memory.plate.get().is_some_and(|p| p.contains(&ev.position));
                    if phase == DispatchPhase::Bubble
                        && ev.button == MouseButton::Left
                        && there.contains(&ev.position)
                        && !on_plate
                    {
                        window.focus(&focus, cx);
                        kit.start_drag(key);
                        go(ev.position.x, window);
                    }
                }
            });
            window.on_mouse_event({
                let kit = kit.clone();
                move |ev: &MouseMoveEvent, phase, window, _| {
                    if phase != DispatchPhase::Capture || kit.drag(key).is_none() {
                        return;
                    }
                    if ev.pressed_button == Some(MouseButton::Left) {
                        go(ev.position.x, window);
                    } else {
                        // let go outside the window
                        kit.end_drag(key);
                    }
                }
            });
            window.on_mouse_event(move |ev: &MouseUpEvent, phase, _, _| {
                if phase == DispatchPhase::Capture && ev.button == MouseButton::Left {
                    kit.end_drag(key);
                }
            });
        },
    )
    .absolute()
    .size_full()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_thin_line_is_whole_at_both_ends() {
        // a frame of 300 at 20, on a screen of 150 %: the line is 3 pixels, 2 wide
        assert_eq!(line_at(20.0, 20.0, 300.0, 3.0, 1.5), (20.0, 22.0));
        assert_eq!(line_at(320.0, 20.0, 300.0, 3.0, 1.5), (318.0, 320.0));
        // in between it has the cut in its middle pixel
        assert_eq!(line_at(120.0, 20.0, 300.0, 2.0, 1.0), (119.0, 121.0));
    }

    #[test]
    fn the_cut_is_on_a_whole_screen_pixel() {
        // 150 %: 504 px of the design are 504 window pixels and 756 on the screen
        for share in [0.0, 0.1234, 0.5, 0.777, 1.0] {
            let cut = cut_at(28.0, 504.0, share, 1.5);
            assert!((cut * 1.5).fract().abs() < 1e-3, "{share}: {cut}");
            assert!((cut - (28.0 + 504.0 * share)).abs() <= 0.5 / 1.5 + 1e-4);
        }
        // the ends are the frame's own edges
        assert_eq!(cut_at(28.0, 504.0, 0.0, 1.0), 28.0);
        assert_eq!(cut_at(28.0, 504.0, 1.0, 1.0), 532.0);
    }

    #[test]
    fn the_pointer_stops_at_both_ends() {
        assert_eq!(share_at(280.0, 28.0, 504.0), 0.5);
        assert_eq!(share_at(-90.0, 28.0, 504.0), 0.0);
        assert_eq!(share_at(900.0, 28.0, 504.0), 1.0);
    }

    #[test]
    fn keys_move_the_line_by_a_twentieth() {
        assert_eq!(share_after("right", 0.5), Some(0.55));
        assert_eq!(share_after("left", 0.5), Some(0.45));
        assert_eq!(share_after("left", 0.02), Some(0.0));
        assert_eq!(share_after("right", 0.98), Some(1.0));
        assert_eq!(share_after("home", 0.5), Some(0.0));
        assert_eq!(share_after("end", 0.5), Some(1.0));
        assert_eq!(share_after("up", 0.5), None);
    }

    #[test]
    fn the_frame_is_sixteen_to_nine_and_whole_pixels_high() {
        assert_eq!(whole_height(1.0, 1.0), 284.0);
        // 425.25 screen pixels
        assert_eq!(whole_height(1.0, 1.5) * 1.5, 425.0);
        assert_eq!((whole_height(1.5, 1.25) * 1.5 * 1.25).round(), 532.0);
    }

    #[test]
    fn a_smaller_field_of_view_is_cut_by_the_same_factor_both_ways() {
        // 2.4 of 3: four fifths of the picture fill the frame, in width and in height
        let frame = area(28.0, 100.0, 532.0, 384.0);
        let whole = around(frame, 3.0 / 2.4);
        let share = |part: Pixels, all: Pixels| f32::from(part) / f32::from(all);
        assert!((share(frame.size.width, whole.size.width) - 0.8).abs() < 1e-5);
        assert!((share(frame.size.height, whole.size.height) - 0.8).abs() < 1e-5);
        assert_eq!(whole.center(), frame.center());
        assert_eq!(around(frame, 1.0), frame);
    }

    #[test]
    fn the_line_does_not_stand_out_of_the_round_corners() {
        // in the middle it is as high as the frame, at the very edge as short as the straight side
        assert_eq!(corner(200.0, 504.0, 9.0), 0.0);
        assert_eq!(corner(0.0, 504.0, 9.0), 9.0);
        assert_eq!(corner(504.0, 504.0, 9.0), 9.0);
        assert!(corner(3.0, 504.0, 9.0) > 2.0 && corner(3.0, 504.0, 9.0) < 3.0);
    }

    #[test]
    fn another_picture_comes_over_the_one_before() {
        let mut half = Half::default();
        let (a, b) = (shot(), shot());
        assert!(half.layers(Some(&a), 1.0) == [(a.clone(), 1.0)]);
        // the next is being read: the one there is stays
        assert!(half.layers(None, 1.0) == [(a.clone(), 1.0)]);
        assert!(half.layers(Some(&b), 0.25) == [(a.clone(), 1.0), (b.clone(), 0.25)]);
        // turned round half way: what was half there stays so under the next
        assert!(half.layers(Some(&a), 0.5) == [(a.clone(), 1.0), (b.clone(), 0.25), (a.clone(), 0.5)]);
        assert!(half.layers(Some(&b), 1.0) == [(b.clone(), 1.0)]);
        // nothing holds the old one any more, so its owner can let go of it
        assert_eq!(Arc::strong_count(&a), 1);
    }

    fn shot() -> Arc<RenderImage> {
        let frame = gpui::ImageFrame::from_bgra(1, 1, vec![0; 4], Default::default()).unwrap();
        Arc::new(RenderImage::from_frames([frame]))
    }
}
