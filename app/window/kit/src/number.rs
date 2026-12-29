//! A box one types a number into, and two of them as one field.

use std::ops::Range;
use std::rc::Rc;
use std::time::Duration;

use gpui::accesskit::{Action, ActionData, Node, NodeId, TextDirection, TextPosition, TextSelection};
use gpui::{
    A11ySubtreeBuilder, App, Bounds, ClipboardItem, ClipboardKind, ContentMask, Context, CursorStyle,
    DispatchPhase, ElementId, ElementInputHandler, Entity, EntityInputHandler, FocusHandle, IntoElement,
    KeyDownEvent, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels, Point, RenderOnce, Rgba,
    Role, ShapedLine, SharedString, Subscription, Task, TextAlign, TextRun, UTF16Selection, UnderlineStyle,
    Window, canvas, div, fill, font, point, prelude::*, px, size,
};

use crate::edit::{Edit, scrolled};
use crate::reader::{Reader, by_reader};
use crate::root::{Touch, ring};
use crate::scale::{Place, tall, z, zoom};
use crate::state::{Key, Kit};
use crate::text::{Type, text};
use crate::theme::{Fade, INK, MID, WELL, col, thinned};

const TYPE: Type = Type::BODY;
const RADIUS: f32 = 8.0;
/// What the page kept free at both sides of the text.
pub(crate) const SIDE: f32 = 2.0;
/// The caret is this long in its line of 22, as tall as the letters' own line.
const CARET: f32 = 17.0;
/// It shows and hides in turn, as long each as Windows does it.
const BLINK: Duration = Duration::from_millis(530);
/// The light on what is selected.
const SELECTED: f32 = 0.28;

pub(crate) type Say = Rc<dyn Fn(&str, &mut Window, &mut App)>;
pub(crate) type Left = Rc<dyn Fn(&mut Window, &mut App)>;

/// What a box remembers from one picture to the next.
pub(crate) struct Typing {
    focus: FocusHandle,
    /// What the screen says stands in the box.
    pub(crate) given: SharedString,
    /// The style of the letters.
    pub(crate) ty: Type,
    /// The box has not yet taken the keyboard it wants when it comes.
    pub(crate) grab: bool,
    /// A short text stands at the left end, not in the middle.
    pub(crate) from_left: bool,
    /// Escape puts the old text back before it goes on to the window.
    escape_reverts: bool,
    /// Only while the box is typed in: what is in it now, and what was when that began.
    edit: Option<(Edit, String)>,
    /// The caret's turn to be seen.
    caret: bool,
    blinking: Option<Task<()>>,
    /// The pointer went down in it and has not come up.
    selecting: bool,
    /// How far a long text is moved left, in screen-independent pixels.
    moved: f32,
    line: Option<(ShapedLine, Point<Pixels>)>,
    pub(crate) on_type: Option<Say>,
    pub(crate) on_done: Option<Say>,
    /// Called whenever the box is left, changed or not.
    pub(crate) on_left: Option<Left>,
    _watch: [Subscription; 3],
}

impl Typing {
    pub(crate) fn new(
        focus: FocusHandle,
        given: SharedString,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let watch = [
            cx.on_focus(&focus, window, |s, _, cx| s.begin(cx)),
            cx.on_blur(&focus, window, Self::end),
            // the panel shut around it, as by Escape: nobody is told of a blur then
            cx.on_release_in(window, Self::hand_over),
        ];
        let focused = focus.is_focused(window);
        let mut typing = Self {
            focus,
            given,
            ty: TYPE,
            grab: false,
            from_left: false,
            escape_reverts: false,
            edit: None,
            caret: true,
            blinking: None,
            selecting: false,
            moved: 0.0,
            line: None,
            on_type: None,
            on_done: None,
            on_left: None,
            _watch: watch,
        };
        if focused {
            // the focus was here before the box: nobody is told of it any more
            typing.begin(cx);
        }
        typing
    }

