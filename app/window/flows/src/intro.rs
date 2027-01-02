//! The introduction of the first start: what the pack does, how to go on, and the switch "Start clean".

use std::rc::Rc;

use dlpack_kit::gpui::{
    App, Div, ElementId, IntoElement, RenderOnce, Role, SharedString, Stateful, Toggled, Window, div,
    prelude::*,
};
use dlpack_kit::{
    ARCHIVO_600, Column, FILL, Fade, INK, Key, Kit, MID, PANEL, Place, Reader, Switch, Touch, Type, WHITE,
    col, ring, row_light, row_light_strength, said, stop, tall, text, words, z,
};
use dlpack_model::Action;
use dlpack_model::flow::intro::{CleanView, IntroView};
use dlpack_model::flow::{Act, Link};
use dlpack_text::Arrival;

use crate::button::OnAction;
use crate::para::over;

/// Above the first block, beside all of them, and below the last one.
const TOP: f32 = 16.0;
const SIDE: f32 = 28.0;
const FOOT: f32 = 16.0;
const WIDTH: f32 = 504.0;
/// Under the title, between paragraphs, between two of the three lines, and under them.
const UNDER_TITLE: f32 = 6.0;
const APART: f32 = 14.0;
const BETWEEN: f32 = 6.0;
const UNDER_PARTS: f32 = 16.0;
/// Where the text of the three lines begins.
const LABEL: f32 = 78.0;
/// In the switch row: a line, then this much room, above the words and below them.
const RULE: f32 = 1.0;
const PAD: f32 = 12.0;
/// Between the words of the switch row and the switch.
const BEFORE_SWITCH: f32 = 24.0;

const TITLE: Type = Type {
    family: ARCHIVO_600,
    size: 18.0,
    line: 24.0,
    ..Type::BODY
};
const STRONG: Type = Type {
    family: ARCHIVO_600,
    ..Type::BODY
};
const SMALL: Type = Type::NOTE;

/// One paragraph, broken into its lines.
struct Lines {
    said: SharedString,
    lines: Rc<[SharedString]>,
    ty: Type,
    colour: u32,
}

impl Lines {
    fn new(kit: &Kit, window: &Window, said: &str, ty: Type, colour: u32, width: f32) -> Lines {
        Lines {
            said: said.to_string().into(),
            lines: kit.wrap(window, said, ty, width),
            ty,
            colour,
        }
    }

    fn height(&self) -> f32 {
        self.lines.len() as f32 * self.ty.line
    }

    /// The lines with the first one's top at `y`.
    fn draw(&self, place: Div, y: f32) -> Div {
        self.lines.iter().enumerate().fold(place, |place, (n, line)| {
            let one = div()
                .left(z(0.0))
                .child(text(line.clone(), self.ty, col(self.colour)));
            place.child(one.at(y + n as f32 * self.ty.line))
        })
    }

    /// As one sentence for a screen reader.
    fn read(&self, id: &'static str, y: f32) -> impl IntoElement + use<> {
        over((0.0, y), (WIDTH, self.height()), words(id, self.said.clone()))
    }
}

struct Layout {
    title: Lines,
    what: Lines,
    parts: Vec<(SharedString, SharedString)>,
    how: Option<Lines>,
    clean: Option<(CleanView, Lines)>,
    safe: Lines,
}

impl Layout {
    fn new(kit: &Kit, window: &Window, view: &IntroView) -> Layout {
        let lines = |said: &str, ty, colour, width| Lines::new(kit, window, said, ty, colour, width);
        Layout {
            title: lines(&view.title, TITLE, WHITE, WIDTH),
            what: lines(&view.what, Type::BODY, MID, WIDTH),
            parts: view
                .parts
                .iter()
                .map(|(a, b)| (a.clone().into(), b.clone().into()))
                .collect(),
            how: view.how.as_ref().map(|how| lines(how, Type::BODY, INK, WIDTH)),
            clean: view.clean.as_ref().map(|clean| {
                let width = WIDTH - Switch::WIDTH - BEFORE_SWITCH;
                (clean.clone(), lines(&clean.text, SMALL, MID, width))
            }),
            safe: lines(&view.safe, SMALL, MID, WIDTH),
        }
    }

    fn parts_height(&self) -> f32 {
        let rows = self.parts.len() as f32;
        rows * Type::BODY.line + (rows - 1.0).max(0.0) * BETWEEN
    }

    fn switch_height(text: &Lines) -> f32 {
        2.0 * (RULE + PAD) + STRONG.line + text.height()
    }

    fn height(&self) -> f32 {
        let how = self.how.as_ref().map_or(0.0, |how| how.height() + APART);
        let clean = self
            .clean
            .as_ref()
            .map_or(0.0, |(_, text)| Self::switch_height(text) + APART);
        let under_parts = if self.how.is_some() { UNDER_PARTS } else { APART };
        TOP + self.title.height()
            + UNDER_TITLE
            + self.what.height()
            + APART
            + self.parts_height()
            + under_parts
            + how
            + clean
            + self.safe.height()
            + FOOT
    }
}

/// The panel from its top edge to the window's foot, as wide as its parent and [`IntroPanel::height`] high.
#[derive(IntoElement)]
pub struct IntroPanel {
    view: Rc<IntroView>,
    arrival: Arrival,
    on: Option<OnAction>,
}

impl IntroPanel {
    pub fn new(view: Rc<IntroView>) -> Self {
        Self {
            view,
            arrival: Arrival::There,
            on: None,
        }
    }

    pub fn arrival(mut self, arrival: Arrival) -> Self {
        self.arrival = arrival;
        self
    }

