//! One of a few: plain words in a row, and the pick sits on a lighter plate that slides.

use std::rc::Rc;

use gpui::{
    AnyElement, App, ElementId, IntoElement, RenderOnce, Rgba, SharedString, Window, div, prelude::*,
};

use crate::motion::{Bez, PRESS_MS, PRESSED_SCALE};
use crate::paint::painted;
use crate::root::{Touch, ring, stop};
use crate::scale::{z, z_up};
use crate::state::{Key, Kit};
use crate::switch::{Note, explanation, note_words, pointed_note, row_light, row_light_strength};
use crate::text::{Type, text};
use crate::theme::{FILL, Fade, GOLD, INK, LINE, MID, WHITE, col, mix, thinned};

const PLATE: u64 = 0x9101;
const PICKED: u64 = 0x9102;
const GAME: u64 = 0x9103;
const PRESS: u64 = 0x9104;
const WAITS: u64 = 0x9105;
/// The first of the choices' own keys.
const CHOICES: u64 = 16;

/// One of the words to choose from.
#[derive(Clone, Debug, PartialEq)]
pub struct Choice {
    pub label: SharedString,
    /// Smaller, right behind the label: "lowest", "+2.1% FPS".
    pub small: Option<SharedString>,
    /// What the foot line says while the pointer or the focus is on this one, in the place of
    /// what it says about the row.
    pub hint: Option<SharedString>,
}