    /// The box is typed in from now on. All of the text is selected, until a press says otherwise.
    fn begin(&mut self, cx: &mut Context<Self>) {
        if self.edit.is_none() {
            self.edit = Some((Edit::new(&self.given), self.given.to_string()));
            self.stir(cx);
        }
    }

    /// The box is left.
    fn end(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.selecting = false;
        self.blinking = None;
        if self.edit.is_some() {
            cx.notify();
            self.hand_over(window, cx);
            // after what was typed
            if let Some(f) = self.on_left.clone() {
                window.defer(cx, move |window, cx| f(window, cx));
            }
        }
    }

    /// What was typed goes to the screen once, if it is something else than before.
    fn hand_over(&mut self, window: &mut Window, cx: &mut App) {
        let Some((edit, before)) = self.edit.take() else {
            return;
        };
        if edit.text() != before
            && let Some(f) = self.on_done.clone()
        {
            let typed = edit.text().to_string();
            window.defer(cx, move |window, cx| f(&typed, window, cx));
        }
    }

    /// The caret is seen at once after everything that moves it.
    fn stir(&mut self, cx: &mut Context<Self>) {
        self.caret = true;
        self.blinking = (!Kit::of(cx).stopped()).then(|| {
            cx.spawn(async move |this, cx| {
                loop {
                    cx.background_executor().timer(BLINK).await;
                    let there = this.update(cx, |s, cx| {
                        s.caret = !s.caret;
                        cx.notify();
                    });
                    if there.is_err() {
                        break;
                    }
                }
            })
        });
        cx.notify();
    }

    /// Something was done to the text; `typed` if it is another one now.
    fn after(&mut self, typed: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.stir(cx);
        if typed {
            window.notify_text_input_changed(&self.focus);
            if let (Some((edit, _)), Some(f)) = (&self.edit, self.on_type.clone()) {
                let now = edit.text().to_string();
                window.defer(cx, move |window, cx| f(&now, window, cx));
            }
        } else {
            window.notify_text_selection_changed(&self.focus);
        }
    }

    /// Whether the key was one for the box.
    pub(crate) fn key(&mut self, ev: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let reverts = self.escape_reverts;
        let Some((edit, before)) = &mut self.edit else {
            return false;
        };
        // an input method has the keys while it composes
        if edit.marked().is_some() {
            return false;
        }
        let with = ev.keystroke.modifiers;
        let (word, shift) = (with.control && !with.alt, with.shift);
        let mut typed = false;
        // with Ctrl the letter counts, whatever the system calls its key
        let letter = |c: &&String| word && c.chars().all(char::is_alphabetic);
        let key = ev.keystroke.key_char.as_ref().filter(letter);
        match key.unwrap_or(&ev.keystroke.key).to_lowercase().as_str() {
            "left" if word => edit.go(0, shift),
            "right" if word => edit.go(usize::MAX, shift),
            "left" => edit.left(shift),
            "right" => edit.right(shift),
            "home" | "up" => edit.go(0, shift),
            "end" | "down" => edit.go(usize::MAX, shift),
            "backspace" => typed = edit.backspace(),
            "delete" => typed = edit.delete(),
            // without a change it is the window's
            "escape" if reverts && edit.text() != before => {
                *edit = Edit::new(before);
                typed = true;
            }
            "enter" => {
                window.blur(cx);
                return true;
            }
            // the same keys on a Russian keyboard
            "a" | "ф" if word => edit.select_all(),
            "c" | "с" if word => copy(edit, cx),
            "x" | "ч" if word => {
                copy(edit, cx);
                if !edit.selected().is_empty() {
                    typed = edit.delete();
                }
            }
            "v" | "м" if word => {
                let held = cx
                    .read_clipboard(ClipboardKind::Standard)
                    .and_then(|item| item.text());
                typed = held.is_some_and(|text| edit.put(None, text.trim()));
            }
            _ => return false,
        }
        self.after(typed, window, cx);
        true
    }

