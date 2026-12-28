//! `--exact`: a row whose picked choice opens a slider under it, in every state, and the sliders of the
//! same kind. Made-up data. The cards answer: a press on the picked choice opens and shuts, the knob,
//! the labels, the box and the keys move the value.

use dlpack_kit::gpui::{
    AnyElement, Context, ElementId, IntoElement, Render, SharedString, Window, div, prelude::*, px, size,
};
use dlpack_kit::{
    BASE, Best, Choice, ChoiceRow, Eye, GentlePanel, INK, Kit, LIGHT_HOVER, Label, MID, NumberBox, PANEL,
    Plates, Posed, Slider, SliderRow, Type, WHITE, col, col_a, root, spot, text, z, zoom,
};

const CARD: f32 = 560.0;
const PAD: f32 = 28.0;
const ROW: f32 = 504.0;
const DRAWER: f32 = 62.0;
/// Room over a card for what it shows.
const TITLE: f32 = 24.0;
const BETWEEN: f32 = 14.0;
const TRACK: f32 = 416.0;
/// The number that was refused.
const REFUSED: &str = "900";
/// The panel of a drawer reaches this far beside the row, as the light does: a ring at either end is
/// not cut.
const OUT: f32 = 10.0;
/// The light of a row on the panel, as one colour.
const LIT: u32 = 0x2c2c2c;

/// One row with its drawer.
#[derive(Clone, Copy)]
struct Kind {
    name: &'static str,
    eye: bool,
    /// Places of the slider, the last stop among them if it stands apart.
    places: usize,
    apart: Option<f32>,
    /// The number at the first place, what a step adds, and how it is written.
    from: f64,
    step: f64,
    decimals: usize,
    unit: &'static str,
    /// The named choices and their places, in order, and which is recommended.
    named: &'static [(&'static str, usize)],
    recommended: usize,
    /// Figures behind the recommended choice, and behind a value of one's own.
    gains: Option<(&'static str, &'static str)>,
    labels: &'static [(usize, &'static str, bool)],
}

const DRAW: Kind = Kind {
    name: "Draw distance",
    eye: true,
    places: 62,
    apart: Some(0.72),
    from: 6000.0,
    step: 100.0,
    decimals: 0,
    unit: "",
    named: &[("6000", 0), ("Game's own", 61)],
    recommended: 0,
    gains: Some(("about +4% FPS", "0 to +4% FPS")),
    labels: &[(0, "6000", false), (60, "12000", true), (61, "Game's own", false)],
};

const MOVEMENT: Kind = Kind {
    name: "Enemy movement",
    eye: false,
    places: 32,
    apart: None,
    from: 0.0,
    step: 1.0,
    decimals: 0,
    unit: " ms",
    named: &[("Exact", 0), ("Normal", 16), ("Smooth", 31)],
    recommended: 1,
    gains: None,
    labels: &[(0, "Exact", false), (16, "Normal", false), (31, "Smooth", false)],
};

const SMALL_THINGS: Kind = Kind {
    name: "Small things far away",
    eye: true,
    places: 17,
    apart: None,
    from: 0.8,
    step: 0.1,
    decimals: 1,
    unit: "",
    named: &[("Game's own", 0), ("Pack", 8), ("Most FPS", 16)],
    recommended: 1,
    gains: None,
    labels: &[
        (0, "Game's own 0.8", false),
        (8, "Pack 1.6", false),
        (16, "Most FPS 2.4", false),
    ],
};

struct Card {
    says: &'static str,
    kind: Kind,
    at: usize,
    /// What is in the game, where that is shown to differ.
    in_game: Option<usize>,
    open: bool,
    /// The pointer is on the picked choice.
    pointed: bool,
    /// The keyboard is on the knob.
    keyed: bool,
    /// A number out of reach has just been typed.
    refused: bool,
}

fn card(says: &'static str, kind: Kind, at: usize, open: bool) -> Card {
    Card {
        says,
        kind,
        at,
        in_game: None,
        open,
        pointed: false,
        keyed: false,
        refused: false,
    }
}

pub struct Exact {
    cards: Vec<Card>,
    voice: usize,
    /// The box of the refused number has been typed into.
    typed: bool,
}

impl Exact {
    pub fn new() -> Self {
        let cards = vec![
            card("At rest, as recommended", DRAW, 0, false),
            Card {
                pointed: true,
                ..card("Pointer on the picked choice", DRAW, 0, false)
            },
            Card {
                pointed: true,
                ..card("Opened with a click", DRAW, 0, true)
            },
            card("Dragged", DRAW, 15, true),
            card("At the right end: the game's own", DRAW, 61, true),
            card("Closed again, the value stays in the row", DRAW, 15, false),
            Card {
                in_game: Some(15),
                ..card("7500 is in the game, 6000 is picked again", DRAW, 0, true)
            },
            Card {
                keyed: true,
                ..card("By keyboard", DRAW, 15, true)
            },
            Card {
                refused: true,
                ..card("A typed number that is out of range", DRAW, 15, true)
            },
            card(
                "Fine steps with three labels, a value of one's own",
                MOVEMENT,
                24,
                true,
            ),
            card("Labels that carry their numbers", SMALL_THINGS, 12, true),
        ];
        Self {
            cards,
            voice: 9,
            typed: false,
        }
    }
}

