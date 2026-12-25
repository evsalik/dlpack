//! The slider: a knob on a thin track, with the two marks the choices have.

use std::cell::Cell;
use std::rc::Rc;

use gpui::{
    AnyElement, App, Bounds, DispatchPhase, ElementId, FocusHandle, IntoElement, MouseButton, MouseDownEvent,
    MouseMoveEvent, MouseUpEvent, Pixels, RenderOnce, Role, SharedString, Window, canvas, div, prelude::*,
};

use crate::motion::{Bez, FADE_MS, PRESS_MS};
use crate::paint::{Brush, painted};
use crate::plates::row_head;
use crate::reader::{Move, Reader, said};
use crate::root::{Touch, ring, stop};
use crate::scale::{Place, tall, z, zoom};
use crate::state::{Key, Kit};
use crate::switch::{Note, pointed_note, row_light, row_light_strength};
use crate::text::{Type, text};
use crate::theme::{Fade, GOLD, GREY, INK, PANEL, WELL, WHITE, col, mix, thinned};

const KNOB: u64 = 0x5101;
const SCALE: u64 = 0x5102;
const BEST: u64 = 0x5103;
const GAME: u64 = 0x5104;
const LIT: u64 = 0x5105;

/// The knob glides to a click in this time, with [`Bez::SOFT`].
const GLIDE_MS: f64 = 200.0;
/// Under the pointer it follows more closely, and closest where the steps are so small that
/// the pull itself looks smooth.
const PULL_MS: f64 = 100.0;
const PULL_FINE_MS: f64 = 50.0;
/// From this many places on the steps count as small.
const FINE: usize = 12;
/// The marks leave the way of a dragged knob faster than they come back.
const LEAVE_MS: f64 = 100.0;
/// A mark that is not there is a little smaller, too.
const MARK_SMALL: f32 = 0.8;
/// How large the knob is under the pointer, and held.
const KNOB_HOVER: f32 = 1.06;
const KNOB_HELD: f32 = 1.12;
/// The ring's middle while its row is lit.
const RING_LIT: u32 = 0x2c2c2c;

/// Half the knob: its middle stays this far from both ends of the track.
const HALF_KNOB: f32 = 8.0;

/// What is recommended on a slider.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Best {
    /// A mustard dot at this share of the way. It is gone while the knob stands on it.
    At(f32),
    /// A mustard line under the track from one share to the other. It stays, also under the knob.
    Range(f32, f32),
}

type Slide = Rc<dyn Fn(&usize, &mut Window, &mut App)>;

/// A slider with a number of places, 190 x 24. The knob stands where `share` says, which may be
/// between two places: a typed number.
///
/// Two marks, as on the choices: what is recommended ([`Best`]) and a ring at what is in the game
/// now. They are out of the way while the knob is dragged.
#[derive(IntoElement)]
pub struct Slider {
    id: ElementId,
    places: usize,
    share: f32,
    best: Option<Best>,
    in_game: Option<f32>,
    lit: bool,
    called: SharedString,
    value: Option<SharedString>,
    described: Option<SharedString>,
    ends: Option<(f64, f64)>,
    hint: Option<SharedString>,
    fade: Fade,
    on_slide: Option<Slide>,
}

impl Slider {
    pub const WIDTH: f32 = 190.0;
    pub const HEIGHT: f32 = 24.0;