    /// A screen reader puts another number in, as if it was typed and Enter pressed.
    pub(crate) fn put(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        let typed_in = self.focus.is_focused(window);
        self.begin(cx);
        let Some((edit, _)) = &mut self.edit else {
            return;
        };
        edit.settle();
        edit.select_all();
        let typed = edit.put(None, text.trim());
        self.after(typed, window, cx);
        if !typed_in {
            self.end(window, cx);
        }
    }

    /// A screen reader moves the caret or selects. Counted in letters.
    pub(crate) fn choose(&mut self, from: usize, to: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some((edit, _)) = &mut self.edit else {
            return;
        };
        let at = |n: usize| {
            edit.text()
                .char_indices()
                .nth(n)
                .map_or(edit.text().len(), |(at, _)| at)
        };
        let (from, to) = (at(from), at(to));
        edit.settle();
        edit.go(from, false);
        edit.go(to, true);
        self.after(false, window, cx);
    }

    /// What a screen reader is told of the text: its letters, and while it is typed in the caret.
    pub(crate) fn tell(&self) -> Told {
        let Some((edit, _)) = &self.edit else {
            return Told {
                text: self.given.to_string(),
                chosen: None,
            };
        };
        let letters = |at: usize| edit.text()[..at].chars().count();
        let chosen = edit.selected();
        let (from, to) = if edit.reversed() {
            (chosen.end, chosen.start)
        } else {
            (chosen.start, chosen.end)
        };
        Told {
            text: edit.text().to_string(),
            chosen: Some((letters(from), letters(to))),
        }
    }

    /// The place in the text nearest to a point of the window.
    fn at(&self, x: Pixels) -> usize {
        self.line
            .as_ref()
            .map_or(0, |(line, from)| line.closest_index_for_x(x - from.x))
    }

    fn press(&mut self, ev: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        self.begin(cx);
        let at = self.at(ev.position.x);
        let Some((edit, _)) = &mut self.edit else {
            return;
        };
        edit.settle();
        if ev.click_count > 1 {
            edit.select_all();
        } else {
            edit.go(at, ev.modifiers.shift);
            self.selecting = true;
        }
        self.after(false, window, cx);
    }

    fn drag(&mut self, ev: &MouseMoveEvent, window: &mut Window, cx: &mut Context<Self>) {
        if ev.pressed_button != Some(MouseButton::Left) {
            self.selecting = false;
            return;
        }
        let at = self.at(ev.position.x);
        if let Some((edit, _)) = &mut self.edit
            && edit.caret() != at
        {
            edit.go(at, true);
            self.after(false, window, cx);
        }
    }
}

/// The text of a box for a screen reader. `chosen`: from which letter to which, the caret at the second.
pub(crate) struct Told {
    pub(crate) text: String,
    chosen: Option<(usize, usize)>,
}

/// Which letter of the box the reader means.
const LETTERS: &str = "letters";

impl Told {
    pub(crate) fn write(&self, builder: &mut A11ySubtreeBuilder<'_>) {
        let id = builder.synthetic_node_id(LETTERS);
        let mut run = Node::new(Role::TextRun);
        run.set_value(self.text.as_str());
        run.set_text_direction(TextDirection::LeftToRight);
        run.set_character_lengths(self.text.chars().map(|c| c.len_utf8() as u8).collect::<Vec<_>>());
        run.set_word_starts(word_starts(&self.text));
        builder.push_child(id, run);
        if let Some((from, to)) = self.chosen {
            let at = |node: NodeId, character_index| TextPosition {
                node,
                character_index,
            };
            builder.parent_node().set_text_selection(TextSelection {
                anchor: at(id, from),
                focus: at(id, to),
            });
        }
    }
}

/// The letters words begin at. A screen reader can count to 255 of them.
fn word_starts(text: &str) -> Vec<u8> {
    let mut before = ' ';
    let mut starts = Vec::new();
    for (n, c) in text.chars().enumerate() {
        if before.is_whitespace()
            && !c.is_whitespace()
            && let Ok(n) = u8::try_from(n)
        {
            starts.push(n);
        }
        before = c;
    }
    starts
}

