//! Links: words with a thin line under them, alone or inside text that wraps. With a [`Look`] a link is a
//! button: a plate that does something, or words with an arrow that lead somewhere or unfold something.

use std::rc::Rc;

use gpui::{
    App, ClickEvent, Div, ElementId, IntoElement, MouseButton, RenderOnce, Role, SharedString, Stateful,
    Window, div, prelude::*,
};

use crate::motion::{Bez, PRESS_MS};
use crate::paint::{Brush, painted};
use crate::reader::{Reader, words};
use crate::root::{Touch, ring, stop};
use crate::scale::{Place, dots, screen, spot, z, zoom};
use crate::signs::{self, Sign};
use crate::state::{Key, Kit};
use crate::text::{Type, text};
use crate::theme::{
    ARROW_HOVER, ARROW_PRESSED, ARROW_WORDS, FILL, Fade, INK, MID, OFF_INK, PLATE, PLATE_DOWN, PLATE_OFF,
    PLATE_OFF_ON_BASE, PLATE_ON_BASE, UNDERLINE_REST, WHITE, col, col_a, mix, thinned,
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

/// One piece of a link on one line: the words and their line, 4 px under the baseline. GPUI
/// cannot put an underline there, so it is drawn.
fn piece(words: SharedString, ty: Type, width: f32, lit: f32, line_lit: f32, fade: Fade) -> Div {
    let colour = fade.ink(mix(col(MID), col(INK), lit));
    let line = fade.ink(mix(col_a(WHITE, UNDERLINE_REST), col(INK), line_lit));
    // as Chrome drew it: 4 px under the baseline and 1 px thick, each rounded on the screen, so at 150 %
    // it is 2 px thick
    let scale = screen() * zoom();
    let under = ty.baseline_on_screen(scale) + (4.0 * scale).round();
    let thick = scale.round().max(1.0);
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
                .h(dots(thick))
                .bg(line),
        )
}

/// The name of a row in the colours a row gives it, with the link's line under the pointer only.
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

