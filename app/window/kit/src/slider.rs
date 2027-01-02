//! The slider: a knob on a thin track, with the two marks the choices have.

use std::cell::Cell;
use std::rc::Rc;

use gpui::{
    AnyElement, App, Bounds, DispatchPhase, ElementId, FocusHandle, IntoElement, MouseButton, MouseDownEvent,
    MouseMoveEvent, MouseUpEvent, Pixels, RenderOnce, Role, SharedString, Window, canvas, div, prelude::*,
};

use crate::link::Posed;
use crate::motion::{Bez, FADE_MS, PRESS_MS};
use crate::paint::{Brush, painted};
use crate::plates::row_head;
use crate::reader::{Move, Reader, said};
use crate::root::{Touch, ring, stop};
use crate::scale::{Place, tall, z, zoom};
use crate::state::{Key, Kit};
use crate::switch::{Note, pointed_note, row_area, row_light, row_light_strength};
use crate::text::{Type, text};
use crate::theme::{ACCENT_INK, Fade, GREY, INK, LINE, MID, PANEL, WELL, WHITE, col, mix, thinned};

const KNOB: u64 = 0x5101;
const SCALE: u64 = 0x5102;
const BEST: u64 = 0x5103;
const GAME: u64 = 0x5104;
const LIT: u64 = 0x5105;

/// The knob glides to a click in this time, with [`Bez::SOFT`]. Held and pulled it is under the pointer, and
/// let go it is on its place after [`PRESS_MS`].
const GLIDE_MS: f64 = 200.0;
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
/// How far past both ends of the track, and over and under its box, the slider answers: a knob at an end can be
/// taken from both sides, and a row 42 high is pressed as a whole.
const BESIDE: f32 = 8.0;
const OVER: f32 = 9.0;
/// The tick at a labelled place.
const TICK: (f32, f32) = (2.0, 6.0);
/// Two labels have at least this much free between them.
const LABEL_FREE: f32 = 8.0;
/// The names a test knows the words under a track by.
const SPOT: u64 = 1000;
/// How near a caught place the pointer is taken there: this share of the track, or this share of a step
/// where the places lie further apart.
const CATCH_SHARE: f32 = 0.012;
const CATCH_STEP: f32 = 0.6;

/// What is recommended on a slider.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Best {
    /// A dot in the accent at this share of the way. It is gone while the knob stands on it.
    At(f32),
    /// A line in the accent under the track from one share to the other. It stays, also under the knob.
    Range(f32, f32),
}

type Slide = Rc<dyn Fn(&usize, &mut Window, &mut App)>;
type Digit = Rc<dyn Fn(&char, &mut Window, &mut App)>;

/// Words under one place of a slider, with a tick on the track there (none at the two ends of the
/// track, under the knob's own place). A press on the words brings the knob there.
#[derive(Clone, Debug, PartialEq)]
pub struct Label {
    place: usize,
    words: SharedString,
    unnamed: bool,
}

impl Label {
    pub fn new(place: usize, words: impl Into<SharedString>) -> Self {
        Self {
            place,
            words: words.into(),
            unnamed: false,
        }
    }
    /// It names no choice, only where the numbers end: the first to go where words come too close.
    pub fn unnamed(mut self) -> Self {
        self.unnamed = true;
        self
    }
}

/// Where the knob stands: said as a place, or as a share of the way.
#[derive(Clone, Copy)]
enum Stands {
    Place(usize),
    Share(f32),
}

/// How the places lie on the track.
#[derive(Clone, Copy)]
struct Track {
    places: usize,
    /// All places but the last lie evenly on the way up to this share, the last one at its end.
    apart: Option<f32>,
}

impl Track {
    fn share_of(self, place: usize) -> f32 {
        let last = self.places - 1;
        let place = place.min(last);
        match self.apart {
            Some(end) if place < last => end * place as f32 / (last - 1).max(1) as f32,
            Some(_) => 1.0,
            None => place as f32 / last as f32,
        }
    }
    /// The place nearest to a share of the way.
    fn nearest(self, share: f32) -> usize {
        let last = self.places - 1;
        match self.apart {
            Some(end) if share >= (end + 1.0) / 2.0 => last,
            Some(end) => nearest(share / end, last),
            None => nearest(share, self.places),
        }
    }
}

