//! Every button in every state, on the panel and on the base under the heading.

use dlpack_kit::gpui::{Context, IntoElement, Render, Window, div, prelude::*, px, size};
use dlpack_kit::{BASE, Kit, Link, Look, MID, PANEL, Posed, Sign, Type, col, root, spot, text, z, zoom};

const WIDTH: f32 = 848.0;
const BAND: f32 = 264.0;
const LINE: f32 = 36.0;
const NAMES: [&str; 6] = [
    "At rest",
    "Pointer",
    "Pressed",
    "Keyboard",
    "Not possible",
    "After the press",
];

fn rows() -> [(&'static str, Look, &'static str); 5] {
    [
        ("Copy setup", Look::Does(Some(Sign::Copy)), "Copied"),
        ("Undo this install", Look::Does(Some(Sign::Undo)), ""),
        ("Change something", Look::Does(None), ""),
        ("Take me there", Look::Goes, ""),
        ("What they do", Look::Unfolds, "What they do"),
    ]
}

/// Paste, folder and bin, which the grid does not show.
fn others() -> [(&'static str, Look); 3] {
    [
        ("Paste setup", Look::Does(Some(Sign::Paste))),
        ("Open backup", Look::Does(Some(Sign::Folder))),
        ("Clean up", Look::Does(Some(Sign::Bin))),
    ]
}

#[derive(Default)]
pub struct Buttons;

impl Render for Buttons {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let kit = Kit::of(cx);
        kit.frame(window);
        let height = 2.0 * BAND + 16.0;
        let wanted = size(px((WIDTH * zoom()).round()), px((height * zoom()).round()));
        if window.viewport_size() != wanted {
            window.resize(wanted);
        }
        let mut page = root(window, cx).size_full().bg(col(BASE));
        for (band, ground) in [PANEL, BASE].into_iter().enumerate() {
            let top = band as f32 * BAND;
            page = page.child(spot(0.0, top, div().w(z(WIDTH)).h(z(BAND)).bg(col(ground))));
            for (n, name) in NAMES.iter().enumerate() {
                let x = 16.0 + n as f32 * 140.0;
                page = page.child(spot(x, top + 8.0, text(*name, Type::SMALL, col(MID))));
                for (r, (words, look, after)) in rows().into_iter().enumerate() {
                    let words = match n {
                        5 if after.is_empty() => continue,
                        5 => after,
                        _ => words,
                    };
                    let id = ("button", (band * 1000 + n * 10 + r) as u64);
                    let mut link = Link::new(id, words)
                        .look(look)
                        .off(n == 4)
                        .opens((look == Look::Unfolds).then_some(n == 5))
                        .lit(look == Look::Unfolds && n == 5)
                        .posed(match n {
                            1 => Some(Posed::Pointer),
                            2 => Some(Posed::Pressed),
                            3 => Some(Posed::Keyboard),
                            _ => None,
                        });
                    if band == 1 {
                        link = link.on_base().ty(Type::BODY);
                    }
                    if n == 5 && look == Look::Does(Some(Sign::Copy)) {
                        link = link.min_width(Link::width(&kit, window, "Copy setup", Type::SMALL, 0.0));
                    }
                    page = page.child(spot(x, top + 40.0 + r as f32 * LINE, link));
                }
            }
            let mut x = 16.0;
            for (words, look) in others() {
                let mut link = Link::new(("other", band as u64 * 10 + x as u64), words).look(look);
                if band == 1 {
                    link = link.on_base().ty(Type::BODY);
                }
                page = page.child(spot(x, top + 40.0 + 5.0 * LINE, link));
                x += Link::look_width(&kit, window, words, Type::SMALL, 0.0, look) + 8.0;
            }
        }
        page
    }
}