impl Choice {
    pub fn new(label: impl Into<SharedString>) -> Self {
        Self {
            label: label.into(),
            small: None,
            hint: None,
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
}

impl<T: Into<SharedString>> From<T> for Choice {
    fn from(label: T) -> Self {
        Choice::new(label)
    }
}

type Pick = Rc<dyn Fn(&usize, &mut Window, &mut App)>;

/// The row of choices. As wide as its words need, 32 high.
///
/// Two marks: a mustard line along the foot of what the pack recommends, and, once something
/// else is picked, an outline around what is in the game now.
#[derive(IntoElement)]
pub struct Plates {
    id: ElementId,
    choices: Vec<Choice>,
    picked: Option<usize>,
    recommended: Option<usize>,
    in_game: Option<usize>,
    hint: Option<SharedString>,
    fade: Fade,
    waiting: bool,
    on_pick: Option<Pick>,
}

impl Plates {
    pub const HEIGHT: f32 = 32.0;

    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            choices: Vec::new(),
            picked: Some(0),
            recommended: None,
            in_game: None,
            hint: None,
            fade: Fade::none(),
            waiting: false,
            on_pick: None,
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

    /// The hint of the choice the pointer is on.
    fn pointed_hint(&self, kit: &Kit) -> Option<SharedString> {
        let key = Key::new(&self.id);
        self.choices
            .iter()
            .enumerate()
            .find(|(i, _)| !self.waiting && kit.hovered(key.part(*i as u64 + CHOICES)))
            .and_then(|(_, c)| c.hint.clone())
    }

    /// The width the group will have, in px of the design.
    pub fn width(kit: &Kit, window: &Window, choices: &[Choice]) -> f32 {
        let widths: f32 = choices.iter().map(|c| choice_width(kit, window, c)).sum();
        widths + 2.0 * choices.len().saturating_sub(1) as f32
    }
}

fn choice_width(kit: &Kit, window: &Window, c: &Choice) -> f32 {
    let small = c
        .small
        .as_ref()
        .map_or(0.0, |s| 5.0 + kit.width(window, s, Type::SMALL));
    kit.width(window, &c.label, Type::BODY) + small + 24.0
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
        let widths: Vec<f32> = self
            .choices
            .iter()
            .map(|c| choice_width(&kit, window, c))
            .collect();
        let mut lefts = Vec::with_capacity(widths.len());
        let mut x = 0.0;
        for w in &widths {
            lefts.push(x);
            x += w + 2.0;
        }
        let total = (x - 2.0).max(0.0);
        let picked = self.picked.filter(|p| *p < widths.len());
        // the one the keyboard is on
        let stands = picked.unwrap_or(0);

        // the plate lies on whole px, as the page's did
        let place = picked.map(|p| {
            let l = lefts[p].round();
            kit.strip(key.part(PLATE), l, l + widths[p].round())
        });
        let plate = fade.solid(col(FILL));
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
        let gold = fade.solid(col(GOLD));

        let under = painted(move |b| {
            if let Some((l, r)) = place {
                b.rounded(l, 0.0, r, 32.0, 8.0, plate);
            }
            if let Some((x0, x1)) = game_box
                && game_share > 0.001
            {
                b.outline([x0, 0.0, x1, 32.0], 8.0, 1.0, outline);
            }
        });
        let over = painted(move |b| {
            if let Some((x0, x1)) = rec_box {
                b.foot_of_box(x0, x1, 32.0, 8.0, 2.0, gold);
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
            .relative()
            .flex_none()
            .w(z(total))
            .h(z(Self::HEIGHT))
            .child(under);
        for (i, choice) in self.choices.iter().enumerate() {
            let k = key.part(i as u64 + CHOICES);
            let lit = kit.fade(k, if kit.hovered(k) && !self.waiting { 1.0 } else { 0.0 });
            let chosen = kit.fade_keys(k.part(PICKED), if Some(i) == picked { 1.0 } else { 0.0 });
            let colour = fade.ink(mix(col(MID), col(INK), lit.max(chosen)));
            // pressed: the word comes 3 % closer to its middle. GPUI cannot scale text, so only its place moves.
            let down = kit.tween(
                k.part(PRESS),
                if kit.pressed(k) && !self.waiting { 1.0 } else { 0.0 },
                PRESS_MS,
                Bez::OUT,
                kit.keys(),
            );
            let label_w = widths[i] - 24.0;
            let squeeze = (1.0 - PRESSED_SCALE as f32) * down * label_w / 2.0;
            let mut one = div()
                .id(("choice", i))
                .absolute()
                .left(z(lefts[i]))
                .top(z(0.0))
                .w(z(widths[i]))
                .h(z(Self::HEIGHT))
                .child(
                    text(choice.label.clone(), Type::BODY, colour)
                        .absolute()
                        .left(z(12.0 + squeeze))
                        .top(z(5.0)),
                );
            if let Some(small) = &choice.small {
                let lw = kit.width(window, &choice.label, Type::BODY);
                one = one.child(
                    text(small.clone(), Type::SMALL, colour)
                        .absolute()
                        .left(z(12.0 + lw + 5.0 - squeeze))
                        .top(z(5.0)),
                );
            }
            if !self.waiting {
                let on_pick = self.on_pick.clone();
                one = one.cursor_pointer().touch(k, cx).on_click(move |_, window, cx| {
                    if Some(i) != picked
                        && let Some(f) = &on_pick
                    {
                        f(&i, window, cx);
                    }
                });
            }
            group = group.child(one);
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
                    .h(z(Self::HEIGHT))
                    .child(ring(8.0, 3.0)),
            );
        }
        let on_pick = self.on_pick;
        let n = widths.len();
        group
            .track_focus(&focus.handle)
            .on_key_down(move |ev, window, cx| {
                // past the last one comes the first, as with the page's choices
                let to = match ev.keystroke.key.as_str() {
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
            .top(z(10.0))
            .into_any_element(),
    ];
    if let Some((element, width)) = after_name {
        head.push(
            div()
                .absolute()
                .left(z(x + 4.0))
                .top(z(5.0))
                .child(element)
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
        let colour = fade.ink(col(if note.strong { GOLD } else { MID }));
        head.push(
            note_words(row, n, note, ty, colour, cx)
                .absolute()
                .left(z(x))
                .top(z(13.0))
                .into_any_element(),
        );
        x += kit.width(window, &note.text, ty);
    }
    head
}

/// A row with a name on the left and choices on the right. Not a button itself: it only lights
/// up under the pointer. 504 x 42, and taller by its explanation as `opened` goes to 1.
#[derive(IntoElement)]
pub struct ChoiceRow {
    id: ElementId,
    name: SharedString,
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
}

impl ChoiceRow {
    pub const HEIGHT: f32 = 42.0;

    pub fn new(id: impl Into<ElementId>, name: impl Into<SharedString>, plates: Plates) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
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
        }
    }
    pub fn width(mut self, width: f32) -> Self {
        self.width = width;
        self
    }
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
        let h = self
            .height
            .unwrap_or(Self::HEIGHT + 18.0 * self.explanation.len() as f32 * opened);
        let mut plates = self.plates.waiting(self.waiting);
        if plates.hint.is_none() {
            plates.hint = self.hint.clone();
        }
        let hint = plates
            .pointed_hint(&kit)
            .or_else(|| pointed_note(&kit, key, &self.notes))
            .or(self.hint);
        let hovered = kit.hovered(key);
        let light = row_light_strength(&kit, key, hovered, false);
        let hover_share = kit.fade(key, if hovered { 1.0 } else { 0.0 });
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
            .children(row_head(
                key,
                self.name,
                name_colour,
                self.after_name,
                &self.notes,
                fade,
                window,
                cx,
            ));
        row = row.child(
            div()
                .absolute()
                .right(z(0.0))
                .top(z_up(5.0))
                .child(plates.fade(fade)),
        );
        if let Some(explained) = explanation(&self.explanation, opened, 0.0, 32.0, w, fade) {
            row = row.child(explained);
        }
        row.touch_with_hint(key, hint, cx)
    }
}
