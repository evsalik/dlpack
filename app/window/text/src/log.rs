//! The list of all versions, scrolling in the room that the newest two had.

use dlpack_kit::{Fade, Key, Kit, MID, PANEL, Reader, Touch, col, col_a, ring, stop, z, zoom};
use gpui::{
    AnyElement, App, Bounds, ElementId, Entity, KeyDownEvent, MouseButton, MouseDownEvent, MouseMoveEvent,
    MouseUpEvent, Pixels, Role, ScrollDelta, ScrollEvent, Window, canvas, div, linear_color_stop,
    linear_gradient, prelude::*,
};

use crate::WIDTH;
use crate::layout::LogAt;
use crate::read::read;
use crate::scroll::{Scroll, dragged, key, thumb};
use crate::view::{colour, words_at};

/// The list reaches this far to the left of its words, for the focus ring.
pub const LEFT: f32 = 10.0;
/// The bar stands in the window's margin, so no line breaks differently.
const BAR_LEFT: f32 = LEFT + WIDTH + 8.0;
/// The room the bar takes the pointer in.
pub const BAR_WIDTH: f32 = 12.0;
/// The handle is thinner than the room it is taken by.
pub const BAR_EDGE: f32 = 4.0;
/// The handle's grey, and under the pointer.
pub const THUMB: u32 = 0x5a5a5a;
pub const THUMB_HOVER: u32 = 0x8c8c8c;
/// The soft edge where there is more to read.
const EDGE: f32 = 34.0;
/// One step of the wheel is three lines and 100 px, as in Chrome.
pub const WHEEL_LINE: f32 = 100.0 / 3.0;

/// What the window keeps of the list while the versions are shown.
#[derive(Default)]
pub struct LogState {
    scroll: Scroll,
    /// Whether all versions were shown in the last picture. None before the first.
    all: Option<bool>,
    /// The bar is held: where the pointer took it, and how far the list was then.
    held: Option<(f32, f32)>,
    /// Where the bar is in the window.
    bar: Bounds<Pixels>,
}

/// The list's id, for setting the keyboard focus on it.
pub fn log_id() -> ElementId {
    ElementId::from("text-log")
}

/// To be called in every picture that has the versions, short or as a list: it notices the moment they become
/// one. Then the list moves by itself to the first earlier version, and takes the focus of the link that is gone.
pub fn follow(log: Option<&LogAt>, window: &mut Window, cx: &mut App) -> Entity<LogState> {
    let kit = Kit::of(cx);
    let state = window.use_keyed_state("text-log-state", cx, |_, _| LogState::default());
    let opened = state.update(cx, |s, _| {
        let opened = log.is_some() && s.all == Some(false);
        s.all = Some(log.is_some());
        match log {
            None => s.scroll = Scroll::default(),
            Some(log) if opened && kit.keys() => s.scroll.jump(log.opens_at, log.full - log.height),
            Some(log) if opened => s.scroll.open(log.opens_at, kit.now()),
            Some(_) => {}
        }
        opened
    });
    if opened {
        kit.focus_handle(Key::new(&log_id()), cx).focus(window, cx);
    }
    state
}

/// How far the list is scrolled in this picture.
pub fn scrolled(state: &Entity<LogState>, log: &LogAt, cx: &App) -> f32 {
    let at = state.read(cx).scroll.at(Kit::of(cx).now());
    at.clamp(0.0, (log.full - log.height).max(0.0))
}

/// The list as high as `log` says, [`LEFT`] px to the left of its words.
/// `marks`: what is marked of each stretch of its words.
pub fn log_list(
    log: LogAt,
    marks: &[Option<(f32, f32)>],
    fade: Fade,
    state: Entity<LogState>,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let kit = Kit::of(cx);
    let now = kit.now();
    let (height, full, most) = (log.height, log.full, (log.full - log.height).max(0.0));
    if state.read(cx).scroll.moving(now) {
        window.request_animation_frame();
    }
    let at = scrolled(&state, &log, cx);
    let held = state.read(cx).held.is_some();
    let id = log_id();
    let focus = stop(Key::new(&id), window, cx);

    // a screen reader has all of them, wherever the list is scrolled to
    let read = read(&log.runs);
    let read = read.into_iter().map(|piece| piece.place("log-read", 0.0, 0.0));
    let mut words = div().absolute().left(z(LEFT)).top(z(-at)).children(read);
    for (run, mark) in log.runs.into_iter().zip(marks) {
        let seen = run.y + run.style.ty.line > at && run.y < at + height;
        if seen {
            let ink = fade.ink(colour(run.style.ink));
            words = words.child(words_at(&run, (run.x, run.y), *mark, ink));
        }
    }
    let list = div()
        .id(id)
        .role(Role::Region)
        .aria_label(dlpack_words::t("All versions"))
        .absolute()
        .size_full()
        .overflow_hidden()
        .track_focus(&focus.handle)
        .reached(&focus.handle)
        .child(words)
        .on_mouse_down(MouseButton::Left, {
            let (state, handle) = (state.clone(), focus.handle.clone());
            move |_, window, cx| {
                let now = Kit::of(cx).now();
                state.update(cx, |s, _| s.scroll.hold(now));
                handle.focus(window, cx);
            }
        })
        .on_scroll({
            let state = state.clone();
            move |ev: &ScrollEvent, window, cx| {
                // at its ends the list keeps the wheel to itself
                cx.stop_propagation();
                let now = Kit::of(cx).now();
                state.update(cx, |s, _| match ev.delta {
                    ScrollDelta::Pixels(by) => {
                        let to = s.scroll.at(now) - f32::from(by.y) / zoom();
                        s.scroll.jump(to, most);
                    }
                    ScrollDelta::Lines(by) => s.scroll.wheel(-by.y * WHEEL_LINE, most, now),
                    ScrollDelta::Pages(by) => s.scroll.wheel(-by.y * height * 0.875, most, now),
                });
                window.refresh();
            }
        })
        .on_key_down({
            let state = state.clone();
            move |ev: &KeyDownEvent, window, cx| {
                let m = ev.keystroke.modifiers;
                if m.control || m.alt || m.platform {
                    return;
                }
                let now = Kit::of(cx).now();
                let to = key(
                    &ev.keystroke.key,
                    m.shift,
                    state.read(cx).scroll.at(now),
                    height,
                    full,
                );
                if let Some(to) = to {
                    cx.stop_propagation();
                    state.update(cx, |s, _| s.scroll.jump(to, most));
                    window.refresh();
                }
            }
        });

    let mut all = div()
        .absolute()
        .w(z(BAR_LEFT + BAR_WIDTH))
        .h(z(height))
        .child(list)
        .child(edge(&kit, "up", at > 2.0, fade).top(z(0.0)))
        .child(edge(&kit, "down", at < most - 2.0, fade).bottom(z(0.0)));
    if let Some(place) = thumb(height, full, at) {
        all = all.child(bar(&kit, place, held, fade, state, (height, full), cx));
    }
    if focus.ring {
        all = all.child(ring(8.0, 0.0));
    }
    all.into_any_element()
}

