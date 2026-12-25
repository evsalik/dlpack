//! A line of short facts side by side at the foot of a panel, and the last one with its links.

use dlpack_kit::gpui::{App, IntoElement, RenderOnce, Window, div, prelude::*};
use dlpack_kit::{INK, Kit, MID, Type, col, z};
use dlpack_model::flow::Piece;

use crate::button::OnAction;
use crate::para::Para;

const WIDTH: f32 = 504.0;
const LINE: Type = Type {
    line: 20.0,
    ..Type::NOTE
};
/// Above the facts, and above the line of plates under them: a plate hangs over its line.
const BEFORE: f32 = 16.0;
const BEFORE_END: f32 = 10.0;
/// Between two facts, between two plates of the last line, and between two lines of them.
const APART: f32 = 22.0;
const PLATES_APART: f32 = 8.0;
const UNDER: f32 = 4.0;

/// Where things of these widths and heights stand: as many side by side as fit, `apart` px between them.
fn placed(sizes: &[(f32, f32)], apart: f32) -> (Vec<(f32, f32)>, f32) {
    let mut out: Vec<(f32, f32)> = Vec::new();
    let mut y = 0.0;
    let mut i = 0;
    while i < sizes.len() {
        let mut end = i + 1;
        let mut wide = sizes[i].0;
        while end < sizes.len() && wide + apart + sizes[end].0 <= WIDTH {
            wide += apart + sizes[end].0;
            end += 1;
        }
        if i > 0 {
            y += UNDER;
        }
        let mut x = 0.0;
        let mut high: f32 = 0.0;
        for (w, h) in &sizes[i..end] {
            out.push((x, y));
            x += w + apart;
            high = high.max(*h);
        }
        y += high;
        i = end;
    }
    (out, y)
}

struct Layout {
    parts: Vec<((f32, f32), Para)>,
    height: f32,
}

impl Layout {
    fn of(kit: &Kit, window: &Window, parts: &[Vec<Piece>], end: bool) -> Layout {
        let set = |p: &Vec<Piece>| Para::new(kit, window, p, LINE, WIDTH);
        let paras: Vec<Para> = parts.iter().map(set).collect();
        let sizes: Vec<_> = paras.iter().map(|p| (p.width(), p.height())).collect();
        let (at, height) = placed(&sizes, if end { PLATES_APART } else { APART });
        let before = if end { BEFORE_END } else { BEFORE };
        Layout {
            parts: at.into_iter().map(|(x, y)| (x, before + y)).zip(paras).collect(),
            height: before + height,
        }
    }
}

/// The facts, 504 px wide.
#[derive(IntoElement)]
pub(crate) struct Facts {
    parts: Vec<Vec<Piece>>,
    end: bool,
    on: Option<OnAction>,
}

impl Facts {
    /// `end`: the last line of a panel, its plates side by side.
    pub fn new(parts: &[Vec<Piece>], end: bool) -> Self {
        Self {
            parts: parts.to_vec(),
            end,
            on: None,
        }
    }

    pub fn on(mut self, on: OnAction) -> Self {
        self.on = Some(on);
        self
    }

    pub fn height(kit: &Kit, window: &Window, parts: &[Vec<Piece>], end: bool) -> f32 {
        Layout::of(kit, window, parts, end).height
    }
}

impl RenderOnce for Facts {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let kit = Kit::of(cx);
        let at = Layout::of(&kit, window, &self.parts, self.end);
        let on = self.on.as_ref();
        let parts = at.parts.iter();
        let parts = parts.enumerate().flat_map(|(n, ((x, y), para))| {
            para.read(n, *x, *y)
                .chain(para.draw(*x, *y, col(MID), col(INK), on))
        });
        div()
            .relative()
            .flex_none()
            .w(z(WIDTH))
            .h(z(at.height))
            .children(parts.collect::<Vec<_>>())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn facts_stand_side_by_side() {
        let (at, height) = placed(&[(100.0, 20.0), (80.0, 20.0)], 22.0);
        assert_eq!(at, [(0.0, 0.0), (122.0, 0.0)]);
        assert_eq!(height, 20.0);
        // what does not fit begins a line
        let (at, height) = placed(&[(400.0, 40.0), (90.0, 20.0)], 22.0);
        assert_eq!(at, [(0.0, 0.0), (0.0, 44.0)]);
        assert_eq!(height, 64.0);
        // the plates of the last line stand at the left, 8 apart
        let (at, _) = placed(&[(140.0, 20.0), (130.0, 20.0), (120.0, 20.0)], 8.0);
        assert_eq!(at, [(0.0, 0.0), (148.0, 0.0), (286.0, 0.0)]);
    }
}
