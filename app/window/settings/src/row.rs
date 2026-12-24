//! What every row has in common: its id, how it comes in, its notes and its hint.

use dlpack_kit::gpui::{AnyElement, App, ElementId, SharedString, Window, div, prelude::*};
use dlpack_kit::motion::{ARRIVE_DROP, ARRIVE_MS, arrive_wait, arrived};
use dlpack_kit::{Fade, Key, Kit, Type, z};
use dlpack_model::view::{Control, Hint, Note as Said, NoteKind, RowKey, RowView};

use crate::Send;

/// Parts of a row that are remembered between two pictures, beside what the kit remembers.
const SHOWN: u64 = 0x5e01;

/// Draws the rows of one panel, one after another.
pub struct Draw<'a> {
    pub send: Send,
    /// How much of the panel is there, and the colour behind it.
    pub fade: Fade,
    pub kit: Kit,
    pub window: &'a mut Window,
    pub cx: &'a mut App,
    /// What the foot line says about rows whose name was cut: the whole name first.
    pub cut: Vec<String>,
    /// How many rows have come in together so far.
    late: usize,
}

impl<'a> Draw<'a> {
    pub fn new(send: Send, fade: Fade, window: &'a mut Window, cx: &'a mut App) -> Self {
        Self {
            send,
            fade,
            kit: Kit::of(cx),
            window,
            cx,
            cut: Vec::new(),
            late: 0,
        }
    }

    /// One row and its height. None for a row that is not there now; a row that comes to the
    /// others drops in, a little after the one above it.
    pub fn row(&mut self, row: &RowView) -> Option<(f32, AnyElement)> {
        // asked for hidden rows, too: only then it is known that one has just come
        let come = self.come(Key::new(&id(&row.key)).part(SHOWN), row.shown);
        if !row.shown {
            return None;
        }
        Some(self.coming_in(come, |draw| draw.control(row)))
    }

    /// A row in its place.
    pub fn control(&mut self, row: &RowView) -> (f32, AnyElement) {
        match &row.control {
            Control::Switch(view) => self.switch(row, view),
            Control::Choice(view) => match &view.size {
                Some(size) => self.choice_and_size(row, view, size),
                None => self.choice(row, view),
            },
            Control::Slider(view) => self.slider(row, view),
            Control::Fov(view) => self.fov(row, view),
            Control::Link(words) => self.link(row, words),
            Control::Part(words) => self.part(words),
            Control::Aside(words) => self.aside(words),
        }
    }

    /// The name as it fits into `room` px beside its notes and `behind` px right behind it, and the row's hint.
    pub fn name(&mut self, row: &RowView, behind: f32, room: f32) -> (SharedString, Option<SharedString>) {
        let room = name_room(row, behind, room, &self.measure());
        let (name, cut) = self.fitting(&row.name, room);
        if !cut {
            return (name, hint(&row.hint));
        }
        let whole = format!("{}. {}", row.name, row.hint.line());
        self.cut.push(whole.trim_end().to_string());
        (name, self.cut.last().map(|whole| whole.clone().into()))
    }

    /// How wide one line of words is here.
    pub fn measure(&self) -> impl Fn(&str, Type) -> f32 {
        let (kit, window) = (&self.kit, &*self.window);
        |words, ty| kit.width(window, words, ty)
    }

    /// How far a thing that is there or not has come in, 0 to 1. It is there at once when the
    /// panel opens and after a key.
    pub fn come(&mut self, key: Key, there: bool) -> f32 {
        match self.kit.since_change(key, there as u64) {
            Some(ms) if there && ms < 2.0 * ARRIVE_MS => {
                self.late += 1;
                arrived(ms, arrive_wait(self.late - 1), ARRIVE_MS) as f32
            }
            _ => 1.0,
        }
    }

    /// Draws something that has come in by `come`: faint at first, and a little above its place.
    pub fn coming_in(
        &mut self,
        come: f32,
        what: impl FnOnce(&mut Self) -> (f32, AnyElement),
    ) -> (f32, AnyElement) {
        if come >= 1.0 {
            return what(self);
        }
        let fade = self.fade;
        self.fade.share *= come;
        let (height, element) = what(self);
        self.fade = fade;
        let drop = (1.0 - come) * ARRIVE_DROP as f32;
        let moved = div()
            .absolute()
            .left(z(0.0))
            .top(z(-drop))
            .w_full()
            .h(z(height))
            .child(element);
        (height, moved.into_any_element())
    }
}

/// How wide one line of words is, in px of the design.
pub type Measure<'a> = &'a dyn Fn(&str, Type) -> f32;

/// What is left for the name of a row of `room` px that has `behind` px right behind it and then its notes.
pub fn name_room(row: &RowView, behind: f32, room: f32, width: Measure) -> f32 {
    let beside: f32 = notes(&row.notes)
        .map(|note| {
            let ty = if note.strong {
                Type::NOTE_STRONG
            } else {
                Type::NOTE
            };
            12.0 + width(&note.text, ty)
        })
        .sum();
    // in a half row the notes stand under the name
    let beside = if row.half { behind } else { behind + beside };
    room - beside - 10.0
}

/// Something `height` high, drawn this far to the right and down of its place.
pub fn beside(element: AnyElement, right: f32, down: f32, height: f32) -> AnyElement {
    if right == 0.0 && down == 0.0 {
        return element;
    }
    div()
        .absolute()
        .left(z(right))
        .top(z(down))
        .w_full()
        .h(z(height))
        .child(element)
        .into_any_element()
}

/// The element id of a row. The window has one of each.
pub fn id(key: &RowKey) -> ElementId {
    let name = match key {
        RowKey::Setting(id) => format!("settings-set-{id}"),
        RowKey::Mod(name) => format!("settings-mod-{name}"),
        RowKey::Skin(name) => format!("settings-skin-{name}"),
        RowKey::Own(id) => format!("settings-own-{id}"),
        RowKey::Fine => "settings-fine".into(),
        RowKey::Less => "settings-less".into(),
        RowKey::SeeHead => "settings-more".into(),
        RowKey::SolNote => "settings-sol".into(),
    };
    ElementId::Name(name.into())
}

/// A part of a row that is an element of its own.
pub fn part(key: &RowKey, name: &'static str) -> ElementId {
    ElementId::Name(format!("{}-{name}", id(key)).into())
}

pub fn hint(hint: &Hint) -> Option<SharedString> {
    let line = hint.line();
    (!line.is_empty()).then(|| line.into())
}

/// The small words behind a name. Why a typed number was refused is not one of them: it comes in
/// by itself.
pub fn notes(notes: &[Said]) -> impl Iterator<Item = dlpack_kit::Note> {
    notes.iter().filter(|n| n.kind != NoteKind::Limits).map(|said| {
        let note = if said.kind == NoteKind::New {
            dlpack_kit::Note::strong(said.text.clone())
        } else {
            dlpack_kit::Note::plain(said.text.clone())
        };
        match &said.hint {
            Some(hint) => note.hint(hint.clone()),
            None => note,
        }
    })
}