/// The words go under in the panel's grey.
fn edge(kit: &Kit, name: &'static str, more: bool, fade: Fade) -> gpui::Div {
    let up = name == "up";
    let share = kit.fade(
        Key::new(&ElementId::from(("text-log-edge", up as usize))),
        if more { 1.0 } else { 0.0 },
    );
    let (grey, none) = (col_a(PANEL, share * fade.share), col_a(PANEL, 0.0));
    // 180 degrees: from the top down
    let (top, bottom) = if up { (grey, none) } else { (none, grey) };
    let ground = linear_gradient(180.0, linear_color_stop(top, 0.0), linear_color_stop(bottom, 1.0));
    div().absolute().left(z(LEFT)).w(z(WIDTH)).h(z(EDGE)).bg(ground)
}

/// The bar: its handle is dragged, a press beside the handle goes on by a page.
fn bar(
    kit: &Kit,
    (top, high): (f32, f32),
    held: bool,
    fade: Fade,
    state: Entity<LogState>,
    (height, full): (f32, f32),
    cx: &App,
) -> impl IntoElement {
    let id = ElementId::from("text-log-thumb");
    let key = Key::new(&id);
    let colour = match (held, kit.hovered(key)) {
        (true, _) => MID,
        (_, true) => THUMB_HOVER,
        _ => THUMB,
    };
    let seen = div()
        .absolute()
        .left(z(BAR_EDGE))
        .top(z(BAR_EDGE))
        .w(z(BAR_WIDTH - 2.0 * BAR_EDGE))
        .h(z(high - 2.0 * BAR_EDGE))
        .rounded(z(2.0))
        .bg(fade.ink(col(colour)));
    let handle = div().id(id).absolute().top(z(top)).w(z(BAR_WIDTH)).h(z(high));
    let pointer = {
        let state = state.clone();
        canvas(
            {
                let state = state.clone();
                move |bounds, _, cx| state.update(cx, |s, _| s.bar = bounds)
            },
            move |_, (), window, _| follow_pointer(state, (height, full), window),
        )
        .absolute()
        .size_full()
    };
    div()
        .id("text-log-bar")
        .absolute()
        .left(z(BAR_LEFT))
        .top(z(0.0))
        .w(z(BAR_WIDTH))
        .h(z(height))
        .child(pointer)
        .child(handle.child(seen).touch(key, cx))
        .on_mouse_down(MouseButton::Left, move |ev: &MouseDownEvent, window, cx| {
            cx.stop_propagation();
            let now = Kit::of(cx).now();
            state.update(cx, |s, _| {
                let at = s.scroll.at(now);
                let y = f32::from(ev.position.y - s.bar.origin.y) / zoom();
                let page = height * 0.875;
                let to = if y < top {
                    at - page
                } else if y > top + high {
                    at + page
                } else {
                    s.held = Some((f32::from(ev.position.y) / zoom(), at));
                    at
                };
                s.scroll.jump(to, full - height);
            });
            window.refresh();
        })
}

/// While the handle is held, the pointer moves the list wherever it is in the window or outside it.
fn follow_pointer(state: Entity<LogState>, (height, full): (f32, f32), window: &mut Window) {
    let up = state.clone();
    window.on_mouse_event(move |ev: &MouseMoveEvent, _, window, cx| {
        if state.read(cx).held.is_none() {
            return;
        }
        let released = ev.pressed_button != Some(MouseButton::Left);
        state.update(cx, |s, _| {
            let Some((from, at)) = s.held else { return };
            if released {
                s.held = None;
            } else {
                let by = f32::from(ev.position.y) / zoom() - from;
                s.scroll.jump(at + dragged(height, full, by), full - height);
            }
        });
        window.refresh();
    });
    window.on_mouse_event(move |ev: &MouseUpEvent, _, window, cx| {
        if ev.button == MouseButton::Left && up.read(cx).held.is_some() {
            up.update(cx, |s, _| s.held = None);
            window.refresh();
        }
    });
}
