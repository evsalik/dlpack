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
use dlpack_kit::motion::{ARRIVE_DROP, ARRIVE_MS, ARRIVE_SLIDE, ARRIVE_STEP_MS, arrive_wait, arrived};
use dlpack_model::{Action, View};
use dlpack_settings::Peek;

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

/// How the open panel comes in, as on the 1.3.x page. The window knows it and tells the panel's screen before
/// every picture ([`Screen::coming`]); the screen draws its rows or blocks by [`Coming::at`].
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Coming {
    /// It is there. Also at once after a key, and for the panel the window opens with.
    #[default]
    There,
    /// Another tab was open, or the Full list: the panel slides in as one piece from the side its tab lies on,
    /// 1 from the right and -1 from the left. `ms` since it opened.
    Beside { ms: f64, side: f32 },
    /// Nothing of the tab line was open before: its rows come down one after another.
    Below { ms: f64 },
}

impl Coming {
    /// How long the last row is on its way, in ms.
    pub const LASTS: f64 = ARRIVE_MS + 5.0 * ARRIVE_STEP_MS;

    /// For the `nth` row or block that is shown, from 0: how far it has come, 0 to 1, and how far to the right
    /// and down of its place it is drawn, in px of the design. Give the first to the row as its `Fade`'s share.
    /// The line at the foot is no row: it is there from the start.
    pub fn at(self, nth: usize) -> (f32, f32, f32) {
        let off = |share: f64, way: f64| ((1.0 - share) * way) as f32;
        match self {
            Coming::There => (1.0, 0.0, 0.0),
            Coming::Beside { ms, side } => {
                let share = arrived(ms, 0.0, ARRIVE_MS);
                (share as f32, side * off(share, ARRIVE_SLIDE), 0.0)
            }
            Coming::Below { ms } => {
                let share = arrived(ms, arrive_wait(nth), ARRIVE_MS);
                (share as f32, 0.0, -off(share, ARRIVE_DROP))
            }
        }
    }
}

pub trait Screen: 'static {
    /// Called for every picture in which the screen's place is on the screen.
    ///
    /// The head gets every view. A panel gets the views in which it is the open one: `view.rows` holds its rows if
    /// it is one of the five with settings, `view.main.panel` its blocks if it is one of text.
    ///
    /// Element ids differ across the whole window (rule 3 of the kit): begin them with the screen's name.
    fn draw(&mut self, view: &View, send: &Send, window: &mut Window, cx: &mut App) -> Drawn;

    /// For a panel, just before every [`Screen::draw`]: how it comes in at this picture. Keep it and draw by it.
    /// A screen that leaves this out is simply there.
    fn coming(&mut self, _coming: Coming) {}

    /// For a panel, just after every [`Screen::draw`]: the setting whose picture was open in it. The window moves
    /// a panel it cannot show whole so that both are seen.
    fn peek(&self) -> Option<Peek> {
        None
    }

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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_panel_beside_comes_as_one_piece_from_its_side() {
        assert_eq!(Coming::Beside { ms: 0.0, side: 1.0 }.at(0), (0.0, 10.0, 0.0));
        assert_eq!(Coming::Beside { ms: 0.0, side: -1.0 }.at(7), (0.0, -10.0, 0.0));
        let half = Coming::Beside { ms: 60.0, side: 1.0 };
        assert_eq!(half.at(0), half.at(9));
        assert_eq!(Coming::Beside { ms: 200.0, side: 1.0 }.at(3), (1.0, 0.0, 0.0));
    }

    #[test]
    fn rows_from_above_come_one_after_another() {
        let start = Coming::Below { ms: 0.0 };
        assert_eq!(start.at(0), (0.0, 0.0, -4.0));
        let early = Coming::Below { ms: 50.0 };
        assert!(early.at(0).0 > early.at(1).0 && early.at(1).0 > early.at(2).0);
        // the sixth and all after it come with the fifth
        assert_eq!(early.at(5), early.at(30));
        assert_eq!(early.at(3).0, 0.0);
        assert_eq!(Coming::Below { ms: Coming::LASTS }.at(30), (1.0, 0.0, 0.0));
        assert!(
            Coming::Below {
                ms: Coming::LASTS - 20.0
            }
            .at(30)
            .0 < 1.0
        );
    }

    #[test]
    fn what_is_there_does_not_move() {
        assert_eq!(Coming::There.at(4), (1.0, 0.0, 0.0));
        assert_eq!(Coming::default(), Coming::There);
    }
}
