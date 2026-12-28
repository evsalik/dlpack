//! The Mods panel: three kinds of mod, "What they do", and rows of which two can stand side by
//! side.

use std::borrow::Cow;
use std::rc::Rc;

use dlpack_kit::gpui::{AnyElement, SharedString, Window, div, prelude::*};
use dlpack_kit::motion::{ARRIVE_MS, ARRIVE_SLIDE, arrived};
use dlpack_kit::{Column, Dot, Key, Kit, Link, Look, Place, SwitchRow, Tab, Tabs, Type, coming, z};
use dlpack_model::view::{Control, GroupTab, GroupsBar, LinkView, RowView};
use dlpack_model::{Action, Group};
use dlpack_words::t;

use crate::row::{Draw, hint, id};
use crate::switch::laid;
use crate::{PAD, ROW, Send};

/// The bar with the kinds of mod is this high, from the panel's top edge to the first row.
pub const BAR: f32 = 52.0;
pub const TABS_TOP: f32 = 6.0;
const LINKS_TOP: f32 = 14.0;
/// Between "What they do" and the plate "All off" at the right.
const LINKS_GAP: f32 = 16.0;

/// Which kind of mod or part of Graphics was open in the last picture, and from which side the rows
/// of this one come: 1 from the right, -1 from the left.
struct Side {
    open: usize,
    from: f32,
}

/// The bar above the rows, as wide as the window.
pub fn bar(view: &GroupsBar, send: &Send, kit: &Kit, window: &Window) -> AnyElement {
    let open = view.tabs.iter().position(|tab| tab.open);
    let groups: Vec<Group> = view.tabs.iter().map(|tab| tab.group).collect();
    let tabs = Tabs::thin("settings-groups")
        .called(t("Kind of mod"))
        .tabs(view.tabs.iter().map(tab))
        .open(open)
        .rule(-PAD, ROW + 2.0 * PAD)
        .on_pick({
            let send = send.clone();
            move |n: &usize, window, cx| send(Action::Group(groups[*n]), window, cx)
        });
    let link = |name: &'static str, view: &LinkView, action: Action| {
        let send = send.clone();
        let link = Link::new(name, view.label.clone())
            .on_click(move |_, window, cx| send(action.clone(), window, cx));
        match hint(&view.hint) {
            Some(hint) => link.hint(hint),
            None => link,
        }
    };
    let what = link("settings-what", &view.what, Action::What)
        .look(Look::Unfolds)
        .lit(view.telling)
        .opens(Some(view.telling));
    // "All off" and "All on" are one plate's width, and "What they do" does not move with them
    let all_words = [t("All off"), t("All on"), &view.all.label]
        .map(|words| kit.width(window, words, Type::SMALL))
        .into_iter()
        .fold(0.0, f32::max);
    let all = link("settings-all", &view.all, Action::GroupAll)
        .look(Look::Does(None))
        .min_width(all_words)
        .middle();
    let all_room = all_words + Look::Does(None).extra();
    let right = PAD + ROW;
    let place = |right_edge: f32, link: Link| {
        let from_right = 2.0 * PAD + ROW - right_edge;
        div().right(z(from_right)).child(link).at(LINKS_TOP)
    };
    div()
        .relative()
        .size_full()
        .child(div().absolute().left(z(PAD)).child(tabs).at(TABS_TOP))
        .child(place(right - all_room - LINKS_GAP, what))
        .child(place(right, all))
        .into_any_element()
}

fn tab(view: &GroupTab) -> Tab {
    let tab = Tab::new(view.label.clone()).dot(if view.fresh { Dot::Gold } else { Dot::None });
    if view.tip.is_empty() {
        tab
    } else {
        tab.tip(view.tip.join("\n"))
    }
}

/// One line of the list: a row, or two half ones beside one another.
struct Line<'a> {
    rows: Vec<(Cow<'a, RowView>, Rc<[SharedString]>)>,
}

impl Line<'_> {
    /// How much taller it is with the explanations open.
    fn room(&self) -> f32 {
        let lines = self.rows.iter().map(|(_, said)| said.len()).max();
        SwitchRow::room(lines.unwrap_or(0))
    }
}

