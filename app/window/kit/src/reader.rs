//! What a screen reader is told: the words of the window, and what it can do to its parts.
//!
//! GPUI hands Windows' Narrator (and NVDA) every element that has a role and an id. The parts of the kit
//! give theirs by themselves; a screen adds [`words`] for the texts it draws, because a line on the screen
//! is only a picture of letters to GPUI.

use gpui::accesskit::{Action, ActionData, Live, Node};
use gpui::{
    AccessibleAction, App, Bounds, Element, ElementId, FocusHandle, GlobalElementId, InspectorElementId,
    LayoutId, Pixels, Position, Role, SharedString, Style, Window, relative,
};
use gpui::{Div, Stateful, prelude::*, px};

use crate::state::Kit;

/// Words as a screen reader reads them, for the box they are put in: [`words`].
pub struct Words {
    id: ElementId,
    words: SharedString,
    heading: bool,
    told: bool,
}

/// Says `words` to a screen reader for the box this is a child of, which must be positioned (`relative` or
/// `absolute`). Draws nothing and leaves the pointer alone. One for a whole sentence, not one for each line it
/// is drawn in. Without words it is not there.
pub fn words(id: impl Into<ElementId>, words: impl Into<SharedString>) -> Words {
    Words {
        id: id.into(),
        words: words.into(),
        heading: false,
        told: false,
    }
}

impl Words {
    /// They are a heading.
    pub fn heading(mut self) -> Self {
        self.heading = true;
        self
    }
    /// They are read out by themselves when they come or change, once the reader is done with what it says.
    pub fn told(mut self) -> Self {
        self.told = true;
        self
    }
}

impl Element for Words {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        Some(self.id.clone())
    }
    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }
    fn a11y_role(&self) -> Option<Role> {
        match (self.words.is_empty(), self.heading) {
            (true, _) => None,
            (_, true) => Some(Role::Heading),
            _ => Some(Role::Label),
        }
    }
    fn write_a11y_info(&self, node: &mut Node) {
        if self.heading {
            node.set_label(self.words.to_string());
            node.set_level(1);
        } else {
            node.set_value(self.words.to_string());
        }
        if self.told {
            node.set_live(Live::Polite);
        }
    }
    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        let mut style = Style {
            position: Position::Absolute,
            ..Style::default()
        };
        (style.inset.left, style.inset.top) = (px(0.0).into(), px(0.0).into());
        (style.size.width, style.size.height) = (relative(1.0).into(), relative(1.0).into());
        (window.request_layout(style, [], cx), ())
    }
    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        (): &mut (),
        _: &mut Window,
        _: &mut App,
    ) {
    }
    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        (): &mut (),
        (): &mut (),
        _: &mut Window,
        _: &mut App,
    ) {
    }
}

/// Several things a screen reader says as one, with a pause between them.
pub fn said<'a>(parts: impl IntoIterator<Item = &'a str>) -> SharedString {
    let parts: Vec<&str> = parts.into_iter().filter(|part| !part.is_empty()).collect();
    parts.join(", ").into()
}

/// What a screen reader does to a part. Without these GPUI clicks into the middle of the part's box, which may
/// be out of sight or under something else.
///
/// All of it counts as done by a key: changes happen at once.
pub trait Reader: Sized {
    /// The reader can put the keyboard on it, and the focus ring shows where it is.
    fn reached(self, handle: &FocusHandle) -> Self;

    /// The reader can press it.
    fn pressed_by_reader(self, f: impl Fn(&mut Window, &mut App) + 'static) -> Self;

    /// The reader can press it, and it opens and shuts something. `open` as it is now; `None` for a part that
    /// is only pressed.
    fn opened_by_reader(self, open: Option<bool>, f: impl Fn(&mut Window, &mut App) + 'static) -> Self;

    /// The reader can move its value: by a step up or down (1 and -1), or to a value.
    fn moved_by_reader(self, f: impl Fn(Move, &mut Window, &mut App) + 'static) -> Self;
}

/// How a screen reader moves a value.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Move {
    By(isize),
    To(f64),
}

impl Reader for Stateful<Div> {
    fn reached(self, handle: &FocusHandle) -> Self {
        let handle = handle.clone();
        self.on_a11y_action(AccessibleAction::Focus, move |_, window, cx| {
            let kit = Kit::of(cx);
            kit.key_down("tab");
            kit.clear_hint();
            handle.focus(window, cx);
            window.refresh();
        })
    }

    fn pressed_by_reader(self, f: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.opened_by_reader(None, f)
    }

    fn opened_by_reader(self, open: Option<bool>, f: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        let f = std::rc::Rc::new(f);
        let press = || {
            let f = f.clone();
            move |_: Option<&ActionData>, window: &mut Window, cx: &mut App| {
                by_reader(window, cx);
                f(window, cx);
            }
        };
        let part = self.on_a11y_action(Action::Click, press());
        match open {
            None => part,
            Some(true) => part.aria_expanded(true).on_a11y_action(Action::Collapse, press()),
            Some(false) => part.aria_expanded(false).on_a11y_action(Action::Expand, press()),
        }
    }

    fn moved_by_reader(self, f: impl Fn(Move, &mut Window, &mut App) + 'static) -> Self {
        let f = std::rc::Rc::new(f);
        let step = |by: isize| {
            let f = f.clone();
            move |_: Option<&ActionData>, window: &mut Window, cx: &mut App| {
                by_reader(window, cx);
                f(Move::By(by), window, cx);
            }
        };
        let (up, down) = (step(1), step(-1));
        self.on_a11y_action(Action::Increment, up)
            .on_a11y_action(Action::Decrement, down)
            .on_a11y_action(Action::SetValue, move |data, window, cx| {
                if let Some(ActionData::NumericValue(to)) = data {
                    by_reader(window, cx);
                    f(Move::To(*to), window, cx);
                }
            })
    }
}

/// The player did something through a screen reader: as good as a key.
pub(crate) fn by_reader(window: &mut Window, cx: &App) {
    Kit::of(cx).key_down("enter");
    window.refresh();
}
