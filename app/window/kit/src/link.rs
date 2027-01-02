//! Buttons on one line: a plate that does something, or words with an arrow that lead somewhere or unfold
//! something. No line under any word.

use std::rc::Rc;

use gpui::{
    App, ClickEvent, Div, ElementId, IntoElement, RenderOnce, Role, SharedString, Stateful, Window, div,
    prelude::*,
};

use crate::areas::around;
use crate::motion::{Bez, PRESS_MS};
use crate::paint::{Brush, painted};
use crate::reader::Reader;
use crate::root::{Touch, ring, stop};
use crate::scale::{dots, screen, z, zoom};
use crate::signs::{self, Sign};
use crate::state::{Key, Kit};
use crate::text::{Type, text};
use crate::theme::{
    ARROW_HOVER, ARROW_PRESSED, ARROW_WORDS, FILL, Fade, INK, MID, OFF_INK, PLATE, PLATE_DOWN, PLATE_OFF,
    PLATE_OFF_ON_BASE, PLATE_ON_BASE, PLATE_ON_LIGHT, PRESSED, WHITE, col, col_a, mix, thinned,
};

const LIT: u64 = 0x1101;
const TURN: u64 = 0x1103;

/// A plate is this high in a panel, and [`PLATE_LOW`] under the heading and in the title bar.
const PLATE_HIGH: f32 = 24.0;
const PLATE_LOW: f32 = 22.0;
const PLATE_RADIUS: f32 = 7.0;
/// Left and right of a plate's words, and left of its sign.
const PLATE_SIDE: f32 = 10.0;
const SIGN_SIDE: f32 = 8.0;
const SIGN_SIZE: f32 = 14.0;
const SIGN_GAP: f32 = 6.0;
/// Between words and their arrow, and how wide its box is.
const ARROW_GAP: f32 = 6.0;
const GOES_BOX: (f32, f32) = (6.0, 10.0);
const UNFOLDS_BOX: (f32, f32) = (10.0, 6.0);
/// How far the plate behind words with an arrow reaches beside them and the arrow.
const BEHIND: f32 = 8.0;
/// How far beside its plate a button answers, half of what is between two of them, and how far over and under it.
const BESIDE: f32 = 4.0;
const OVER: f32 = 8.0;

/// A button held in one state, for the gallery's picture of all of them.
#[doc(hidden)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Posed {
    Pointer,
    Pressed,
    Keyboard,
}

/// What a link looks like. **A plate does something. Words with an arrow lead somewhere or unfold something.**
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Look {
    /// Words with an arrow to the right: another place in the window.
    Goes,
    /// Words with an arrow down, up while open: something unfolds here.
    Unfolds,
    /// A plate that does something, with its sign if it has one.
    Does(Option<Sign>),
}

impl Look {
    /// How much wider than its words it is: what every place that breaks lines adds.
    pub const fn extra(self) -> f32 {
        match self {
            Look::Goes => ARROW_GAP + GOES_BOX.0,
            Look::Unfolds => ARROW_GAP + UNFOLDS_BOX.0,
            Look::Does(None) => 2.0 * PLATE_SIDE,
            Look::Does(Some(_)) => SIGN_SIDE + SIGN_SIZE + SIGN_GAP + PLATE_SIDE,
        }
    }

    /// How high what is pressed and drawn is, in a panel or `low` on the window's base.
    pub const fn high(self, low: bool) -> f32 {
        if low { PLATE_LOW } else { PLATE_HIGH }
    }

    /// Where its words start, from its left edge.
    const fn words_at(self) -> f32 {
        match self {
            Look::Does(None) => PLATE_SIDE,
            Look::Does(Some(_)) => SIGN_SIDE + SIGN_SIZE + SIGN_GAP,
            Look::Goes | Look::Unfolds => 0.0,
        }
    }
}

type Click = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// How far something is pressed down, 0 to 1, with the press's own time and curve. For buttons
/// a screen makes itself; use it with [`crate::Brush::pressed_box`] and [`Type::pressed`].
pub fn press_share(kit: &Kit, key: Key) -> f32 {
    kit.tween(
        key.part(0x1102),
        if kit.pressed(key) { 1.0 } else { 0.0 },
        PRESS_MS,
        Bez::OUT,
        kit.keys(),
    )
}

