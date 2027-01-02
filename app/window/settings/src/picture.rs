//! The eye behind the name of a row, and the picture of the game it opens under the row.

use std::sync::Arc;

use dlpack_kit::gpui::{AnyElement, App, ElementId, RenderImage, Window, div, prelude::*};
use dlpack_kit::{Eye, Fade, GamePicture, GentlePanel, Key, Kit, Side, z, zoom};
/// What the pictures of a row are called in the list of pictures.
pub(crate) use dlpack_model::picture_folder as folder;
use dlpack_model::view::{Places, RowKey, RowView, Sides};
use dlpack_model::{Action, Val};
use dlpack_pictures::{Album, Pixels, Shown};
use dlpack_words::tf;

use crate::Send;
use crate::row::{Draw, part};

/// Above and below a picture.
const OVER: f32 = 5.0;
const UNDER: f32 = 10.0;
/// Between two things behind a name.
const GAP: f32 = 4.0;
/// The eye of a row that waits has no plate, and what is behind it comes closer by this, as on the page:
/// "needs Low detail map" and the choices of Snow leave no more.
const NO_PLATE: f32 = 10.0;

/// The field of view has one picture, taken at its widest. A smaller number shows a smaller part
/// of its middle, as much smaller in width as in height: measured in the game.
const FOV: &str = "fov";
const WIDEST: &str = "3";
const WIDEST_FOV: f64 = 3.0;
const NARROWEST_FOV: f64 = 1.6;

/// Whether an eye is there is remembered beside its id.
const THERE: u64 = 0x5e02;

/// The eye of a row, so that the keyboard can be put on it.
pub fn eye_id(key: &RowKey) -> ElementId {
    part(key, "eye")
}

fn panel_id(key: &RowKey) -> ElementId {
    part(key, "picture")
}

/// The eye the window draws on this row, and whether it is open. A half row has it like a full one.
pub(crate) fn drawn_eye(row: &RowView) -> Option<bool> {
    row.eye.filter(|_| folder(&row.key).is_some())
}

/// How many times as large as the frame the picture of this field of view is.
fn closer(fov: &Val) -> f32 {
    let Val::Num(fov) = fov else { return 1.0 };
    (WIDEST_FOV / fov.clamp(NARROWEST_FOV, WIDEST_FOV)) as f32
}

/// The place of a picture in pixels of the screen, `large` times the frame.
fn pixels(large: f64, window: &Window) -> Pixels {
    let on_screen = |v: f64| (v * f64::from(zoom() * window.scale_factor())).round() as u32;
    (
        on_screen(f64::from(GamePicture::WIDTH) * large),
        on_screen(f64::from(GamePicture::height(window)) * large),
    )
}

/// What the eye of a row and something `other` wide behind it take of the name's line, with the 4 px before them.
pub fn behind_room(row: &RowView, other: Option<f32>) -> f32 {
    let wide = match drawn_eye(row) {
        Some(_) => Some(behind_width(row.waits, other.unwrap_or(0.0))),
        None => other,
    };
    wide.map_or(0.0, |wide| 4.0 + wide)
}

/// How wide the eye of a row and something `other` wide behind it are together.
pub fn behind_width(waits: bool, other: f32) -> f32 {
    let eye = if waits { Eye::WIDTH - NO_PLATE } else { Eye::WIDTH };
    eye + if other > 0.0 { GAP + other } else { 0.0 }
}

/// Shuts gently and keeps the height of both together, if another picture opens in this very
/// drawing. Before the rows are drawn.
pub fn one_for_another(rows: &[RowView], kit: &Kit, window: &mut Window, cx: &mut App) {
    let open = rows.iter().find(|row| row.eye == Some(true));
    let open = open.map(|row| row.key.clone());
    let last = window.use_keyed_state("settings-picture", cx, |_, _| None::<RowKey>);
    let was = last.update(cx, |last, _| std::mem::replace(last, open.clone()));
    if let (Some(was), Some(open)) = (was, open)
        && was != open
    {
        kit.make_room(Key::new(&panel_id(&was)));
    }
}

