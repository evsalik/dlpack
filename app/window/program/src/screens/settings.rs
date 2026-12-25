//! The five panels with settings. Their crate is `app/window/settings`.

use dlpack_engine::Ask;
use dlpack_kit::gpui::{App, Window};
use dlpack_model::{Effect, View};
use dlpack_settings::{escape, focus, panel_coming};

use crate::screen::{Coming, Drawn, Screen, Send};

/// How its panel comes in at the next picture.
#[derive(Default)]
pub struct Settings(Coming);

impl Screen for Settings {
    fn coming(&mut self, coming: Coming) {
        self.0 = coming;
    }

    fn draw(&mut self, view: &View, send: &Send, window: &mut Window, cx: &mut App) -> Drawn {
        let rows = view.rows.as_ref().expect("the open panel has rows");
        let coming = self.0;
        let drawn = panel_coming(rows, send.clone(), &|nth| coming.at(nth), window, cx);
        Drawn {
            height: drawn.height,
            element: drawn.element,
        }
    }

    fn ask(&mut self, ask: &Ask, window: &mut Window, cx: &mut App) -> bool {
        let effect = match ask {
            Ask::FocusRow(row) => Effect::FocusRow(row.clone()),
            Ask::FocusSize => Effect::FocusSize,
            _ => return false,
        };
        focus(&effect, window, cx)
    }

    /// The picture of a setting shuts.
    fn escape(&mut self, view: &View, send: &Send, window: &mut Window, cx: &mut App) -> bool {
        view.rows
            .as_ref()
            .is_some_and(|rows| escape(rows, send, window, cx))
    }
}
