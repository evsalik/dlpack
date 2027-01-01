//! The places of a picture: small words in its upper left corner that show the same setting somewhere
//! else in the game. A part of [`crate::GamePicture`].

use std::cell::Cell;
use std::rc::Rc;

use gpui::{
    AnyElement, App, Bounds, ElementId, IntoElement, MouseButton, Pixels, Role, SharedString, Toggled,
    Window, canvas, div, prelude::*,
};

use crate::paint::painted;
use crate::reader::Reader;
use crate::root::{Touch, ring, stop};
use crate::scale::{Place, z};
use crate::state::{Key, Kit};
use crate::text::{ARCHIVO_500, Type, text};
use crate::theme::{FILL, INK, MID, col, col_a, mix, thinned};

const PLATE: u64 = 0x91d1;
const FILLED: u64 = 0x91d2;
/// The first of the names' own keys.
const NAMES: u64 = 0x91e0;

/// The plate: how far from the picture's top and left, what is around its names, its corners.
const EDGE: f32 = 8.0;
const PAD: f32 = 2.0;
const ROUND: f32 = 8.0;
const BACK: u32 = 0x141414;
const BACK_ALPHA: f32 = 0.85;
/// A name: its height, what is left and right of it, the corners of the filled piece.
const HIGH: f32 = 24.0;
const SIDE: f32 = 10.0;
const PIECE_ROUND: f32 = 6.0;
const BETWEEN: f32 = 2.0;
/// The plate is no wider than this: the picture, less its edge on both sides.
const WIDEST: f32 = crate::GamePicture::WIDTH - 2.0 * EDGE;
/// What the open name leaves at least for each of the others.
const LEAST: f32 = 30.0;
const NAME_TYPE: Type = Type {
    family: ARCHIVO_500,
    size: 13.0,
    line: HIGH,
    even_figures: false,
};

type Pick = Rc<dyn Fn(usize, &mut Window, &mut App)>;

/// The names on a picture, and which of them is shown.
pub(crate) struct Places {
    pub names: Vec<SharedString>,
    pub open: usize,
    pub on_pick: Pick,
}

/// The key of one name of the picture `id`: [`Kit::hovered`] answers for it.
pub(crate) fn name_key(id: &ElementId, n: usize) -> Key {
    Key::new(id).part(NAMES + n as u64)
}

/// How wide each name's piece is, from how wide each would be: as it is while all fit, else every one
/// but the open one gets less, the longest first.
fn widths(natural: &[f32], open: usize) -> Vec<f32> {
    let others = natural.len().saturating_sub(1) as f32;
    let room = WIDEST - 2.0 * PAD - BETWEEN * others;
    if natural.iter().sum::<f32>() <= room {
        return natural.to_vec();
    }
    let mut out = natural.to_vec();
    let kept = natural.get(open).map_or(0.0, |w| w.min(room - LEAST * others));
    let mut left = room - kept;
    let mut rest: Vec<usize> = (0..natural.len()).filter(|n| *n != open).collect();
    rest.sort_by(|a, b| natural[*a].total_cmp(&natural[*b]));
    for (done, n) in rest.iter().enumerate() {
        // only what is cut goes to whole pixels: a name left as it is keeps its width, or it would be cut after all
        let share = left / (rest.len() - done) as f32;
        out[*n] = if natural[*n] <= share {
            natural[*n]
        } else {
            share.floor()
        };
        left -= out[*n];
    }
    if let Some(w) = out.get_mut(open) {
        *w = kept;
    }
    out
}

/// The room the words of a piece are held to, and shortened in: only where the piece is narrower than they are.
/// A piece as wide as its words is not: the layout rounds it to whole pixels, and "Taxi" came out as "T…".
fn held(natural: f32, width: f32) -> Option<f32> {
    (width < natural).then_some(width - 2.0 * SIDE)
}

