//! The big button. While something is fetched or written it is the progress bar.

use std::rc::Rc;

use dlpack_kit::gpui::{
    App, Background, ElementId, IntoElement, RenderOnce, Rgba, Role, Window, div, linear_color_stop,
    linear_gradient, prelude::*,
};
use dlpack_kit::motion::{Bez, FADE_MS, WORD_MS, WORD_RISE, arrived};
use dlpack_kit::{
    ACCENT, ACCENT_UP, Brush, FILL, GREY, INK, Key, Kit, ON_ACCENT, Place, Reader, Touch, Type, WHITE, col,
    col_a, mix, painted, press_share, ring, stop, text, thinned, z,
};
use dlpack_model::Action;
use dlpack_model::flow::{Act, ButtonView, MainView, State};

use crate::bar::{SHEEN, SHEEN_ACCENT, sheen, slice};

/// What a press asks of the model.
pub type OnAction = Rc<dyn Fn(&Action, &mut Window, &mut App)>;

pub const BUTTON_WIDTH: f32 = 128.0;
pub const BUTTON_HEIGHT: f32 = 44.0;
const RADIUS: f32 = 9.0;
/// Left and right of a word that is longer than all of today's.
const PADDING: f32 = 12.0;

/// The button's element id: `Key::new(&GO.into())` is what the kit knows it by.
pub const GO: &str = "go";

/// The bar while files are still on their way to this PC.
const ON_ITS_WAY: u32 = 0x5e5e5e;
/// The grey button under the pointer.
const FILL_UP: u32 = 0x444444;

/// The colours of the button. The accent is for what goes into the game, grey for everything else.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Scheme {
    /// "Install", "Try again", "Choose folder".
    Accent,
    /// Files go into the game: the bar is in the accent.
    Writing,
    /// Files are still on their way to this PC, something waits, or an undo or a removal runs.
    Quiet,
    /// "Close", "Install again", and every question before something is taken back.
    Grey,
    /// Install with nothing to install: the game holds all that is picked.
    Spent,
}

impl Scheme {
    fn of(main: &MainView) -> Scheme {
        match main.state {
            State::Getting => Scheme::Quiet,
            State::Installing if main.waits || main.back => Scheme::Quiet,
            State::Installing => Scheme::Writing,
            // the question before an install, once nothing risky is left in it
            State::Ask if main.button.installs => Scheme::Accent,
            State::Done | State::Ask | State::Went | State::Nope => Scheme::Grey,
            State::Ready if main.button.spent => Scheme::Spent,
            State::Ready if main.button.again => Scheme::Grey,
            State::Ready | State::Nonet | State::Lost | State::Failed => Scheme::Accent,
        }
    }

    /// How strong the light is that runs over the bar.
    fn light(self) -> f32 {
        match self {
            Scheme::Accent | Scheme::Writing => SHEEN_ACCENT,
            Scheme::Quiet | Scheme::Grey | Scheme::Spent => SHEEN,
        }
    }

    /// At rest, under the pointer, the word, the bar.
    fn colours(self) -> (u32, u32, u32, u32) {
        match self {
            Scheme::Accent => (ACCENT, ACCENT_UP, ON_ACCENT, ACCENT),
            Scheme::Writing => (FILL, FILL, ON_ACCENT, ACCENT),
            Scheme::Quiet => (FILL, FILL, INK, ON_ITS_WAY),
            Scheme::Grey => (FILL, FILL_UP, INK, ON_ITS_WAY),
            Scheme::Spent => (FILL, FILL, GREY, ON_ITS_WAY),
        }
    }
}

/// The button is the progress bar now, and not to be pressed.
fn is_bar(state: State) -> bool {
    matches!(state, State::Installing | State::Getting)
}

/// What stands on it: a share is counted up with the bar, not ahead of it.
fn label(button: &ButtonView, share: f32) -> String {
    if button.share.is_some() && button.label.ends_with('%') {
        format!("{}%", (share * 100.0).round() as u32)
    } else {
        button.label.clone()
    }
}

/// A colour that goes to where it should be in the 150 ms every colour takes.
fn glide(kit: &Kit, key: Key, to: Rgba) -> Rgba {
    let one = |n: u64, to: f32| kit.tween(key.part(n), to, FADE_MS, Bez::EASE, false);
    Rgba {
        r: one(1, to.r),
        g: one(2, to.g),
        b: one(3, to.b),
        a: to.a,
    }
}

