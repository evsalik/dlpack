//! A box to type a name into, in the letters of the name it stands in place of.

use std::rc::Rc;

use dlpack_words::t;
use gpui::accesskit::{Action, ActionData};
use gpui::{
    App, CursorStyle, ElementId, IntoElement, MouseButton, RenderOnce, Role, SharedString, Window, div,
    prelude::*,
};

use crate::number::{Left, SIDE, Say, Typing, ears_of, words_of};
use crate::reader::{Reader, by_reader};
use crate::root::{Touch, ring};
use crate::scale::z;
use crate::state::{Key, Kit};
use crate::text::Type;
use crate::theme::{Fade, INK, WELL, col};

/// The box, as high as a line of the name: the row does not change.
///
/// It takes the keyboard as it comes, with all of the name selected. `on_type` hears everything typed,
/// `on_done` the text when the box is left or Enter is pressed and it is another one, `on_left` that
/// it was left at all.
#[derive(IntoElement)]
pub struct NameBox {
    id: ElementId,
    text: SharedString,
    width: f32,
    hint: Option<SharedString>,
    fade: Fade,
    on_type: Option<Say>,
    on_done: Option<Say>,
    on_left: Option<Left>,
}

impl NameBox {
    pub fn new(id: impl Into<ElementId>, text: impl Into<SharedString>, width: f32) -> Self {
        Self {
            id: id.into(),
            text: text.into(),
            width,
            hint: None,
            fade: Fade::none(),
            on_type: None,
            on_done: None,
            on_left: None,
        }
    }
    /// What the foot line says while it is typed in.
    pub fn hint(mut self, hint: impl Into<SharedString>) -> Self {
        self.hint = Some(hint.into());
        self
    }
    pub fn fade(mut self, fade: Fade) -> Self {
        self.fade = fade;
        self
    }
    pub fn on_type(mut self, f: impl Fn(&str, &mut Window, &mut App) + 'static) -> Self {
        self.on_type = Some(Rc::new(f));
        self
    }
    pub fn on_done(mut self, f: impl Fn(&str, &mut Window, &mut App) + 'static) -> Self {
        self.on_done = Some(Rc::new(f));
        self
    }
    pub fn on_left(mut self, f: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_left = Some(Rc::new(f));
        self
    }
}

impl RenderOnce for NameBox {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let kit = Kit::of(cx);
        let key = Key::new(&self.id);
        let focus = kit.focus_handle(key, cx);
        let typing = window.use_keyed_state(self.id.clone(), cx, {
            let (focus, given) = (focus.clone(), self.text.clone());
            move |window, cx| {
                let mut typing = Typing::new(focus, given, window, cx);
                typing.ty = Type::NAME;
                typing.grab = true;
                typing.from_left = true;
                typing
            }
        });
        let grab = typing.update(cx, |s, _| {
            s.given = self.text;
            s.on_type = self.on_type;
            s.on_done = self.on_done;
            s.on_left = self.on_left;
            std::mem::take(&mut s.grab)
        });
        if grab {
            // once the box stands in a drawn picture: only then is it told of the focus
            let focus = focus.clone();
            window.defer(cx, move |window, cx| focus.focus(window, cx));
        }
        let focused = focus.is_focused(window);
        kit.stop_drawn(key, focused);
        if focused && let Some(hint) = &self.hint {
            kit.set_hint_now(key, hint, window);
        }
        let fade = self.fade;
        let told = typing.read(cx).tell();
        let mut field = div()
            .id(self.id)
            .role(Role::TextInput)
            .aria_label(t("Name of this mod"))
            .aria_value(told.text.clone())
            .reached(&focus)
            .on_a11y_action(Action::SetValue, {
                let typing = typing.clone();
                move |data, window, cx| {
                    if let Some(ActionData::Value(text)) = data {
                        let text = text.to_string();
                        by_reader(window, cx);
                        typing.update(cx, |s, cx| s.put(&text, window, cx));
                    }
                }
            })
            .a11y_synthetic_children(move |builder| told.write(builder))
            .relative()
            .flex_none()
            // the letters stay where the name's were
            .ml(z(-SIDE))
            .w(z(self.width + SIDE))
            .h(z(Type::NAME.line))
            .rounded(z(4.0))
            .bg(fade.solid(col(WELL)))
            .cursor(CursorStyle::IBeam)
            .track_focus(&focus)
            .on_key_down({
                let typing = typing.clone();
                move |ev, window, cx| {
                    if typing.update(cx, |s, cx| s.key(ev, window, cx)) {
                        cx.stop_propagation();
                    }
                }
            })
            // the row under it is not pressed with it
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(|_, _, cx| cx.stop_propagation())
            .child(ears_of(typing.clone(), focus))
            .child(words_of(typing, fade.ink(col(INK)), Type::NAME.line, Type::NAME));
        if focused {
            field = field.child(ring(4.0, 0.0));
        }
        field.touch(key, cx)
    }
}