/// The plate over the picture known by `key`. `covered` learns where a press is the plate's and not the
/// line's: the plate, and what lies between it and the picture's upper left corner.
pub(crate) fn plate(
    key: Key,
    id: &ElementId,
    places: Places,
    alpha: f32,
    covered: Rc<Cell<Option<Bounds<Pixels>>>>,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let kit = Kit::of(cx);
    let count = places.names.len();
    let open = places.open.min(count.saturating_sub(1));
    let natural: Vec<f32> = places
        .names
        .iter()
        .map(|name| kit.width(window, name, NAME_TYPE) + 2.0 * SIDE)
        .collect();
    let widths = widths(&natural, open);
    let mut lefts = Vec::with_capacity(count);
    let mut x = EDGE + PAD;
    for w in &widths {
        lefts.push(x);
        x += w + BETWEEN;
    }
    let wide = x - BETWEEN + PAD - EDGE;
    let tall = HIGH + 2.0 * PAD;
    let (l, r) = lefts.get(open).map_or((0.0, 0.0), |l| (*l, l + widths[open]));
    let (l, r) = kit.strip(key.part(FILLED), l, r);
    let back = thinned(col_a(BACK, BACK_ALPHA), alpha);
    let fill = thinned(col(FILL), alpha);
    let under = painted(move |b| {
        b.rounded(EDGE, EDGE, EDGE + wide, EDGE + tall, ROUND, back);
        b.rounded(l, EDGE + PAD, r, EDGE + PAD + HIGH, PIECE_ROUND, fill);
    });
    let focus = stop(key.part(PLATE), window, cx);
    // what a press or the pointer on the plate must not reach: the line under it
    let blocks = div()
        .absolute()
        .left(z(0.0))
        .top(z(0.0))
        .w(z(EDGE + wide))
        .h(z(EDGE + tall))
        .occlude()
        .cursor_pointer()
        .child(canvas(move |bounds, _, _| covered.set(Some(bounds)), |_, _, _, _| {}).size_full());
    let mut group = div()
        .id(("places", 0usize))
        .role(Role::RadioGroup)
        .aria_label(dlpack_words::t("Where"))
        .aria_size_of_set(count)
        .absolute()
        .left(z(0.0))
        .top(z(0.0))
        .w(z(EDGE + wide))
        .h(z(EDGE + tall))
        .child(under)
        .child(blocks);
    for (n, name) in places.names.iter().enumerate() {
        let k = name_key(id, n);
        let lit = kit.fade(k, if kit.hovered(k) { 1.0 } else { 0.0 });
        let chosen = kit.fade_keys(k.part(FILLED), if n == open { 1.0 } else { 0.0 });
        let colour = thinned(mix(col(MID), col(INK), lit.max(chosen)), alpha);
        // the piece takes presses from the top of the picture, the first one from its left edge too
        let from = if n == 0 { 0.0 } else { lefts[n] };
        let pick = places.on_pick.clone();
        let by_reader = places.on_pick.clone();
        let handle = focus.handle.clone();
        let mut one = div()
            .id(("place", n))
            .role(Role::RadioButton)
            .aria_label(name.clone())
            .aria_toggled(Toggled::from(n == open))
            .aria_position_in_set(n + 1)
            .absolute()
            .left(z(from))
            .top(z(0.0))
            .w(z(lefts[n] + widths[n] - from))
            .h(z(EDGE + PAD + HIGH))
            .occlude()
            .cursor_pointer()
            .child(
                text(name.clone(), NAME_TYPE, colour)
                    .absolute()
                    .left(z(lefts[n] - from + SIDE))
                    .when_some(held(natural[n], widths[n]), |d, room| d.w(z(room)).truncate())
                    .at(EDGE + PAD),
            )
            .touch(k, cx)
            .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                window.focus(&handle, cx);
                cx.stop_propagation();
            })
            .pressed_by_reader(move |window, cx| by_reader(n, window, cx))
            .on_click(move |_, window, cx| {
                if n != open {
                    pick(n, window, cx);
                }
            });
        if n == open {
            // the group is one stop, and this one is what is read
            one = one.aria_active_descendant();
        }
        group = group.child(one);
    }
    if focus.ring {
        group = group.child(
            div()
                .absolute()
                .left(z(lefts[open]))
                .top(z(EDGE + PAD))
                .w(z(widths[open]))
                .h(z(HIGH))
                .child(ring(PIECE_ROUND, 1.0)),
        );
    }
    let pick = places.on_pick;
    group
        .track_focus(&focus.handle)
        .reached(&focus.handle)
        .on_key_down(move |ev, window, cx| {
            if ev.keystroke.modifiers.modified() {
                return;
            }
            let Some(to) = after(&ev.keystroke.key, open, count) else {
                return;
            };
            cx.stop_propagation();
            if to != open {
                pick(to, window, cx);
            }
        })
        .into_any_element()
}

