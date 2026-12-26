//! What is still to be seen and no longer there: a panel on its way out.

use std::panic::Location;

use gpui::accesskit::{Node, Role};

use crate::Kit;
use gpui::{
    AnyElement, App, Bounds, Element, ElementId, GlobalElementId, InspectorElementId, IntoElement, LayoutId,
    Pixels, Window,
};

/// `child` as it is, which a screen reader is not told of and Tab does not come to. The pointer is not its
/// business: put an element over it.
pub struct Unheard {
    id: ElementId,
    child: AnyElement,
}

impl Unheard {
    pub fn new(id: impl Into<ElementId>, child: impl IntoElement) -> Self {
        Unheard {
            id: id.into(),
            child: child.into_any_element(),
        }
    }
}

fn still<R>(cx: &mut App, draw: impl FnOnce(&mut App) -> R) -> R {
    let kit = Kit::of(cx);
    kit.still(true);
    let drawn = draw(cx);
    kit.still(false);
    drawn
}

impl Element for Unheard {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        Some(self.id.clone())
    }

    fn source_location(&self) -> Option<&'static Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        // the parts of the kit are built from here on: under this they take no Tab stop
        (still(cx, |cx| self.child.request_layout(window, cx)), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        still(cx, |cx| {
            self.child.prepaint(window, cx);
        });
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        still(cx, |cx| self.child.paint(window, cx));
    }

    fn a11y_role(&self) -> Option<Role> {
        Some(Role::GenericContainer)
    }

    fn write_a11y_info(&self, node: &mut Node) {
        node.set_hidden();
    }
}