/// Paints the bar as far as it is, and the light that runs over it, `strongest` in its middle.
fn paint_bar(b: &mut Brush, share: f32, colour: Rgba, strongest: f32, light_ms: f64) {
    let (at, size, r, end) = ((b.x, b.y), (b.w, b.h), RADIUS * b.s, b.w * share);
    let Some(bar) = slice(at, size, r, 0.0, end) else {
        return;
    };
    b.window.paint_path(bar, colour);
    let (left, middle, right) = sheen(light_ms);
    // two halves, each from clear to white. A gradient runs over the box of what is painted, so a half that is
    // cut off starts with the strength it has there
    for (from, to, white_at) in [(left, middle, middle), (middle, right, middle)] {
        let (from, to) = (from * b.w, to * b.w);
        let (x0, x1) = (from.max(0.0), to.min(end));
        let Some(half) = slice(at, size, r, x0, x1) else {
            continue;
        };
        let strength = |x: f32| strongest * (1.0 - (x - white_at * b.w).abs() / (to - from)).clamp(0.0, 1.0);
        let light: Background = linear_gradient(
            90.0,
            linear_color_stop(col_a(WHITE, strength(x0)), 0.0),
            linear_color_stop(col_a(WHITE, strength(x1)), 1.0),
        );
        b.window.paint_path(half, light);
    }
}

/// The big button, drawn from the whole head's view: its colours belong to the state.
#[derive(IntoElement)]
pub struct Go {
    button: ButtonView,
    state: State,
    scheme: Scheme,
    on: Option<OnAction>,
}

impl Go {
    pub fn new(main: &MainView) -> Self {
        Self {
            button: main.button.clone(),
            state: main.state,
            scheme: Scheme::of(main),
            on: None,
        }
    }

    /// Gets `Act::Go` when it is pressed.
    pub fn on(mut self, on: OnAction) -> Self {
        self.on = Some(on);
        self
    }

    /// How wide it is: 128, or what a longer word needs.
    pub fn width(kit: &Kit, window: &Window, button: &ButtonView) -> f32 {
        BUTTON_WIDTH.max(kit.width(window, &button.label, Type::BUTTON) + 2.0 * PADDING)
    }
}

impl RenderOnce for Go {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let kit = Kit::of(cx);
        let key = Key::new(&ElementId::from(GO));
        let part = |n: u64| Key::from("go").part(n);
        let bar = is_bar(self.state);
        let rests = bar || self.button.inert;

        let (rest, up, word, filled) = self.scheme.colours();
        let hover = kit.light(key, kit.hovered(key) && !rests);
        let ground = mix(
            glide(&kit, part(1), col(rest)),
            glide(&kit, part(2), col(up)),
            hover,
        );
        let ink = glide(&kit, part(3), col(word));
        let press = if rests { 0.0 } else { press_share(&kit, key) };

        let to = self.button.share.unwrap_or(0.0) as f32;
        let ms = f64::from(self.button.ms);
        let share = kit.tween(part(4), to, ms, Bez::LINEAR, ms == 0.0);
        let words = label(&self.button, share);

        // another word rises into place. A share only counts, and the word that ends a progress comes in too
        let mut told = std::hash::DefaultHasher::new();
        std::hash::Hash::hash(if bar { "" } else { &words }, &mut told);
        let since = kit.since_change(part(5), std::hash::Hasher::finish(&told));
        let here = since.filter(|_| !bar).map_or(1.0, |ms| arrived(ms, 0.0, WORD_MS));

        let ty = Type::BUTTON.pressed(press);
        let w = Self::width(&kit, window, &self.button);
        let word_w = kit.width(window, &words, ty);
        let top = 11.0 + (Type::BUTTON.size - ty.size) * 11.0 / 15.0 + ((1.0 - here) * WORD_RISE) as f32;
        let mut button = div()
            .id(GO)
            .role(if bar {
                Role::ProgressIndicator
            } else {
                Role::Button
            })
            .aria_label(self.button.label.clone())
            .relative()
            .flex_none()
            .w(z(w))
            .h(z(BUTTON_HEIGHT))
            .child(painted(move |b| b.pressed_box(RADIUS, ground, press)));
        if bar && share > 0.0 {
            let since = kit.since_change(part(6), 1).unwrap_or_else(|| kit.now());
            let (colour, light) = (col(filled), self.scheme.light());
            button = button.child(painted(move |b| paint_bar(b, share, colour, light, since)));
            window.request_animation_frame();
        } else {
            kit.since_change(part(6), 0);
        }
        button = button.child(
            text(words, ty, thinned(ink, here as f32))
                .absolute()
                .left(z((w - word_w) / 2.0))
                .at(top),
        );
        let focus = stop(key, window, cx);
        if focus.ring {
            button = button.child(ring(RADIUS, 3.0));
        }
        // also while it is the bar it knows whether the pointer is on it: afterwards it is a button again
        let button = button
            .track_focus(&focus.handle)
            .reached(&focus.handle)
            .touch(key, cx);
        if bar {
            // where it is going, not every step of the way there
            return button
                .aria_min_numeric_value(0.0)
                .aria_max_numeric_value(100.0)
                .aria_numeric_value(f64::from((to * 100.0).round()));
        }
        if rests {
            return button.aria_disabled(true);
        }
        let on = self.on;
        let go = move |window: &mut Window, cx: &mut App| {
            if let Some(on) = &on {
                on(&Action::Flow(Act::Go), window, cx);
            }
        };
        let by_reader = go.clone();
        button
            .pressed_by_reader(by_reader)
            .cursor_pointer()
            .on_click(move |_, window, cx| go(window, cx))
    }
}

