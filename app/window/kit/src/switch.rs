//! The switch, and the rows whose whole width is the switch's button.

use std::rc::Rc;

use gpui::{
    AnyElement, App, Div, ElementId, IntoElement, RenderOnce, Rgba, Role, SharedString, Stateful, Toggled,
    Window, div, linear_color_stop, linear_gradient, prelude::*,
};

use crate::motion::reveal;
use crate::paint::painted;
use crate::reader::{Reader, said};
use crate::root::{Touch, ring, stop};
use crate::scale::{Place, Placed, spot, tall, z};
use crate::state::{Key, Kit};
use crate::text::{Type, text};
use crate::theme::{
    ACCENT, ACCENT_INK, Fade, GREY, INK, KNOB_OFF, LIGHT_HOVER, LIGHT_PRESSED, MID, WELL, WHITE, col, col_a,
    mix, thinned,
};

const ON: u64 = 0x5701;
const KNOB: u64 = 0x5702;
const LIGHT: u64 = 0x5703;
const PRESSED: u64 = 0x5704;
const NOTES: u64 = 0x5710;

/// The switch alone, 34 x 20: a track in the accent with a white knob when on. The knob stretches
/// the way it will go while it is held, travels with a leading edge and settles with a small
/// bounce. It only shows; the row around it is the button.
#[derive(IntoElement)]
pub struct Switch {
    key: Key,
    on: bool,
    held: bool,
    fade: Fade,
}

impl Switch {
    pub const WIDTH: f32 = 34.0;
    pub const HEIGHT: f32 = 20.0;

    pub fn new(key: Key) -> Self {
        Self {
            key,
            on: false,
            held: false,
            fade: Fade::none(),
        }
    }
    pub fn on(mut self, on: bool) -> Self {
        self.on = on;
        self
    }
    /// The pointer is held down on its row.
    pub fn held(mut self, held: bool) -> Self {
        self.held = held;
        self
    }
    pub fn fade(mut self, fade: Fade) -> Self {
        self.fade = fade;
        self
    }
}

/// Left and right edge of the knob: at rest and held, off and on.
fn knob_shape(on: bool, held: bool) -> (f64, f64) {
    match (on, held) {
        (false, false) => (4.0, 16.0),
        (false, true) => (4.0, 19.0),
        (true, false) => (18.0, 30.0),
        (true, true) => (15.0, 30.0),
    }
}

impl RenderOnce for Switch {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let kit = Kit::of(cx);
        let Self { key, on, held, fade } = self;
        let share = kit.fade_keys(key.part(ON), if on { 1.0 } else { 0.0 });
        let want = knob_shape(on, held);
        let first = (want.0 as f32, want.1 as f32);
        let (l, r) = kit.with_strip(key.part(KNOB), first, true, |e, start, at_once| {
            let from = e.target();
            if from == want {
                return;
            }
            if at_once {
                e.set(want.0, want.1);
            } else if from == knob_shape(!on, false) || from == knob_shape(!on, true) {
                // it was flipped: the knob travels, from wherever it is
                e.travel(start, want.0, want.1);
            } else {
                e.press(start, want.0, want.1, on);
            }
        });
        let track = fade.solid(mix(col(WELL), col(ACCENT), share));
        let knob = fade.solid(mix(col(KNOB_OFF), col(WHITE), share));
        div()
            .relative()
            .flex_none()
            .w(z(Self::WIDTH))
            .h(z(Self::HEIGHT))
            .child(painted(move |b| {
                b.boxed(0.0, 0.0, 34.0, 20.0, 10.0, track);
                b.rounded(l, 4.0, r, 16.0, 6.0, knob);
            }))
    }
}

/// A small note in a row: behind the name in a full row, under it in a half row.
#[derive(Clone, Debug, PartialEq)]
pub struct Note {
    pub text: SharedString,
    /// "New": in the accent and a little heavier.
    pub strong: bool,
    /// Darker than a plain note: "stock", which is to be found and not to be noticed.
    pub dim: bool,
    /// What the foot line says while the pointer is on the note, in the place of what it says
    /// about the row.
    pub hint: Option<SharedString>,
}

