//! The title bar: the app's name and version (a press opens the versions), what is said about updates, the
//! round arrow that looks for them, minimise and close. The rest of the bar moves the window.
//!
//! 560 x 36 px of the design. Every size in here is measured on the page of app 1.3.x.

use dlpack_kit::gpui::{
    App, Div, ElementId, MouseButton, Rgba, Stateful, Window, WindowControlArea, div, point, prelude::*, px,
};
use dlpack_kit::motion::Bez;
use dlpack_kit::{
    Brush, FILL, INK, Key, Kit, Link, MID, PRESSED, Touch, Type, col, col_a, mix, painted, stop, stroke,
    text, thinned, z, z_up,
};
use dlpack_model::Action;
use dlpack_model::flow::text::{Piece, plain};
use dlpack_model::flow::{Act, Link as Linked, TitleView};

use crate::WIDTH;
use crate::screen::Send;

pub const HEIGHT: f32 = 36.0;
const PAD: f32 = 28.0;
/// The text stands in the middle of the bar: at 150 % on a half pixel, which goes up as on the page.
const TEXT_TOP: f32 = 7.0;
/// A button of the bar, and where the three stand.
const BUTTON: f32 = 42.0;
const CHECK: f32 = 434.0;
const MINIMISE: f32 = 476.0;
const CLOSE: f32 = 518.0;
/// The line that fades when it has been read, ms.
const BYE_MS: f64 = 300.0;

#[derive(Clone, Copy)]
enum Icon {
    /// The round arrow.
    Check,
    Minimise,
    Close,
}

impl Icon {
    /// Its lines, in px of the design. The page drew each icon in a small box of its own in the middle of the
    /// button, and put that box on whole screen pixels, a half going up: so does this.
    fn draw(self, b: &mut Brush, colour: Rgba) {
        // the box's left top in the button, and screen px of the design per unit of the drawing
        let (left, top, unit) = match self {
            Icon::Check => (13.5, 10.5, 15.0 / 14.0),
            Icon::Minimise | Icon::Close => (16.0, 13.0, 1.0),
        };
        let whole = |v: f32| (v * b.f + 0.5).floor() / b.f;
        let (x, y, s) = (whole(b.x + left * b.s), whole(b.y + top * b.s), b.s * unit);
        let at = |ux: f32, uy: f32| point(px(x + ux * s), px(y + uy * s));
        let lines: Vec<Vec<(f32, f32)>> = match self {
            Icon::Minimise => vec![vec![(1.0, 5.0), (9.0, 5.0)]],
            Icon::Close => vec![vec![(1.5, 1.5), (8.5, 8.5)], vec![(8.5, 1.5), (1.5, 8.5)]],
            Icon::Check => {
                // 82 % of a circle, begun 25 degrees past three o'clock, and the arrow's head
                let arc = (0..=40).map(|n| {
                    let angle = (25.0 + 360.0 * 0.82 * n as f32 / 40.0).to_radians();
                    (7.0 + 4.6 * angle.cos(), 7.0 + 4.6 * angle.sin())
                });
                vec![arc.collect(), vec![(11.3, 2.1), (11.3, 4.9), (8.5, 4.9)]]
            }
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

/// One of the three buttons: a plate 4 px inside it that lights up under the pointer, and its icon.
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

/// The key of the name at the left, for the keyboard to come back to it when the versions are shut by Escape.
pub fn about_key() -> Key {
    Key::new(&ElementId::from("title-about"))
}

/// "Deadlock Pack 2.0.0": opens the versions, or shuts them.
fn about(title: &TitleView, send: &Send, window: &mut Window, cx: &mut App) -> Stateful<Div> {
    let kit = Kit::of(cx);
    let key = about_key();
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
        .child(div().absolute().left(z(0.0)).top(z_up(TEXT_TOP)).child(text(
            "Deadlock Pack",
            Type::SMALL,
            ink,
        )))
        .child(
            div()
                .absolute()
                .left(z(name + 4.0))
                .top(z_up(TEXT_TOP))
                .child(text(title.version.clone(), Type::SMALL, thinned(ink, 0.75))),
        )
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_click(move |_, window, cx| send(Action::Flow(Act::Link(Linked::About)), window, cx))
        .touch(key, cx)
}

/// What is said about updates, at the left of the round arrow. It goes faint once it has been read.
fn line(title: &TitleView, send: &Send, window: &mut Window, cx: &mut App) -> Option<Stateful<Div>> {
    if title.hidden || title.line.is_empty() {
        return None;
    }
    let kit = Kit::of(cx);
    let there = kit.tween(
        Key::from("title-line"),
        if title.bye { 0.0 } else { 1.0 },
        BYE_MS,
        Bez::EASE,
        false,
    );
    let mut pieces: Vec<&Piece> = Vec::new();
    flat(&title.line, &mut pieces);
    // from the right: the line ends 4 px before the arrow's button
    let mut right = CHECK - 4.0;
    let mut row = div()
        .id("title-line")
        .occlude()
        .absolute()
        .left(z(0.0))
        .top(z_up(TEXT_TOP));
    for (n, piece) in pieces.into_iter().enumerate().rev() {
        let words = plain(std::slice::from_ref(piece));
        let width = kit.width(window, &words, Type::SMALL);
        right -= width;
        let place = div().absolute().left(z(right)).top(z(0.0));
        row = row.child(match piece {
            Piece::Link(link) => {
                let (send, act) = (send.clone(), link.act);
                place.child(
                    Link::new(("title-link", n), words)
                        .on_click(move |_, window, cx| send(Action::Flow(Act::Link(act)), window, cx)),
                )
            }
            Piece::Soft(_) => place.child(text(words, Type::SMALL, thinned(col(MID), 0.75 * there))),
            _ => place.child(text(words, Type::SMALL, thinned(col(MID), there))),
        });
    }
    Some(row)
}

/// The pieces of a line one after the other, those inside others too.
fn flat<'a>(pieces: &'a [Piece], out: &mut Vec<&'a Piece>) {
    for piece in pieces {
        match piece {
            Piece::One(inner) | Piece::Line(inner) => flat(inner, out),
            Piece::Chip(chip) => flat(&chip.pieces, out),
            other => out.push(other),
        }
    }
}

/// The whole bar. `close`: the player wants the window shut.
pub fn bar(
    title: &TitleView,
    send: &Send,
    close: impl Fn(&mut Window, &mut App) + 'static,
    window: &mut Window,
    cx: &mut App,
) -> Stateful<Div> {
    let mut bar = div()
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
    if let Some(line) = line(title, send, window, cx) {
        bar = bar.child(line);
    }
    if !title.hidden {
        let send = send.clone();
        let check = button("title-check", CHECK, Icon::Check, window, cx)
            .on_click(move |_, window, cx| send(Action::Flow(Act::Check), window, cx));
        bar = bar.child(check);
    }
    let minimise = button("title-minimise", MINIMISE, Icon::Minimise, window, cx)
        .on_click(|_, window, _| window.minimize_window());
    let close = button("title-close", CLOSE, Icon::Close, window, cx)
        .on_click(move |_, window, cx| close(window, cx));
    bar.child(minimise).child(close)
}
