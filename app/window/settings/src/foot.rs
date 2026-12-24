//! The line at a panel's foot: what is pointed at, else what the marks mean.

use dlpack_kit::gpui::{App, Window};
use dlpack_kit::{FootLine, Kit, Mark};
use dlpack_model::view::{Foot, Mark as Shown};

use crate::ROW;

/// As high as the longest line it can say on this panel, so that the window keeps its height
/// while the pointer goes down the rows. `cut` is what it says about rows with a name that
/// was too long.
pub fn room(foot: &Foot, cut: &[String], window: &Window, cx: &App) -> f32 {
    let lines = foot.room.iter().chain(cut).map(String::as_str);
    FootLine::room(&Kit::of(cx), window, lines, ROW)
}

pub fn line(foot: &Foot, room: f32) -> FootLine {
    foot.legend.iter().fold(FootLine::new(room), |line, key| {
        let marks = key.marks.iter().map(|mark| match mark {
            Shown::Bar => Mark::Bar,
            Shown::Dot => Mark::Dot,
            Shown::Box => Mark::Box,
            Shown::Ball => Mark::Ball,
        });
        line.keys(marks, key.text.clone())
    })
}