#[cfg(test)]
mod tests {
    use dlpack_kit::contrast;

    use super::*;

    fn main(state: State) -> MainView {
        MainView {
            state,
            ..MainView::default()
        }
    }

    #[test]
    fn the_accent_is_only_for_what_goes_into_the_game() {
        for state in [State::Ready, State::Nonet, State::Lost, State::Failed] {
            assert_eq!(Scheme::of(&main(state)), Scheme::Accent, "{state:?}");
        }
        for state in [State::Done, State::Ask, State::Went, State::Nope] {
            assert_eq!(Scheme::of(&main(state)), Scheme::Grey, "{state:?}");
        }
        // what the question before an install does goes into the game
        let mut asked = main(State::Ask);
        asked.button.installs = true;
        assert_eq!(Scheme::of(&asked), Scheme::Accent);
        assert_eq!(Scheme::of(&main(State::Installing)), Scheme::Writing);
        assert_eq!(Scheme::of(&main(State::Getting)), Scheme::Quiet);
        let waits = MainView {
            waits: true,
            ..main(State::Installing)
        };
        let back = MainView {
            back: true,
            ..main(State::Installing)
        };
        assert_eq!(Scheme::of(&waits), Scheme::Quiet);
        assert_eq!(Scheme::of(&back), Scheme::Quiet);
    }

    /// WCAG wants 4.5 to 1 for words. Only an Install that has nothing to do is greyed out on purpose.
    #[test]
    fn the_word_can_be_read_on_the_button_and_on_its_bar() {
        for scheme in [Scheme::Accent, Scheme::Writing, Scheme::Quiet, Scheme::Grey] {
            let (rest, up, word, bar) = scheme.colours();
            for behind in [rest, up, bar] {
                let has = contrast(col(word), col(behind));
                assert!(has >= 4.5, "{scheme:?}, {word:06x} on {behind:06x}: {has:.2}");
            }
        }
    }

    /// Also at the moment the light that runs over the bar is on it.
    #[test]
    fn the_light_on_the_bar_leaves_the_word_readable() {
        let (_, _, word, bar) = Scheme::Writing.colours();
        let lit = mix(col(bar), col(WHITE), Scheme::Writing.light());
        let has = contrast(col(word), lit);
        assert!(has >= 4.5, "{has:.2}");
    }

    #[test]
    fn install_that_has_nothing_to_do_is_greyed_out() {
        let mut spent = main(State::Ready);
        spent.button.spent = true;
        assert_eq!(Scheme::of(&spent), Scheme::Spent);
        let (rest, _, word, _) = Scheme::Spent.colours();
        assert_eq!((rest, word), (FILL, GREY));
    }

    #[test]
    fn install_again_is_grey_and_answers_the_pointer() {
        let mut again = main(State::Ready);
        again.button.again = true;
        assert_eq!(Scheme::of(&again), Scheme::Grey);
        let (rest, up, word, _) = Scheme::of(&again).colours();
        assert_eq!((rest, up, word), (FILL, FILL_UP, INK));
    }

    #[test]
    fn the_number_goes_with_the_bar() {
        let mut b = ButtonView {
            label: "60%".into(),
            share: Some(0.6),
            ..ButtonView::default()
        };
        assert_eq!(label(&b, 0.424), "42%");
        // nobody knows how long: a word, though there is a share of 0
        b.label = "Waiting".into();
        b.share = Some(0.0);
        assert_eq!(label(&b, 0.0), "Waiting");
        b.share = None;
        b.label = "100%".into();
        assert_eq!(label(&b, 0.0), "100%");
    }
}