/// A button on one line: "What they do", "All off", "2 changes from recommended". A plate that does something
/// unless [`Link::look`] says otherwise.
#[derive(IntoElement)]
pub struct Link {
    id: ElementId,
    words: SharedString,
    ty: Type,
    lit: bool,
    opens: Option<bool>,
    look: Look,
    off: bool,
    on_base: bool,
    on_light: bool,
    middle: bool,
    posed: Option<Posed>,
    name: Option<bool>,
    called: Option<SharedString>,
    min_width: f32,
    /// How far it is to the lines above and below that have a button too.
    near: [Option<f32>; 2],
    coming: Option<Coming>,
    hint: Option<SharedString>,
    fade: Fade,
    on_click: Option<Click>,
}

/// The first letters of a link that have just changed and come into their place.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Coming {
    letters: usize,
    /// How far they are, 0 to 1, and how far below (or above) their place they set out, px.
    share: f32,
    from: f32,
}

impl Link {
    pub fn new(id: impl Into<ElementId>, words: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            words: words.into(),
            ty: Type::SMALL,
            lit: false,
            opens: None,
            look: Look::Does(None),
            off: false,
            on_base: false,
            on_light: false,
            middle: false,
            posed: None,
            name: None,
            called: None,
            min_width: 0.0,
            near: [None; 2],
            coming: None,
            hint: None,
            fade: Fade::none(),
            on_click: None,
        }
    }
    /// Another text style than the small one, such as [`Type::BODY`] under the heading. A plate takes its line
    /// height from it and keeps its own size of letters.
    pub fn ty(mut self, ty: Type) -> Self {
        self.ty = ty;
        self
    }
    /// What it opens is open: the words with an arrow are lit.
    pub fn lit(mut self, lit: bool) -> Self {
        self.lit = lit;
        self
    }
    /// It opens and shuts something, and whether that is open now: a screen reader says so.
    pub fn opens(mut self, open: Option<bool>) -> Self {
        self.opens = open;
        self
    }
    /// A plate, or words with an arrow.
    pub fn look(mut self, look: Look) -> Self {
        self.look = look;
        self
    }
    /// It cannot be pressed now: greyed, not a Tab stop.
    pub fn off(mut self, off: bool) -> Self {
        self.off = off;
        self
    }
    /// It stands on [`crate::BASE`], under the heading or in the title bar: a plate is lower and darker.
    pub fn on_base(mut self) -> Self {
        self.on_base = true;
        self
    }
    /// It stands on a lit row, where the usual plate can't be seen.
    pub fn on_light(mut self) -> Self {
        self.on_light = true;
        self
    }
    /// On a plate wider than its words (`min_width`), the words stand in the middle. Without it they start at
    /// the same place as any other, so "Copied" stands where "Copy setup" did.
    pub fn middle(mut self) -> Self {
        self.middle = true;
        self
    }
    #[doc(hidden)]
    pub fn posed(mut self, posed: Option<Posed>) -> Self {
        self.posed = posed;
        self
    }
    /// A name that can be typed over: it looks like the name of a row whose switch is `on`, not like a button,
    /// and a line under it shows only under the pointer.
    pub fn name_of_row(mut self, on: bool) -> Self {
        self.name = Some(on);
        self
    }
    /// What a screen reader calls it, where that is more than its words.
    pub fn called(mut self, name: impl Into<SharedString>) -> Self {
        self.called = Some(name.into());
        self
    }
    /// The words take at least this much room: "All off" keeps that of "All on". The look's extra comes on top.
    pub fn min_width(mut self, width: f32) -> Self {
        self.min_width = width;
        self
    }
    /// It stands on the line at `top` in a text whose buttons stand on the lines at `tops`, px of the design: where
    /// the next of these lines is near, the two share what is between their plates.
    pub fn among(mut self, top: f32, tops: &[f32]) -> Self {
        let next = |down: f32| {
            let far = tops.iter().map(|other| (other - top) * down);
            far.filter(|far| *far > 0.5).min_by(f32::total_cmp)
        };
        self.near = [next(-1.0), next(1.0)];
        self
    }
    /// The first `letters` of the words have changed and are `share` of the way in, from `from` px below
    /// their place: the number in "3 changes" when it counts on. Give it `motion::arrived`.
    pub fn coming(mut self, letters: usize, share: f32, from: f32) -> Self {
        self.coming = Some(Coming { letters, share, from });
        self
    }
    /// What the foot line says while the pointer or the focus is on it.
    pub fn hint(mut self, hint: impl Into<SharedString>) -> Self {
        self.hint = Some(hint.into());
        self
    }
    pub fn fade(mut self, fade: Fade) -> Self {
        self.fade = fade;
        self
    }
    /// As GPUI's own `on_click`, so `cx.listener(|this, _, window, cx| ...)` fits.
    pub fn on_click(mut self, f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_click = Some(Rc::new(f));
        self
    }

    /// The room of its words, in px of the design: what [`Link::min_width`] takes.
    pub fn width(kit: &Kit, window: &Window, words: &str, ty: Type, min_width: f32) -> f32 {
        kit.width(window, words, ty).max(min_width)
    }

    /// The type its words are drawn in: a plate's are the small ones' size on the line of `ty`.
    pub fn words_type(look: Look, ty: Type) -> Type {
        match look {
            Look::Does(_) => Type {
                line: ty.line,
                ..Type::SMALL
            },
            Look::Goes | Look::Unfolds => ty,
        }
    }

    /// How wide a button will be, in px of the design: its words (at least `min_width`, which means the words,
    /// the plate comes on top) and what its look adds.
    pub fn look_width(kit: &Kit, window: &Window, words: &str, ty: Type, min_width: f32, look: Look) -> f32 {
        kit.width(window, words, Self::words_type(look, ty))
            .max(min_width)
            + look.extra()
    }
}

