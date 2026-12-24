//! The title bar: the app's name and version (a press opens the versions), minimise and close. The rest of the
//! bar moves the window.
//!
//! 560 x 36 px of the design. Every size in here is measured on the page of app 1.3.x.

use dlpack_kit::gpui::{
    App, Div, ElementId, MouseButton, Rgba, Stateful, Window, WindowControlArea, div, point, prelude::*, px,
};
use dlpack_kit::{
    Brush, FILL, INK, Key, Kit, MID, PRESSED, Touch, Type, col, col_a, mix, painted, stop, stroke, text,
    thinned, z,
};
use dlpack_model::Action;
use dlpack_model::flow::{Act, Link as Linked, TitleView};

use crate::WIDTH;
use crate::screen::Send;

pub const HEIGHT: f32 = 36.0;
const PAD: f32 = 28.0;
/// A button of the bar, and where they stand.
const BUTTON: f32 = 42.0;
const MINIMISE: f32 = 476.0;
const CLOSE: f32 = 518.0;

#[derive(Clone, Copy)]
enum Icon {
    Minimise,
    Close,
}

impl Icon {
    /// Its lines, in px of the design. The page drew each icon in a small box of its own in the middle of the
    /// button, and put that box on whole screen pixels, a half going up: so does this.
    fn draw(self, b: &mut Brush, colour: Rgba) {
        // the box's left top in the button, and screen px of the design per unit of the drawing
        let (left, top, unit) = match self {
            Icon::Minimise | Icon::Close => (16.0, 13.0, 1.0),
        };
        let whole = |v: f32| (v * b.f + 0.5).floor() / b.f;
        let (x, y, s) = (whole(b.x + left * b.s), whole(b.y + top * b.s), b.s * unit);
        let at = |ux: f32, uy: f32| point(px(x + ux * s), px(y + uy * s));
        let lines: Vec<Vec<(f32, f32)>> = match self {
            Icon::Minimise => vec![vec![(1.0, 5.0), (9.0, 5.0)]],
            Icon::Close => vec![vec![(1.5, 1.5), (8.5, 8.5)], vec![(8.5, 1.5), (1.5, 8.5)]],
        };
        for line in lines {
            let mut path = stroke(1.2 * s);
            for (n, (ux, uy)) in line.into_iter().enumerate() {
                if n == 0 {
                    path.move_to(at(ux, uy));
                } else {
                    path.line_to(at(ux, uy));
                }
            }
            if let Ok(path) = path.build() {
                b.window.paint_path(path, colour);
            }
        }
    }
}

/// One of the buttons: a plate 4 px inside it that lights up under the pointer, and its icon.
fn button(id: &'static str, left: f32, icon: Icon, window: &mut Window, cx: &mut App) -> Stateful<Div> {
    let kit = Kit::of(cx);
    let key = Key::new(&ElementId::from(id));
    let hover = kit.fade(key, if kit.hovered(key) { 1.0 } else { 0.0 });
    let press = kit.fade(key.part(1), if kit.pressed(key) { 1.0 } else { 0.0 });
    let focus = stop(key, window, cx);
    let lit = hover.max(press);
    let plate = mix(col_a(FILL, lit), col_a(PRESSED, lit), press);
    let ink = mix(col(MID), col(INK), if focus.ring { 1.0 } else { hover });
    let ring = focus.ring;
    div()
        .id(id)
        .occlude()
        .absolute()
        .left(z(left))
        .top(z(0.0))
        .w(z(BUTTON))
        .h(z(HEIGHT))
        .track_focus(&focus.handle)
        .child(painted(move |b: &mut Brush| {
            b.rounded(4.0, 4.0, BUTTON - 4.0, HEIGHT - 4.0, 7.0, plate);
            if ring {
                // inside the plate: nothing may be cut off by the window's edge
                b.outline([4.0, 4.0, BUTTON - 4.0, HEIGHT - 4.0], 7.0, 2.0, col(INK));
            }
            icon.draw(b, ink);
        }))
        // a press on a button never moves the window
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .touch(key, cx)
}

/// "Deadlock Pack 2.0.0": opens the versions, or shuts them.
fn about(title: &TitleView, send: &Send, window: &mut Window, cx: &mut App) -> Stateful<Div> {
    let kit = Kit::of(cx);
    let key = Key::new(&ElementId::from("title-about"));
    let focus = stop(key, window, cx);
    let lit = title.open || kit.hovered(key) || focus.ring;
    let ink = mix(col(MID), col(INK), kit.fade(key, if lit { 1.0 } else { 0.0 }));
    let name = kit.width(window, "Deadlock Pack ", Type::SMALL);
    let width = name + 4.0 + kit.width(window, &title.version, Type::SMALL);
    let (send, ring) = (send.clone(), focus.ring);
    div()
        .id("title-about")
        .occlude()
        .absolute()
        .left(z(PAD))
        .top(z(0.0))
        .w(z(width))
        .h(z(HEIGHT))
        .track_focus(&focus.handle)
        .child(painted(move |b: &mut Brush| {
            if ring {
                b.outline([-8.0, 4.0, width + 8.0, HEIGHT - 4.0], 7.0, 2.0, col(INK));
            }
        }))
        .child(
            div()
                .absolute()
                .left(z(0.0))
                .top(z(7.0))
                .child(text("Deadlock Pack", Type::SMALL, ink)),
        )
        .child(div().absolute().left(z(name + 4.0)).top(z(7.0)).child(text(
            title.version.clone(),
            Type::SMALL,
            thinned(ink, 0.75),
        )))
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_click(move |_, window, cx| send(Action::Flow(Act::Link(Linked::About)), window, cx))
        .touch(key, cx)
}

/// The whole bar. `close`: the player wants the window shut.
pub fn bar(
    title: &TitleView,
    send: &Send,
    close: impl Fn(&mut Window, &mut App) + 'static,
    window: &mut Window,
    cx: &mut App,
) -> Stateful<Div> {
    let bar = div()
        .id("title-bar")
        .absolute()
        .left(z(0.0))
        .top(z(0.0))
        .w(z(WIDTH))
        .h(z(HEIGHT))
        // Windows moves the window by this itself; elsewhere the press does
        .window_control_area(WindowControlArea::Drag)
        .on_mouse_down(MouseButton::Left, |_, window, _| window.start_window_move())
        .child(about(title, send, window, cx));
    let minimise = button("title-minimise", MINIMISE, Icon::Minimise, window, cx)
        .on_click(|_, window, _| window.minimize_window());
    let close = button("title-close", CLOSE, Icon::Close, window, cx)
        .on_click(move |_, window, cx| close(window, cx));
    bar.child(minimise).child(close)
}
