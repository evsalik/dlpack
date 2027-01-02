//! One of a few: plain words in a row, and the pick sits on a lighter plate that slides.

use dlpack_words::t;
use std::rc::Rc;

use gpui::{
    AnyElement, App, ElementId, IntoElement, RenderOnce, Rgba, Role, SharedString, Toggled, Window, div,
    prelude::*,
};

use crate::areas::shared;
use crate::link::{Posed, press_share};
use crate::paint::painted;
use crate::reader::{Reader, said, words};
use crate::root::{Touch, ring, stop};
use crate::scale::{Place, dots, screen, z, zoom};
use crate::signs;
use crate::state::{Key, Kit};
use crate::switch::{Note, explanation, note_words, pointed_note, row_area, row_light, row_light_strength};
use crate::text::{Type, text};
use crate::theme::{ACCENT_INK, FILL, Fade, GREY, INK, LINE, MID, PLATE_DOWN, WHITE, col, mix, thinned};

const PLATE: u64 = 0x9101;
const PICKED: u64 = 0x9102;
const GAME: u64 = 0x9103;
const WAITS: u64 = 0x9105;
const TURN: u64 = 0x9106;
/// Between a picked choice's words and its arrow, and the arrow's box.
const ARROW_GAP: f32 = 7.0;
const ARROW: (f32, f32) = (10.0, 6.0);
/// Between two choices.
const BETWEEN: f32 = 2.0;
/// Over and under the choices in their row.
const PLATES_TOP: f32 = 5.0;
/// The first of the choices' own keys.
const CHOICES: u64 = 16;

/// One of the words to choose from.
#[derive(Clone, Debug, PartialEq)]
pub struct Choice {
    pub label: SharedString,
    /// Smaller, right behind the label: "lowest", "+2.1% FPS".
    pub small: Option<SharedString>,
    /// Deadlock's own value: the mark behind the label.
    pub stock: bool,
    /// What the foot line says while the pointer or the focus is on this one, in the place of
    /// what it says about the row.
    pub hint: Option<SharedString>,
    /// What a screen reader says about it after its name: "recommended, in your game now".
    pub described: Option<SharedString>,
    /// Its figures all have one width, so that a number that changes leaves the plate as wide.
    pub even: bool,
}

impl Choice {
    pub fn new(label: impl Into<SharedString>) -> Self {
        Self {
            label: label.into(),
            small: None,
            stock: false,
            hint: None,
            described: None,
            even: false,
        }
    }
    /// For a number that changes under the hand: see [`Choice::even`].
    pub fn even(mut self) -> Self {
        self.even = true;
        self
    }
    /// The label's and the small words' styles.
    fn types(&self) -> (Type, Type) {
        if self.even {
            (Type::BODY.even(), Type::SMALL.even())
        } else {
            (Type::BODY, Type::SMALL)
        }
    }
    pub fn small(mut self, small: impl Into<SharedString>) -> Self {
        self.small = Some(small.into());
        self
    }
    pub fn hint(mut self, hint: impl Into<SharedString>) -> Self {
        self.hint = Some(hint.into());
        self
    }
    pub fn stock(mut self, stock: bool) -> Self {
        self.stock = stock;
        self
    }
    pub fn described(mut self, words: impl Into<SharedString>) -> Self {
        self.described = Some(words.into());
        self
    }
}

impl<T: Into<SharedString>> From<T> for Choice {
    fn from(label: T) -> Self {
        Choice::new(label)
    }
}

type Pick = Rc<dyn Fn(&usize, &mut Window, &mut App)>;

/// The row of choices. As wide as its words need, 32 high.
///
/// Two marks: a line in the accent along the foot of what the pack recommends, and, once something
/// else is picked, an outline around what is in the game now.
#[derive(IntoElement)]
pub struct Plates {
    id: ElementId,
    choices: Vec<Choice>,
    picked: Option<usize>,
    recommended: Option<usize>,
    in_game: Option<usize>,
    called: SharedString,
    hint: Option<SharedString>,
    fade: Fade,
    waiting: bool,
    on_pick: Option<Pick>,
    on_tune: Option<Pick>,
    tuning: bool,
    posed: Option<Posed>,
    /// How far over and under them they answer: to the edges of the row they stand in.
    row: f32,
}