    /// `places`: how many places the knob can be put on, both ends among them.
    pub fn new(id: impl Into<ElementId>, places: usize) -> Self {
        Self {
            id: id.into(),
            places: places.max(2),
            share: 0.0,
            best: None,
            in_game: None,
            lit: false,
            called: SharedString::default(),
            value: None,
            described: None,
            ends: None,
            hint: None,
            fade: Fade::none(),
            on_slide: None,
        }
    }
    /// Where the knob stands, 0 at the left end and 1 at the right.
    pub fn share(mut self, share: f32) -> Self {
        self.share = share.clamp(0.0, 1.0);
        self
    }
    /// The knob stands on this place, from 0.
    pub fn at(self, place: usize) -> Self {
        let last = self.places - 1;
        self.share(place.min(last) as f32 / last as f32)
    }
    pub fn best(mut self, best: Option<Best>) -> Self {
        self.best = best;
        self
    }
    /// Where the ring for what is in the game now stands, 0 to 1. None while that is what is
    /// picked.
    pub fn in_game(mut self, share: Option<f32>) -> Self {
        self.in_game = share;
        self
    }
    /// The row around it is lit: the ring's middle takes the row's light. A [`crate::SliderRow`]
    /// says it itself.
    pub fn lit(mut self, lit: bool) -> Self {
        self.lit = lit;
        self
    }
    /// What a screen reader calls it. A [`crate::SliderRow`] gives its own name.
    pub fn called(mut self, name: impl Into<SharedString>) -> Self {
        self.called = name.into();
        self
    }
    /// The value as a screen reader says it: "75%". A [`crate::SliderRow`] gives its own.
    pub fn value(mut self, value: impl Into<SharedString>) -> Self {
        self.value = Some(value.into());
        self
    }
    /// What a screen reader says about it after its name and value: "recommended 2.1".
    pub fn described(mut self, words: impl Into<SharedString>) -> Self {
        self.described = Some(words.into());
        self
    }
    /// The numbers at the two ends, for a screen reader. Without them it counts the places from 0.
    pub fn ends(mut self, from: f64, to: f64) -> Self {
        self.ends = Some((from, to));
        self
    }
    /// What the foot line says while the slider has the focus.
    pub fn hint(mut self, hint: impl Into<SharedString>) -> Self {
        self.hint = Some(hint.into());
        self
    }
    pub fn fade(mut self, fade: Fade) -> Self {
        self.fade = fade;
        self
    }
    /// Called with the place, from 0, whenever the knob is brought to another one: by a press on
    /// the track, at every step of a drag, and by the arrow keys.
    pub fn on_slide(mut self, f: impl Fn(&usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_slide = Some(Rc::new(f));
        self
    }
}

/// The middle of the knob in px of the design.
fn middle(share: f32) -> f32 {
    HALF_KNOB + (Slider::WIDTH - 2.0 * HALF_KNOB) * share
}

/// The place nearest to `x` px of the design.
fn place_at(x: f32, places: usize) -> usize {
    let share = (x - HALF_KNOB) / (Slider::WIDTH - 2.0 * HALF_KNOB);
    nearest(share, places)
}

/// The place a screen reader moves the knob to from `place`, on a slider whose ends are these numbers.
fn place_moved(to: Move, place: usize, places: usize, (from, until): (f64, f64)) -> usize {
    match to {
        Move::By(steps) => place.saturating_add_signed(steps).min(places - 1),
        Move::To(value) => nearest(((value - from) / (until - from)) as f32, places),
    }
}

fn nearest(share: f32, places: usize) -> usize {
    (share.clamp(0.0, 1.0) * (places - 1) as f32).round() as usize
}

/// Where a key brings the knob from `place`. Page up and down go a tenth of the way.
fn place_after(key: &str, place: usize, places: usize) -> Option<usize> {
    let last = places - 1;
    let page = ((last as f32 / 10.0).round() as usize).max(1);
    Some(match key {
        "left" | "down" => place.saturating_sub(1),
        "right" | "up" => (place + 1).min(last),
        "pagedown" => place.saturating_sub(page),
        "pageup" => (place + page).min(last),
        "home" => 0,
        "end" => last,
        _ => return None,
    })
}

/// The number where the knob stands, without the dust of the share's halving.
fn number_at(share: f32, (from, until): (f64, f64)) -> f64 {
    ((from + (until - from) * f64::from(share)) * 1000.0).round() / 1000.0
}

/// How long the knob takes to where it should be, and along which curve. `steps`: how many a
/// drag has made so far.
fn glide(steps: u32, places: usize) -> (f64, Bez) {
    match (steps, places) {
        (0 | 1, _) => (GLIDE_MS, Bez::SOFT),
        (_, FINE..) => (PULL_FINE_MS, Bez::LINEAR),
        _ => (PULL_MS, Bez::SOFT),
    }
}

impl RenderOnce for Slider {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let kit = Kit::of(cx);
        let key = Key::new(&self.id);
        let (places, fade) = (self.places, self.fade);
        let at = nearest(self.share, places);
        let steps = kit.drag(key).unwrap_or(0);

        let (ms, bez) = glide(steps, places);
        let x = middle(kit.tween(key.part(KNOB), self.share, ms, bez, kit.keys()));
        let size = match (kit.pressed(key), kit.hovered(key)) {
            (true, _) => KNOB_HELD,
            (false, true) => KNOB_HOVER,
            _ => 1.0,
        };
        let size = kit.tween(key.part(SCALE), size, PRESS_MS, Bez::OUT, kit.keys());