impl Draw<'_> {
    /// The rows of the open kind, and how far they stand beside their place while they come in.
    pub fn mods(&mut self, view: &GroupsBar, rows: &[RowView], at: crate::Arrive) -> (Column, f32) {
        let open = view.tabs.iter().position(|tab| tab.open).unwrap_or(0);
        let beside = self.come_from_side("settings-side", "settings-group", open);

        let lines = self.lines(rows);
        // every kind has explanations of its own that open: another one is there at once
        let told = Key::from("settings-told").part(open as u64);
        let unroll = self.kit.unroll(told, view.telling, lines.len());
        let mut column = Column::new();
        // the line with the kinds was the first thing of the panel
        let mut nth = 1;
        for (n, line) in lines.into_iter().enumerate() {
            // a line of two half rows has a picture for each of them
            let on_line = line.rows.iter().map(|(row, _)| row.clone());
            let on_line: Vec<Cow<RowView>> = on_line.collect();
            let (share, right, down) = at(nth);
            nth += line.rows.len();
            let whole = self.fade;
            self.fade.share *= share;
            let (height, element) = self.line(line, unroll.p(n) as f32);
            self.fade = whole;
            self.ended(height);
            column = column.row(height, crate::row::beside(element, right, down, height));
            for row in on_line {
                let Some((height, element)) = self.picture(&row) else {
                    continue;
                };
                column = column.row(height, element);
            }
        }
        (column, beside)
    }

    /// The rows of another tab of the thin line come in from its side. Fades them in as far as they have
    /// come and says how far beside their place they stand.
    pub fn come_from_side(&mut self, side: &'static str, change: &'static str, open: usize) -> f32 {
        let state = self
            .window
            .use_keyed_state(side, self.cx, |_, _| Side { open, from: 1.0 });
        let from = state.update(self.cx, |side, _| {
            if side.open != open {
                side.from = if open > side.open { 1.0 } else { -1.0 };
                side.open = open;
            }
            side.from
        });
        let come = self
            .kit
            .since_change(Key::from(change), open as u64)
            .map_or(1.0, |ms| arrived(ms, 0.0, ARRIVE_MS)) as f32;
        self.fade.share *= come;
        from * (1.0 - come) * ARRIVE_SLIDE as f32
    }

    fn lines<'v>(&mut self, rows: &'v [RowView]) -> Vec<Line<'v>> {
        let mut lines: Vec<Line> = Vec::new();
        for row in rows.iter().filter(|row| row.shown) {
            let ring = coming(Key::new(&id(&row.key)), row.coming, true, self.fade, self.cx);
            let row = laid(row, ring.map(|(_, wide)| wide), &self.measure());
            let width = match (&row.control, row.half) {
                (Control::Switch(_), true) => SwitchRow::text_width(SwitchRow::HALF_WIDTH),
                (Control::Switch(_), false) => SwitchRow::text_width(SwitchRow::FULL_WIDTH),
                _ => ROW,
            };
            let said = match &row.what {
                Some(what) => self.kit.wrap(self.window, &what.text, Type::NOTE, width),
                None => Rc::from([]),
            };
            match lines.last_mut() {
                Some(line) if row.half && line.rows.len() == 1 && line.rows[0].0.half => {
                    line.rows.push((row, said));
                }
                _ => lines.push(Line {
                    rows: vec![(row, said)],
                }),
            }
        }
        lines
    }

    /// One line with its explanations opened by `p`, 0 to 1.
    fn line(&mut self, line: Line, p: f32) -> (f32, AnyElement) {
        let more = line.room() * p;
        if !line.rows[0].0.half {
            let (row, said) = &line.rows[0];
            return match &row.control {
                Control::Switch(view) => {
                    let switch = self.switch_row(row, view).explanation(said.clone(), p);
                    (SwitchRow::FULL_HEIGHT + more, switch.into_any_element())
                }
                // one with a drawer is drawn as anywhere else
                Control::Choice(view) if view.tune.is_none() => {
                    let choice = self.choice_row(row, view).explanation(said.clone(), p);
                    (choice.tall() + more, choice.into_any_element())
                }
                _ => self.control(row),
            };
        }
        let height = SwitchRow::HALF_HEIGHT + more;
        let mut pair = div().relative().size_full();
        for (n, (row, said)) in line.rows.iter().enumerate() {
            let Control::Switch(view) = &row.control else {
                continue;
            };
            let left = n as f32 * (SwitchRow::HALF_WIDTH + SwitchRow::HALF_GAP);
            let switch = self
                .switch_row(row, view)
                .half()
                .height(height)
                .explanation(said.clone(), p);
            pair = pair.child(div().absolute().left(z(left)).top(z(0.0)).child(switch));
        }
        (height, pair.into_any_element())
    }
}