fn number(kind: &Kind, place: usize) -> String {
    format!("{:.*}", kind.decimals, kind.from + kind.step * place as f64)
}

fn box_id(n: usize) -> ElementId {
    ("exact-box", n).into()
}

impl Exact {
    /// The choices of a card: the named ones, and one of its own for a value that is picked or in the
    /// game; and the place of each.
    fn choices(card: &Card) -> (Vec<Choice>, Vec<usize>) {
        let kind = &card.kind;
        let named = |place: usize| kind.named.iter().any(|(_, p)| *p == place);
        let mut places: Vec<usize> = kind.named.iter().map(|(_, p)| *p).collect();
        for place in [Some(card.at), card.in_game].into_iter().flatten() {
            if !named(place) && !places.contains(&place) {
                places.push(place);
            }
        }
        places.sort();
        let own_there = places.len() > kind.named.len();
        let recommended = kind.named[kind.recommended].1;
        let choices = places
            .iter()
            .map(|&place| {
                let name = kind.named.iter().find(|(_, p)| *p == place);
                let mut choice = match name {
                    Some((name, _)) => Choice::new(*name),
                    None => Choice::new(format!("{}{}", number(kind, place), kind.unit)).even(),
                };
                // with a value of one's own in the row only the picked plate shows its figure
                if let Some((best, own)) = kind.gains
                    && (place == card.at || !own_there)
                {
                    if place == recommended {
                        choice = choice.small(best);
                    } else if name.is_none() {
                        choice = choice.small(own);
                    }
                }
                choice
            })
            .collect();
        (choices, places)
    }

    fn drawer(&self, n: usize, card: &Card, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let kit = Kit::of(cx);
        let kind = card.kind;
        let slider = Slider::new(("exact-slider", n), kind.places)
            .width(TRACK)
            .at(card.at)
            .page(10);
        let slider = match kind.apart {
            Some(end) => slider.apart(end),
            None => slider,
        };
        let best = Best::At(slider.share_of(kind.named[kind.recommended].1));
        let ring = card.in_game.filter(|p| *p != card.at).map(|p| slider.share_of(p));
        let last = kind.places - 1 - usize::from(kind.apart.is_some());
        let stop = kind.apart.is_some() && card.at == kind.places - 1;
        let said = if stop {
            "Game's own".to_string()
        } else {
            format!("{}{}", number(&kind, card.at), kind.unit)
        };
        let slider = slider
            .best(Some(best))
            .in_game(ring)
            .lit(true)
            .called(kind.name)
            .value(said.clone())
            .ends(kind.from, kind.from + kind.step * last as f64)
            .labels(kind.labels.iter().map(|&(place, words, unnamed)| {
                let label = Label::new(place, words);
                if unnamed { label.unnamed() } else { label }
            }))
            .labels_hidden(card.refused)
            .posed(card.keyed.then_some(Posed::Keyboard))
            .on_slide(cx.listener(move |this, place: &usize, _, cx| {
                this.cards[n].at = *place;
                this.cards[n].refused = false;
                cx.notify();
            }))
            .on_digit(move |digit, window, cx| {
                NumberBox::type_into(&box_id(n), digit.to_string(), window, cx);
            });
        let shown = if stop { "Own".to_string() } else { said };
        let typed = NumberBox::new(box_id(n), shown)
            .width(64.0)
            .escape_reverts()
            .called(kind.name)
            .on_type(cx.listener(move |this, words: &str, _, cx| {
                // the reason goes as soon as something else is typed
                if words != REFUSED {
                    this.cards[n].refused = false;
                    cx.notify();
                }
            }))
            .on_done(cx.listener(move |this, words: &str, _, cx| {
                let card = &mut this.cards[n];
                let words: String = words
                    .chars()
                    .filter(|c| !c.is_whitespace() && c.is_ascii_digit() || *c == ',' || *c == '.')
                    .collect();
                if let Ok(v) = words.replace(',', ".").parse::<f64>() {
                    let place = ((v - kind.from) / kind.step).round();
                    let inside = v >= kind.from && v <= kind.from + kind.step * last as f64;
                    card.refused = !inside;
                    if inside {
                        card.at = place as usize;
                    }
                }
                cx.notify();
            }));
        let mut drawer = div()
            .relative()
            .flex_none()
            .w(z(ROW + 2.0 * OUT))
            .h(z(DRAWER))
            .child(spot(OUT, 9.0, slider))
            .child(spot(OUT + ROW - 64.0, 5.0, typed));
        if card.refused {
            let words = format!("{} to {} only", number(&kind, 0), number(&kind, last));
            let wide = kit.width(window, &words, Type::NOTE);
            drawer = drawer.child(spot(OUT + ROW - wide, 40.0, text(words, Type::NOTE, col(INK))));
        }
        drawer.into_any_element()
    }
}