        let there = |n: u64, there: bool| {
            let (to, ms) = if there { (1.0, FADE_MS) } else { (0.0, LEAVE_MS) };
            kit.tween(key.part(n), to, ms, Bez::EASE, false)
        };
        let still = steps == 0;
        let dot = match self.best {
            Some(Best::At(share)) => Some(share),
            _ => None,
        };
        let away = there(
            BEST,
            still && dot.is_some_and(|share| nearest(share, places) != at),
        );
        let dot = dot.map(|share| (middle(share), away));
        // a ring that goes fades where it stood
        let stood = kit.last_place(key.part(GAME), self.in_game);
        let here = there(GAME, still && self.in_game.is_some());
        let game = stood.map(|share| (middle(share), here));
        let range = match self.best {
            Some(Best::Range(from, to)) => Some((middle(from), middle(to))),
            _ => None,
        };
        let lit = kit.fade(key.part(LIT), if self.lit { 1.0 } else { 0.0 });

        let (well, grey) = (fade.solid(col(WELL)), fade.solid(col(GREY)));
        let (gold, ink) = (fade.solid(col(GOLD)), fade.solid(col(INK)));
        let inside = fade.solid(mix(col(PANEL), col(RING_LIT), lit));
        // these two have edges on whole pixels, so each has its own true place; the knob glides
        let track = painted(move |b: &mut Brush| {
            b.boxed(0.0, 0.0, Self::WIDTH, 4.0, 0.0, well);
            b.level_line(0.0, x, 0.0, 4.0, grey);
        });
        let under = range.map(|(from, to)| {
            let line = painted(move |b: &mut Brush| b.boxed(from, 0.0, to, 2.0, 1.0, gold));
            line.w_full().h(tall(2.0)).at(22.0)
        });
        let picture = painted(move |b: &mut Brush| {
            let round = |b: &mut Brush, x: f32, r: f32, c| b.rounded(x - r, 12.0 - r, x + r, 12.0 + r, r, c);
            if let Some((x, there)) = game
                && there > 0.001
            {
                let r = HALF_KNOB * (MARK_SMALL + (1.0 - MARK_SMALL) * there);
                round(b, x, r - 0.5, thinned(inside, there));
                b.circle(x, 12.0, r - 0.5, 1.0, thinned(grey, there));
            }
            if let Some((x, there)) = dot
                && there > 0.001
            {
                round(
                    b,
                    x,
                    5.0 * (MARK_SMALL + (1.0 - MARK_SMALL) * there),
                    thinned(gold, there),
                );
            }
            round(b, x, HALF_KNOB * size, ink);
        });

        let focus = stop(key, window, cx);
        if focus.ring
            && let Some(hint) = &self.hint
        {
            kit.set_hint_now(key, hint, window);
        }
        let on_slide = self.on_slide;
        let ends = self.ends.unwrap_or((0.0, (places - 1) as f64));
        let by_reader = on_slide.clone();
        let mut slider = div()
            .id(self.id)
            .role(Role::Slider)
            .aria_label(self.called)
            .aria_min_numeric_value(ends.0)
            .aria_max_numeric_value(ends.1)
            .aria_numeric_value_step((ends.1 - ends.0) / (places - 1) as f64)
            .aria_numeric_value(number_at(self.share, ends))
            .reached(&focus.handle)
            .moved_by_reader(move |to, window, cx| {
                let to = place_moved(to, at, places, ends);
                if to != at
                    && let Some(f) = &by_reader
                {
                    f(&to, window, cx);
                }
            })
            .relative()
            .flex_none()
            .w(z(Self::WIDTH))
            .h(z(Self::HEIGHT))
            .cursor_pointer()
            .track_focus(&focus.handle)
            .child(track.w_full().h(tall(4.0)).at(10.0))
            .children(under)
            .child(picture)
            .child(pointer(
                key,
                self.share,
                places,
                focus.handle.clone(),
                on_slide.clone(),
            ))
            .on_key_down(move |ev, window, cx| {
                let Some(to) = place_after(&ev.keystroke.key, at, places) else {
                    return;
                };
                cx.stop_propagation();
                if to != at
                    && let Some(f) = &on_slide
                {
                    f(&to, window, cx);
                }
            });
        if let Some(value) = self.value {
            slider = slider.aria_value(value);
        }
        if let Some(described) = self.described {
            slider = slider.aria_description(described);
        }
        if focus.ring {
            slider = slider.child(ring(6.0, 3.0));
        }
        slider.touch(key, cx)
    }
}