impl Note {
    /// A grey note, such as "partly outdated".
    pub fn plain(text: impl Into<SharedString>) -> Self {
        Self {
            text: text.into(),
            strong: false,
            dim: false,
            hint: None,
        }
    }
    /// "stock", a shade darker than the others.
    pub fn dim(text: impl Into<SharedString>) -> Self {
        Self {
            dim: true,
            ..Self::plain(text)
        }
    }
    /// The colour of its words.
    pub(crate) fn colour(&self) -> u32 {
        match (self.strong, self.dim) {
            (true, _) => ACCENT_INK,
            (_, true) => GREY,
            _ => MID,
        }
    }
    /// "New", in the accent.
    pub fn strong(text: impl Into<SharedString>) -> Self {
        Self {
            text: text.into(),
            strong: true,
            dim: false,
            hint: None,
        }
    }
    pub fn hint(mut self, hint: impl Into<SharedString>) -> Self {
        self.hint = Some(hint.into());
        self
    }
}

/// The words of a row's `n`th note. One with a hint of its own answers the pointer.
pub(crate) fn note_words(row: Key, n: usize, note: &Note, ty: Type, colour: Rgba, cx: &App) -> Stateful<Div> {
    let words = text(note.text.clone(), ty, colour).id(("note", n));
    if note.hint.is_some() {
        words.touch(row.part(NOTES + n as u64), cx)
    } else {
        words
    }
}

/// The hint of the note the pointer is on.
pub(crate) fn pointed_note(kit: &Kit, row: Key, notes: &[Note]) -> Option<SharedString> {
    notes
        .iter()
        .enumerate()
        .find(|(n, note)| note.hint.is_some() && kit.hovered(row.part(NOTES + *n as u64)))
        .and_then(|(_, note)| note.hint.clone())
}

type Flip = Rc<dyn Fn(&bool, &mut Window, &mut App)>;

/// A row that is one switch: name on the left, switch on the right, the whole row the button.
///
/// Full width (504 x 42, with a gain before the switch) or half width (236 x 48, two beside
/// one another, 32 apart). With an explanation it gets taller by [`SwitchRow::room`] as
/// `opened` goes from 0 to 1.
#[derive(IntoElement)]
pub struct SwitchRow {
    id: ElementId,
    name: SharedString,
    called: Option<SharedString>,
    on: bool,
    half: bool,
    width: Option<f32>,
    height: Option<f32>,
    gain: Option<SharedString>,
    notes: Vec<Note>,
    after_name: Option<(AnyElement, f32)>,
    in_place_of_name: Option<AnyElement>,
    explanation: Rc<[SharedString]>,
    opened: f32,
    hint: Option<SharedString>,
    fade: Fade,
    waiting: bool,
    lit: bool,
    on_flip: Option<Flip>,
}

impl SwitchRow {
    pub const FULL_WIDTH: f32 = 504.0;
    pub const HALF_WIDTH: f32 = 236.0;
    /// Between two half rows side by side.
    pub const HALF_GAP: f32 = 32.0;
    pub const FULL_HEIGHT: f32 = 42.0;
    pub const HALF_HEIGHT: f32 = 48.0;
    /// One line of an explanation.
    pub const LINE: f32 = 18.0;