impl Plates {
    pub const HEIGHT: f32 = 32.0;
    /// How much wider the picked choice is with [`Plates::on_tune`]: its arrow and the gap before it.
    pub const ARROW_ROOM: f32 = ARROW_GAP + ARROW.0;

    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            choices: Vec::new(),
            picked: Some(0),
            recommended: None,
            in_game: None,
            called: SharedString::default(),
            hint: None,
            fade: Fade::none(),
            waiting: false,
            on_pick: None,
            on_tune: None,
            tuning: false,
            row: 0.0,
            posed: None,
        }
    }
    pub fn choice(mut self, choice: impl Into<Choice>) -> Self {
        self.choices.push(choice.into());
        self
    }
    pub fn choices(mut self, choices: impl IntoIterator<Item = impl Into<Choice>>) -> Self {
        self.choices.extend(choices.into_iter().map(Into::into));
        self
    }
    /// Which one is picked, from 0. None: no plate, as when a preset's own settings were
    /// changed one by one and it is none of them any more.
    pub fn picked(mut self, picked: impl Into<Option<usize>>) -> Self {
        self.picked = picked.into();
        self
    }
    pub fn recommended(mut self, recommended: Option<usize>) -> Self {
        self.recommended = recommended;
        self
    }
    /// What is in the game now. Its outline shows only while something else is picked.
    pub fn in_game(mut self, in_game: Option<usize>) -> Self {
        self.in_game = in_game;
        self
    }
    /// What a screen reader calls the group. A [`ChoiceRow`] gives its own name.
    pub fn called(mut self, name: impl Into<SharedString>) -> Self {
        self.called = name.into();
        self
    }
    /// What the foot line says while the group has the focus and the picked choice has no hint
    /// of its own. A [`ChoiceRow`] passes its own.
    pub fn hint(mut self, hint: impl Into<SharedString>) -> Self {
        self.hint = Some(hint.into());
        self
    }
    pub fn fade(mut self, fade: Fade) -> Self {
        self.fade = fade;
        self
    }
    /// Needs something else that is off: dimmed and not to be pressed.
    pub fn waiting(mut self, waiting: bool) -> Self {
        self.waiting = waiting;
        self
    }
    /// Called with the number of the choice that was pressed, if it is not the picked one.
    pub fn on_pick(mut self, f: impl Fn(&usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_pick = Some(Rc::new(f));
        self
    }

    /// The picked choice opens something that fine-tunes it: it has an arrow behind its words, lights
    /// up under the pointer, and a press on it (or Enter or Space) calls this with its number. A screen
    /// reader hears it as a button that is expanded or not ([`Plates::tuning`]). The other choices are
    /// as ever.
    pub fn on_tune(mut self, f: impl Fn(&usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_tune = Some(Rc::new(f));
        self
    }
    /// What [`Plates::on_tune`] opens is open: the arrow points up.
    pub fn tuning(mut self, open: bool) -> Self {
        self.tuning = open;
        self
    }
    /// The picked choice held in one state, for the gallery's picture.
    #[doc(hidden)]
    pub fn posed(mut self, posed: Option<Posed>) -> Self {
        self.posed = posed;
        self
    }

    /// The hint of the choice the pointer is on.
    fn pointed_hint(&self, kit: &Kit) -> Option<SharedString> {
        let key = Key::new(&self.id);
        self.choices
            .iter()
            .enumerate()
            .find(|(i, _)| !self.waiting && kit.hovered(key.part(*i as u64 + CHOICES)))
            .and_then(|(_, c)| c.hint.clone())
    }

    /// How high the group is, in px of the design: 32, and a little more where a choice carries
    /// small words, as on the page.
    pub fn tall(&self) -> f32 {
        choices_height(&self.choices)
    }
    /// The width the group will have, in px of the design. With [`Plates::on_tune`] it is
    /// [`Plates::ARROW_ROOM`] more.
    pub fn width(kit: &Kit, window: &Window, choices: &[Choice]) -> f32 {
        Self::width_by(choices, &|words, ty| kit.width(window, words, ty))
    }
    /// The same, with `width` to say how wide one line of words is: for tests, which have no window.
    pub fn width_by(choices: &[Choice], width: &dyn Fn(&str, Type) -> f32) -> f32 {
        let widths: f32 = choices.iter().map(|c| choice_width(c, width)).sum();
        widths + BETWEEN * choices.len().saturating_sub(1) as f32
    }
}

/// How high choices are, in px of the design: 32, and where one carries small words what the page
/// had, whose line grew by them (see [`Type::line_with`]): 33 at 100 %, 49 of the screen's pixels at
/// 150 %.
fn choices_height(choices: &[Choice]) -> f32 {
    if choices.iter().all(|c| c.small.is_none()) {
        return Plates::HEIGHT;
    }
    with_small_on_screen(zoom() * screen()) / (zoom() * screen())
}

/// The height of choices with small words in the screen's own pixels: 5 px of the design above and
/// below the line the two sizes make together.
fn with_small_on_screen(scale: f32) -> f32 {
    10.0 * scale + Type::BODY.line_with(Type::SMALL, scale).0
}

/// How far under a choice's top its small words begin, in px of the design: on the baseline of the
/// label, whose line begins 5 px down, as on the page.
fn small_top(scale: f32) -> f32 {
    5.0 + Type::BODY.beside(Type::SMALL, scale)
}

/// How far under a choice's top its label begins in choices `tall` high, in px of the design. One without
/// small words of its own stands in the middle beside those that have some.
fn label_top(choice: &Choice, tall: f32) -> f32 {
    let more = tall - Plates::HEIGHT;
    5.0 + if choice.small.is_none() { more / 2.0 } else { 0.0 }
}

fn choice_width(c: &Choice, width: &dyn Fn(&str, Type) -> f32) -> f32 {
    let (label, small_ty) = c.types();
    let small = c.small.as_ref().map_or(0.0, |s| 5.0 + width(s, small_ty));
    let mark = if c.stock {
        5.0 + width(t(STOCK), Type::SMALL)
    } else {
        0.0
    };
    width(&c.label, label) + small + mark + 24.0
}

/// The mark behind the label of Deadlock's own value.
const STOCK: &str = "stock";

/// Words of a choice that is pressed down.
struct Pressed {
    ty: Type,
    /// From where the choice's words begin, in px of the design.
    left: f32,
    /// How much lower their line begins, so that they stay on their baseline.
    down: f32,
}

impl Pressed {
    /// Words in `ty` that begin at `left` of all the choice's words, which are `wide` together, `share` of
    /// the way pressed down, at `scale`.
    fn new(ty: Type, left: f32, wide: f32, share: f32, scale: f32) -> Self {
        let small = ty.pressed(share);
        let middle = wide / 2.0;
        Self {
            ty: small,
            left: middle + (left - middle) * small.size / ty.size,
            down: ty.beside(small, scale),
        }
    }
}

impl RenderOnce for Plates {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let kit = Kit::of(cx);
        let key = Key::new(&self.id);
        let dim = kit.fade(key.part(WAITS), if self.waiting { 0.35 } else { 1.0 });
        let fade = Fade {
            share: self.fade.share * dim,
            ..self.fade
        };
        let picked = self.picked.filter(|p| *p < self.choices.len());
        // the picked one has an arrow, if it opens something
        let arrowed = picked.filter(|_| self.on_tune.is_some());
        let widths: Vec<f32> = self
            .choices
            .iter()
            .enumerate()
            .map(|(i, c)| {
                let arrow = if Some(i) == arrowed { Self::ARROW_ROOM } else { 0.0 };
                choice_width(c, &|words, ty| kit.width(window, words, ty)) + arrow
            })
            .collect();
        let mut lefts = Vec::with_capacity(widths.len());
        let mut x = 0.0;
        for w in &widths {
            lefts.push(x);
            x += w + BETWEEN;
        }
        let total = (x - BETWEEN).max(0.0);
        let parts: Vec<(f32, f32)> = lefts.iter().copied().zip(widths.iter().copied()).collect();
        let areas = shared(&parts, BETWEEN / 2.0);
        let tall = choices_height(&self.choices);
        // the one the keyboard is on
        let stands = picked.unwrap_or(0);

        // the plate lies on whole px, as the page's did
        let place = picked.map(|p| {
            let l = lefts[p].round();
            kit.strip(key.part(PLATE), l, l + widths[p].round())
        });
        let posed = self.posed;
        let pointed = |i: usize| {
            !self.waiting
                && (kit.hovered(key.part(i as u64 + CHOICES))
                    || (Some(i) == arrowed && posed == Some(Posed::Pointer)))
        };
        // the plate of one that opens something lights up under the pointer
        let plate_lit = arrowed.map_or(0.0, |p| kit.light(key.part(p as u64 + CHOICES), pointed(p)));
        let plate = fade.solid(mix(col(FILL), col(PLATE_DOWN), plate_lit));
        let rise = kit.fade_keys(key.part(TURN), if self.tuning { -1.0 } else { 1.0 });
        let game = self.in_game.filter(|g| *g < widths.len());
        let game_share = kit.fade_keys(
            key.part(GAME),
            if game.is_some() && game != picked {
                1.0
            } else {
                0.0
            },
        );
        let game_box = game.map(|g| (lefts[g], lefts[g] + widths[g]));
        let outline = thinned(fade.ink(col(LINE)), game_share);
        let rec_box = self
            .recommended
            .filter(|r| *r < widths.len())
            .map(|r| (lefts[r], lefts[r] + widths[r]));
        let accent = fade.solid(col(ACCENT_INK));

        let under = painted(move |b| {
            if let Some((l, r)) = place {
                b.rounded(l, 0.0, r, tall, 8.0, plate);
            }
            if let Some((x0, x1)) = game_box
                && game_share > 0.001
            {
                b.outline([x0, 0.0, x1, tall], 8.0, 1.0, outline);
            }
        });
        let over = painted(move |b| {
            if let Some((x0, x1)) = rec_box {
                b.foot_of_box(x0, x1, tall, 8.0, 2.0, accent);
            }
        });

        let focus = stop(key, window, cx);
        if focus.ring
            && let Some(hint) = self
                .choices
                .get(stands)
                .and_then(|c| c.hint.as_ref())
                .or(self.hint.as_ref())
        {
            kit.set_hint_now(key, hint, window);
        }
        let mut group = div()
            .id(self.id)
            .role(Role::RadioGroup)
            .aria_label(self.called)
            .aria_size_of_set(widths.len())
            .aria_disabled(self.waiting)
            .relative()
            .flex_none()
            .w(z(total))
            .h(z(tall))
            .child(under);
        for (i, choice) in self.choices.iter().enumerate() {
            let k = key.part(i as u64 + CHOICES);
            let lit = kit.light(k, pointed(i));
            let tunes = Some(i) == arrowed;
            let chosen = kit.fade_keys(k.part(PICKED), if Some(i) == picked { 1.0 } else { 0.0 });
            let mut colour = mix(col(MID), col(INK), lit.max(chosen));
            if tunes {
                colour = mix(colour, col(WHITE), lit);
            }
            let colour = fade.ink(colour);
            // pressed: the words shrink to 97 % around their middle, as on the page, so that the press is
            // seen before the button is let go
            let down = press_share(&kit, k);
            let scale = zoom() * screen();
            let (label_ty, small_ty) = choice.types();
            let label = Pressed::new(label_ty, 0.0, widths[i] - 24.0, down, scale);
            let small = choice.small.as_deref().unwrap_or_default();
            let (from, to) = areas[i];
            let mut one = div()
                .id(("choice", i))
                .role(if tunes { Role::Button } else { Role::RadioButton })
                .aria_label(said([&*choice.label, small]))
                .aria_position_in_set(i + 1)
                .aria_disabled(self.waiting)
                .left(dots(from))
                .w(dots(to - from))
                .h(crate::scale::tall(tall + 2.0 * self.row));
            let mut drawn = div()
                .absolute()
                .left(z(lefts[i]))
                .top(z(0.0))
                .w(z(widths[i]))
                .h(z(tall))
                .child(
                    text(choice.label.clone(), label.ty, colour)
                        .absolute()
                        .left(z(12.0 + label.left))
                        .at(label_top(choice, tall) + label.down),
                );
            if let Some(small) = &choice.small {
                let lw = kit.width(window, &choice.label, label_ty);
                let words = Pressed::new(small_ty, lw + 5.0, widths[i] - 24.0, down, scale);
                drawn = drawn.child(
                    text(small.clone(), words.ty, colour)
                        .absolute()
                        .left(z(12.0 + words.left))
                        .at(small_top(scale) + words.down),
                );
            }
            if !tunes {
                one = one.aria_toggled(Toggled::from(Some(i) == picked));
            }
            if tunes {
                let ink = fade.ink(mix(col(MID), col(INK), lit));
                let (wide, shrink) = (widths[i], 1.0 - 0.03 * down);
                let at = (wide - 12.0 - ARROW.0, (tall - ARROW.1) / 2.0);
                let arrow = painted(move |b| {
                    let place = |x: f32, y: f32| {
                        let (mx, my) = (wide / 2.0, tall / 2.0);
                        (mx + (x - mx) * shrink, my + (y - my) * shrink)
                    };
                    signs::draw(b, &signs::unfolds(rise), at, place, ink);
                });
                drawn = drawn.child(arrow);
            }
            // behind the label and its small words, on their baseline and darker than they are
            if choice.stock {
                let small = choice
                    .small
                    .as_ref()
                    .map_or(0.0, |s| 5.0 + kit.width(window, s, choice.types().1));
                let lw = kit.width(window, &choice.label, choice.types().0) + small;
                let words = Pressed::new(Type::SMALL, lw + 5.0, widths[i] - 24.0, down, scale);
                let top = label_top(choice, tall) + Type::BODY.beside(Type::SMALL, scale);
                drawn = drawn.child(
                    text(t(STOCK), words.ty, fade.ink(col(GREY)))
                        .absolute()
                        .left(z(12.0 + words.left))
                        .at(top + words.down),
                );
            }
            if let Some(described) = &choice.described {
                one = one.aria_description(described.clone());
            }
            if !self.waiting {
                if i == stands {
                    // the group has the keyboard, and this one is what is read
                    one = one.aria_active_descendant();
                }
                // a press picks another one, or opens what the picked one opens
                let press = if Some(i) != picked {
                    self.on_pick.clone()
                } else {
                    self.on_tune.clone()
                };
                let by_reader = press.clone();
                one = one.opened_by_reader(tunes.then_some(self.tuning), move |window, cx| {
                    if let Some(f) = &by_reader {
                        f(&i, window, cx);
                    }
                });
                one = one.cursor_pointer().touch(k, cx).on_click(move |_, window, cx| {
                    if let Some(f) = &press {
                        f(&i, window, cx);
                    }
                });
            }
            group = group.child(drawn).child(one.at(-self.row));
        }
        group = group.child(over);
        if self.waiting || widths.is_empty() {
            return group;
        }
        if focus.ring {
            // the group is one stop; the ring is around the word the keyboard is on
            group = group.child(
                div()
                    .absolute()
                    .left(z(lefts[stands]))
                    .top(z(0.0))
                    .w(z(widths[stands]))
                    .h(z(tall))
                    .child(ring(8.0, 3.0)),
            );
        }
        let (on_pick, on_tune) = (self.on_pick, self.on_tune);
        let n = widths.len();
        group
            .track_focus(&focus.handle)
            .reached(&focus.handle)
            .on_key_down(move |ev, window, cx| {
                if matches!(ev.keystroke.key.as_str(), "enter" | "space")
                    && let (Some(p), Some(f)) = (picked, &on_tune)
                {
                    cx.stop_propagation();
                    if !ev.is_held {
                        f(&p, window, cx);
                    }
                    return;
                }
                // past the last one comes the first, as with the page's choices
                let to = match ev.keystroke.key.as_str() {
                    // none is picked: the one the ring is on
                    "enter" | "space" if picked.is_none() && !ev.is_held => stands,
                    "left" | "up" => (stands + n - 1) % n,
                    "right" | "down" => (stands + 1) % n,
                    "home" => 0,
                    "end" => n - 1,
                    _ => return,
                };
                cx.stop_propagation();
                if Some(to) != picked
                    && let Some(f) = &on_pick
                {
                    f(&to, window, cx);
                }
            })
    }
}