/// Listens to the pointer for a slider, also beside it while the knob is held.
fn pointer(
    key: Key,
    share: f32,
    places: usize,
    focus: FocusHandle,
    on_slide: Option<Slide>,
) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |bounds: Bounds<Pixels>, _, window, cx| {
            let kit = Kit::of(cx);
            let x_of = move |x: Pixels| f32::from(x - bounds.origin.x) / zoom();
            // where the drag is: more than one step can come between two pictures
            let now = Rc::new(Cell::new(nearest(share, places)));
            let go = {
                let (kit, now) = (kit.clone(), now.clone());
                move |x: f32, window: &mut Window, cx: &mut App| {
                    let to = place_at(x, places);
                    if to != now.replace(to) {
                        kit.step_drag(key);
                        if let Some(f) = &on_slide {
                            f(&to, window, cx);
                        }
                        window.refresh();
                    }
                }
            };
            window.on_mouse_event({
                let (kit, go) = (kit.clone(), go.clone());
                move |ev: &MouseDownEvent, phase, window, cx| {
                    if phase != DispatchPhase::Bubble
                        || ev.button != MouseButton::Left
                        || !bounds.contains(&ev.position)
                    {
                        return;
                    }
                    window.focus(&focus, cx);
                    kit.start_drag(key);
                    window.refresh();
                    let x = x_of(ev.position.x);
                    // a press on the knob takes hold of it, one beside it brings it there
                    if (x - middle(share)).abs() > HALF_KNOB {
                        go(x, window, cx);
                    }
                }
            });
            window.on_mouse_event({
                let (kit, go) = (kit.clone(), go.clone());
                move |ev: &MouseMoveEvent, phase, window, cx| {
                    if phase != DispatchPhase::Capture || kit.drag(key).is_none() {
                        return;
                    }
                    if ev.pressed_button == Some(MouseButton::Left) {
                        go(x_of(ev.position.x), window, cx);
                    } else {
                        // let go outside the window
                        kit.end_drag(key);
                        window.refresh();
                    }
                }
            });
            window.on_mouse_event(move |ev: &MouseUpEvent, phase, window, _| {
                if phase == DispatchPhase::Capture
                    && ev.button == MouseButton::Left
                    && kit.drag(key).is_some()
                {
                    kit.end_drag(key);
                    window.refresh();
                }
            });
        },
    )
    .absolute()
    .size_full()
}

/// A row with a name on the left, a slider on the right and its value or a box behind it. Not a
/// button itself: it only lights up under the pointer. 504 x 42.
#[derive(IntoElement)]
pub struct SliderRow {
    id: ElementId,
    name: SharedString,
    slider: Slider,
    value: Option<SharedString>,
    end: Option<(AnyElement, f32)>,
    notes: Vec<Note>,
    after_name: Option<(AnyElement, f32)>,
    hint: Option<SharedString>,
    fade: Fade,
}

impl SliderRow {
    pub const WIDTH: f32 = 504.0;
    pub const HEIGHT: f32 = 42.0;
    /// The room of a value, "100%".
    const VALUE: f32 = 38.0;
    const GAP: f32 = 12.0;

    pub fn new(id: impl Into<ElementId>, name: impl Into<SharedString>, slider: Slider) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            slider,
            value: None,
            end: None,
            notes: Vec::new(),
            after_name: None,
            hint: None,
            fade: Fade::none(),
        }
    }
    /// The value in words at the right end, "75%".
    pub fn value(mut self, value: impl Into<SharedString>) -> Self {
        self.value = Some(value.into());
        self
    }
    /// Something else at the right end, `width` wide and up to 32 high: a box to type in.
    pub fn end(mut self, element: impl IntoElement, width: f32) -> Self {
        self.end = Some((element.into_any_element(), width));
        self
    }
    pub fn note(mut self, note: Note) -> Self {
        self.notes.push(note);
        self
    }
    /// Something `width` wide right behind the name, as in a [`crate::SwitchRow`].
    pub fn after_name(mut self, element: impl IntoElement, width: f32) -> Self {
        self.after_name = Some((element.into_any_element(), width));
        self
    }
    /// What the foot line says while the pointer or the focus is on the row.
    pub fn hint(mut self, hint: impl Into<SharedString>) -> Self {
        self.hint = Some(hint.into());
        self
    }
    pub fn fade(mut self, fade: Fade) -> Self {
        self.fade = fade;
        self
    }
}

