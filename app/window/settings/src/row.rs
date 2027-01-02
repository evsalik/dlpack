//! What every row has in common: its id, how it comes in, its notes and its hint.

use dlpack_kit::gpui::{AnyElement, App, ElementId, SharedString, Window, div, prelude::*};
use dlpack_kit::motion::{ARRIVE_DROP, ARRIVE_MS, arrive_wait, arrived};
use dlpack_kit::{Fade, Key, Kit, Place, Type, tall, z};
use dlpack_model::view::{Control, Hint, Note as Said, NoteKind, RowKey, RowView};

use crate::switch::NAME_FREE;
use crate::tune::{DRAWER, drawer_id};
use crate::{Peek, Send};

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
    /// Where the rows will be once the pictures under them have opened and shut.
    pub ends: Ends,
    /// The drawer of the row drawn last: its panel's key, whether it is open and the height it takes now.
    pub(crate) drawer: Option<(Key, bool, f32)>,
    /// How many rows have come in together so far.
    late: usize,
}

/// A picture under an open drawer, as one thing to follow with it.
const PICTURE: u64 = 0x5e04;

/// The rows of a panel with every picture as high as it is going to be. The same call adds a row or a
/// picture here and to the column.
#[derive(Default)]
pub struct Ends {
    /// The foot of the last thing, and the top of the last row, under the first row's top.
    foot: f32,
    row: f32,
    peek: Option<Peek>,
    /// From the top of the first lit row to the foot of the last one.
    lit: Option<(f32, f32)>,
}

impl Ends {
    pub fn row(&mut self, height: f32) {
        self.row = self.foot;
        self.foot += height;
    }

    /// The last row is lit.
    pub fn lit(&mut self) {
        let top = self.lit.map_or(self.row, |(top, _)| top);
        self.lit = Some((top, self.foot));
    }

    /// The drawer of the last row, whose height had `room` of it: open it will be `tall`.
    pub fn drawer(&mut self, key: Key, open: bool, tall: f32, room: f32) {
        self.foot -= room;
        if open {
            self.foot += tall;
            self.peek = Some(Peek {
                key,
                top: self.row,
                foot: self.foot,
                whole: 0.0,
                share: (room / tall).clamp(0.0, 1.0),
            });
        }
    }

    /// The picture under the last row, `tall` when it is open; `share` of it is there now.
    pub fn picture(&mut self, key: Key, open: bool, tall: f32, share: f32) {
        if !open {
            return;
        }
        self.foot += tall;
        // under an open drawer both are to be seen, and whichever opened last is followed
        let (key, share) = match self.peek.filter(|peek| peek.top == self.row) {
            Some(drawer) => (drawer.key.part(PICTURE), drawer.share.min(share)),
            None => (key, share),
        };
        self.peek = Some(Peek {
            key,
            top: self.row,
            foot: self.foot,
            whole: 0.0,
            share: share.clamp(0.0, 1.0),
        });
    }

    /// The open picture in the panel, whose rows begin at `head` and which has a foot line of `foot` px. Where
    /// none is open, the rows that are lit: who was led to them is to see them.
    pub fn peek(&self, head: f32, foot: f32) -> Option<Peek> {
        let lit = self.lit.map(|(top, foot)| Peek {
            key: Key::from("settings-lit"),
            top,
            foot,
            whole: 0.0,
            share: 1.0,
        });
        self.peek.or(lit).map(|peek| Peek {
            top: head + peek.top,
            foot: head + peek.foot,
            whole: head + self.foot + foot,
            ..peek
        })
    }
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
            ends: Ends::default(),
            drawer: None,
            late: 0,
        }
    }

    /// A row of this height has been put into the column.
    pub(crate) fn ended(&mut self, height: f32, lit: bool) {
        self.ends.row(height);
        if let Some((key, open, room)) = self.drawer.take() {
            self.ends.drawer(key, open, DRAWER, room);
        }
        if lit {
            self.ends.lit();
        }
    }

    /// Remembers the drawer of the row that is being drawn, for [`Draw::ended`].
    pub(crate) fn has_drawer(&mut self, row: &RowView, open: bool, room: f32) {
        self.drawer = Some((Key::new(&drawer_id(row)), open, room));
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
            Control::Aside(words) => self.aside(words),
        }
    }

    /// The name as it fits into `room` px beside its notes and `behind` px right behind it, and the row's hint.
    pub fn name(&mut self, row: &RowView, behind: f32, room: f32) -> (SharedString, Option<SharedString>) {
        let room = shown_room(row, behind, room, &self.measure());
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
        let fade = self.fade;
        self.fade.share *= come;
        let (height, element) = what(self);
        self.fade = fade;
        let drop = (1.0 - come) * ARRIVE_DROP as f32;
        (height, beside(element, 0.0, -drop, height))
    }
}

/// How wide one line of words is, in px of the design.
pub type Measure<'a> = &'a dyn Fn(&str, Type) -> f32;