/// Escape: shuts the open picture and puts the keyboard on its eye. False if none is open.
pub fn escape(rows: &[RowView], send: &Send, window: &mut Window, cx: &mut App) -> bool {
    // an open drawer shuts first: that is the model's to do
    if rows.iter().any(crate::tune::is_open) {
        return false;
    }
    let Some(row) = rows.iter().find(|row| row.eye == Some(true)) else {
        return false;
    };
    let eye = Kit::of(cx).focus_handle(Key::new(&eye_id(&row.key)), cx);
    eye.focus(window, cx);
    send(Action::Peek(row.key.clone()), window, cx);
    true
}

impl Draw<'_> {
    /// What stands right behind the name of a row: its eye, then `other`. `free` is left behind the eye's plate
    /// before a choice begins; in a row that is a switch nothing else is pressed.
    pub fn behind_name(
        &mut self,
        row: &RowView,
        other: Option<(AnyElement, f32)>,
        free: Option<f32>,
    ) -> Option<(AnyElement, f32)> {
        let Some(eye) = self.eye(row, free) else {
            return other;
        };
        let at = |left: f32| div().absolute().left(z(left)).top(z(0.0));
        let both = div().relative().h(z(32.0));
        let width = behind_width(row.waits, other.as_ref().map_or(0.0, |(_, wide)| *wide));
        let both = match other {
            Some((other, wide)) => both.child(at(width - wide).w(z(wide)).h(z(32.0)).child(other)),
            None => both,
        };
        let both = both.w(z(width)).child(at(0.0).child(eye));
        Some((both.into_any_element(), width))
    }

    fn eye(&mut self, row: &RowView, free: Option<f32>) -> Option<Eye> {
        let id = eye_id(&row.key);
        // asked for without an eye too: one that comes while its row is there fades in
        let there = if row.eye.is_some() { 1.0 } else { 0.0 };
        let there = self.kit.fade(Key::new(&id).part(THERE), there);
        let open = drawn_eye(row)?;
        let (send, key) = (self.send.clone(), row.key.clone());
        let fade = Fade {
            share: self.fade.share * there,
            ..self.fade
        };
        let eye = Eye::new(id, tf!("See {name} in the game", name = row.name))
            .open(open)
            .waiting(row.waits)
            .free(free)
            .fade(fade)
            .on_press(move |window, cx| send(Action::Peek(key.clone()), window, cx));
        Some(eye)
    }

    /// The picture under a row, with the height it takes now. It has to be asked for in every
    /// drawing, also for a row that is hidden: a picture that shuts goes on without its row.
    pub fn picture(&mut self, row: &RowView) -> Option<(f32, AnyElement)> {
        folder(&row.key)?;
        let open = drawn_eye(row) == Some(true);
        let tall = OVER + GamePicture::height(self.window) + UNDER;
        let id = panel_id(&row.key);
        let room = GentlePanel::room(&self.kit, &id, open, tall);
        // what a picture showed is still drawn while it shuts because it has gone from this PC. One that
        // shuts keeps its place too: the model is back at the first one by then
        let last = self
            .window
            .use_keyed_state(part(&row.key, "sides"), self.cx, |_, _| {
                None::<(Sides, Option<Places>)>
            });
        if let Some(sides) = row.sides.as_ref().filter(|_| open || room <= 0.0) {
            last.update(self.cx, |last, _| {
                *last = Some((sides.clone(), row.places.clone()))
            });
        }
        let (sides, places) = last.read(self.cx).clone()?;
        self.ends.picture(Key::new(&id), open, tall, room / tall);
        if room <= 0.0 {
            if self.on_eye(&row.key) {
                // read now, they are there when the eye is pressed
                self.sides(&sides);
            }
            return None;
        }
        let picture = self.drawn(row, sides, places);
        let share = self.fade.share;
        let panel = GentlePanel::new(id, tall).open(open).content(move |reveal| {
            let picture = picture.alpha(reveal.alpha as f32 * share);
            div().pt(z(OVER)).child(picture)
        });
        Some((room, panel.into_any_element()))
    }

    /// Whether the pointer or the keyboard is on the eye of this row.
    fn on_eye(&mut self, key: &RowKey) -> bool {
        let key = Key::new(&eye_id(key));
        self.kit.hovered(key)
            || self.kit.walking() && self.kit.focus_handle(key, self.cx).is_focused(self.window)
    }

    fn drawn(&mut self, row: &RowView, sides: Sides, places: Option<Places>) -> GamePicture {
        // one id for every place of a row: the line stays where it is
        let id = part(&row.key, "game");
        let mut both = self.sides(&sides);
        let mut name = row.name.clone();
        if let Some(places) = &places {
            // the pictures of the name under the pointer are read before it is pressed
            if let Some(folder) = GamePicture::pointed_place(&self.kit, &id, places.names.len())
                .and_then(|n| places.folders.get(n))
            {
                self.sides(&Sides {
                    folder: folder.clone(),
                    ..sides.clone()
                });
            }
            // the two come together: until both are read the two before them stay
            if sides.right.is_some() && both.iter().any(Option::is_none) {
                both = [None, None];
            }
            if let Some(place) = places.names.get(places.open) {
                name = format!("{name}, {place}");
            }
        }
        let [left, right] = both;
        let left = Side::new(left, sides.left_words);
        let picture = if sides.right.is_some() {
            let name = tf!("{name}, before and after", name = name);
            GamePicture::new(id, name, left)
                .against(Side::new(right, sides.right_words))
                .start(sides.line)
        } else {
            let alone = GamePicture::new(id, name, left);
            if sides.folder == FOV {
                alone.closer(closer(&sides.left))
            } else {
                alone.beside(sides.right_words)
            }
        };
        match places {
            Some(places) => {
                let (send, key) = (self.send.clone(), row.key.clone());
                picture.places(places.names, places.open, move |n, window, cx| {
                    send(Action::Place(key.clone(), n), window, cx);
                })
            }
            None => picture,
        }
    }

    /// The pictures of both sides, as far as they have been read.
    fn sides(&mut self, sides: &Sides) -> [Option<Arc<RenderImage>>; 2] {
        let folder = &sides.folder;
        let Some(album) = Album::of(self.cx) else {
            return [None, None];
        };
        let (window, cx) = (&*self.window, &*self.cx);
        let read =
            |choice: &str, large: f64| match album.picture(folder, choice, pixels(large, window), window, cx)
            {
                Shown::Here(picture) => Some(picture),
                Shown::Coming | Shown::None => None,
            };
        if folder == FOV {
            // as large as the smallest number needs it, so it is read once for all of them
            return [read(WIDEST, WIDEST_FOV / NARROWEST_FOV), None];
        }
        let right = sides.right.as_ref();
        [
            read(&sides.left.to_string(), 1.0),
            right.and_then(|right| read(&right.to_string(), 1.0)),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::row::id;

    #[test]
    fn the_field_of_view_is_cut_out_of_the_widest_picture() {
        assert_eq!(closer(&Val::Num(3.0)), 1.0);
        assert_eq!(closer(&Val::Num(2.4)), 1.25);
        assert_eq!(closer(&Val::Num(1.6)), 1.875);
        // the box takes nothing beyond the ends, and the picture shows nothing beyond its edges
        assert_eq!(closer(&Val::Num(9.0)), 1.0);
        assert_eq!(closer(&Val::Num(0.0)), 1.875);
    }

    #[test]
    fn a_mod_has_its_pictures_under_its_name() {
        assert_eq!(folder(&RowKey::Mod("HUD++".into())).as_deref(), Some("mod-hud"));
        assert_eq!(folder(&RowKey::Setting("light".into())).as_deref(), Some("light"));
        assert_eq!(folder(&RowKey::SolNote), None);
        assert_ne!(
            eye_id(&RowKey::Mod("light".into())),
            eye_id(&RowKey::Setting("light".into()))
        );
        assert_ne!(id(&RowKey::SolNote), eye_id(&RowKey::SolNote));
    }
}
