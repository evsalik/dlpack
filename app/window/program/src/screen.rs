//! What a screen is to the window.
//!
//! The window is drawn in parts: the title bar and the tabs are the window's own, the head (heading, the line
//! under it, the big button) and every panel under the tabs are screens. A screen draws its part of the model's
//! [`View`] with the kit and says what the player did; it holds no logic and never sizes the window.
//!
//! A screen is one file in `screens/` and one line in `screens.rs`. The file may hold the whole screen, or only
//! hand on to a crate of its own.

use std::rc::Rc;

use dlpack_engine::Ask;
use dlpack_kit::gpui::{AnyElement, App, Window};
use dlpack_model::{Action, View};

/// How a screen says what the player did: `send(Action::Mod(name), window, cx)`, from any handler of the kit.
/// The window hands the action to the desk and draws the new view.
///
/// It is this plain type and no struct, so that a screen's own crate can name it without depending on this one.
pub type Send = Rc<dyn Fn(Action, &mut Window, &mut App)>;

/// A screen's part of one picture.
pub struct Drawn {
    /// How high it is in this picture, in px of the design. It may change picture by picture while something
    /// rolls. The window sums the heights up and follows.
    pub height: f32,
    /// 560 px of the design wide. The screen places its own content in it, the 28 px at both sides included.
    pub element: AnyElement,
}

pub trait Screen: 'static {
    /// Called for every picture in which the screen's place is on the screen.
    ///
    /// The head gets every view. A panel gets the views in which it is the open one: `view.rows` holds its rows if
    /// it is one of the five with settings, `view.main.panel` its blocks if it is one of text.
    ///
    /// Element ids differ across the whole window (rule 3 of the kit): begin them with the screen's name.
    fn draw(&mut self, view: &View, send: &Send, window: &mut Window, cx: &mut App) -> Drawn;

    /// Something only a window can do, and that may be this screen's: the focus on a row, a link or the width
    /// box, a movement of its own (`Ask::Cue`). Every screen is asked. True: it was this screen's and is done.
    fn ask(&mut self, _ask: &Ask, _window: &mut Window, _cx: &mut App) -> bool {
        false
    }

    /// Escape was pressed. True: something of this screen's was open and has shut. Only the open panel is asked,
    /// before anything else in the window hears the key.
    fn escape(&mut self, _view: &View, _send: &Send, _window: &mut Window, _cx: &mut App) -> bool {
        false
    }
}