/// What stands at the left of a row 42 high: its name, what comes right behind it, its notes.
#[allow(clippy::too_many_arguments)]
pub(crate) fn row_head(
    row: Key,
    name: SharedString,
    colour: Rgba,
    after_name: Option<(AnyElement, f32)>,
    notes: &[Note],
    fade: Fade,
    window: &Window,
    cx: &App,
) -> Vec<AnyElement> {
    let kit = Kit::of(cx);
    let mut x = kit.width(window, &name, Type::NAME);
    let mut head = vec![
        text(name, Type::NAME, colour)
            .absolute()
            .left(z(0.0))
            .at(10.0)
            .into_any_element(),
    ];
    if let Some((element, width)) = after_name {
        head.push(
            div()
                .absolute()
                .left(z(x + 4.0))
                .child(element)
                .at(5.0)
                .into_any_element(),
        );
        x += 4.0 + width;
    }
    for (n, note) in notes.iter().enumerate() {
        x += 12.0;
        let ty = if note.strong {
            Type::NOTE_STRONG
        } else {
            Type::NOTE
        };
        let colour = fade.ink(col(note.colour()));
        head.push(
            note_words(row, n, note, ty, colour, cx)
                .absolute()
                .left(z(x))
                .at(13.0)
                .into_any_element(),
        );
        x += kit.width(window, &note.text, ty);
    }
    head
}

