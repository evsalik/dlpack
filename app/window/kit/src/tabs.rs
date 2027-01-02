//! Tabs with a line that slides under the open one: thick for the main tabs, thin for the
//! groups of mods. A tab can carry a dot.

use std::rc::Rc;

use gpui::{
    App, ClickEvent, ElementId, IntoElement, MouseButton, RenderOnce, Role, SharedString, Window, deferred,
    div, prelude::*,
};

use crate::areas::shared;
use crate::motion::{Bez, DOT_MS, DOT_SMALL};
use crate::paint::painted;
use crate::reader::Reader;
use crate::root::{Touch, ring, stop};
use crate::scale::{Place, dots, z};
use crate::state::{Key, Kit};
use crate::text::{Type, text};
use crate::theme::{ACCENT_INK, FILL, INK, MID, col, mix};

const LINE: u64 = 0x7a01;
const OPEN: u64 = 0x7a02;
const DOT: u64 = 0x7a03;
/// How far beside its name a tab answers, where no other tab is nearer.
const BESIDE: f32 = 16.0;

/// The dot behind a tab's name.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Dot {
    #[default]
    None,
    /// Something in there differs from what is recommended.
    Ink,
    /// Something in there is new: in the accent, which wins over ink.
    New,
}

/// One tab: its name, its dot, and what a tooltip says about it.
#[derive(Clone, Debug, PartialEq)]
pub struct Tab {
    pub name: SharedString,
    pub dot: Dot,
    pub tip: Option<SharedString>,
}

impl Tab {
    pub fn new(name: impl Into<SharedString>) -> Self {
        Self {
            name: name.into(),
            dot: Dot::None,
            tip: None,
        }
    }
    pub fn dot(mut self, dot: Dot) -> Self {
        self.dot = dot;
        self
    }
    /// Shown when the pointer rests on the tab: what its dot stands for.
    pub fn tip(mut self, tip: impl Into<SharedString>) -> Self {
        self.tip = Some(tip.into());
        self
    }
}

impl<T: Into<SharedString>> From<T> for Tab {
    fn from(name: T) -> Self {
        Tab::new(name)
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Thick,
    Thin,
}

type Pick = Rc<dyn Fn(&usize, &mut Window, &mut App)>;

/// A row of tabs with its sliding line.
///
/// Thick: the main tabs. 48 high, names in the heavier face 26 apart, a 2 px line at the foot. Each is a
/// button that opens and shuts its panel, and a stop for the Tab key. Two of them share the room between them.
/// Thin: the groups under them. 38 high, plain names 22 apart, a 1 px line. One of them is always open: they
/// are one stop, and the arrow keys go round them.
#[derive(IntoElement)]
pub struct Tabs {
    id: ElementId,
    kind: Kind,
    called: SharedString,
    tabs: Vec<Tab>,
    open: Option<usize>,
    spread: Option<f32>,
    within: Option<f32>,
    rule: Option<(f32, f32)>,
    on_pick: Option<Pick>,
}

impl Tabs {
    pub const THICK_HEIGHT: f32 = 48.0;
    pub const THIN_HEIGHT: f32 = 38.0;

    /// The main tabs.
    pub fn thick(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            kind: Kind::Thick,
            called: SharedString::default(),
            tabs: Vec::new(),
            open: None,
            spread: None,
            within: None,
            rule: None,
            on_pick: None,
        }
    }
    /// The tabs under the main tabs.
    pub fn thin(id: impl Into<ElementId>) -> Self {
        Self {
            kind: Kind::Thin,
            ..Self::thick(id)
        }
    }
    /// The key of the `nth` tab of the tab line with this id, for [`Kit::focus_handle`]: the window puts the
    /// keyboard back on a tab when its panel is shut by Escape.
    pub fn key(id: impl Into<ElementId>, nth: usize) -> Key {
        Self::nth(Key::new(&id.into()), nth)
    }

    fn nth(line: Key, nth: usize) -> Key {
        line.part(nth as u64 + 16)
    }