/// The name of a row in the colours a row gives it, with a line under it under the pointer only.
fn name_piece(words: SharedString, ty: Type, width: f32, on: f32, hover: f32, fade: Fade) -> Div {
    let colour = fade.ink(mix(mix(col(MID), col(INK), on), col(WHITE), hover));
    let scale = screen() * zoom();
    let under = ty.baseline_on_screen(scale) + (4.0 * scale).round();
    div()
        .relative()
        .flex_none()
        .w(z(width))
        .h(z(ty.line))
        .child(text(words, ty, colour))
        .child(
            div()
                .absolute()
                .left(z(0.0))
                .top(dots(under))
                .w(z(width))
                .h(dots(scale.round().max(1.0)))
                .bg(thinned(colour, hover)),
        )
}

impl Link {
    /// A name that can be typed over ([`Link::name_of_row`]).
    fn name_of(self, on: bool, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let kit = Kit::of(cx);
        let key = Key::new(&self.id);
        let width = kit.width(window, &self.words, self.ty);
        let hover = kit.light(key, kit.hovered(key));
        let on = kit.fade(key.part(LIT), if on { 1.0 } else { 0.0 });
        let focus = stop(key, window, cx);
        if focus.ring
            && let Some(hint) = &self.hint
        {
            kit.set_hint_now(key, hint, window);
        }
        let mut link = div()
            .id(self.id)
            .role(Role::Button)
            .aria_label(self.called.unwrap_or_else(|| self.words.clone()))
            .relative()
            .flex_none()
            .w(z(width))
            .h(z(self.ty.line))
            .track_focus(&focus.handle)
            .child(name_piece(
                self.words.clone(),
                self.ty,
                width,
                on,
                hover,
                self.fade,
            ));
        if focus.ring {
            link = link.child(ring(6.0, 3.0));
        }
        let on_click = self.on_click;
        let by_reader = on_click.clone();
        // a name inside a row is not the row: its press goes no further
        link.reached(&focus.handle)
            .opened_by_reader(self.opens, move |window, cx| {
                if let Some(f) = &by_reader {
                    f(&ClickEvent::default(), window, cx);
                }
            })
            .cursor_pointer()
            .touch_alone(key, self.hint, cx)
            .on_click(move |ev, window, cx| {
                cx.stop_propagation();
                if let Some(f) = &on_click {
                    f(ev, window, cx);
                }
            })
    }
}

