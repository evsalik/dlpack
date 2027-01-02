//! The Graphics panel: the thin line with its parts, and the rows of the open one.

use dlpack_kit::gpui::{AnyElement, div, prelude::*};
use dlpack_kit::{Column, Dot, Place, Tab, Tabs, z};
use dlpack_model::Action;
use dlpack_model::view::{GraphicsPart, PartTab, PartsBar, RowView};
use dlpack_words::t;

use crate::mods::TABS_TOP;
use crate::row::Draw;
use crate::{PAD, ROW, Send};

/// The line above the rows, as wide as the window.
pub fn bar(view: &PartsBar, send: &Send) -> AnyElement {
    let parts: Vec<GraphicsPart> = view.tabs.iter().map(|tab| tab.part).collect();
    let tabs = Tabs::thin("settings-parts")
        .called(t("Part of Graphics"))
        .tabs(view.tabs.iter().map(tab))
        .open(view.tabs.iter().position(|tab| tab.open))
        .rule(-PAD, ROW + 2.0 * PAD)
        .on_pick({
            let send = send.clone();
            move |n: &usize, window, cx| send(Action::Part(parts[*n]), window, cx)
        });
    div()
        .relative()
        .size_full()
        .child(div().absolute().left(z(PAD)).child(tabs).at(TABS_TOP))
        .into_any_element()
}

fn tab(view: &PartTab) -> Tab {
    let dot = match (view.fresh, view.mine) {
        (true, _) => Dot::New,
        (false, true) => Dot::Ink,
        (false, false) => Dot::None,
    };
    let tab = Tab::new(view.label.clone()).dot(dot);
    if view.tip.is_empty() {
        tab
    } else {
        tab.tip(view.tip.join("\n"))
    }
}

impl Draw<'_> {
    /// The rows of the open part, and how far they stand beside their place while they come in.
    pub fn part(&mut self, view: &PartsBar, rows: &[RowView], at: crate::Arrive) -> (Column, f32) {
        let open = view.tabs.iter().position(|tab| tab.open).unwrap_or(0);
        let beside = self.come_from_side("settings-part-side", "settings-part", open);
        let mut column = Column::new();
        // the line with the parts was the first thing of the panel
        let shown = rows.iter().filter(|row| row.shown);
        for (nth, row) in (1..).zip(shown) {
            let (share, right, down) = at(nth);
            let whole = self.fade;
            self.fade.share *= share;
            let (height, element) = self.control(row);
            self.fade = whole;
            self.ended(height, row.lit);
            column = column.row(height, crate::row::beside(element, right, down, height));
            if let Some((height, element)) = self.picture(row) {
                column = column.row(height, element);
            }
        }
        (column, beside)
    }
}
