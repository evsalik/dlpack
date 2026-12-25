//! The small ring behind the name of what is still on its way.

use gpui::{AnyElement, App, div, prelude::*};

use crate::motion::Bez;
use crate::paint::painted;
use crate::scale::z;
use crate::state::{Key, Kit};
use crate::theme::{Fade, MID, WHITE, col, thinned};

const THERE: u64 = 0xc001;
const SEEN: u64 = 0xc002;

/// Once round.
const ROUND_MS: f64 = 1400.0;
/// It fades in this time when the thing has come.
const DONE_MS: f64 = 300.0;
const SIZE: f32 = 11.0;
const THICK: f32 = 1.3;
/// How strong the white of the ring is, under its running quarter.
const REST: f32 = 0.141;
/// From the name to the ring, in a full row and in a half one. A row puts what is behind its name
/// 4 px from it.
const FULL_GAP: f32 = 10.0 - 4.0;
const HALF_GAP: f32 = 8.0 - 4.0;

/// The ring behind a row's name while the row's mod is still being downloaded, with its width,
/// for `.after_name(..)` of a row. Ask for it in every picture. When the mod has come the ring
/// fades and its room stays, so that the notes beside it do not move. None if it was never there.
pub fn coming(row: Key, on: bool, half: bool, fade: Fade, cx: &App) -> Option<(AnyElement, f32)> {
    let kit = Kit::of(cx);
    let there = kit.tween(
        row.part(THERE),
        if on { 1.0 } else { 0.0 },
        DONE_MS,
        Bez::EASE,
        // it fades when it goes, and does not when it comes
        on,
    );
    kit.last_place(row.part(SEEN), on.then_some(0.0))?;
    let gap = if half { HALF_GAP } else { FULL_GAP };
    let ring = div().relative().w(z(gap + SIZE)).h(z(32.0));
    if there <= 0.001 {
        return Some((ring.into_any_element(), gap + SIZE));
    }
    let turn = kit.turn(ROUND_MS);
    let rest = fade.ink(thinned(col(WHITE), REST * there));
    let run = fade.ink(thinned(col(MID), there));
    let ring = ring.child(painted(move |b| {
        let (x, y, r) = (gap + SIZE / 2.0, 11.0 + SIZE / 2.0, (SIZE - THICK) / 2.0);
        b.circle(x, y, r, THICK, rest);
        b.quarter(x, y, r, THICK, turn, run);
    }));
    Some((ring.into_any_element(), gap + SIZE))
}