fn copy(edit: &Edit, cx: &App) {
    if !edit.selected().is_empty() {
        cx.write_clipboard(
            ClipboardKind::Standard,
            ClipboardItem::new_string(edit.selected_text().to_string()),
        );
    }
}

/// What Windows and its input methods ask of the box and do to it.
impl EntityInputHandler for Typing {
    fn text_for_range(
        &mut self,
        range: Range<usize>,
        actual: &mut Option<Range<usize>>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<String> {
        let (edit, _) = self.edit.as_ref()?;
        let range = edit.in_bytes(&range);
        actual.replace(edit.in_utf16(&range));
        Some(edit.text()[range].to_string())
    }
    fn selected_text_range(
        &mut self,
        _: bool,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        let (edit, _) = self.edit.as_ref()?;
        Some(UTF16Selection {
            range: edit.in_utf16(&edit.selected()),
            reversed: edit.reversed(),
        })
    }
    fn set_selected_text_range(&mut self, range: Range<usize>, window: &mut Window, cx: &mut Context<Self>) {
        if let Some((edit, _)) = &mut self.edit {
            edit.select(edit.in_bytes(&range));
            self.after(false, window, cx);
        }
    }
    fn text_length_utf16(&mut self, _: &mut Window, _: &mut Context<Self>) -> Option<usize> {
        let (edit, _) = self.edit.as_ref()?;
        Some(edit.text().encode_utf16().count())
    }
    fn marked_text_range(&self, _: &mut Window, _: &mut Context<Self>) -> Option<Range<usize>> {
        let (edit, _) = self.edit.as_ref()?;
        edit.marked().map(|range| edit.in_utf16(&range))
    }
    fn unmark_text(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some((edit, _)) = &mut self.edit {
            edit.settle();
            window.notify_text_input_changed(&self.focus);
            cx.notify();
        }
    }
    fn replace_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        new: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.begin(cx);
        if let Some((edit, _)) = &mut self.edit {
            let range = range.map(|r| edit.in_bytes(&r));
            let typed = edit.put(range, new);
            self.after(typed, window, cx);
        }
    }
    fn replace_and_mark_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        new: &str,
        selected: Option<Range<usize>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.begin(cx);
        if let Some((edit, _)) = &mut self.edit {
            let range = range.map(|r| edit.in_bytes(&r));
            let typed = edit.compose(range, new, selected);
            self.after(typed, window, cx);
        }
    }
    /// Where an input method puts its list of suggestions.
    fn bounds_for_range(
        &mut self,
        range: Range<usize>,
        bounds: Bounds<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        let (edit, _) = self.edit.as_ref()?;
        let (line, from) = self.line.as_ref()?;
        let range = edit.in_bytes(&range);
        Some(Bounds::from_corners(
            point(from.x + line.x_for_index(range.start), bounds.top()),
            point(from.x + line.x_for_index(range.end), bounds.bottom()),
        ))
    }
    fn character_index_for_point(
        &mut self,
        at: Point<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<usize> {
        let at = self.at(at.x);
        let (edit, _) = self.edit.as_ref()?;
        Some(edit.in_utf16(&(at..at)).start)
    }
}

/// A box to type a number into, 56 x 32. What is typed stays in the box as it is typed, also
/// with an input method; what it means is up to the screen.
///
/// The box shows `text` while nobody types in it. A press puts the caret where it lands, Tab
/// selects everything. Enter leaves the box, as a press anywhere else does.
#[derive(IntoElement)]
pub struct NumberBox {
    id: ElementId,
    text: SharedString,
    called: SharedString,
    described: Option<SharedString>,
    width: f32,
    bare: bool,
    hint: Option<SharedString>,
    fade: Fade,
    on_type: Option<Say>,
    on_done: Option<Say>,
    escape_reverts: bool,
}

impl NumberBox {
    pub const WIDTH: f32 = 56.0;
    pub const HEIGHT: f32 = 32.0;