impl RenderOnce for SliderRow {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let kit = Kit::of(cx);
        let key = Key::new(&self.id);
        let fade = self.fade;
        let hovered = kit.hovered(key);
        let light = row_light_strength(&kit, key, hovered, false);
        let hover = kit.fade(key, if hovered { 1.0 } else { 0.0 });
        let name_colour = fade.ink(mix(col(INK), col(WHITE), hover));
        let hint = pointed_note(&kit, key, &self.notes).or(self.hint.clone());

        let mut slider = self.slider.fade(fade).lit(hovered);
        let notes = self.notes.iter().map(|note| &*note.text);
        slider.called = said([&*self.name].into_iter().chain(notes));
        slider.value = slider.value.or(self.value.clone());
        if slider.hint.is_none() {
            slider.hint = self.hint;
        }
        let (end, width) = match (self.end, self.value) {
            (Some((element, width)), _) => (Some(element), width),
            (None, Some(value)) => {
                let ty = Type::BODY.even();
                let w = kit.width(window, &value, ty);
                let words = text(value, ty, fade.ink(col(INK)))
                    .absolute()
                    .right(z(0.0))
                    .at(5.0);
                (Some(words.into_any_element()), w.max(Self::VALUE))
            }
            (None, None) => (None, -Self::GAP),
        };
        let mut row = div()
            .id(self.id)
            .relative()
            .flex_none()
            .w(z(Self::WIDTH))
            .h(z(Self::HEIGHT))
            .child(row_light(light, 1.0, Self::HEIGHT - 2.0, Self::WIDTH))
            .children(row_head(
                key,
                self.name,
                name_colour,
                self.after_name,
                &self.notes,
                fade,
                window,
                cx,
            ))
            .child(
                div()
                    .absolute()
                    .left(z(Self::WIDTH - width - Self::GAP - Slider::WIDTH))
                    .child(slider)
                    .at(9.0),
            );
        if let Some(end) = end {
            row = row.child(
                div()
                    .absolute()
                    .left(z(Self::WIDTH - width))
                    .w(z(width))
                    .h(tall(32.0))
                    .child(end)
                    .at(5.0),
            );
        }
        row.touch_with_hint(key, hint, cx)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // the field of view has 29 places from 1.6 to 3, the voices 4
    #[test]
    fn a_press_finds_its_place() {
        assert_eq!(place_at(8.0, 4), 0);
        assert_eq!(place_at(95.0, 4), 2);
        assert_eq!(place_at(94.0, 4), 1);
        assert_eq!(place_at(182.0, 4), 3);
        // beyond the ends
        assert_eq!(place_at(-300.0, 29), 0);
        assert_eq!(place_at(900.0, 29), 28);
        // every place is found again where its knob stands
        for n in 0..29 {
            assert_eq!(place_at(middle(n as f32 / 28.0), 29), n);
        }
    }

    #[test]
    fn keys_go_as_far_as_the_pages_did() {
        assert_eq!(place_after("right", 3, 29), Some(4));
        assert_eq!(place_after("down", 0, 29), Some(0));
        assert_eq!(place_after("pageup", 3, 29), Some(6));
        assert_eq!(place_after("pagedown", 1, 29), Some(0));
        assert_eq!(place_after("pageup", 0, 4), Some(1));
        assert_eq!(place_after("end", 0, 4), Some(3));
        assert_eq!(place_after("a", 0, 4), None);
    }

    #[test]
    fn a_screen_reader_moves_it_by_numbers() {
        let fov = (1.6, 3.0);
        assert_eq!(place_moved(Move::To(2.1), 0, 29, fov), 10);
        assert_eq!(place_moved(Move::To(9.0), 0, 29, fov), 28);
        assert_eq!(place_moved(Move::By(-1), 0, 29, fov), 0);
        assert_eq!(place_moved(Move::By(1), 28, 29, fov), 28);
        assert_eq!(place_moved(Move::By(1), 1, 4, (0.0, 3.0)), 2);
        for n in 0..29 {
            let value = number_at(n as f32 / 28.0, fov);
            assert_eq!(place_moved(Move::To(value), 5, 29, fov), n);
        }
    }

    #[test]
    fn a_click_glides_and_a_drag_pulls() {
        assert_eq!(glide(0, 4), (200.0, Bez::SOFT));
        // the press itself is the first step
        assert_eq!(glide(1, 29), (200.0, Bez::SOFT));
        assert_eq!(glide(2, 29), (50.0, Bez::LINEAR));
        assert_eq!(glide(9, 4), (100.0, Bez::SOFT));
    }
}
