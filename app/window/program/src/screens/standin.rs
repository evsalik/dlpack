//! Stand-ins: what the window shows in a place until its screen is built. They say enough of the view to see
//! that the right one arrived, and the head's button can be pressed.

use dlpack_kit::gpui::{App, ElementId, Window, div, prelude::*};
use dlpack_kit::{
    Brush, Column, GOLD, GOLD_UP, INK, Key, Kit, MID, ON_GOLD, Touch, Type, col, mix, painted, press_share,
    text, z,
};
use dlpack_model::View;
use dlpack_model::flow::Act;
use dlpack_model::flow::text::plain;
use dlpack_model::{Action, view::RowsPanel};

use crate::screen::{Coming, Drawn, Screen, Send};
use crate::screens::open_panel;
use dlpack_kit::{Fade, PANEL};

const PAD: f32 = 28.0;

/// The head: the heading, the line under it as plain words, the FPS total and the big button.
pub struct Head;

impl Screen for Head {
    fn draw(&mut self, view: &View, send: &Send, window: &mut Window, cx: &mut App) -> Drawn {
        let kit = Kit::of(cx);
        let main = &view.main;
        let place = |x: f32, y: f32| div().absolute().left(z(x)).top(z(y));
        let total = plain(&main.total);
        let total_left = 380.0 - kit.width(window, &total, Type::NOTE_TIGHT);
        let mut head = div()
            .relative()
            .w(z(crate::WIDTH))
            .h(z(70.0))
            .child(place(PAD, 14.0).child(text(main.heading.clone(), Type::HEADING, col(INK))))
            .child(
                place(PAD, 48.0)
                    .w(z(total_left - PAD - 14.0))
                    .overflow_hidden()
                    .child(text(plain(&main.sub), Type::BODY, col(MID))),
            )
            .child(place(total_left, 52.0).child(text(total, Type::NOTE_TIGHT, col(MID))));
        if !main.button.hidden {
            let key = Key::new(&ElementId::from("standin-go"));
            let hover = kit.fade(key, if kit.hovered(key) { 1.0 } else { 0.0 });
            let press = press_share(&kit, key);
            let gold = mix(col(GOLD), col(GOLD_UP), hover);
            let label = main.button.label.clone();
            let left = (128.0 - kit.width(window, &label, Type::BUTTON)) / 2.0;
            let send = send.clone();
            let inert = main.button.inert;
            let button = div()
                .id("standin-go")
                .absolute()
                .left(z(404.0))
                .top(z(20.0))
                .w(z(128.0))
                .h(z(44.0))
                .child(painted(move |b: &mut Brush| b.pressed_box(9.0, gold, press)))
                .child(place(left, 11.0).child(text(label, Type::BUTTON, col(ON_GOLD))))
                .on_click(move |_, window, cx| {
                    if !inert {
                        send(Action::Flow(Act::Go), window, cx);
                    }
                })
                .touch(key, cx);
            head = head.child(button);
        }
        Drawn {
            height: 70.0,
            element: head.into_any_element(),
        }
    }
}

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