/// What a button draws apart from its words, for one picture.
struct Drawn {
    look: Look,
    plate: gpui::Rgba,
    sign: gpui::Rgba,
    /// How far it is pressed down.
    press: f32,
    /// The arrow down is up: 1 down, -1 up.
    rise: f32,
    /// Where the arrow begins, from the element's left edge.
    arrow_at: f32,
}

impl Drawn {
    /// Draws into an element as large as the button's plate, pressed down around its middle.
    fn paint(self, b: &mut Brush) {
        let k = 1.0 - 0.03 * self.press;
        let (mx, my) = (b.w / b.s / 2.0, b.h / b.s / 2.0);
        let place = move |x: f32, y: f32| (mx + (x - mx) * k, my + (y - my) * k);
        if self.plate.a > 0.0 {
            b.pressed_box(PLATE_RADIUS, self.plate, self.press);
        }
        let middle = |high: f32| (b.h / b.s - high) / 2.0;
        match self.look {
            Look::Does(Some(sign)) => {
                signs::draw(b, &sign.steps(), (SIGN_SIDE, middle(SIGN_SIZE)), place, self.sign);
            }
            Look::Does(None) => {}
            Look::Goes => {
                let at = (self.arrow_at, middle(GOES_BOX.1));
                signs::draw(b, &signs::goes(), at, place, self.sign);
            }
            Look::Unfolds => {
                let at = (self.arrow_at, middle(UNFOLDS_BOX.1));
                signs::draw(b, &signs::unfolds(self.rise), at, place, self.sign);
            }
        }
    }
}

/// It takes its words and [`Look::extra`] in the layout, one line high; what is drawn is the plate, which reaches
/// over the line above and below, and beside words with an arrow. What is pressed is a little more than that.
impl RenderOnce for Link {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        if let Some(on) = self.name {
            return self.name_of(on, window, cx).into_any_element();
        }
        let look = self.look;
        let kit = Kit::of(cx);
        let key = Key::new(&self.id);
        let ty = Self::words_type(look, self.ty);
        let words_w = kit.width(window, &self.words, ty);
        let room = words_w.max(self.min_width);
        let width = room + look.extra();
        let high = look.high(self.on_base);
        let beside = match look {
            Look::Does(_) => 0.0,
            Look::Goes | Look::Unfolds => BEHIND,
        };
        let can = !self.off;
        let posed = self.posed;
        let pointed = posed == Some(Posed::Pointer) || kit.hovered(key);
        let hover = kit.light(key, can && pointed);
        let press = match posed {
            Some(Posed::Pressed) if can => 1.0,
            _ if can => press_share(&kit, key),
            _ => 0.0,
        };
        let hover = if posed == Some(Posed::Pressed) && can {
            1.0
        } else {
            hover
        };
        let lit = kit.fade(key.part(LIT), if can && self.lit { 1.0 } else { 0.0 });
        let rise = kit.fade_keys(key.part(TURN), if self.opens == Some(true) { -1.0 } else { 1.0 });
        let focus = can.then(|| stop(key, window, cx));
        if let Some(focus) = &focus
            && focus.ring
            && let Some(hint) = &self.hint
        {
            kit.set_hint_now(key, hint, window);
        }
        let fade = self.fade;