    pub fn new(id: impl Into<ElementId>, text: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            text: text.into(),
            called: SharedString::default(),
            described: None,
            width: Self::WIDTH,
            bare: false,
            hint: None,
            fade: Fade::none(),
            on_type: None,
            on_done: None,
            escape_reverts: false,
        }
    }
    /// Another width than [`NumberBox::WIDTH`].
    pub fn width(mut self, width: f32) -> Self {
        self.width = width;
        self
    }
    /// Escape in a box whose text was changed puts the old text back and goes no further; the next one
    /// does what Escape does in the window.
    pub fn escape_reverts(mut self) -> Self {
        self.escape_reverts = true;
        self
    }
    /// Puts the keyboard on the box `id` and `text` in the place of what it shows, as if it had been typed
    /// there: a digit typed on a slider goes on in its box. The box may be drawn only in the next picture.
    pub fn type_into(id: &ElementId, text: impl Into<SharedString>, window: &mut Window, cx: &mut App) {
        let kit = Kit::of(cx);
        let key = Key::new(id);
        kit.seed(key, text.into());
        kit.focus_handle(key, cx).focus(window, cx);
        window.refresh();
    }
    /// What a screen reader calls it: "Width".
    pub fn called(mut self, name: impl Into<SharedString>) -> Self {
        self.called = name.into();
        self
    }
    /// What a screen reader says about it after its name and number: "480 to 16384 only".
    pub fn described(mut self, words: impl Into<SharedString>) -> Self {
        self.described = Some(words.into());
        self
    }
    /// What the foot line says while the box is typed in.
    pub fn hint(mut self, hint: impl Into<SharedString>) -> Self {
        self.hint = Some(hint.into());
        self
    }
    pub fn fade(mut self, fade: Fade) -> Self {
        self.fade = fade;
        self
    }
    /// Called with all of the text after everything typed, pasted or erased.
    pub fn on_type(mut self, f: impl Fn(&str, &mut Window, &mut App) + 'static) -> Self {
        self.on_type = Some(Rc::new(f));
        self
    }
    /// Called with the text when the box is left or Enter is pressed, unless it is what it was.
    pub fn on_done(mut self, f: impl Fn(&str, &mut Window, &mut App) + 'static) -> Self {
        self.on_done = Some(Rc::new(f));
        self
    }

    fn focused(&self, window: &Window, cx: &mut App) -> bool {
        Kit::of(cx)
            .focus_handle(Key::new(&self.id), cx)
            .is_focused(window)
    }
}

impl RenderOnce for NumberBox {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let kit = Kit::of(cx);
        let key = Key::new(&self.id);
        let focus = kit.focus_handle(key, cx);
        let focused = focus.is_focused(window);
        kit.stop_drawn(key, focused);
        let typing = window.use_keyed_state(self.id.clone(), cx, {
            let (focus, given) = (focus.clone(), self.text.clone());
            move |window, cx| Typing::new(focus, given, window, cx)
        });
        if focused && let Some(text) = kit.take_seed(key) {
            let typing = typing.clone();
            window.defer(cx, move |window, cx| {
                typing.update(cx, |s, cx| s.put(&text, window, cx));
            });
        }
        let escape_reverts = self.escape_reverts;
        typing.update(cx, |s, _| {
            s.escape_reverts = escape_reverts;
            s.given = self.text;
            s.on_type = self.on_type;
            s.on_done = self.on_done;
        });
        if focused && let Some(hint) = &self.hint {
            kit.set_hint_now(key, hint, window);
        }
        let (fade, bare) = (self.fade, self.bare);
        let told = typing.read(cx).tell();
        let mut field = div()
            .id(self.id)
            .role(Role::TextInput)
            .aria_label(self.called)
            .aria_value(told.text.clone())
            .reached(&focus)
            .on_a11y_action(Action::SetValue, {
                let typing = typing.clone();
                move |data, window, cx| {
                    let text = match data {
                        Some(ActionData::Value(text)) => text.to_string(),
                        Some(ActionData::NumericValue(number)) => number.to_string(),
                        _ => return,
                    };
                    by_reader(window, cx);
                    typing.update(cx, |s, cx| s.put(&text, window, cx));
                }
            })
            .on_a11y_action(Action::SetTextSelection, {
                let typing = typing.clone();
                move |data, window, cx| {
                    if let Some(ActionData::SetTextSelection(to)) = data {
                        let (from, to) = (to.anchor.character_index, to.focus.character_index);
                        typing.update(cx, |s, cx| s.choose(from, to, window, cx));
                    }
                }
            })
            .a11y_synthetic_children(move |builder| told.write(builder))
            .relative()
            .flex_none()
            .w(z(self.width))
            .h(z(Self::HEIGHT))
            .cursor(CursorStyle::IBeam)
            .track_focus(&focus)
            .on_key_down({
                let typing = typing.clone();
                move |ev, window, cx| {
                    if typing.update(cx, |s, cx| s.key(ev, window, cx)) {
                        cx.stop_propagation();
                    }
                }
            });
        if let Some(described) = self.described {
            field = field.aria_description(described);
        }
        if !bare {
            field = field.rounded(z(RADIUS)).bg(fade.solid(col(WELL)));
        }
        field = field.child(ears_of(typing.clone(), focus)).child(words_of(
            typing,
            fade.ink(col(INK)),
            Self::HEIGHT,
            TYPE,
        ));
        if focused && !bare {
            field = field.child(ring(RADIUS, 3.0));
        }
        field.touch(key, cx)
    }
}