impl Render for Exact {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let kit = Kit::of(cx);
        kit.frame(window);
        // the box of the refused card shows what was typed
        if !self.typed {
            self.typed = true;
            if let Some(n) = self.cards.iter().position(|c| c.refused) {
                NumberBox::type_into(&box_id(n), REFUSED, window, cx);
            }
        }

        let mut page = root(window, cx).size_full().relative().bg(col(BASE));
        let mut tops = [BETWEEN, BETWEEN];
        for n in 0..self.cards.len() {
            let column = usize::from(n >= 9);
            let left = BETWEEN + column as f32 * (CARD + BETWEEN);
            let top = tops[column];
            let card = &self.cards[n];
            let (choices, places) = Self::choices(card);
            let index = |place: usize| places.iter().position(|p| *p == place);
            let picked = index(card.at);
            let recommended = index(card.kind.named[card.kind.recommended].1);
            let in_game = card.in_game.and_then(index);
            let drawer_id = ElementId::from(("exact-drawer", n));
            let grown = GentlePanel::room(&kit, &drawer_id, card.open, DRAWER);
            let high = 7.0 + ChoiceRow::HEIGHT + grown + 7.0;

            let plates = Plates::new(("exact-pick", n))
                .choices(choices)
                .picked(picked)
                .recommended(recommended)
                .in_game(in_game)
                .tuning(card.open)
                .posed(card.pointed.then_some(Posed::Pointer))
                .on_tune(cx.listener(move |this, _: &usize, _, cx| {
                    this.cards[n].open = !this.cards[n].open;
                    this.cards[n].pointed = false;
                    cx.notify();
                }))
                .on_pick(cx.listener(move |this, i: &usize, _, cx| {
                    this.cards[n].at = places[*i];
                    this.cards[n].refused = false;
                    cx.notify();
                }));
            let mut row = ChoiceRow::new(("exact-row", n), card.kind.name, plates).unlit(card.open);
            if card.kind.eye {
                row = row.after_name(
                    Eye::new(("exact-eye", n), format!("Picture of {}", card.kind.name)),
                    Eye::WIDTH,
                );
            }
            let drawer = self.drawer(n, card, window, cx);
            let panel = GentlePanel::new(drawer_id, DRAWER)
                .open(card.open)
                .behind(LIT)
                .content(move |_| drawer);

            // row and drawer share one light; the pointer's card is lit as under the pointer
            let lit = card.open || card.pointed;
            let says: SharedString = card.says.into();
            page = page
                .child(spot(left, top, text(says, Type::SMALL, col(MID))))
                .child(spot(
                    left,
                    top + TITLE,
                    div().w(z(CARD)).h(z(high)).bg(col(PANEL)),
                ));
            if lit {
                let h = ChoiceRow::HEIGHT + grown - if card.open { 0.0 } else { 2.0 };
                page = page.child(spot(
                    left + PAD - OUT,
                    top + TITLE + 7.0,
                    div()
                        .w(z(ROW + 2.0 * OUT))
                        .h(z(h))
                        .rounded(z(9.0))
                        .bg(col_a(WHITE, LIGHT_HOVER)),
                ));
            }
            page = page.child(spot(left + PAD, top + TITLE + 7.0, row)).child(spot(
                left + PAD - OUT,
                top + TITLE + 7.0 + ChoiceRow::HEIGHT,
                div().w(z(ROW + 2.0 * OUT)).child(panel),
            ));
            tops[column] = top + TITLE + high + BETWEEN;
        }

        // a slider that stays in its row, with its box
        let steps = 16;
        let left = BETWEEN + CARD + BETWEEN;
        let top = tops[1];
        let percent = format!("{}%", 25 + 5 * self.voice);
        let slider = Slider::new("exact-voices", steps)
            .at(self.voice)
            .ends(25.0, 100.0)
            .on_slide(cx.listener(|this, place: &usize, _, cx| {
                this.voice = *place;
                cx.notify();
            }));
        let typed = NumberBox::new("exact-voices-box", percent.clone())
            .escape_reverts()
            .on_done(cx.listener(|this, words: &str, _, cx| {
                if let Ok(v) = words.trim().trim_end_matches('%').parse::<usize>()
                    && (25..=100).contains(&v)
                {
                    this.voice = (v - 25 + 2) / 5;
                }
                cx.notify();
            }));
        let voices = SliderRow::new("exact-voices-row", "Hero voices", slider.value(percent))
            .end(typed, NumberBox::WIDTH);
        page = page
            .child(spot(
                left,
                top,
                text("A slider in its row, with a box", Type::SMALL, col(MID)),
            ))
            .child(spot(
                left,
                top + TITLE,
                div().w(z(CARD)).h(z(56.0)).bg(col(PANEL)),
            ))
            .child(spot(left + PAD, top + TITLE + 7.0, voices));

        let high = tops[0].max(top + TITLE + 56.0 + BETWEEN);
        let wanted = size(
            px(((2.0 * CARD + 3.0 * BETWEEN) * zoom()).round()),
            px((high * zoom()).round()),
        );
        if window.viewport_size() != wanted {
            window.resize(wanted);
        }
        page
    }
}