        let (plate, words_ink, sign_ink) = match look {
            Look::Does(_) if !can => {
                let off = if self.on_base {
                    PLATE_OFF_ON_BASE
                } else {
                    PLATE_OFF
                };
                (fade.solid(col(off)), col(OFF_INK), col(OFF_INK))
            }
            Look::Does(_) => {
                let (rest, up) = if self.on_base {
                    (PLATE_ON_BASE, FILL)
                } else if self.on_light {
                    (PLATE_ON_LIGHT, PRESSED)
                } else {
                    (PLATE, FILL)
                };
                let over = mix(col(rest), col(up), hover);
                let plate = mix(over, col(PLATE_DOWN), press);
                let words = mix(col(INK), col(WHITE), hover.max(press));
                let sign = mix(col(MID), col(INK), hover.max(press));
                (fade.solid(plate), words, sign)
            }
            Look::Goes | Look::Unfolds if !can => {
                (gpui::transparent_black().into(), col(OFF_INK), col(OFF_INK))
            }
            Look::Goes | Look::Unfolds => {
                // the plate also comes up under the ring
                let behind = if posed == Some(Posed::Keyboard) {
                    1.0
                } else {
                    hover
                };
                let alpha = ARROW_HOVER * behind + (ARROW_PRESSED - ARROW_HOVER) * press;
                let to = hover.max(press).max(lit);
                let words = mix(col(ARROW_WORDS), col(WHITE), to);
                let sign = mix(col(MID), col(INK), to);
                (fade.ink(col_a(WHITE, alpha)), words, sign)
            }
        };
        let words_ink = fade.ink(words_ink);
        let drawn = Drawn {
            look,
            plate,
            sign: fade.ink(sign_ink),
            press,
            rise,
            arrow_at: beside + words_w + ARROW_GAP,
        };

        // the words shrink with the plate under a press, around its middle
        let size = width + 2.0 * beside;
        let shrink = 1.0 - 0.03 * press;
        let place = move |x: f32| size / 2.0 + (x - size / 2.0) * shrink;
        let top = (high - ty.line) / 2.0;
        let mut x = beside + look.words_at();
        if self.middle {
            x += (room - words_w) / 2.0;
        }
        let drawn_ty = ty.pressed(press);
        let one = move |words: SharedString, x: f32, down: f32, colour| {
            div()
                .absolute()
                .left(z(place(x)))
                .top(z(top + down))
                .child(text(words, drawn_ty, colour))
        };
        let coming = self.coming.filter(|c| c.share < 1.0);
        let words: Vec<Div> = match coming.and_then(|c| Some((c, self.words.split_at_checked(c.letters)?))) {
            None => vec![one(self.words.clone(), x, 0.0, words_ink)],
            // the number moves with its own bit of the line, the rest stands still
            Some((c, (number, rest))) => {
                let at = kit.width(window, number, ty);
                let faint = Fade {
                    share: fade.share * c.share,
                    ..fade
                };
                vec![
                    one(
                        number.to_string().into(),
                        x,
                        (1.0 - c.share) * c.from,
                        faint.ink(words_ink),
                    ),
                    one(rest.to_string().into(), x + at, 0.0, words_ink),
                ]
            }
        };

        let edge = z((ty.line - high) / 2.0);
        let mut plate = div()
            .absolute()
            .left(z(-beside))
            .top(edge)
            .w(z(size))
            .h(z(high))
            .child(painted(move |b| drawn.paint(b)).absolute().size_full())
            .children(words);
        let [over, under] = self
            .near
            .map(|far| around(far.map_or(OVER, |far| OVER.min((far - high) / 2.0))));
        let side = around(BESIDE);
        let button: Stateful<Div> = div()
            .id(self.id)
            .role(Role::Button)
            .aria_label(self.called.unwrap_or_else(|| self.words.clone()))
            .absolute()
            .left(z(-beside) - dots(side))
            .top(edge - dots(over))
            .w(z(size) + dots(2.0 * side))
            .h(z(high) + dots(over + under));
        let outer = div().relative().flex_none().w(z(width)).h(z(ty.line));
        let Some(focus) = focus else {
            return outer.child(plate).child(button).into_any_element();
        };
        let button = button.track_focus(&focus.handle);
        if focus.ring || posed == Some(Posed::Keyboard) {
            plate = plate.child(ring(PLATE_RADIUS, 2.0));
        }
        let on_click = self.on_click;
        let by_reader = on_click.clone();
        // a link inside a row is not the row: its press goes no further
        outer
            .child(plate)
            .child(
                button
                    .reached(&focus.handle)
                    .opened_by_reader(self.opens, move |window, cx| {
                        if let Some(f) = &by_reader {
                            f(&ClickEvent::default(), window, cx);
                        }
                    })
                    .cursor_pointer()
                    .touch_alone(key, self.hint, cx)
                    .on_click(move |ev, window, cx| {
                        cx.stop_propagation();
                        if let Some(f) = &on_click {
                            f(ev, window, cx);
                        }
                    }),
            )
            .into_any_element()
    }
}