/// A slider with a number of places, 190 x 24. The knob stands where `share` says, which may be
/// between two places: a typed number.
///
/// Two marks, as on the choices: what is recommended ([`Best`]) and a ring at what is in the game
/// now. They are out of the way while the knob is dragged.
#[derive(IntoElement)]
pub struct Slider {
    id: ElementId,
    places: usize,
    stands: Stands,
    apart: Option<f32>,
    width: f32,
    page: Option<usize>,
    labels: Vec<Label>,
    labels_hidden: bool,
    posed: Option<Posed>,
    on_digit: Option<Digit>,
    catch: Vec<usize>,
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
    /// How far under the slider's top its labels begin.
    pub const LABELS_TOP: f32 = 27.0;
    /// How high a slider with [`Slider::labels`] is, labels and all.
    pub const LABELED_HEIGHT: f32 = Self::LABELS_TOP + Type::NOTE.line;

    /// `places`: how many places the knob can be put on, both ends among them.
    pub fn new(id: impl Into<ElementId>, places: usize) -> Self {
        Self {
            id: id.into(),
            places: places.max(2),
            stands: Stands::Share(0.0),
            apart: None,
            width: Self::WIDTH,
            page: None,
            labels: Vec::new(),
            labels_hidden: false,
            posed: None,
            on_digit: None,
            catch: Vec::new(),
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
        self.stands = Stands::Share(share.clamp(0.0, 1.0));
        self
    }
    /// The knob stands on this place, from 0.
    pub fn at(mut self, place: usize) -> Self {
        self.stands = Stands::Place(place.min(self.places - 1));
        self
    }
    /// Another width than [`Slider::WIDTH`].
    pub fn width(mut self, width: f32) -> Self {
        self.width = width;
        self
    }
    /// The last place stands apart at the right end, a stop of its own: all the others lie evenly
    /// from the left end up to `end` of the way (0.72), and between there and the last one the knob
    /// goes to the nearer. [`Slider::ends`] are then the numbers of the first place and of the last
    /// but one.
    pub fn apart(mut self, end: f32) -> Self {
        self.apart = Some(end.clamp(0.01, 1.0));
        self
    }
    /// Where a place lies on the track, 0 to 1: what [`Best`] and [`Slider::in_game`] take. After
    /// [`Slider::apart`].
    pub fn share_of(&self, place: usize) -> f32 {
        self.track().share_of(place)
    }
    fn track(&self) -> Track {
        Track {
            places: self.places,
            apart: self.apart,
        }
    }
    /// Page up and down go this many places. Without it, a tenth of the way.
    pub fn page(mut self, places: usize) -> Self {
        self.page = Some(places.max(1));
        self
    }
    /// Words under places of the track, in the order of the track. The slider is then
    /// [`Slider::LABELED_HEIGHT`] high. The first one at the left end begins there, the last one at
    /// the right end ends there, the others stand in the middle under their place. Where two come
    /// closer than 8, one goes: an unnamed one first, then one in the middle.
    pub fn labels(mut self, labels: impl IntoIterator<Item = Label>) -> Self {
        self.labels = labels.into_iter().collect();
        self
    }
    /// The words are not shown, their ticks and their room stay: something else is said there.
    pub fn labels_hidden(mut self, hidden: bool) -> Self {
        self.labels_hidden = hidden;
        self
    }
    /// Called when a digit is typed while the slider has the keyboard.
    pub fn on_digit(mut self, f: impl Fn(&char, &mut Window, &mut App) + 'static) -> Self {
        self.on_digit = Some(Rc::new(f));
        self
    }
    /// Held in one state, for the gallery's picture.
    #[doc(hidden)]
    pub fn posed(mut self, posed: Option<Posed>) -> Self {
        self.posed = posed;
        self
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
    /// Places the knob catches on: a press or a drag that comes near one puts it there. The keys go past
    /// them like past any other place.
    pub fn catching(mut self, places: impl IntoIterator<Item = usize>) -> Self {
        self.catch = places.into_iter().collect();
        self
    }
    /// Called with the place, from 0, whenever the knob is brought to another one: by a press on
    /// the track, at every step of a drag, and by the arrow keys.
    pub fn on_slide(mut self, f: impl Fn(&usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_slide = Some(Rc::new(f));
        self
    }
}

/// The middle of the knob in px of the design, on a track `width` wide.
fn middle(share: f32, width: f32) -> f32 {
    HALF_KNOB + (width - 2.0 * HALF_KNOB) * share
}

/// The place nearest to `x` px of the design.
fn place_at(x: f32, width: f32, track: Track) -> usize {
    track.nearest((x - HALF_KNOB) / (width - 2.0 * HALF_KNOB))
}

/// The place a pointer at `x` brings the knob to: one of `catch` when it is within a hundredth of the track
/// or most of a step of it, else the nearest.
fn caught(x: f32, width: f32, track: Track, catch: &[usize]) -> usize {
    let length = width - 2.0 * HALF_KNOB;
    let step = length * track.share_of(1);
    let near = (CATCH_SHARE * length).max(CATCH_STEP * step);
    let off = |place: &usize| (x - middle(track.share_of(*place), width)).abs();
    let close = catch
        .iter()
        .filter(|p| off(p) <= near)
        .min_by(|a, b| off(a).total_cmp(&off(b)));
    close.copied().unwrap_or_else(|| place_at(x, width, track))
}

/// A label as it would be drawn: its left edge and width, and whether it is unnamed.
#[derive(Clone, Copy)]
struct Spot {
    left: f32,
    width: f32,
    unnamed: bool,
}

/// Which labels are shown, given from left to right: while two neighbours have less than
/// [`LABEL_FREE`] between them, an unnamed one of the two goes, else one that is at neither end.
fn shown(spots: &[Spot]) -> Vec<bool> {
    let mut there = vec![true; spots.len()];
    loop {
        let left: Vec<usize> = (0..spots.len()).filter(|i| there[*i]).collect();
        let close: Vec<(usize, usize)> = left
            .windows(2)
            .map(|w| (w[0], w[1]))
            .filter(|(a, b)| spots[*b].left - (spots[*a].left + spots[*a].width) < LABEL_FREE)
            .collect();
        let both = || close.iter().flat_map(|(a, b)| [*a, *b]);
        let middle = |i: &usize| *i != 0 && *i != spots.len() - 1;
        let goes = both().find(|i| spots[*i].unnamed).or_else(|| both().find(middle));
        match goes {
            Some(i) => there[i] = false,
            None => return there,
        }
    }
}

/// The place a screen reader moves the knob to from `place`, on a slider whose ends are these numbers.
fn place_moved(to: Move, place: usize, track: Track, (from, until): (f64, f64)) -> usize {
    match to {
        Move::By(steps) => place.saturating_add_signed(steps).min(track.places - 1),
        // a number is never the stop that stands apart
        Move::To(value) => nearest(
            ((value - from) / (until - from)) as f32,
            track.places - usize::from(track.apart.is_some()),
        ),
    }
}

fn nearest(share: f32, places: usize) -> usize {
    (share.clamp(0.0, 1.0) * (places - 1) as f32).round() as usize
}

/// Where a key brings the knob from `place`. Page up and down go `page` places, or a tenth of the way.
fn place_after(key: &str, place: usize, places: usize, page: Option<usize>) -> Option<usize> {
    let last = places - 1;
    let page = page.unwrap_or(((last as f32 / 10.0).round() as usize).max(1));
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

/// Where the knob's middle is when the pointer is at `x`, having taken it `grab` beside its middle.
fn pulled(x: f32, grab: f32, width: f32) -> f32 {
    (x - grab).clamp(HALF_KNOB, width - HALF_KNOB)
}

impl RenderOnce for Slider {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let kit = Kit::of(cx);
        let key = Key::new(&self.id);
        let (places, fade) = (self.places, self.fade);
        let (track_, width) = (self.track(), self.width);
        let share = match self.stands {
            Stands::Place(place) => track_.share_of(place),
            Stands::Share(share) => share,
        };
        let at = track_.nearest(share);
        let steps = kit.drag(key).unwrap_or(0);

        // under the pointer while it is pulled, else it goes to where it stands
        let x = match kit.held(key).and_then(|drag| drag.knob) {
            Some(x) => {
                let way = width - 2.0 * HALF_KNOB;
                middle(
                    kit.tween(key.part(KNOB), (x - HALF_KNOB) / way, 0.0, Bez::OUT, true),
                    width,
                )
            }
            None => {
                let (ms, bez) = if kit.just_let_go(key) {
                    (PRESS_MS, Bez::OUT)
                } else {
                    (GLIDE_MS, Bez::SOFT)
                };
                middle(kit.tween(key.part(KNOB), share, ms, bez, kit.keys()), width)
            }
        };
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
            still && dot.is_some_and(|share| track_.nearest(share) != at),
        );
        let dot = dot.map(|share| (middle(share, width), away));
        // a ring that goes fades where it stood
        let stood = kit.last_place(key.part(GAME), self.in_game);
        let here = there(GAME, still && self.in_game.is_some());
        let game = stood.map(|share| (middle(share, width), here));
        let range = match self.best {
            Some(Best::Range(from, to)) => Some((middle(from, width), middle(to, width))),
            _ => None,
        };
        let lit = kit.light(key.part(LIT), self.lit);

        let (well, grey) = (fade.solid(col(WELL)), fade.solid(col(GREY)));
        let (accent, ink) = (fade.solid(col(ACCENT_INK)), fade.solid(col(INK)));
        let inside = fade.solid(mix(col(PANEL), col(RING_LIT), lit));
        let ticks: Vec<f32> = self
            .labels
            .iter()
            .map(|label| track_.share_of(label.place))
            .filter(|share| *share > 0.0 && *share < 1.0)
            .map(|share| middle(share, width))
            .collect();
        let tick = fade.solid(col(LINE));
        // these two have edges on whole pixels, so each has its own true place; the knob glides
        let track = painted(move |b: &mut Brush| {
            b.boxed(0.0, 0.0, width, 4.0, 0.0, well);
            b.level_line(0.0, x, 0.0, 4.0, grey);
        });
        let ticked = (!ticks.is_empty()).then(|| {
            painted(move |b: &mut Brush| {
                for x in ticks {
                    b.boxed(x - TICK.0 / 2.0, 0.0, x + TICK.0 / 2.0, TICK.1, 0.0, tick);
                }
            })
            .w_full()
            .h(tall(TICK.1))
            .at(12.0 - TICK.1 / 2.0)
        });
        let under = range.map(|(from, to)| {
            let line = painted(move |b: &mut Brush| b.boxed(from, 0.0, to, 2.0, 1.0, accent));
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
                    thinned(accent, there),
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
        let by_label = on_slide.clone();
        let numbers = places - usize::from(self.apart.is_some());
        let ends = self.ends.unwrap_or((0.0, (numbers - 1) as f64));
        let (page, on_digit, catch) = (self.page, self.on_digit, self.catch);
        let labels = (!self.labels.is_empty()).then(|| {
            let hidden = self.labels_hidden;
            let mut spots = Vec::with_capacity(self.labels.len());
            for label in &self.labels {
                let share = track_.share_of(label.place);
                let wide = kit.width(window, &label.words, Type::NOTE);
                let left = if share <= 0.0 {
                    0.0
                } else if share >= 1.0 {
                    width - wide
                } else {
                    middle(share, width) - wide / 2.0
                };
                spots.push(Spot {
                    left,
                    width: wide,
                    unnamed: label.unnamed,
                });
            }
            let there = if hidden {
                vec![false; spots.len()]
            } else {
                shown(&spots)
            };
            (self.labels, spots, there)
        });
        let whole = ElementId::NamedChild(std::sync::Arc::new(self.id.clone()), "labels".into());
        let by_reader = on_slide.clone();
        // as far down as the row goes, or to the words under the track
        let foot = if labels.is_some() {
            Self::LABELS_TOP
        } else {
            Self::HEIGHT + OVER
        };
        let mut area = div()
            .id("area")
            .role(Role::Slider)
            .aria_label(self.called)
            .aria_min_numeric_value(ends.0)
            .aria_max_numeric_value(ends.1)
            .aria_numeric_value_step((ends.1 - ends.0) / (numbers - 1).max(1) as f64)
            .aria_numeric_value(number_at((share / self.apart.unwrap_or(1.0)).min(1.0), ends))
            .reached(&focus.handle)
            .moved_by_reader(move |to, window, cx| {
                let to = place_moved(to, at, track_, ends);
                if to != at
                    && let Some(f) = &by_reader
                {
                    f(&to, window, cx);
                }
            })
            .left(z(-BESIDE))
            .w(z(width + 2.0 * BESIDE))
            .h(tall(OVER + foot))
            .cursor_pointer()
            .track_focus(&focus.handle)
            .child(pointer(
                key,
                share,
                width,
                track_,
                focus.handle.clone(),
                catch,
                on_slide.clone(),
            ))
            .on_key_down(move |ev, window, cx| {
                let keys = &ev.keystroke;
                let typed = keys.key_char.as_deref().unwrap_or(&keys.key);
                if let Some(f) = &on_digit
                    && !keys.modifiers.control
                    && !keys.modifiers.alt
                    && !keys.modifiers.platform
                    && let [digit @ b'0'..=b'9'] = typed.as_bytes()
                {
                    cx.stop_propagation();
                    f(&char::from(*digit), window, cx);
                    return;
                }
                let Some(to) = place_after(&keys.key, at, places, page) else {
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
            area = area.aria_value(value);
        }
        if let Some(described) = self.described {
            area = area.aria_description(described);
        }
        let mut slider = div()
            .id(self.id)
            .relative()
            .flex_none()
            .w(z(width))
            .h(z(Self::HEIGHT))
            .child(area.touch(key, cx).at(-OVER))
            .child(track.w_full().h(tall(4.0)).at(10.0))
            .children(ticked)
            .children(under)
            .child(picture);
        if focus.ring || self.posed == Some(Posed::Keyboard) {
            // with a width of its own the knob is ringed, not the whole track
            slider = slider.child(if width == Self::WIDTH {
                ring(6.0, 3.0)
            } else {
                ring(HALF_KNOB, 3.0)
                    .left(z(x - HALF_KNOB - 5.0))
                    .top(z(12.0 - HALF_KNOB - 5.0))
                    .right(z(width - x - HALF_KNOB - 5.0))
                    .bottom(z(12.0 - HALF_KNOB - 5.0))
            });
        }
        let Some((labels, spots, there)) = labels else {
            return slider.into_any_element();
        };
        let mut all = div()
            .id(whole)
            .relative()
            .flex_none()
            .w(z(width))
            .h(z(Self::LABELED_HEIGHT))
            .child(slider);
        for (i, (label, spot)) in labels.into_iter().zip(spots).enumerate() {
            if !there[i] {
                continue;
            }
            let (place, on_slide) = (label.place, by_label.clone());
            let ink = fade.ink(col(if place == at { INK } else { MID }));
            let one = div()
                .id(("label", i))
                .absolute()
                .left(z(spot.left))
                .w(z(spot.width))
                .h(z(Type::NOTE.line))
                .cursor_pointer()
                .child(text(label.words, Type::NOTE, ink))
                .on_click(move |_, window, cx| {
                    if place != at
                        && let Some(f) = &on_slide
                    {
                        f(&place, window, cx);
                    }
                });
            // a word under the track answers the pointer too: the tester must find it
            all = all.child(crate::boxes::spotted(one, key.part(SPOT + i as u64)).at(Self::LABELS_TOP));
        }
        all.into_any_element()
    }
}

/// Listens to the pointer for a slider, also beside it while the knob is held. It fills what answers, which
/// begins [`BESIDE`] before the track.
fn pointer(
    key: Key,
    share: f32,
    width: f32,
    track: Track,
    focus: FocusHandle,
    catch: Vec<usize>,
    on_slide: Option<Slide>,
) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |bounds: Bounds<Pixels>, _, window, cx| {
            let kit = Kit::of(cx);
            let x_of = move |x: Pixels| f32::from(x - bounds.origin.x) / zoom() - BESIDE;
            // where the drag is: more than one step can come between two pictures
            let now = Rc::new(Cell::new(track.nearest(share)));
            let go = {
                let (kit, now) = (kit.clone(), now.clone());
                move |x: f32, window: &mut Window, cx: &mut App| {
                    let to = caught(x, width, track, &catch);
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
                    let off = x - middle(share, width);
                    if off.abs() > HALF_KNOB {
                        kit.grab(key, x, 0.0);
                        go(x, window, cx);
                    } else {
                        kit.grab(key, x, off);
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
                        let x = x_of(ev.position.x);
                        let Some(drag) = kit.held(key) else { return };
                        // a hold that has not moved pulls nothing
                        if drag.knob.is_some() || x != drag.pressed_at {
                            let x = pulled(x, drag.grab, width);
                            kit.pull(key, x);
                            go(x, window, cx);
                            window.refresh();
                        }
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
    lit: bool,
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
            lit: false,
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
    /// Lit as under the pointer: for a moment, when the player was led to this row.
    pub fn lit(mut self, lit: bool) -> Self {
        self.lit = lit;
        self
    }
}

impl RenderOnce for SliderRow {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let kit = Kit::of(cx);
        let key = Key::new(&self.id);
        let fade = self.fade;
        let hovered = kit.hovered(key) || self.lit;
        let light = row_light_strength(&kit, key, hovered, false, fade);
        let hover = kit.light(key, hovered);
        let name_colour = fade.ink(mix(col(INK), col(WHITE), hover));
        let hint = pointed_note(&kit, key, &self.notes).or(self.hint.clone());

        let mut slider = self.slider.fade(fade).lit(hovered);
        let slider_width = slider.width;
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
            .child(
                row_area(Self::WIDTH, Self::HEIGHT)
                    .touch_with_hint(key, hint, cx)
                    .at(0.0),
            )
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
                    .left(z(Self::WIDTH - width - Self::GAP - slider_width))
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
        row
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn even(places: usize) -> Track {
        Track { places, apart: None }
    }
    // 6000 to 12000 in steps of 100, and the game's own
    const DRAW: Track = Track {
        places: 62,
        apart: Some(0.72),
    };

    // the field of view has 29 places from 1.6 to 3, the voices 4
    #[test]
    fn a_drag_catches_on_a_named_place() {
        // the field of view's 141 places on a track of 416: less than 3 px apart
        let track = even(141);
        let at = |share: f32| middle(share, 416.0);
        assert_eq!(caught(at(19.6 / 140.0), 416.0, track, &[18, 80]), 18);
        assert_eq!(caught(at(22.0 / 140.0), 416.0, track, &[18, 80]), 22);
        assert_eq!(caught(at(19.6 / 140.0), 416.0, track, &[]), 20);
        // few places far apart: most of a step
        assert_eq!(caught(at(0.57 / 3.0), 416.0, even(4), &[0]), 0);
        assert_eq!(caught(at(0.63 / 3.0), 416.0, even(4), &[0]), 1);
    }

    #[test]
    fn a_press_finds_its_place() {
        assert_eq!(place_at(8.0, Slider::WIDTH, even(4)), 0);
        assert_eq!(place_at(95.0, Slider::WIDTH, even(4)), 2);
        assert_eq!(place_at(94.0, Slider::WIDTH, even(4)), 1);
        assert_eq!(place_at(182.0, Slider::WIDTH, even(4)), 3);
        // beyond the ends
        assert_eq!(place_at(-300.0, Slider::WIDTH, even(29)), 0);
        assert_eq!(place_at(900.0, Slider::WIDTH, even(29)), 28);
        // every place is found again where its knob stands
        for n in 0..29 {
            assert_eq!(
                place_at(middle(n as f32 / 28.0, Slider::WIDTH), Slider::WIDTH, even(29)),
                n
            );
        }
    }

    #[test]
    fn keys_go_as_far_as_the_pages_did() {
        assert_eq!(place_after("right", 3, 29, None), Some(4));
        assert_eq!(place_after("down", 0, 29, None), Some(0));
        assert_eq!(place_after("pageup", 3, 29, None), Some(6));
        assert_eq!(place_after("pagedown", 1, 29, None), Some(0));
        assert_eq!(place_after("pageup", 0, 4, None), Some(1));
        assert_eq!(place_after("end", 0, 4, None), Some(3));
        assert_eq!(place_after("a", 0, 4, None), None);
    }

    #[test]
    fn a_screen_reader_moves_it_by_numbers() {
        let fov = (1.6, 3.0);
        assert_eq!(place_moved(Move::To(2.1), 0, even(29), fov), 10);
        assert_eq!(place_moved(Move::To(9.0), 0, even(29), fov), 28);
        assert_eq!(place_moved(Move::By(-1), 0, even(29), fov), 0);
        assert_eq!(place_moved(Move::By(1), 28, even(29), fov), 28);
        assert_eq!(place_moved(Move::By(1), 1, even(4), (0.0, 3.0)), 2);
        for n in 0..29 {
            let value = number_at(n as f32 / 28.0, fov);
            assert_eq!(place_moved(Move::To(value), 5, even(29), fov), n);
        }
    }

    #[test]
    fn a_pulled_knob_stays_on_the_track_and_where_it_was_taken() {
        assert_eq!(pulled(100.0, 0.0, 190.0), 100.0);
        assert_eq!(pulled(100.0, 5.0, 190.0), 95.0);
        assert_eq!(pulled(-40.0, 0.0, 190.0), 8.0);
        assert_eq!(pulled(400.0, -5.0, 190.0), 182.0);
    }

    #[test]
    fn the_last_stop_stands_apart() {
        assert_eq!(DRAW.share_of(0), 0.0);
        assert_eq!(DRAW.share_of(15), 0.18);
        assert_eq!(DRAW.share_of(60), 0.72);
        assert_eq!(DRAW.share_of(61), 1.0);
        for n in 0..62 {
            assert_eq!(DRAW.nearest(DRAW.share_of(n)), n);
        }
        // between the end of the numbers and the stop, the nearer one
        assert_eq!(DRAW.nearest(0.85), 60);
        assert_eq!(DRAW.nearest(0.87), 61);
        assert_eq!(DRAW.nearest(9.0), 61);
        // the knob of 7500 on a track 416 wide
        assert_eq!(middle(DRAW.share_of(15), 416.0), 80.0);
    }

    #[test]
    fn ten_steps_a_page_and_no_number_is_the_stop_apart() {
        assert_eq!(place_after("pageup", 15, 62, Some(10)), Some(25));
        assert_eq!(place_after("pagedown", 5, 62, Some(10)), Some(0));
        assert_eq!(place_after("end", 0, 62, Some(10)), Some(61));
        let ends = (6000.0, 12000.0);
        assert_eq!(place_moved(Move::To(7500.0), 0, DRAW, ends), 15);
        assert_eq!(place_moved(Move::To(99999.0), 0, DRAW, ends), 60);
        assert_eq!(place_moved(Move::By(1), 60, DRAW, ends), 61);
    }

    #[test]
    fn crowded_labels_go_the_unnamed_first_then_the_middle() {
        let spot = |left, width, unnamed| Spot { left, width, unnamed };
        let free = [
            spot(0.0, 30.0, false),
            spot(38.0, 30.0, true),
            spot(80.0, 30.0, false),
        ];
        assert_eq!(shown(&free), [true, true, true]);
        let close = [
            spot(0.0, 30.0, false),
            spot(40.0, 40.0, true),
            spot(82.0, 30.0, false),
        ];
        assert_eq!(shown(&close), [true, false, true]);
        let middle = [
            spot(0.0, 30.0, false),
            spot(33.0, 40.0, false),
            spot(90.0, 30.0, false),
        ];
        assert_eq!(shown(&middle), [true, false, true]);
        let ends = [spot(0.0, 30.0, false), spot(31.0, 30.0, false)];
        assert_eq!(shown(&ends), [true, true]);
    }

    /// A slider of four places at the window's corner, and what it said.
    struct One {
        at: usize,
        said: Vec<usize>,
    }

    impl gpui::Render for One {
        fn render(&mut self, window: &mut Window, cx: &mut gpui::Context<Self>) -> impl IntoElement {
            Kit::of(cx).frame(window);
            let slider =
                Slider::new("one", 4)
                    .at(self.at)
                    .on_slide(cx.listener(|this, place: &usize, _, cx| {
                        this.at = *place;
                        this.said.push(*place);
                        cx.notify();
                    }));
            crate::root(window, cx).size_full().child(slider)
        }
    }

    #[gpui::test]
    fn held_the_knob_is_under_the_pointer_and_let_go_it_goes_to_its_place(cx: &mut gpui::TestAppContext) {
        use gpui::{Modifiers, point, px};

        let options = crate::KitOptions {
            stopped_clock: true,
            ..crate::KitOptions::default()
        };
        cx.update(|cx| Kit::install(cx, options).expect("the kit"));
        let (one, cx) = cx.add_window_view(|_, _| One {
            at: 0,
            said: Vec::new(),
        });
        let cx = &mut cx.clone();
        let draw = |cx: &mut gpui::VisualTestContext| {
            for _ in 0..2 {
                cx.update(|window, _| window.refresh());
                cx.run_until_parked_with_frame();
            }
        };
        let pass = |ms: f64, cx: &mut gpui::VisualTestContext| {
            cx.update(|_, cx| Kit::of(cx).advance(ms));
            draw(cx);
        };
        // the knob's middle, in px: its share of the way on the 190 px track
        let knob = |cx: &mut gpui::VisualTestContext| {
            let key = Key::new(&ElementId::from("one")).part(KNOB);
            cx.update(|_, cx| middle(Kit::of(cx).peek(key).expect("drawn"), Slider::WIDTH))
        };
        let at = |x: f32| point(px(x), px(12.0));
        draw(cx);
        assert_eq!(knob(cx), 8.0);

        // taken 3 px right of its middle: a hold that does not move sends nothing
        cx.simulate_mouse_down(at(11.0), MouseButton::Left, Modifiers::none());
        draw(cx);
        pass(300.0, cx);
        cx.simulate_mouse_move(at(11.0), Some(MouseButton::Left), Modifiers::none());
        draw(cx);
        assert_eq!(knob(cx), 8.0);
        assert!(one.read_with(cx, |one, _| one.said.is_empty()));

        // pulled: between two places the knob is where the pointer has it, the value is the nearest place
        for x in [31.0, 80.0, 90.0] {
            cx.simulate_mouse_move(at(x), Some(MouseButton::Left), Modifiers::none());
            draw(cx);
            assert!((knob(cx) - (x - 3.0)).abs() < 0.5, "{x}: {}", knob(cx));
        }
        one.read_with(cx, |one, _| assert_eq!((one.at, one.said.clone()), (1, vec![1])));

        // let go: on its place after 120 ms, and not before 40
        cx.simulate_mouse_up(at(90.0), MouseButton::Left, Modifiers::none());
        draw(cx);
        let place = middle(1.0 / 3.0, Slider::WIDTH);
        assert!((knob(cx) - 87.0).abs() < 0.5, "{}", knob(cx));
        pass(40.0, cx);
        assert!((knob(cx) - place).abs() > 1.0 && knob(cx) < 87.0, "{}", knob(cx));
        pass(85.0, cx);
        assert!((knob(cx) - place).abs() < 0.01, "{}", knob(cx));

        // a press beside the knob glides there in 200 ms, as before
        cx.simulate_mouse_down(at(182.0), MouseButton::Left, Modifiers::none());
        draw(cx);
        pass(120.0, cx);
        assert!(knob(cx) < 181.0, "{}", knob(cx));
        pass(90.0, cx);
        assert_eq!(knob(cx), 182.0);
        cx.simulate_mouse_up(at(182.0), MouseButton::Left, Modifiers::none());
        draw(cx);
        assert_eq!(knob(cx), 182.0);
        one.read_with(cx, |one, _| assert_eq!(one.said, [1, 3]));
    }
}