/// The text of a box with its caret and selection, on its own line in the middle of the box.
pub(crate) fn words_of(typing: Entity<Typing>, ink: Rgba, height: f32, ty: Type) -> impl IntoElement {
    let words = canvas(
        |_, _, _| (),
        move |bounds: Bounds<Pixels>, _, window, cx| {
            typing.update(cx, |s, cx| s.paint(bounds, ink, window, cx));
        },
    );
    let above = (height - ty.line) / 2.0;
    words.left(z(0.0)).w_full().h(tall(ty.line)).at(above)
}

/// The box's ears for the pointer and the keys that write.
pub(crate) fn ears_of(typing: Entity<Typing>, focus: FocusHandle) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |bounds: Bounds<Pixels>, _, window, cx| {
            window.handle_input(&focus, ElementInputHandler::new(bounds, typing.clone()), cx);
            window.on_mouse_event({
                let typing = typing.clone();
                move |ev: &MouseDownEvent, phase, window, cx| {
                    if phase == DispatchPhase::Bubble
                        && ev.button == MouseButton::Left
                        && bounds.contains(&ev.position)
                    {
                        window.focus(&focus, cx);
                        window.prevent_default();
                        typing.update(cx, |s, cx| s.press(ev, window, cx));
                    }
                }
            });
            window.on_mouse_event({
                let typing = typing.clone();
                move |ev: &MouseMoveEvent, phase, window, cx| {
                    if phase == DispatchPhase::Capture && typing.read(cx).selecting {
                        typing.update(cx, |s, cx| s.drag(ev, window, cx));
                    }
                }
            });
            window.on_mouse_event(move |ev: &MouseUpEvent, phase, _, cx| {
                if phase == DispatchPhase::Capture && ev.button == MouseButton::Left {
                    typing.update(cx, |s, _| s.selecting = false);
                }
            });
        },
    )
    .absolute()
    .size_full()
}

