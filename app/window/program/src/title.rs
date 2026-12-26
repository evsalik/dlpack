//! The title bar: the app's name and version (a press opens the versions), what is said about updates, the
//! round arrow that looks for them, minimise and close. All of the bar but its three buttons moves the window
//! (`title/pull.rs`).
//!
//! 560 x 36 px of the design. Every size in here is measured on the page of app 1.3.x.

mod arrow;
mod line;
#[cfg(test)]
mod moves;
mod pull;
mod version;

use dlpack_kit::gpui::{
    App, Div, ElementId, MouseButton, Rgba, Role, Stateful, Window, div, point, prelude::*, px,
};
use dlpack_kit::{
    Brush, FILL, INK, Key, Kit, MID, PRESSED, Place, Reader, Touch, Type, col, col_a, mix, painted, stop,
    stroke, text, tip, z,
};
use dlpack_model::Action;
use dlpack_model::flow::{Act, Link as Linked, MainView, State, TitleView};

use crate::WIDTH;
use crate::screen::Send;

pub const HEIGHT: f32 = 36.0;
const PAD: f32 = 28.0;
/// The text stands in the middle of the bar: at 150 % on a half pixel, which goes up as on the page.
const TEXT_TOP: f32 = 7.0;
/// The small arrow behind the version, which says that the words take a press: how wide and high it is,
/// the room before it, and where its middle is from the bar's top.
const ARROW: (f32, f32) = (7.0, 3.5);
const ARROW_GAP: f32 = 6.0;
const ARROW_MIDDLE: f32 = 19.0;
/// A button of the bar, and where the three stand.
const BUTTON: f32 = 42.0;
const CHECK: f32 = 434.0;
const MINIMISE: f32 = 476.0;
const CLOSE: f32 = 518.0;

/// What the title bar keeps between two pictures.
#[derive(Default)]
pub struct Title {
    turn: arrow::Turn,
    said: line::Said,
    before: version::Before,
    pull: pull::Pull,
}

impl Title {
    /// The model says this now.
    pub fn heard(&mut self, main: &MainView, cx: &App) {
        let kit = Kit::of(cx);
        self.turn.heard(&main.title.up, kit.now());
        self.said.heard(main, kit.now(), kit.keys());
    }

    /// This is the first start after an update: `before` was the version until now.
    pub fn updated(&mut self, before: &str) {
        self.before.told(before);
    }
}

#[derive(Clone, Copy)]
enum Icon {
    /// The round arrow, or the ring it is while something is downloaded.
    Check(arrow::Shape),
    Minimise,
    Close,
}

impl Icon {
    /// Its lines, in px of the design. The page drew each icon in a small box of its own in the middle of the
    /// button, and put that box on whole screen pixels, a half going up: so does this.
    fn draw(self, b: &mut Brush, colour: Rgba) {
        let lines: &[[(f32, f32); 2]] = match self {
            Icon::Check(shape) => return shape.draw(b, colour),
            Icon::Minimise => &[[(1.0, 5.0), (9.0, 5.0)]],
            Icon::Close => &[[(1.5, 1.5), (8.5, 8.5)], [(8.5, 1.5), (1.5, 8.5)]],
        };
        let (x, y) = (b.whole(b.x + 16.0 * b.s), b.whole(b.y + 13.0 * b.s));
        let at = |(ux, uy): (f32, f32)| point(px(x + ux * b.s), px(y + uy * b.s));
        for [from, to] in lines {
            let mut path = stroke(1.2 * b.s);
            path.move_to(at(*from));
            path.line_to(at(*to));
            if let Ok(path) = path.build() {
                b.window.paint_path(path, colour);
            }
        }
    }
}

/// One of the three buttons: a plate 4 px inside it that lights up under the pointer, and its icon.
fn button(
    (id, name): (&'static str, &'static str),
    left: f32,
    icon: Icon,
    does: impl Fn(&mut Window, &mut App) + Clone + 'static,
    window: &mut Window,
    cx: &mut App,
) -> Stateful<Div> {
    let kit = Kit::of(cx);
    let key = Key::new(&ElementId::from(id));
    let hover = kit.fade(key, if kit.hovered(key) { 1.0 } else { 0.0 });
    let press = kit.fade(key.part(1), if kit.pressed(key) { 1.0 } else { 0.0 });
    let focus = stop(key, window, cx);
    let lit = hover.max(press);
    let plate = mix(col_a(FILL, lit), col_a(PRESSED, lit), press);
    // the ring is light whatever the pointer does
    let ring = if let Icon::Check(shape) = icon {
        shape.ring
    } else {
        0.0
    };
    let ink = mix(col(MID), col(INK), if focus.ring { 1.0 } else { hover.max(ring) });
    let ring = focus.ring;
    div()
        .id(id)
        .role(Role::Button)
        .aria_label(name)
        .reached(&focus.handle)
        .pressed_by_reader(does.clone())
        .on_click(move |_, window, cx| does(window, cx))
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
        .cursor_pointer()
        // a press on a button never moves the window
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .touch(key, cx)
}