/// A row with a name on the left and choices on the right. Not a button itself: it only lights
/// up under the pointer. 504 x 42, and taller by its explanation as `opened` goes to 1. Choices
/// with small words are higher, and their row with them: ask [`ChoiceRow::tall`].
#[derive(IntoElement)]
pub struct ChoiceRow {
    id: ElementId,
    name: SharedString,
    called: Option<SharedString>,
    plates: Plates,
    width: f32,
    height: Option<f32>,
    notes: Vec<Note>,
    after_name: Option<(AnyElement, f32)>,
    explanation: Rc<[SharedString]>,
    opened: f32,
    hint: Option<SharedString>,
    fade: Fade,
    waiting: bool,
    unlit: bool,
    lit: bool,
}

impl ChoiceRow {
    pub const HEIGHT: f32 = 42.0;

    pub fn new(id: impl Into<ElementId>, name: impl Into<SharedString>, plates: Plates) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            called: None,
            plates,
            width: 504.0,
            height: None,
            notes: Vec::new(),
            after_name: None,
            explanation: Rc::from([]),
            opened: 0.0,
            hint: None,
            fade: Fade::none(),
            waiting: false,
            unlit: false,
            lit: false,
        }
    }
    /// The row has no light of its own under the pointer: the screen lights it together with what
    /// stands under it ([`crate::row_light`]).
    pub fn unlit(mut self, unlit: bool) -> Self {
        self.unlit = unlit;
        self
    }
    /// Lit as under the pointer: for a moment, when the player was led to this row.
    pub fn lit(mut self, lit: bool) -> Self {
        self.lit = lit;
        self
    }
    /// The whole name for a screen reader, where the one on the screen was cut.
    pub fn called(mut self, name: impl Into<SharedString>) -> Self {
        self.called = Some(name.into());
        self
    }
    /// How high the row is with its explanation closed, in px of the design: 42, and more by what
    /// its choices are higher than 32.
    pub fn tall(&self) -> f32 {
        Self::HEIGHT + self.more()
    }
    fn more(&self) -> f32 {
        self.plates.tall() - Plates::HEIGHT
    }
    pub fn width(mut self, width: f32) -> Self {
        self.width = width;
        self
    }
    /// The whole height, where something else stands in the row under the choices. It has to hold
    /// [`ChoiceRow::tall`].
    pub fn height(mut self, height: f32) -> Self {
        self.height = Some(height);
        self
    }
    pub fn note(mut self, note: Note) -> Self {
        self.notes.push(note);
        self
    }
    /// Something `width` wide right behind the name, 4 px from it and before the notes, as in a
    /// [`crate::SwitchRow`].
    pub fn after_name(mut self, element: impl IntoElement, width: f32) -> Self {
        self.after_name = Some((element.into_any_element(), width));
        self
    }
    /// The lines of "What they do", across the row's whole width, and how far they are opened.
    pub fn explanation(mut self, lines: Rc<[SharedString]>, opened: f32) -> Self {
        self.explanation = lines;
        self.opened = opened;
        self
    }
    /// What the foot line says while the pointer is on the row.
    pub fn hint(mut self, hint: impl Into<SharedString>) -> Self {
        self.hint = Some(hint.into());
        self
    }
    pub fn fade(mut self, fade: Fade) -> Self {
        self.fade = fade;
        self
    }
    /// Needs something else that is off: dimmed, not to be pressed, in its place.
    pub fn waiting(mut self, waiting: bool) -> Self {
        self.waiting = waiting;
        self
    }
}