    pub fn on(mut self, on: impl Fn(&Action, &mut Window, &mut App) + 'static) -> Self {
        self.on = Some(Rc::new(on));
        self
    }

    /// Its height in px of the design, for the height of the window.
    pub fn height(kit: &Kit, window: &Window, view: &IntroView) -> f32 {
        Layout::new(kit, window, view).height()
    }
}

/// The switch row: a line above and below, the name and what it does, and the switch. The whole row is the
/// button.
fn switch_row(
    clean: &CleanView,
    words_under: &Lines,
    on: Option<OnAction>,
    window: &mut Window,
    cx: &mut App,
) -> Stateful<Div> {
    let kit = Kit::of(cx);
    let id = ElementId::from("intro-clean");
    let key = Key::new(&id);
    let h = Layout::switch_height(words_under);
    let focus = stop(key, window, cx);
    let hovered = kit.hovered(key);
    let pressed = kit.pressed(key);
    let light = row_light_strength(&kit, key, hovered, pressed, Fade::none());
    let line = |y: f32| {
        div()
            .absolute()
            .left(z(0.0))
            .w(z(WIDTH))
            .h(z(RULE))
            .bg(col(FILL))
            .at(y)
    };
    let name = div()
        .absolute()
        .left(z(0.0))
        .child(text(clean.name.clone(), STRONG, col(INK)))
        .at(RULE + PAD);
    let switch = div()
        .absolute()
        .left(z(WIDTH - Switch::WIDTH))
        .child(Switch::new(key).on(clean.on).held(pressed))
        .at((h - Switch::HEIGHT) / 2.0);
    let mut row = div()
        .id(id)
        .role(Role::Switch)
        .aria_label(said([clean.name.as_str(), clean.text.as_str()]))
        .aria_toggled(Toggled::from(clean.on))
        .relative()
        .w(z(WIDTH))
        .h(z(h))
        .child(row_light(light, RULE + 2.0, h - 2.0 * (RULE + 2.0), WIDTH))
        .child(line(0.0))
        .child(line(h - RULE))
        .child(name)
        .child(
            words_under
                .draw(div().absolute().left(z(0.0)), 0.0)
                .at(RULE + PAD + STRONG.line),
        )
        .child(switch);
    if focus.ring {
        // inside the two lines
        row = row.child(
            div()
                .absolute()
                .left(z(0.0))
                .w(z(WIDTH))
                .h(tall(h - 2.0 * (RULE + 8.0)))
                .child(ring(6.0, 3.0))
                .at(RULE + 8.0),
        );
    }
    let flip = move |window: &mut Window, cx: &mut App| {
        if let Some(on) = &on {
            on(&Action::Flow(Act::Link(Link::Clean)), window, cx);
        }
    };
    let flip = Rc::new(flip);
    let by_reader = flip.clone();
    row.track_focus(&focus.handle)
        .reached(&focus.handle)
        .pressed_by_reader(move |window, cx| by_reader(window, cx))
        .cursor_pointer()
        .touch(key, cx)
        .on_click(move |_, window, cx| flip(window, cx))
}

impl RenderOnce for IntroPanel {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let kit = Kit::of(cx);
        let layout = Layout::new(&kit, window, &self.view);
        let mut rows = Column::new().space(TOP);
        let mut nth = 0;
        let arrival = self.arrival;
        // each block comes in as one thing, one after another
        let mut block = |rows: Column, height: f32, what: Div| {
            let (share, right, down) = arrival.at(nth);
            nth += 1;
            let what = what.left(z(SIDE + right)).opacity(share).at(down);
            rows.row(height, what)
        };
        let column = || div().relative().w(z(WIDTH));

        let title = &layout.title;
        let what = title.draw(column(), 0.0).child(over(
            (0.0, 0.0),
            (WIDTH, title.height()),
            words("intro-title", title.said.clone()).heading(),
        ));
        rows = block(rows, title.height(), what).space(UNDER_TITLE);

        let what = &layout.what;
        let drawn = what.draw(column(), 0.0).child(what.read("intro-what", 0.0));
        rows = block(rows, what.height(), drawn).space(APART);

        let mut parts = column();
        for (n, (name, said_of_it)) in layout.parts.iter().enumerate() {
            let y = n as f32 * (Type::BODY.line + BETWEEN);
            let label = div().left(z(0.0)).child(text(name.clone(), STRONG, col(WHITE)));
            let rest = div()
                .left(z(LABEL))
                .child(text(said_of_it.clone(), Type::BODY, col(INK)));
            let spoken = format!("{name}: {said_of_it}");
            parts = parts.child(label.at(y)).child(rest.at(y)).child(over(
                (0.0, y),
                (WIDTH, Type::BODY.line),
                words(("intro-part", n), spoken),
            ));
        }
        let under = if layout.how.is_some() { UNDER_PARTS } else { APART };
        rows = block(rows, layout.parts_height(), parts).space(under);

        if let Some(how) = &layout.how {
            let drawn = how.draw(column(), 0.0).child(how.read("intro-how", 0.0));
            rows = block(rows, how.height(), drawn).space(APART);
        }
        if let Some((clean, words_under)) = &layout.clean {
            let row = switch_row(clean, words_under, self.on.clone(), window, cx);
            rows = block(rows, Layout::switch_height(words_under), column().child(row)).space(APART);
        }
        let safe = &layout.safe;
        let drawn = safe.draw(column(), 0.0).child(safe.read("intro-safe", 0.0));
        rows = block(rows, safe.height(), drawn);

        div().flex_none().w_full().bg(col(PANEL)).child(rows.space(FOOT))
    }
}