/// Free between a name with what is behind it and the control, as on the page.
const FREE: f32 = 10.0;
/// The same in a row with an eye, which the page did not have: "Shader detail" and its choices leave no more.
const FREE_BY_EYE: f32 = 5.0;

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
    let free = if row.eye.is_some() { FREE_BY_EYE } else { FREE };
    room - beside - free
}

/// How wide the name on the row may be. An own mod's name is a thing of its own to press and stops a
/// little short of the switch: what is drawn and what the foot line is told go by this one width.
pub(crate) fn shown_room(row: &RowView, behind: f32, room: f32, width: Measure) -> f32 {
    if row.rename.is_some() {
        room - NAME_FREE
    } else {
        name_room(row, behind, room, width)
    }
}

/// Something `height` high, drawn this far to the right and down of its place.
///
/// The frame around it stays when it has arrived: what is typed into a box is remembered by where the box
/// stands among the elements, and without the frame it would be a new box.
pub fn beside(element: AnyElement, right: f32, down: f32, height: f32) -> AnyElement {
    div()
        .absolute()
        .left(z(right))
        .w_full()
        .h(tall(height))
        .child(element)
        .at(down)
        .into_any_element()
}

/// The element id of a row. The window has one of each.
pub fn id(key: &RowKey) -> ElementId {
    let name = match key {
        RowKey::Setting(id) => format!("settings-set-{id}"),
        RowKey::Mod(name) => format!("settings-mod-{name}"),
        RowKey::Skin(name) => format!("settings-skin-{name}"),
        RowKey::Own(id) => format!("settings-own-{id}"),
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
        let note = match said.kind {
            NoteKind::New => dlpack_kit::Note::strong(said.text.clone()),
            NoteKind::Stock => dlpack_kit::Note::dim(said.text.clone()),
            _ => dlpack_kit::Note::plain(said.text.clone()),
        };
        match &said.hint {
            Some(hint) => note.hint(hint.clone()),
            None => note,
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_end_of_an_open_picture_is_known_while_it_opens() {
        let key = Key::from("picture");
        let mut ends = Ends::default();
        ends.row(42.0);
        // the one above shuts: it takes nothing any more
        ends.picture(Key::from("other"), false, 300.0, 0.7);
        ends.row(42.0);
        ends.picture(key, true, 300.0, 0.3);
        ends.row(42.0);
        let wanted = Peek {
            key,
            top: 14.0 + 42.0,
            foot: 14.0 + 84.0 + 300.0,
            whole: 14.0 + 126.0 + 300.0 + 30.0,
            share: 0.3,
        };
        assert_eq!(ends.peek(14.0, 30.0), Some(wanted));
        assert_eq!(Ends::default().peek(14.0, 30.0), None);
    }

    #[test]
    fn rows_that_are_lit_are_seen_from_the_first_to_the_last_unless_something_is_open() {
        let mut ends = Ends::default();
        for lit in [false, true, false, true, false] {
            ends.row(42.0);
            if lit {
                ends.lit();
            }
        }
        let peek = ends.peek(14.0, 30.0).expect("the lit rows");
        assert_eq!((peek.top, peek.foot), (14.0 + 42.0, 14.0 + 4.0 * 42.0));
        assert_eq!((peek.whole, peek.share), (14.0 + 5.0 * 42.0 + 30.0, 1.0));
        ends.picture(Key::from("picture"), true, 300.0, 0.1);
        assert_eq!(ends.peek(14.0, 30.0).expect("the picture").top, 14.0 + 4.0 * 42.0);
    }

    #[test]
    fn a_drawer_counts_as_open_from_the_start_and_as_gone_while_it_shuts() {
        let (drawer, picture) = (Key::from("drawer"), Key::from("picture"));
        let mut ends = Ends::default();
        // a quarter of it is there
        ends.row(42.0 + 15.5);
        ends.drawer(drawer, true, 62.0, 15.5);
        let peek = ends.peek(14.0, 30.0).unwrap();
        assert_eq!((peek.key, peek.top, peek.foot), (drawer, 14.0, 14.0 + 104.0));
        assert_eq!((peek.whole, peek.share), (14.0 + 104.0 + 30.0, 0.25));
        // the picture under it opens: both are one thing now
        ends.picture(picture, true, 300.0, 0.1);
        let both = ends.peek(14.0, 30.0).unwrap();
        assert!(both.key != drawer && both.key != picture);
        assert_eq!((both.top, both.foot, both.share), (14.0, 14.0 + 404.0, 0.1));
        // one that shuts takes nothing
        let mut ends = Ends::default();
        ends.row(42.0 + 30.0);
        ends.drawer(drawer, false, 62.0, 30.0);
        ends.row(42.0);
        assert_eq!(ends.foot, 84.0);
        assert_eq!(ends.peek(14.0, 30.0), None);
    }
}
