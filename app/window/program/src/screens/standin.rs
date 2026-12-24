//! Stand-ins: what the window shows in a place until its screen is built. They say enough of the view to see
//! that the right one arrived.

use dlpack_kit::gpui::{App, Window, div, prelude::*};
use dlpack_kit::{Column, INK, MID, Type, col, text, z};
use dlpack_model::View;
use dlpack_model::view::RowsPanel;

use crate::screen::{Coming, Drawn, Screen, Send};
use crate::screens::open_panel;
use dlpack_kit::{Fade, PANEL};

const PAD: f32 = 28.0;

/// A panel nobody has built yet: its name and what the view holds for it. Its lines come in as rows do.
#[derive(Default)]
pub struct Panel {
    coming: Coming,
}

/// So many lines at most.
const LINES: usize = 12;

fn rows_of(rows: &RowsPanel) -> Vec<String> {
    let shown = rows.rows.iter().filter(|row| row.shown);
    let mut lines: Vec<String> = shown.clone().take(LINES).map(|row| row.name.clone()).collect();
    let more = shown.count().saturating_sub(LINES);
    if more > 0 {
        lines.push(format!("and {more} more"));
    }
    lines
}

impl Screen for Panel {
    fn coming(&mut self, coming: Coming) {
        self.coming = coming;
    }

    fn draw(&mut self, view: &View, _send: &Send, _window: &mut Window, _cx: &mut App) -> Drawn {
        let name = open_panel(view)
            .map(|panel| format!("{panel:?}"))
            .unwrap_or_default();
        let mut lines = vec![format!("{name}: this panel is not built yet")];
        if let Some(rows) = &view.rows {
            lines.extend(rows_of(rows));
        } else if let Some(text) = &view.main.panel {
            lines.push(format!("{} blocks of text", text.blocks.len()));
        }
        let mut column = Column::new();
        for (n, line) in lines.into_iter().enumerate() {
            let (share, right, down) = self.coming.at(n);
            let colour = Fade::new(share, PANEL).ink(if n == 0 { col(INK) } else { col(MID) });
            let line =
                div()
                    .absolute()
                    .left(z(PAD + right))
                    .top(z(down))
                    .child(text(line, Type::BODY, colour));
            column = column.row(Type::BODY.line, line);
        }
        let height = 14.0 + column.height() + 12.0;
        Drawn {
            height,
            element: div()
                .relative()
                .w(z(crate::WIDTH))
                .h(z(height))
                .child(div().absolute().left(z(0.0)).top(z(14.0)).child(column))
                .into_any_element(),
        }
    }
}