impl RenderOnce for ChoiceRow {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let kit = Kit::of(cx);
        let key = Key::new(&self.id);
        let (w, fade) = (self.width, self.fade);
        let opened = self.opened.clamp(0.0, 1.0);
        let more = self.more();
        let h = self
            .height
            .unwrap_or(Self::HEIGHT + more + 18.0 * self.explanation.len() as f32 * opened);
        let mut plates = self.plates.waiting(self.waiting);
        plates.row = PLATES_TOP;
        let notes = self.notes.iter().map(|note| &*note.text);
        plates.called = said(
            [&**self.called.as_ref().unwrap_or(&self.name)]
                .into_iter()
                .chain(notes),
        );
        if plates.hint.is_none() {
            plates.hint = self.hint.clone();
        }
        let hint = plates
            .pointed_hint(&kit)
            .or_else(|| pointed_note(&kit, key, &self.notes))
            .or(self.hint);
        let hovered = kit.hovered(key) || self.lit;
        let light = row_light_strength(&kit, key, hovered && !self.unlit, false, fade);
        let hover_share = kit.light(key, hovered);
        let name_colour = if self.waiting {
            fade.ink(col(MID))
        } else {
            fade.ink(mix(col(INK), col(WHITE), hover_share))
        };
        let mut row = div()
            .id(self.id)
            .relative()
            .flex_none()
            .w(z(w))
            .h(z(h))
            .child(row_light(light, 1.0, h - 2.0, w))
            .child(row_area(w, h).touch_with_hint(key, hint, cx).at(0.0));
        let head = row_head(
            key,
            self.name,
            name_colour,
            self.after_name,
            &self.notes,
            fade,
            window,
            cx,
        );
        // beside choices higher than 32 the page kept the name in the middle
        row = if more > 0.0 {
            row.child(
                div()
                    .absolute()
                    .left(z(0.0))
                    .w(z(w))
                    .children(head)
                    .at(more / 2.0),
            )
        } else {
            row.children(head)
        };
        row = row.child(
            div()
                .absolute()
                .right(z(0.0))
                .child(plates.fade(fade))
                .at(PLATES_TOP),
        );
        if let Some(explained) = explanation(&self.explanation, opened, 0.0, 32.0 + more, w, fade) {
            row = row
                .child(explained)
                .child(words("explained", self.explanation.join(" ")));
        }
        row
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::motion::{Bez, PRESS_MS};
    use crate::scale::half_up;