    /// What a screen reader calls all of them together: "Settings".
    pub fn called(mut self, name: impl Into<SharedString>) -> Self {
        self.called = name.into();
        self
    }
    pub fn tab(mut self, tab: impl Into<Tab>) -> Self {
        self.tabs.push(tab.into());
        self
    }
    pub fn tabs(mut self, tabs: impl IntoIterator<Item = impl Into<Tab>>) -> Self {
        self.tabs.extend(tabs.into_iter().map(Into::into));
        self
    }
    /// Which tab is open, from 0. None: no line, as when no panel is open.
    pub fn open(mut self, open: Option<usize>) -> Self {
        self.open = open;
        self
    }
    /// The last tab stands at the right end of this width, apart from the others ("Full list").
    pub fn spread(mut self, width: f32) -> Self {
        self.spread = Some(width);
        self
    }
    /// Something else that is pressed stands behind them: where the names would go beyond this width, they stand a
    /// little closer together.
    pub fn within(mut self, width: f32) -> Self {
        self.within = Some(width);
        self
    }
    /// A grey line under all tabs, from `left` (px from the first tab's left, may be negative)
    /// and `width` long: the thin tabs' line from edge to edge of the window.
    pub fn rule(mut self, left: f32, width: f32) -> Self {
        self.rule = Some((left, width));
        self
    }
    /// Called with the number of the tab when the mouse button goes down on it. Also for the open one: the main
    /// tabs shut their panel on a second press, but not on the second one of a double click.
    pub fn on_pick(mut self, f: impl Fn(&usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_pick = Some(Rc::new(f));
        self
    }
}

/// How far apart tabs of these widths stand in a line `wide` px wide: `gap`, or a little less where they would not
/// all fit.
pub fn gap_in(wide: f32, widths: &[f32], gap: f32) -> f32 {
    let between = widths.len().saturating_sub(1).max(1) as f32;
    let free = (wide - widths.iter().sum::<f32>()) / between;
    gap.min(free.max(0.0))
}

impl RenderOnce for Tabs {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let kit = Kit::of(cx);
        let key = Key::new(&self.id);
        let thick = self.kind == Kind::Thick;
        let (ty, gap, height, line_h, text_top, dot_top) = if thick {
            (Type::NAME, 26.0, Self::THICK_HEIGHT, 2.0, 13.0, 15.0)
        } else {
            (Type::BODY, 22.0, Self::THIN_HEIGHT, 1.0, 8.0, 9.0)
        };
        let widths: Vec<f32> = self.tabs.iter().map(|t| kit.width(window, &t.name, ty)).collect();
        let wide = self.spread.or(self.within);
        let gap = wide.map_or(gap, |wide| gap_in(wide, &widths, gap));
        let mut lefts = Vec::with_capacity(widths.len());
        let mut x = 0.0;
        for w in &widths {
            lefts.push(x);
            x += w + gap;
        }
        let mut total = (x - gap).max(0.0);
        if let (Some(spread), Some(last)) = (self.spread, lefts.last_mut()) {
            *last = (spread - widths[widths.len() - 1]).max(*last);
            total = spread.max(total);
        }
        let parts: Vec<(f32, f32)> = lefts.iter().copied().zip(widths.iter().copied()).collect();
        let areas = shared(&parts, BESIDE);

        // the line: on whole px under the open tab; without an open tab it is not there
        let open = self.open.filter(|o| *o < widths.len());
        let line = open.map(|o| {
            let l = lefts[o].round();
            kit.strip(key.part(LINE), l, l + widths[o].round())
        });
        let rule = self.rule;
        let lines = painted(move |b| {
            if let Some((left, width)) = rule {
                b.boxed(left, height - 1.0, left + width, height, 0.0, col(FILL));
            }
            match line {
                // the main tabs' line is not on whole pixels: at 187.5 % its top row is faint
                Some((l, r)) if thick => b.rounded(l, height - line_h, r, height, 0.0, col(INK)),
                Some((l, r)) => b.level_line(l, r, height - line_h, height, col(INK)),
                None => {}
            }
        });

