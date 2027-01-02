//! The window's outermost element, and what makes a thing answer the pointer and the keys.

use gpui::{
    App, Bounds, DispatchPhase, Div, KeyDownEvent, Modifiers, MouseButton, MouseExitEvent, MouseMoveEvent,
    MouseUpEvent, PlatformInput, SharedString, Stateful, Window, canvas, div, point, prelude::*, px,
};

use crate::scale::z;
use crate::state::{Key, Kit};
use crate::theme::{INK, col};

/// The pointer is told to be far outside the window, once what is going on is done.
fn pointer_away(window: &mut Window, cx: &mut App) {
    window.defer(cx, |window, cx| {
        let away = MouseMoveEvent {
            position: point(px(-1e4), px(-1e4)),
            pressed_button: None,
            modifiers: Modifiers::default(),
        };
        window.dispatch_event(PlatformInput::MouseMove(away), cx);
    });
}

/// The outermost element of the window. Every screen's content goes into it.
///
/// It notices whether the last input was a key or the pointer, which decides two things
/// everywhere: after a key changes happen at once ([`Kit::keys`]), and the focus ring shows only
/// while the player walks by Tab or arrows ([`Kit::walking`]). It also makes Tab and Shift+Tab
/// move the focus.
pub fn root(window: &mut Window, cx: &mut App) -> Stateful<Div> {
    let kit = Kit::of(cx);
    let focus = kit.root_focus(cx);
    if window.focused(cx).is_none() {
        // keys only reach the window's elements once something in it has the focus
        focus.focus(window, cx);
    }
    // What had the focus may be gone from the window, a link of a panel that was shut: GPUI then hands
    // the keys to nothing. It is looked at once this picture is there, because what gets the focus while
    // a picture is drawn is not in the picture before it.
    let (whole, at_rest) = (focus.clone(), focus.clone());
    window.on_next_frame(move |window, cx| {
        if !at_rest.contains_focused(window, cx) {
            at_rest.focus(window, cx);
        }
    });
    div()
        .id("kit-root")
        .track_focus(&focus)
        .capture_key_down({
            let kit = kit.clone();
            move |ev: &KeyDownEvent, window, _| {
                if kit.key_down(&ev.keystroke.key) {
                    window.refresh();
                }
            }
        })
        .capture_any_mouse_down({
            let kit = kit.clone();
            move |_, window, _| {
                if kit.pointer_down() {
                    window.refresh();
                }
            }
        })
        // GPUI keeps the pointer's last place when it leaves the window, so what it was on
        // would stay lit, a title button at the window's edge most of all. The pointer is
        // told to be far outside instead, and every part hears it the usual way.
        .child(
            canvas(
                |_, _, _| (),
                move |_, _, window, _| {
                    window.on_mouse_event(move |moved: &MouseMoveEvent, phase, window, _| {
                        if phase == DispatchPhase::Capture && kit.pointer_at(moved.position) {
                            window.refresh();
                        }
                    });
                    window.on_mouse_event(|left: &MouseExitEvent, phase, window, cx| {
                        // with a button held something is dragged, and it goes on outside
                        if phase == DispatchPhase::Bubble && left.pressed_button.is_none() {
                            pointer_away(window, cx);
                        }
                    });
                    window.on_mouse_event(|up: &MouseUpEvent, phase, window, cx| {
                        let inside = Bounds::new(point(px(0.0), px(0.0)), window.viewport_size());
                        if phase == DispatchPhase::Bubble && !inside.contains(&up.position) {
                            pointer_away(window, cx);
                        }
                    });
                },
            )
            .absolute()
            .size_0(),
        )
        .on_key_down(move |ev: &KeyDownEvent, window, cx| {
            if ev.keystroke.key == "tab" {
                // what the focus leaves no longer speaks; what it reaches says its own
                let (kit, back) = (Kit::of(cx), ev.keystroke.modifiers.shift);
                kit.clear_hint();
                if whole.is_focused(window)
                    && let Some(from) = kit.walk_from(back, cx)
                {
                    from.focus(window, cx);
                }
                if back {
                    window.focus_prev(cx);
                } else {
                    window.focus_next(cx);
                }
                cx.stop_propagation();
            }
        })
}

/// Makes an element tell the kit when the pointer is on it and when it is held down on it.
pub trait Touch: Sized {
    /// After this, [`Kit::hovered`] and [`Kit::pressed`] answer for `key`, and the window is
    /// drawn anew when either changes.
    fn touch(self, key: Key, cx: &App) -> Self;