    // Chrome with the page's own style sheet, one row with "Brighter +2.1% FPS", at five scalings: how
    // high the choice is, and by how many rows the gain's letters and the row's name stand lower than
    // they would in a row of plain choices.
    #[test]
    fn the_stock_mark_widens_a_choice_and_leaves_its_height() {
        let words = |text: &str, _: Type| 8.0 * text.len() as f32;
        let plain = [Choice::new("Normal")];
        let marked = [Choice::new("Normal").stock(true)];
        let wider = Plates::width_by(&marked, &words) - Plates::width_by(&plain, &words);
        assert_eq!(wider, 5.0 + 8.0 * 5.0);
        assert_eq!(choices_height(&marked), Plates::HEIGHT);
    }

    #[test]
    fn choices_with_a_gain_are_as_high_as_the_page_had_them() {
        let page = [(1.0, 33.0), (1.25, 40.0), (1.5, 49.0), (1.75, 57.0), (2.0, 65.0)];
        for (scale, high) in page {
            assert_eq!(with_small_on_screen(scale), high, "at {scale}");
        }
    }

    // rows of the screen the gain's line begins under the label's
    #[test]
    fn a_gain_stands_on_the_baseline_of_its_choice() {
        for (scale, lower) in [(1.0, 1.0), (1.25, 0.0), (1.5, 1.0), (1.75, 1.0), (2.0, 1.0)] {
            let under_label = (small_top(scale) - 5.0) * scale;
            assert_eq!(under_label.round(), lower, "at {scale}");
        }
    }