    pub fn new(id: impl Into<ElementId>, name: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            called: None,
            on: false,
            half: false,
            width: None,
            height: None,
            gain: None,
            notes: Vec::new(),
            after_name: None,
            in_place_of_name: None,
            explanation: Rc::from([]),
            opened: 0.0,
            hint: None,
            fade: Fade::none(),
            waiting: false,
            lit: false,
            on_flip: None,
        }
    }
    pub fn on(mut self, on: bool) -> Self {
        self.on = on;
        self
    }
    /// The whole name for a screen reader, where the one on the screen was cut.
    pub fn called(mut self, name: impl Into<SharedString>) -> Self {
        self.called = Some(name.into());
        self
    }
    /// A half row: 236 wide, 48 high, its notes under the name.
    pub fn half(mut self) -> Self {
        self.half = true;
        self
    }
    /// Another width than the kind's own.
    pub fn width(mut self, width: f32) -> Self {
        self.width = Some(width);
        self
    }
    /// The height of the row now, if its neighbour makes it taller than it would be alone.
    pub fn height(mut self, height: f32) -> Self {
        self.height = Some(height);
        self
    }
    /// What it gains, before the switch: "+9.7% FPS". Full rows only.
    pub fn gain(mut self, gain: impl Into<SharedString>) -> Self {
        self.gain = Some(gain.into());
        self
    }
    pub fn note(mut self, note: Note) -> Self {
        self.notes.push(note);
        self
    }
    /// Something `width` wide right behind the name, 4 px from it and before the notes: the
    /// eye that opens a picture. It must stop the press itself, or the row flips.
    pub fn after_name(mut self, element: impl IntoElement, width: f32) -> Self {
        self.after_name = Some((element.into_any_element(), width));
        self
    }
    /// Something that stands where the name is drawn and is the name: one that can be pressed, or a box
    /// with it. It must stop the press itself, or the row flips.
    pub fn in_place_of_name(mut self, element: impl IntoElement) -> Self {
        self.in_place_of_name = Some(element.into_any_element());
        self
    }
    /// The lines of "What they do" under the name, from [`Kit::wrap`] at
    /// [`SwitchRow::text_width`], and how far they are opened: 0 to 1.
    pub fn explanation(mut self, lines: Rc<[SharedString]>, opened: f32) -> Self {
        self.explanation = lines;
        self.opened = opened;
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
    /// The row needs another switch that is off: dimmed, not to be pressed, in its place.
    pub fn waiting(mut self, waiting: bool) -> Self {
        self.waiting = waiting;
        self
    }
    /// Lit as under the pointer: for a moment, when the player was led to this row.
    pub fn lit(mut self, lit: bool) -> Self {
        self.lit = lit;
        self
    }
    /// Called with what the switch should become.
    pub fn on_flip(mut self, f: impl Fn(&bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_flip = Some(Rc::new(f));
        self
    }

    /// How wide an explanation may be in a row of this width.
    pub fn text_width(row_width: f32) -> f32 {
        row_width - Switch::WIDTH - 10.0
    }

    /// How much taller `lines` lines of explanation make a row when fully open.
    pub fn room(lines: usize) -> f32 {
        Self::LINE * lines as f32
    }
}

/// How far the light on a row reaches beside it, and what answers the pointer with it.
const ROW_BESIDE: f32 = 10.0;

/// What of a row answers the pointer: as wide as its light. It goes under everything that lies on the row and
/// answers by itself.
pub(crate) fn row_area(row_width: f32, row_height: f32) -> Stateful<Div> {
    div()
        .id("area")
        .left(z(-ROW_BESIDE))
        .w(z(row_width + 2.0 * ROW_BESIDE))
        .h(tall(row_height))
}

/// The light on a row under the pointer, behind its content: a child of the row, reaching
/// 10 px beyond it left and right.
pub fn row_light(strength: f32, top: f32, height: f32, row_width: f32) -> Placed {
    div()
        .absolute()
        .left(z(-ROW_BESIDE))
        .w(z(row_width + 2.0 * ROW_BESIDE))
        .h(tall(height))
        .rounded(z(9.0))
        .bg(col_a(WHITE, strength))
        .at(top)
}

/// How strong the light on a row is now that is `fade` there. None while something opens or shuts.
pub fn row_light_strength(kit: &Kit, key: Key, hovered: bool, pressed: bool, fade: Fade) -> f32 {
    let hover = kit.light(key.part(LIGHT), hovered);
    let press = kit.fade(key.part(PRESSED), if pressed { 1.0 } else { 0.0 });
    if kit.rolling() {
        0.0
    } else {
        (LIGHT_HOVER * hover + (LIGHT_PRESSED - LIGHT_HOVER) * press) * fade.share
    }
}

/// An explanation that is uncovered from its top under a soft edge, `opened` of the way.
/// A child of its row at `left`, `top`; `behind` is the flat colour under it.
pub fn explanation(
    lines: &[SharedString],
    opened: f32,
    left: f32,
    top: f32,
    width: f32,
    fade: Fade,
) -> Option<Placed> {
    if opened <= 0.0 || lines.is_empty() {
        return None;
    }
    let full = SwitchRow::room(lines.len());
    let now = reveal(opened as f64, full as f64);
    let colour = thinned(fade.ink(col(MID)), now.alpha as f32);
    let text_lines = lines.iter().enumerate().map(|(n, line)| {
        let top = now.shift as f32 + n as f32 * Type::NOTE.line;
        spot(0.0, top, text(line.clone(), Type::NOTE, colour))
    });
    let edge = (now.edge as f32).min(full + now.soft as f32);
    let mut clip = div()
        .absolute()
        .left(z(left))
        .w(z(width))
        .h(tall(edge))
        .overflow_hidden()
        .children(text_lines);
    if now.soft > 0.0 {
        // GPUI has no soft mask: the last px are covered by the colour behind, fading in
        let mut clear = fade.behind;
        clear.a = 0.0;
        clip = clip.child(
            div()
                .absolute()
                .left(z(0.0))
                .bottom(z(0.0))
                .w_full()
                .h(z(now.soft as f32))
                .bg(linear_gradient(
                    180.0,
                    linear_color_stop(clear, 0.0),
                    linear_color_stop(fade.behind, 1.0),
                )),
        );
    }
    Some(clip.at(top))
}

impl RenderOnce for SwitchRow {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let kit = Kit::of(cx);
        let key = Key::new(&self.id);
        let half = self.half;
        let w = self
            .width
            .unwrap_or(if half { Self::HALF_WIDTH } else { Self::FULL_WIDTH });
        let lines = self.explanation;
        let opened = self.opened.clamp(0.0, 1.0);
        let base = if half {
            Self::HALF_HEIGHT
        } else {
            Self::FULL_HEIGHT
        };
        let h = self.height.unwrap_or(base + Self::room(lines.len()) * opened);
        let top = if half { 8.0 } else { 5.0 };
        let fade = self.fade;
        let waiting = self.waiting;

        let hovered = (kit.hovered(key) || self.lit) && !waiting;
        let pressed = kit.pressed(key) && !waiting;
        let focus = stop(key, window, cx);
        if focus.ring
            && let Some(hint) = &self.hint
        {
            kit.set_hint_now(key, hint, window);
        }
        let on_share = kit.fade(key.part(ON), if self.on && !waiting { 1.0 } else { 0.0 });
        let hover_share = kit.light(key, hovered);
        let light = row_light_strength(&kit, key, hovered, pressed, fade);
        let name_colour = fade.ink(mix(mix(col(MID), col(INK), on_share), col(WHITE), hover_share));
        let name_width = kit.width(window, &self.name, Type::NAME);
        let has_notes = !self.notes.is_empty();

        let light_height = if half {
            h - 1.0 + if has_notes { 3.0 } else { 0.0 }
        } else {
            h - 2.0
        };
        let switch_fade = if waiting {
            Fade {
                share: fade.share * 0.35,
                ..fade
            }
        } else {
            fade
        };
        // as on the page: the notes and the gain are part of what the switch is called
        let notes = self.notes.iter().map(|note| &*note.text);
        let gain = self.gain.as_deref().filter(|_| !half);
        let called = said(
            [&**self.called.as_ref().unwrap_or(&self.name)]
                .into_iter()
                .chain(notes)
                .chain(gain),
        );
        let mut area = row_area(w, h)
            .role(Role::Switch)
            .aria_label(called)
            .aria_toggled(Toggled::from(self.on))
            .aria_disabled(waiting);
        let whole = div().id(self.id).relative().flex_none().w(z(w)).h(z(h));
        let mut row = div()
            .absolute()
            .left(z(0.0))
            .top(z(0.0))
            .w(z(w))
            .h(z(h))
            .child(row_light(light, 1.0, light_height, w))
            .child(match self.in_place_of_name {
                Some(element) => div().absolute().left(z(0.0)).child(element).at(top + 5.0),
                None => text(self.name.clone(), Type::NAME, name_colour)
                    .absolute()
                    .left(z(0.0))
                    .at(top + 5.0),
            })
            .child(
                div()
                    .absolute()
                    .left(z(w - Switch::WIDTH))
                    .child(Switch::new(key).on(self.on).held(pressed).fade(switch_fade))
                    .at(top + 6.0),
            );

        let mut x = name_width;
        if let Some((element, width)) = self.after_name {
            row = row.child(div().absolute().left(z(x + 4.0)).child(element).at(top));
            x += 4.0 + width;
        }
        if !half && let Some(gain) = &self.gain {
            let ty = Type::SMALL;
            let gw = kit.width(window, gain, ty);
            let colour = fade.ink(mix(col(MID), col(INK), on_share));
            row = row.child(
                text(gain.clone(), ty, colour)
                    .absolute()
                    .left(z(w - 44.0 - gw))
                    .at(top + 5.0),
            );
        }
        let what_h = Self::room(lines.len());
        let mut note_x = if half { 0.0 } else { x + 12.0 };
        for (n, note) in self.notes.iter().enumerate() {
            let colour = fade.ink(col(note.colour()));
            let (ty, y) = match (half, note.strong) {
                (false, false) => (Type::NOTE, top + 8.0),
                (false, true) => (Type::NOTE_STRONG, top + 8.0),
                (true, false) => (Type::NOTE_TIGHT, top + 25.0 + what_h * opened),
                (true, true) => (Type::NOTE_TIGHT_STRONG, top + 25.0 + what_h * opened),
            };
            row = row.child(
                note_words(key, n, note, ty, colour, cx)
                    .absolute()
                    .left(z(note_x))
                    .at(y),
            );
            note_x += kit.width(window, &note.text, ty) + 12.0;
        }
        let text_top = if half { 35.0 } else { 32.0 };
        if let Some(explained) = explanation(&lines, opened, 0.0, text_top, Self::text_width(w), fade) {
            row = row.child(explained);
            area = area.aria_description(lines.join(" "));
        }
        if focus.ring {
            // around the button, which is 32 high when shut
            row = row.child(
                div()
                    .absolute()
                    .left(z(0.0))
                    .w(z(w))
                    .h(tall(h - 2.0 * top))
                    .child(ring(6.0, 3.0))
                    .at(top),
            );
        }
        if waiting {
            return whole.child(area.at(0.0)).child(row);
        }
        let hint = pointed_note(&kit, key, &self.notes).or(self.hint);
        let on = self.on;
        let on_flip = self.on_flip;
        let by_reader = on_flip.clone();
        let area = area
            .track_focus(&focus.handle)
            .reached(&focus.handle)
            .pressed_by_reader(move |window, cx| {
                if let Some(f) = &by_reader {
                    f(&!on, window, cx);
                }
            })
            .cursor_pointer()
            .touch_with_hint(key, hint, cx)
            .on_click(move |_, window, cx| {
                if let Some(f) = &on_flip {
                    f(&!on, window, cx);
                }
            });
        // under what lies on the row: a press on a name in it is not one on the row
        whole.child(area.at(0.0)).child(row)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ChoiceRow, KitOptions, PANEL, Plates, Slider, SliderRow};

    /// A row of each kind.
    struct Rows {
        lit: bool,
    }

    impl gpui::Render for Rows {
        fn render(&mut self, window: &mut Window, cx: &mut gpui::Context<Self>) -> impl IntoElement {
            Kit::of(cx).frame(window);
            let snow = Plates::new("plates").choices(["None", "On the ground"]);
            crate::root(window, cx)
                .size_full()
                // the pointer is in the window's corner, and on none of them
                .pt(z(40.0))
                .child(SwitchRow::new("switch", "Low detail map").lit(self.lit))
                .child(SwitchRow::new("waiting", "Snow").waiting(true).lit(self.lit))
                .child(ChoiceRow::new("choice", "Snow", snow).lit(self.lit))
                .child(SliderRow::new("slider", "Voices", Slider::new("voices", 4)).lit(self.lit))
        }
    }

    #[gpui::test]
    fn the_light_on_a_row_comes_in_with_the_row(cx: &mut gpui::TestAppContext) {
        let mut cx = cx.add_empty_window();
        let strength = cx.update(|window, cx| {
            Kit::install(cx, KitOptions::default()).expect("the kit");
            let kit = Kit::of(cx);
            kit.frame(window);
            // lit from its first picture on, as where "Take me there" leads
            let key = Key::new(&ElementId::from("row"));
            [0.0, 0.5, 1.0].map(|share| row_light_strength(&kit, key, true, false, Fade::new(share, PANEL)))
        });
        assert_eq!(strength, [0.0, LIGHT_HOVER / 2.0, LIGHT_HOVER]);
    }

    #[gpui::test]
    fn a_row_the_player_was_led_to_is_lit_as_under_the_pointer(cx: &mut gpui::TestAppContext) {
        let options = KitOptions {
            stopped_clock: true,
            ..KitOptions::default()
        };
        cx.update(|cx| Kit::install(cx, options).expect("the kit"));
        let (rows, cx) = cx.add_window_view(|_, _| Rows { lit: false });
        let cx = &mut cx.clone();
        // the lights after so many ms, in per cent: of the row itself, and of its name
        let lights = |lit: bool, ms: f64, cx: &mut gpui::VisualTestContext| {
            rows.update(cx, |rows, cx| {
                rows.lit = lit;
                cx.notify();
            });
            cx.run_until_parked_with_frame();
            cx.update(|window, cx| {
                Kit::of(cx).advance(ms);
                window.refresh();
            });
            cx.run_until_parked_with_frame();
            ["switch", "choice", "slider", "waiting"].map(|id| {
                let key = Key::new(&ElementId::from(id));
                let mut share = |key| cx.update(|_, cx| Kit::of(cx).peek(key).expect("drawn"));
                [share(key.part(LIGHT)), share(key)].map(|share| (share * 100.0).round() as i32)
            })
        };
        let (dark, full) = ([0, 0], [100, 100]);
        assert_eq!(lights(false, 0.0, cx), [dark; 4]);
        assert_eq!(lights(true, 80.0, cx), [full, full, full, dark]);
        assert_eq!(lights(true, 1000.0, cx), [full, full, full, dark]);
        assert_eq!(lights(false, 150.0, cx), [dark; 4]);
    }
}