        let n = widths.len();
        let mut row = div()
            .id(self.id)
            .role(if thick { Role::Navigation } else { Role::TabList })
            .aria_label(self.called)
            .relative()
            .flex_none()
            .w(z(total))
            .h(z(height))
            .child(lines);
        for (i, tab) in self.tabs.iter().enumerate() {
            let k = Self::nth(key, i);
            let is_open = open == Some(i);
            let lit = kit.light(k, kit.hovered(k));
            let on = kit.fade(k.part(OPEN), if is_open { 1.0 } else { 0.0 });
            let colour = mix(col(MID), col(INK), lit.max(on));
            let focus = stop(k, window, cx);
            // of the thin ones Tab only comes to the open one
            let walked_to = !kit.is_still() && (thick || open.map_or(i == 0, |open| open == i));
            let (from, to) = areas[i];
            let mut one = div()
                .id(("tab", i))
                .role(if thick { Role::Button } else { Role::Tab })
                .aria_label(tab.name.clone())
                .absolute()
                .left(dots(from))
                .top(z(0.0))
                .w(dots(to - from))
                .h(z(height))
                .track_focus(&focus.handle.clone().tab_stop(walked_to));
            let mut drawn = div()
                .absolute()
                .left(z(lefts[i]))
                .top(z(0.0))
                .w(z(widths[i]))
                .h(z(height))
                .child(
                    text(tab.name.clone(), ty, colour)
                        .absolute()
                        .left(z(0.0))
                        .at(text_top),
                );

            // the dot grows a little while it fades in; one in the accent over an ink one changes colour
            let there = kit.tween(
                k.part(DOT),
                if tab.dot == Dot::None { 0.0 } else { 1.0 },
                DOT_MS,
                Bez::EASE,
                kit.keys(),
            );
            let accent = kit.fade_keys(k.part(DOT).part(1), if tab.dot == Dot::Ink { 0.0 } else { 1.0 });
            if there > 0.001 {
                let size = 5.0 * (DOT_SMALL as f32 + (1.0 - DOT_SMALL as f32) * there);
                let mut colour = mix(col(INK), col(ACCENT_INK), accent);
                colour.a = there;
                let (cx0, cy0) = (widths[i] + 4.0 + 2.5, dot_top + 2.5);
                drawn = drawn.child(painted(move |b| {
                    b.rounded(
                        cx0 - size / 2.0,
                        cy0 - size / 2.0,
                        cx0 + size / 2.0,
                        cy0 + size / 2.0,
                        size / 2.0,
                        colour,
                    );
                }));
            }
            if focus.ring {
                // a group's ring stands closer, so that it stays clear of the line above it
                let around = ring(6.0, if thick { 3.0 } else { 1.0 });
                drawn = if thick {
                    // a main tab's ring reaches into the panel under the tabs, which is painted after
                    // them: the ring is painted last, and the Tab key goes on in the same order
                    drawn.child(deferred(around))
                } else {
                    drawn.child(around)
                };
            }
            if let Some(tip) = &tab.tip {
                one = one
                    .tooltip(crate::tip::tip(tip.clone()))
                    .aria_description(tip.replace('\n', ", "));
            }
            let by_reader = self.on_pick.clone();
            let press = move |window: &mut Window, cx: &mut App| {
                if let Some(f) = &by_reader {
                    f(&i, window, cx);
                }
            };
            one = one.reached(&focus.handle);
            // a main tab is a button that opens its panel, a kind of mod is one of a few
            one = if thick {
                one.opened_by_reader(Some(is_open), press)
            } else {
                one.aria_selected(is_open)
                    .aria_position_in_set(i + 1)
                    .pressed_by_reader(press)
            };
            // a tab only shows something else, so it answers when the mouse button goes down. Who double clicks by
            // habit has opened it with the first press
            let (on_press, on_key) = (self.on_pick.clone(), self.on_pick.clone());
            one = one
                .cursor_pointer()
                .touch(k, cx)
                .on_mouse_down(MouseButton::Left, move |ev, window, cx| {
                    if ev.click_count != 2
                        && let Some(f) = &on_press
                    {
                        f(&i, window, cx);
                    }
                })
                .on_click(move |ev, window, cx| {
                    if matches!(ev, ClickEvent::Keyboard(_))
                        && let Some(f) = &on_key
                    {
                        f(&i, window, cx);
                    }
                });
            if !thick {
                let on_pick = self.on_pick.clone();
                one = one.on_key_down(move |ev, window, cx| {
                    let to = match ev.keystroke.key.as_str() {
                        "left" | "up" => (i + n - 1) % n,
                        "right" | "down" => (i + 1) % n,
                        "home" => 0,
                        "end" => n - 1,
                        _ => return,
                    };
                    cx.stop_propagation();
                    let to_tab = Kit::of(cx).focus_handle(Self::nth(key, to), cx);
                    to_tab.focus(window, cx);
                    if Some(to) != open
                        && let Some(f) = &on_pick
                    {
                        f(&to, window, cx);
                    }
                });
            }
            row = row.child(drawn).child(one);
        }
        row
    }
}