    #[test]
    fn pressed_words_shrink_around_their_middle_and_stay_on_their_baseline() {
        // "Brighter +2.1% FPS": 55 px, a gap of 5, 60 px
        for scale in [1.0, 1.25, 1.5, 1.75, 2.0] {
            let label = |share| Pressed::new(Type::BODY, 0.0, 120.0, share, scale);
            let gain = |share| Pressed::new(Type::SMALL, 60.0, 120.0, share, scale);
            assert_eq!(
                (label(0.0).ty, label(0.0).left, label(0.0).down),
                (Type::BODY, 0.0, 0.0)
            );
            assert!((label(1.0).ty.size - 15.0 * 0.97).abs() < 1e-4);
            assert!((label(1.0).left - 1.8).abs() < 1e-3);
            // it begins in the middle, and stays there
            assert_eq!((gain(0.0).left, gain(1.0).left), (60.0, 60.0));
            for (words, ty) in [(label(1.0), Type::BODY), (gain(1.0), Type::SMALL)] {
                let row = words.down * scale + words.ty.baseline_on_screen(scale);
                assert!((row - ty.baseline_on_screen(scale)).abs() < 1e-3, "at {scale}");
            }
        }
    }

    // the letters have another size in the first picture after a press, 5 to 8 ms later on the laptop
    #[test]
    fn a_press_is_seen_in_its_first_picture() {
        let share = |ms: f64| Bez::OUT.at(ms / PRESS_MS) as f32;
        assert!(Type::BODY.pressed(share(5.0)).size < Type::BODY.size);
    }

    // "Bilinear" beside "16x about -2% FPS", in a row that begins on a whole pixel
    #[test]
    fn a_plain_choice_stands_in_the_middle_beside_higher_ones() {
        for (scale, top) in [(1.0, 6.0), (1.25, 6.0), (1.5, 8.0), (1.75, 9.0), (2.0, 11.0)] {
            let tall = with_small_on_screen(scale) / scale;
            assert_eq!(
                half_up(label_top(&"Bilinear".into(), tall) * scale),
                top,
                "at {scale}"
            );
            let with = Choice::new("16x").small("about -2% FPS");
            assert_eq!(label_top(&with, tall), 5.0);
        }
    }

    #[test]
    fn the_name_stays_in_the_middle_beside_higher_choices() {
        let page = [(1.0, 1.0), (1.25, 0.0), (1.5, 1.0), (1.75, 0.0), (2.0, 1.0)];
        for (scale, down) in page {
            let more = with_small_on_screen(scale) / scale - Plates::HEIGHT;
            let name = half_up((10.0 + more / 2.0) * scale) - half_up(10.0 * scale);
            assert_eq!(name, down, "at {scale}");
        }
    }
}