/// The key of the name at the left, for the keyboard to come back to it when the versions are shut by Escape.
pub fn about_key() -> Key {
    Key::new(&ElementId::from("title-about"))
}

/// How wide the name with its space is, and all of it with the version and its arrow.
fn widths(version: &str, window: &Window, cx: &App) -> (f32, f32) {
    let wide = |words: &str| Kit::of(cx).width(window, words, Type::SMALL);
    let name = wide("Deadlock Pack ");
    (name, name + 4.0 + wide(version) + ARROW_GAP + ARROW.0)
}

/// "Deadlock Pack 2.0.0": opens the versions, or shuts them.
fn about(
    before: &version::Before,
    title: &TitleView,
    send: &Send,
    window: &mut Window,
    cx: &mut App,
) -> Stateful<Div> {
    let kit = Kit::of(cx);
    let key = about_key();
    let focus = stop(key, window, cx);
    let lit = title.open || kit.hovered(key) || focus.ring;
    let ink = mix(col(MID), col(INK), kit.fade(key, if lit { 1.0 } else { 0.0 }));
    let number = before.now(window, cx);
    let version = if number.old {
        before.version()
    } else {
        &title.version
    }
    .to_string();
    let (name, width) = widths(&version, window, cx);
    let (send, ring) = (send.clone(), focus.ring);
    let (arrow, open) = (number.colour(ink), title.open);
    let press = move |window: &mut Window, cx: &mut App| {
        send(Action::Flow(Act::Link(Linked::About)), window, cx);
    };
    div()
        .id("title-about")
        .role(Role::Button)
        .aria_label(format!("Deadlock Pack {}", title.version).trim_end().to_string())
        .reached(&focus.handle)
        .opened_by_reader(Some(title.open), press.clone())
        .absolute()
        .left(z(PAD))
        .top(z(0.0))
        .w(z(width))
        .h(z(HEIGHT))
        .track_focus(&focus.handle)
        .child(painted(move |b: &mut Brush| {
            // down while the versions are shut, up while they are open
            let (half, rise) = (ARROW.0 / 2.0, ARROW.1 / 2.0 * if open { -1.0 } else { 1.0 });
            let at = |x: f32, y: f32| point(px(b.x + x * b.s), px(b.y + y * b.s));
            let middle = width - half;
            let mut line = stroke(1.5 * b.s);
            line.move_to(at(middle - half, ARROW_MIDDLE - rise));
            line.line_to(at(middle, ARROW_MIDDLE + rise));
            line.line_to(at(middle + half, ARROW_MIDDLE - rise));
            if let Ok(path) = line.build() {
                b.window.paint_path(path, arrow);
            }
            if ring {
                b.outline([-8.0, 4.0, width + 8.0, HEIGHT - 4.0], 7.0, 2.0, col(INK));
            }
        }))
        .child(
            div()
                .absolute()
                .left(z(0.0))
                .child(text("Deadlock Pack", Type::SMALL, ink))
                .at(TEXT_TOP),
        )
        .child(
            div()
                .absolute()
                .left(z(name + 4.0))
                .child(text(version, Type::SMALL, number.colour(ink)))
                .at(TEXT_TOP + number.down),
        )
        .cursor_pointer()
        // the window comes along only once the pointer has gone a little way
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_click(move |_, window, cx| press(window, cx))
        .touch(key, cx)
}

/// The whole bar. `close`: the player wants the window shut.
pub fn bar(
    kept: &Title,
    main: &MainView,
    send: &Send,
    close: impl Fn(&mut Window, &mut App) + Clone + 'static,
    window: &mut Window,
    cx: &mut App,
) -> Stateful<Div> {
    let title = &main.title;
    let bar = div()
        .id("title-bar")
        .absolute()
        .left(z(0.0))
        .top(z(0.0))
        .w(z(WIDTH))
        .h(z(HEIGHT));
    let mut bar = kept
        .pull
        .moves(bar)
        .child(about(&kept.before, title, send, window, cx));
    let end = PAD + widths(&title.version, window, cx).1;
    if let Some(line) = line::line(&kept.said, main, end, send, window, cx) {
        bar = bar.child(line);
    }
    // with no connection at the first start the line goes and the arrow stays: it tries again
    if !title.hidden || main.state == State::Nonet {
        let send = send.clone();
        if kept.turn.turning() {
            window.request_animation_frame();
        }
        let icon = Icon::Check(arrow::shape(&kept.turn, &title.up, title.share, cx));
        let press = move |window: &mut Window, cx: &mut App| send(Action::Flow(Act::Check), window, cx);
        let check = button(
            ("title-check", "Check for updates"),
            CHECK,
            icon,
            press,
            window,
            cx,
        )
        .tooltip(tip("Check for updates"));
        bar = bar.child(check);
    }
    let least = |window: &mut Window, _: &mut App| window.minimize_window();
    let name = ("title-minimise", dlpack_words::t("Minimise"));
    let minimise = button(name, MINIMISE, Icon::Minimise, least, window, cx);
    let name = ("title-close", dlpack_words::t("Close window"));
    let close = button(name, CLOSE, Icon::Close, close, window, cx);
    bar.child(minimise).child(close)
}