/// A link on one line: "What they do", "All off", "2 changes from recommended".
#[derive(IntoElement)]
pub struct Link {
    id: ElementId,
    words: SharedString,
    ty: Type,
    lit: bool,
    opens: Option<bool>,
    look: Option<Look>,
    off: bool,
    on_base: bool,
    middle: bool,
    posed: Option<Posed>,
    quiet_line: bool,
    light: bool,
    name: Option<bool>,
    called: Option<SharedString>,
    min_width: f32,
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
            look: None,
            off: false,
            on_base: false,
            middle: false,
            posed: None,
            quiet_line: false,
            light: false,
            name: None,
            called: None,
            min_width: 0.0,
            coming: None,
            hint: None,
            fade: Fade::none(),
            on_click: None,
        }
    }
    /// Another text style than the small one, such as [`Type::BODY`] under the heading.
    pub fn ty(mut self, ty: Type) -> Self {
        self.ty = ty;
        self
    }
    /// What it opens is open: the words are lit.
    pub fn lit(mut self, lit: bool) -> Self {
        self.lit = lit;
        self
    }
    /// It opens and shuts something, and whether that is open now: a screen reader says so.
    pub fn opens(mut self, open: Option<bool>) -> Self {
        self.opens = open;
        self
    }
    /// A button: a plate, or words with an arrow. Without it, words with a line under them.
    pub fn look(mut self, look: Look) -> Self {
        self.look = Some(look);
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
    /// The line under it stays faint while it is lit, as under "What they do".
    pub fn quiet_line(mut self) -> Self {
        self.quiet_line = true;
        self
    }
    /// Its words are light at rest too and only the line under it answers the pointer, as in the title bar.
    pub fn light(mut self) -> Self {
        self.light = true;
        self
    }
    /// A name that can be typed over: it looks like the name of a row whose switch is `on`, and the line
    /// under it shows only under the pointer.
    pub fn name_of_row(mut self, on: bool) -> Self {
        self.name = Some(on);
        self
    }
    /// What a screen reader calls it, where that is more than its words.
    pub fn called(mut self, name: impl Into<SharedString>) -> Self {
        self.called = Some(name.into());
        self
    }
    /// At least this wide, the words at its right end: "All off" keeps the room of "All on".
    pub fn min_width(mut self, width: f32) -> Self {
        self.min_width = width;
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

    /// How wide it will be, in px of the design.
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

impl Link {
    /// A link with a [`Look`]. It takes its words and `extra` in the layout, one line high; what is drawn and
    /// pressed is the plate, which reaches over the line above and below, and beside words with an arrow.
    fn button(self, look: Look, window: &mut Window, cx: &mut App) -> Div {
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
        let hover = kit.fade(key, if can && pointed { 1.0 } else { 0.0 });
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
                let rest = if self.on_base { PLATE_ON_BASE } else { PLATE };
                let over = mix(col(rest), col(FILL), hover);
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

        let mut button: Stateful<Div> = div()
            .id(self.id)
            .role(Role::Button)
            .aria_label(self.words.clone())
            .absolute()
            .left(z(-beside))
            .top(z((ty.line - high) / 2.0))
            .w(z(size))
            .h(z(high))
            .child(painted(move |b| drawn.paint(b)).absolute().size_full())
            .children(words);
        let outer = div().relative().flex_none().w(z(width)).h(z(ty.line));
        let Some(focus) = focus else {
            return outer.child(button);
        };
        button = button.track_focus(&focus.handle);
        if focus.ring || posed == Some(Posed::Keyboard) {
            button = button.child(ring(PLATE_RADIUS, 2.0));
        }
        let on_click = self.on_click;
        let by_reader = on_click.clone();
        // a link inside a row is not the row: its press goes no further
        outer.child(
            button
                .reached(&focus.handle)
                .opened_by_reader(self.opens, move |window, cx| {
                    if let Some(f) = &by_reader {
                        f(&ClickEvent::default(), window, cx);
                    }
                })
                .cursor_pointer()
                .touch_with_hint(key, self.hint, cx)
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(move |ev, window, cx| {
                    cx.stop_propagation();
                    if let Some(f) = &on_click {
                        f(ev, window, cx);
                    }
                }),
        )
    }
}

impl RenderOnce for Link {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        if let Some(look) = self.look {
            return self.button(look, window, cx).into_any_element();
        }
        let kit = Kit::of(cx);
        let key = Key::new(&self.id);
        let words_w = kit.width(window, &self.words, self.ty);
        let w = words_w.max(self.min_width);
        let hover = kit.fade(key, if kit.hovered(key) { 1.0 } else { 0.0 });
        let lit = kit.fade(key.part(LIT), if self.lit { 1.0 } else { 0.0 });
        let line_lit = if self.quiet_line && self.lit {
            0.0
        } else {
            hover.max(lit)
        };
        let words_lit = if self.light { 1.0 } else { hover.max(lit) };
        let focus = stop(key, window, cx);
        if focus.ring
            && let Some(hint) = &self.hint
        {
            kit.set_hint_now(key, hint, window);
        }
        let on = self
            .name
            .map(|on| kit.fade(key.part(LIT), if on { 1.0 } else { 0.0 }));
        let one = |words: SharedString, width: f32, fade: Fade| {
            piece(words, self.ty, width, words_lit, line_lit, fade)
        };
        let coming = self.coming.filter(|c| c.share < 1.0);
        let pieces = match coming.and_then(|c| Some((c, self.words.split_at_checked(c.letters)?))) {
            None => vec![
                match on {
                    Some(on) => name_piece(self.words.clone(), self.ty, words_w, on, hover, self.fade),
                    None => one(self.words.clone(), words_w, self.fade),
                }
                .at(0.0),
            ],
            // the number moves with its own bit of the line, the rest stands still
            Some((c, (number, rest))) => {
                let at = kit.width(window, number, self.ty);
                let faint = Fade {
                    share: self.fade.share * c.share,
                    ..self.fade
                };
                vec![
                    one(number.to_string().into(), at, faint).at((1.0 - c.share) * c.from),
                    div()
                        .left(z(at))
                        .child(one(rest.to_string().into(), words_w - at, self.fade))
                        .at(0.0),
                ]
            }
        };
        let mut link = div()
            .id(self.id)
            .role(Role::Button)
            .aria_label(self.called.unwrap_or_else(|| self.words.clone()))
            .relative()
            .flex_none()
            .w(z(w))
            .h(z(self.ty.line))
            .track_focus(&focus.handle)
            .child(div().absolute().left(z(w - words_w)).top(z(0.0)).children(pieces));
        if focus.ring {
            link = link.child(ring(6.0, if self.light { 2.0 } else { 3.0 }));
        }
        let on_click = self.on_click;
        let by_reader = on_click.clone();
        // a link inside a row is not the row: its press goes no further
        link.reached(&focus.handle)
            .opened_by_reader(self.opens, move |window, cx| {
                if let Some(f) = &by_reader {
                    f(&ClickEvent::default(), window, cx);
                }
            })
            .cursor_pointer()
            .touch_with_hint(key, self.hint, cx)
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(move |ev, window, cx| {
                cx.stop_propagation();
                if let Some(f) = &on_click {
                    f(ev, window, cx);
                }
            })
            .into_any_element()
    }
}

enum Part {
    Plain(SharedString),
    Link(SharedString, Option<Click>),
}

/// Text that wraps, with links inside it: "Deadlock is running. Close it or [install later]."
///
/// Give it a width; it is as high as its lines need ([`LinkedText::lines`] says how many).
#[derive(IntoElement)]
pub struct LinkedText {
    id: ElementId,
    ty: Type,
    width: f32,
    colour: u32,
    parts: Vec<Part>,
    fade: Fade,
}

/// A run of words on one line that belong to one part.
struct Run {
    part: usize,
    words: String,
    /// A space stands between this run and the one before it on the line.
    gap: bool,
}

impl LinkedText {
    pub fn new(id: impl Into<ElementId>, width: f32) -> Self {
        Self {
            id: id.into(),
            ty: Type::BODY,
            width,
            colour: MID,
            parts: Vec::new(),
            fade: Fade::none(),
        }
    }
    pub fn ty(mut self, ty: Type) -> Self {
        self.ty = ty;
        self
    }
    /// The colour of the plain words, from the kit's colours. Grey unless said.
    pub fn colour(mut self, colour: u32) -> Self {
        self.colour = colour;
        self
    }
    pub fn fade(mut self, fade: Fade) -> Self {
        self.fade = fade;
        self
    }
    /// Plain words. Spaces at its ends count: `"Close it or "` then a link.
    pub fn plain(mut self, words: impl Into<SharedString>) -> Self {
        self.parts.push(Part::Plain(words.into()));
        self
    }
    /// Words that are a link.
    pub fn link(
        mut self,
        words: impl Into<SharedString>,
        f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.parts.push(Part::Link(words.into(), Some(Rc::new(f))));
        self
    }

    fn words_of(part: &Part) -> &str {
        match part {
            Part::Plain(w) | Part::Link(w, _) => w,
        }
    }

    /// Breaks the parts into lines of runs.
    fn lay_out(&self, kit: &Kit, window: &Window) -> Vec<Vec<Run>> {
        // every word with its part, and whether a space stands before it
        let mut words: Vec<(usize, &str, bool)> = Vec::new();
        let mut space_before = false;
        for (p, part) in self.parts.iter().enumerate() {
            let text = Self::words_of(part);
            space_before |= text.starts_with(char::is_whitespace);
            for word in text.split_whitespace() {
                words.push((p, word, space_before));
                space_before = true;
            }
            space_before = text.ends_with(char::is_whitespace);
        }
        let space = kit.width(window, "a a", self.ty) - 2.0 * kit.width(window, "a", self.ty);
        let mut lines: Vec<Vec<Run>> = vec![Vec::new()];
        let mut used = 0.0;
        for (part, word, space_before) in words {
            let w = kit.width(window, word, self.ty);
            let line = lines.last_mut().expect("one line at least");
            let gap = space_before && !line.is_empty();
            let needs = w + if gap { space } else { 0.0 };
            if !line.is_empty() && space_before && used + needs > self.width {
                lines.push(vec![Run {
                    part,
                    words: word.to_string(),
                    gap: false,
                }]);
                used = w;
                continue;
            }
            used += needs;
            match line.last_mut() {
                Some(run) if run.part == part => {
                    if gap {
                        run.words.push(' ');
                    }
                    run.words.push_str(word);
                }
                _ => line.push(Run {
                    part,
                    words: word.to_string(),
                    gap,
                }),
            }
        }
        lines
    }

    /// How many lines it takes at its width.
    pub fn lines(&self, kit: &Kit, window: &Window) -> usize {
        self.lay_out(kit, window).len()
    }
}

impl RenderOnce for LinkedText {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let kit = Kit::of(cx);
        let key = Key::new(&self.id);
        let lines = self.lay_out(&kit, window);
        let space = kit.width(window, "a a", self.ty) - 2.0 * kit.width(window, "a", self.ty);
        let (ty, fade) = (self.ty, self.fade);
        let plain = fade.ink(col(self.colour));
        // one stop and one hover for each link, however many lines it runs over
        let stops: Vec<Option<(Key, crate::root::Stop, f32)>> = self
            .parts
            .iter()
            .enumerate()
            .map(|(p, part)| match part {
                Part::Plain(_) => None,
                Part::Link(..) => {
                    let k = key.part(p as u64 + 16);
                    let hover = kit.fade(k, if kit.hovered(k) { 1.0 } else { 0.0 });
                    Some((k, stop(k, window, cx), hover))
                }
            })
            .collect();
        let mut seen = vec![0usize; self.parts.len()];
        let mut block = div()
            .id(self.id)
            .flex_none()
            .w(z(self.width))
            .h(z(ty.line * lines.len() as f32));
        for (n, line) in lines.into_iter().enumerate() {
            let mut row = div().flex().flex_row().h(z(ty.line));
            for run in line {
                let w = kit.width(window, &run.words, ty);
                let left = if run.gap { space } else { 0.0 };
                match (&self.parts[run.part], &stops[run.part]) {
                    (Part::Link(_, on_click), Some((k, focus, hover))) => {
                        let nth = seen[run.part];
                        seen[run.part] += 1;
                        let mut link: Stateful<Div> = div()
                            .id(("link", run.part * 64 + nth))
                            .relative()
                            .flex_none()
                            .ml(z(left))
                            .child(piece(run.words.into(), ty, w, *hover, *hover, fade));
                        if nth == 0 {
                            let by_reader = on_click.clone();
                            link = link
                                .role(Role::Button)
                                .aria_label(Self::words_of(&self.parts[run.part]).trim().to_string())
                                .track_focus(&focus.handle)
                                .reached(&focus.handle)
                                .pressed_by_reader(move |window, cx| {
                                    if let Some(f) = &by_reader {
                                        f(&ClickEvent::default(), window, cx);
                                    }
                                });
                        }
                        if focus.ring {
                            link = link.child(ring(6.0, 3.0));
                        }
                        let on_click = on_click.clone();
                        row = row.child(link.cursor_pointer().touch(*k, cx).on_click(
                            move |ev, window, cx| {
                                if let Some(f) = &on_click {
                                    f(ev, window, cx);
                                }
                            },
                        ));
                    }
                    (part, _) => {
                        let mut bit = text(run.words, ty, plain).relative().flex_none().ml(z(left));
                        if seen[run.part] == 0 {
                            let whole = Self::words_of(part).trim().to_string();
                            bit = bit.child(words(("words", run.part), whole));
                        }
                        seen[run.part] += 1;
                        row = row.child(bit);
                    }
                }
            }
            block = block.child(spot(0.0, n as f32 * ty.line, row));
        }
        block
    }
}