/// Which name a key goes to. Past the last one comes the first, as with choices.
fn after(key: &str, open: usize, count: usize) -> Option<usize> {
    let last = count.checked_sub(1)?;
    Some(match key {
        "left" | "up" => (open + last) % count,
        "right" | "down" => (open + 1) % count,
        "home" => 0,
        "end" => last,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_that_fit_are_left_whole() {
        assert_eq!(widths(&[60.0, 90.0], 0), [60.0, 90.0]);
        assert_eq!(widths(&[84.0, 84.0, 84.0], 2), [84.0, 84.0, 84.0]);
    }

    #[test]
    fn a_plate_too_wide_cuts_every_name_but_the_open_one() {
        // 488 less the edge and two gaps: 480 for the names
        assert_eq!(widths(&[300.0, 290.0, 40.0], 0), [300.0, 140.0, 40.0]);
        assert_eq!(widths(&[300.0, 290.0, 280.0], 1), [95.0, 290.0, 95.0]);
        // two of them: 482
        assert_eq!(widths(&[300.0, 290.0], 1), [192.0, 290.0]);
        // an open name as wide as the plate still leaves the others something to press
        assert_eq!(widths(&[600.0, 100.0, 100.0], 0), [420.0, 30.0, 30.0]);
    }

    #[test]
    fn a_name_left_whole_on_a_full_plate_keeps_its_exact_width() {
        let six = widths(&[150.3, 150.3, 150.3, 47.3, 150.3, 150.3], 0);
        assert_eq!(six[3], 47.3);
        assert!(six[1] < 150.3 && six[1] == six[1].floor(), "{six:?}");
    }

    #[test]
    fn six_long_names_fill_the_picture_s_width_and_no_more() {
        let six = widths(&[150.0, 148.0, 155.0, 160.0, 140.0, 152.0], 3);
        assert_eq!(six[3], 160.0);
        let all: f32 = six.iter().sum::<f32>() + 5.0 * BETWEEN + 2.0 * PAD;
        assert!(all <= 504.0 - 2.0 * EDGE && all > 480.0, "{all}");
        // short names are all whole: 450 of 488
        let short = [62.0, 88.0, 66.0, 136.0, 80.0];
        assert_eq!(widths(&short, 0), short);
    }

    #[test]
    fn a_name_that_has_its_room_is_never_asked_to_shorten() {
        // 47.3 px of piece can be laid out as 47: the words must not be held to it
        assert_eq!(held(47.3, 47.3), None);
        assert_eq!(held(150.0, 52.0), Some(52.0 - 2.0 * SIDE));
    }

    #[test]
    fn keys_go_round_the_names() {
        assert_eq!(after("right", 1, 2), Some(0));
        assert_eq!(after("left", 0, 3), Some(2));
        assert_eq!(after("home", 2, 3), Some(0));
        assert_eq!(after("end", 0, 3), Some(2));
        assert_eq!(after("a", 0, 3), None);
    }
}