impl Typing {
    fn paint(&mut self, bounds: Bounds<Pixels>, ink: Rgba, window: &mut Window, cx: &mut App) {
        let ty = self.ty;
        let edit = self.edit.as_ref().map(|(edit, _)| edit);
        let words = edit.map_or(self.given.clone(), |e| e.text().to_string().into());
        let run = |len: usize, underline: bool| TextRun {
            len,
            font: font(ty.family),
            color: ink.into(),
            background_color: None,
            underline: underline.then(|| UnderlineStyle {
                color: Some(ink.into()),
                thickness: px(1.0),
                wavy: false,
            }),
            strikethrough: None,
        };
        let marked = edit.and_then(Edit::marked).unwrap_or(0..0);
        let runs: Vec<TextRun> = [
            run(marked.start, false),
            run(marked.len(), true),
            run(words.len() - marked.end, false),
        ]
        .into_iter()
        .filter(|run| run.len > 0)
        .collect();
        let line = window.text_system().shape_line(words, z(ty.size), &runs, None);

        let scale = window.scale_factor();
        let whole = |v: f32| (v * scale).round() / scale;
        let room = f32::from(bounds.size.width) - 2.0 * SIDE * zoom();
        let caret = edit.map_or(0.0, |e| f32::from(line.x_for_index(e.caret())));
        self.moved = scrolled(f32::from(line.width()), room, caret, self.moved.max(0.0));
        if self.from_left {
            self.moved = self.moved.max(0.0);
        }
        let height = z(ty.line);
        let from = point(
            bounds.left() + px(whole(SIDE * zoom() - self.moved)),
            bounds.top(),
        );
        let caret_box = |x0: f32, x1: f32| {
            let tall = whole(CARET * zoom());
            let top = f32::from(from.y) + whole((f32::from(height) - tall) / 2.0);
            Bounds::new(
                point(px(whole(x0)), px(top)),
                size(
                    px((whole(x1) - whole(x0)).max(whole(zoom()).max(1.0 / scale))),
                    px(tall),
                ),
            )
        };
        let mask = ContentMask { bounds };
        window.with_content_mask(Some(mask), |window| {
            if let Some(edit) = edit.filter(|_| self.focus.is_focused(window)) {
                let x = |at: usize| f32::from(from.x + line.x_for_index(at));
                let chosen = edit.selected();
                if !chosen.is_empty() {
                    let light = thinned(ink, SELECTED);
                    window.paint_quad(fill(caret_box(x(chosen.start), x(chosen.end)), light));
                } else if self.caret {
                    let x = x(edit.caret());
                    window.paint_quad(fill(caret_box(x, x), ink));
                }
            }
            let _ = line.paint(from, ty.line_to_draw(), TextAlign::Left, None, window, cx);
        });
        self.line = Some((line, from));
    }
}

/// Two boxes that are one field, "1920 x 1080", 32 high and [`NumberPair::width`] wide. The
/// ring is around both while either is typed in.
#[derive(IntoElement)]
pub struct NumberPair {
    first: NumberBox,
    second: NumberBox,
    fade: Fade,
}

impl NumberPair {
    const EACH: f32 = 52.0;
    const PAD: f32 = 6.0;
    const BETWEEN: &'static str = "×";

    pub fn new(first: NumberBox, second: NumberBox) -> Self {
        Self {
            first,
            second,
            fade: Fade::none(),
        }
    }
    pub fn fade(mut self, fade: Fade) -> Self {
        self.fade = fade;
        self
    }
    /// How wide it is, in px of the design.
    pub fn width(window: &Window, cx: &App) -> f32 {
        2.0 * (Self::PAD + Self::EACH) + Kit::of(cx).width(window, Self::BETWEEN, TYPE)
    }
}

impl RenderOnce for NumberPair {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let fade = self.fade;
        let width = Self::width(window, cx);
        let focused = self.first.focused(window, cx) || self.second.focused(window, cx);
        let each = |mut number: NumberBox| {
            number.width = Self::EACH;
            number.bare = true;
            number.fade(fade)
        };
        let field = div()
            .relative()
            .flex_none()
            .w(z(width))
            .h(z(NumberBox::HEIGHT))
            .rounded(z(RADIUS))
            .bg(fade.solid(col(WELL)))
            .child(
                div()
                    .absolute()
                    .left(z(Self::PAD))
                    .top(z(0.0))
                    .child(each(self.first)),
            )
            .child(
                text(Self::BETWEEN, TYPE, fade.ink(col(MID)))
                    .absolute()
                    .left(z(Self::PAD + Self::EACH))
                    .at(5.0),
            )
            .child(
                div()
                    .absolute()
                    .right(z(Self::PAD))
                    .top(z(0.0))
                    .child(each(self.second)),
            );
        if focused {
            field.child(ring(RADIUS, 0.0))
        } else {
            field
        }
    }
}
