//! Moving the window by its title bar. A press on the bar takes the window along at once. The name, the
//! version and a link in the bar are pressed for something else, so there it starts once the pointer has
//! gone a little way with the button held, and that press is no click any more.
//!
//! The window asks for the move itself, on Windows too. The bar is not told to Windows as a title bar of its
//! own (`window_control_area`): Windows would begin a move by itself at the same press, and it would go by
//! where GPUI last saw the pointer and not by where the press is.

use std::cell::Cell;
use std::rc::Rc;

use dlpack_kit::gpui::{
    App, Div, Modifiers, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels, PlatformInput,
    Point, Stateful, Window, canvas, point, prelude::*, px,
};

/// How far the pointer goes before a press on words is a pull, as Windows has it (`SM_CXDRAG`).
const FAR: f32 = 4.0;

/// Where the button went down on the bar, while that press can still become a pull.
#[derive(Clone, Default)]
pub struct Pull(Rc<Cell<Option<Point<Pixels>>>>);

impl Pull {
    /// The bar with this moves the window. What is pressed for something else keeps its press from the bar
    /// with `stop_propagation`; what never moves the window is laid over it with `occlude`.
    pub fn moves(&self, bar: Stateful<Div>) -> Stateful<Div> {
        let (down, own) = (self.clone(), self.clone());
        bar.capture_any_mouse_down(move |press: &MouseDownEvent, _, _| {
            down.0
                .set((press.button == MouseButton::Left).then_some(press.position));
        })
        .on_mouse_down(MouseButton::Left, move |_, window, _| {
            own.0.set(None);
            window.start_window_move();
        })
        .child(self.watch())
    }

    /// Follows the pointer wherever it is: a fast one has left the words before it has gone far enough.
    fn watch(&self) -> impl IntoElement + use<> {
        let pull = self.clone();
        canvas(
            |_, _, _| (),
            move |_, (), window, _| {
                let up = pull.clone();
                window.on_mouse_event(move |_: &MouseUpEvent, _, _, _| up.0.set(None));
                window.on_mouse_event(move |moved: &MouseMoveEvent, _, window, cx| {
                    let Some(from) = pull.0.get() else { return };
                    if moved.pressed_button != Some(MouseButton::Left) {
                        pull.0.set(None);
                    } else if (moved.position - from).magnitude() >= f64::from(FAR) {
                        pull.0.set(None);
                        let_go(window, cx);
                        window.start_window_move();
                    }
                });
            },
        )
        .absolute()
        .size_0()
    }
}

/// While the window is moved the system has the pointer, and the button's way up is never told. So the words
/// are told now that it went up, far outside: they are not held down any more and nothing is clicked.
fn let_go(window: &mut Window, cx: &mut App) {
    window.defer(cx, |window, cx| {
        let up = MouseUpEvent {
            button: MouseButton::Left,
            position: point(px(-1e4), px(-1e4)),
            modifiers: Modifiers::default(),
            click_count: 1,
        };
        window.dispatch_event(PlatformInput::MouseUp(up), cx);
    });
}
