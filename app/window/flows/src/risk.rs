//! The lit row of the question before an install: a value that is highly not recommended.

use dlpack_kit::gpui::{App, IntoElement, Role, SharedString, Window, div, prelude::*};
use dlpack_kit::{INK, Key, Kit, LIGHT_PRESSED, Link, MID, Type, WARNING, col, row_light, spot, text, z};
use dlpack_model::flow::{Link as Act, RiskRow};
use dlpack_text::{kit_look, link_id};

use crate::button::OnAction;

const WIDTH: f32 = 504.0;
/// Above and below the words of a row, inside its light.
const PAD: f32 = 9.0;
/// Between two rows.
const APART: f32 = 6.0;
const LINE: Type = Type {
    line: 20.0,
    ..Type::NOTE
};
/// The name's line, the word's and each of the sentence's begin here.
const WORD_AT: f32 = PAD + 26.0;
const TEXT_AT: f32 = PAD + 46.0;
/// Between the name, the value and the figure.
const BETWEEN: f32 = 10.0;

fn lines(kit: &Kit, window: &Window, row: &RiskRow) -> std::rc::Rc<[SharedString]> {
    kit.wrap(window, &row.text, LINE, WIDTH)
}

/// The same whether the row is lit or not: nothing under it moves.
pub(crate) fn height(kit: &Kit, window: &Window, row: &RiskRow) -> f32 {
    TEXT_AT + LINE.line * lines(kit, window, row).len().max(1) as f32 + PAD + APART
}

/// What a screen reader reads for the row, as one text.
fn read(row: &RiskRow) -> String {
    let mut out = format!("{} {}", row.name, row.value);
    if !row.fps.is_empty() {
        out = format!("{out}, {}", row.fps);
    }
    out = format!("{out}. {}.", row.word);
    if !row.calm {
        out = format!("{out} {}", row.text);
    }
    out
}

pub(crate) fn row(
    window: &Window,
    cx: &App,
    row: &RiskRow,
    on: Option<OnAction>,
) -> impl IntoElement + use<> {
    let kit = Kit::of(cx);
    let high = height(&kit, window, row);
    let act = Act::Rec(row.n);
    let at = |x: f32, y: f32, words: &str, ty: Type, colour: u32| {
        spot(x, y, text(words.to_string(), ty, col(colour)))
    };
    let value_at = kit.width(window, &row.name, Type::NAME) + BETWEEN;
    let figure_at = value_at + kit.width(window, &row.value, Type::NAME) + BETWEEN;
    // the light goes and comes back with the recommended value
    let light = kit.fade(
        Key::new(&link_id(act)).part(1),
        if row.calm { 0.0 } else { LIGHT_PRESSED },
    );
    let mut words = div()
        .id(("risk-words", usize::from(row.n)))
        .role(Role::Label)
        .aria_label(read(row))
        .absolute()
        .left(z(0.0))
        .top(z(0.0))
        .w(z(WIDTH))
        .h(z(high - APART))
        .child(at(0.0, PAD, &row.name, Type::NAME, INK))
        .child(at(value_at, PAD, &row.value, Type::NAME, INK))
        .child(at(figure_at, PAD + 2.0, &row.fps, Type::SMALL, MID))
        .child(at(
            0.0,
            WORD_AT,
            &row.word,
            LINE,
            if row.calm { MID } else { WARNING },
        ));
    if !row.calm {
        for (n, line) in lines(&kit, window, row).iter().enumerate() {
            words = words.child(at(0.0, TEXT_AT + LINE.line * n as f32, line, LINE, INK));
        }
    }
    let mut out = div()
        .relative()
        .flex_none()
        .w(z(WIDTH))
        .h(z(high))
        .child(row_light(light, 0.0, high - APART, WIDTH))
        .child(words);
    if !row.plate.is_empty() {
        let look = kit_look(act.look());
        let wide = Link::look_width(&kit, window, &row.plate, Type::NOTE, 0.0, look);
        let mut plate = Link::new(link_id(act), row.plate.clone())
            .look(look)
            .ty(Type::NOTE)
            .called(format!("{}, {}", row.plate, row.name));
        if !row.calm {
            plate = plate.on_light();
        }
        if let Some(on) = on {
            plate = plate.on_click(move |_, window, cx| {
                on(
                    &dlpack_model::Action::Flow(dlpack_model::flow::Act::Link(act)),
                    window,
                    cx,
                )
            });
        }
        out = out.child(spot(WIDTH - wide, PAD, plate));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_row_is_read_as_one_text() {
        let row = RiskRow {
            name: "Draw distance".into(),
            value: "3500".into(),
            fps: "+6% FPS".into(),
            word: "Barely playable".into(),
            text: "Streets go missing.".into(),
            ..RiskRow::default()
        };
        assert_eq!(
            read(&row),
            "Draw distance 3500, +6% FPS. Barely playable. Streets go missing."
        );
    }
}