    /// [`Touch::touch`], and the foot line says `hint` while the pointer is on it.
    fn touch_with_hint(self, key: Key, hint: Option<SharedString>, cx: &App) -> Self;

    /// [`Touch::touch_with_hint`] for a part that lies on another one: a press on it is not one on what is
    /// under it.
    fn touch_alone(self, key: Key, hint: Option<SharedString>, cx: &App) -> Self;
}

impl Touch for Stateful<Div> {
    fn touch(self, key: Key, cx: &App) -> Self {
        self.touch_with_hint(key, None, cx)
    }

    fn touch_with_hint(self, key: Key, hint: Option<SharedString>, cx: &App) -> Self {
        let kit = Kit::of(cx);
        kit.draws(key, hint.as_ref());
        let press = |down: bool| {
            let kit = kit.clone();
            move |window: &mut Window| {
                if kit.set_pressed(key, down) {
                    window.refresh();
                }
            }
        };
        let (down, up, up_out) = (press(true), press(false), press(false));
        crate::boxes::spotted(self, key)
            .on_hover({
                let kit = kit.clone();
                move |on: &bool, window, _| {
                    if *on && let Some(hint) = &hint {
                        kit.set_hint(key, hint.clone());
                    }
                    if kit.set_hovered(key, *on) || hint.is_some() {
                        window.refresh();
                    }
                }
            })
            .on_mouse_down(MouseButton::Left, move |_, window, _| down(window))
            // heard on its way in: a button keeps the click to itself, and would stay pressed for ever
            .capture_any_mouse_up(move |ev, window, _| {
                if ev.button == MouseButton::Left {
                    up(window);
                }
            })
            .on_mouse_up_out(MouseButton::Left, move |_, window, _| up_out(window))
    }

    fn touch_alone(self, key: Key, hint: Option<SharedString>, cx: &App) -> Self {
        // what is given first hears last: the other way round the part itself never knew that it was pressed
        self.on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .touch_with_hint(key, hint, cx)
    }
}

/// A stop for the Tab key, and whether its ring shows now.
pub struct Stop {
    pub handle: gpui::FocusHandle,
    /// The thing has the focus and the player walks by keys: draw [`ring`] on it.
    pub ring: bool,
}

/// The Tab stop of the part known by `key`. Give `handle` to the element's `track_focus`.
pub fn stop(key: Key, window: &Window, cx: &mut App) -> Stop {
    let kit = Kit::of(cx);
    let handle = kit.focus_handle(key, cx);
    let focused = handle.is_focused(window) && !kit.is_still();
    if !kit.is_still() {
        kit.stop_drawn(key, focused);
    }
    let ring = kit.walking() && focused;
    if ring {
        kit.ring_stop(key);
    }
    Stop { handle, ring }
}

/// `inside` with its focus rings watched: [`Kit::ring_drawn`] says where the ring of the last
/// picture was. For the one part of a window that scrolls. `inside` lies at the upper left corner.
pub fn rings_watched(inside: impl IntoElement) -> Div {
    let mark = |on: bool| {
        canvas(move |_, _, cx| Kit::of(cx).rings_watched(on), |_, _, _, _| {})
            .absolute()
            .size_0()
    };
    div().child(mark(true)).child(inside).child(mark(false))
}

/// The focus ring: 2 px in the text colour, `gap` px outside the box it is a child of, parallel
/// to that box's corners of `radius`. A negative `gap` draws it inside, as on the title buttons.
/// The parent must be positioned (`relative` or `absolute`) and must not clip.
pub fn ring(radius: f32, gap: f32) -> Div {
    let out = gap + 2.0;
    div()
        .absolute()
        .left(z(-out))
        .top(z(-out))
        .right(z(-out))
        .bottom(z(-out))
        .rounded(z((radius + out).max(0.0)))
        .border(z(2.0))
        .border_color(col(INK))
        .child(
            canvas(
                |bounds, window, cx| {
                    if Kit::of(cx).ring_at(bounds) {
                        // who scrolls learns of it in the next picture
                        window.request_animation_frame();
                    }
                },
                |_, _, _, _| {},
            )
            .absolute()
            .left(z(-2.0))
            .top(z(-2.0))
            .right(z(-2.0))
            .bottom(z(-2.0)),
        )
}
