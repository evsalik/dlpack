//! The head of the window: the heading, the line under it, the FPS of what is picked, and the big button. In most
//! states of an install it is all there is.

use std::rc::Rc;

use dlpack_kit::gpui::{
    App, ElementId, IntoElement, RenderOnce, Rgba, SharedString, Window, div, prelude::*,
};
use dlpack_kit::motion::{Bez, WORD_MS, WORD_RISE};
use dlpack_kit::{
    ACCENT_INK, BASE, Fade, INK, Key, Kit, Link as KitLink, MID, Type, col, mix, said, screen, spot, text,
    thinned, tip, words as read, z, zoom,
};
use dlpack_model::Action;
use dlpack_model::action::{Cue, Focus};
use dlpack_model::flow::{Act, Link, LinkPiece, Look, MainView, Piece, State};
use dlpack_text::kit_look;
use dlpack_words::Lang;

use crate::button::{BUTTON_HEIGHT, GO, Go, OnAction};
use crate::lines::{Run, Word, balance, opened, set};
use crate::para::over;

/// The window's width and its side padding.
const WIDTH: f32 = 560.0;
const PAD: f32 = 28.0;
/// Between the words and the button.
const GAP: f32 = 24.0;
/// Above the heading, and above the button, which hangs a little lower so that it keeps its place under a longer
/// text.
const TOP: f32 = 14.0;
const BUTTON_TOP: f32 = TOP + 6.0;
/// Between the heading and the line under it.
const UNDER: f32 = 2.0;
/// Between words with an arrow, or a sentence and the words with an arrow that answer it.
const APART: f32 = 18.0;
/// Between two plates, between words and a plate, and between words with an arrow and a plate.
const BESIDE_PLATE: f32 = 8.0;
const AFTER_WORDS: f32 = 14.0;
const BESIDE_ARROW: f32 = 16.0;
/// How much further apart two lines stand when a plate is in one of them.
const PLATE_LINES: f32 = 4.0;
/// Before the FPS at the right end of the line.
const BEFORE_TOTAL: f32 = 14.0;
/// The room of "Could not copy", so that nothing moves while "Copy details" says how it went. In Russian the
/// longest of the three is "Copy details" itself.
fn copy_room() -> f32 {
    match dlpack_words::lang() {
        Lang::En => 6.9 * 13.0,
        Lang::Ru => 9.6 * 13.0,
    }
}
/// How far below its place a new heading sets out, and the one that tells of a new pack.
const RISE: f32 = 4.0;
const ARRIVED_RISE: f32 = 8.0;
const ARRIVED_MS: f64 = 1800.0;

/// How often each thing came into view with a movement of its own. The window keeps one of these and gives it every
/// `Effect::Cue`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Cues {
    pub heading: u64,
    pub arrived: u64,
    pub sub: u64,
    pub finished: u64,
}

impl Cues {
    pub fn note(&mut self, cue: Cue) {
        match cue {
            Cue::Heading => self.heading += 1,
            Cue::Arrived => self.arrived += 1,
            Cue::Sub => self.sub += 1,
            Cue::Finished => self.finished += 1,
            // the title bar's and the lists'
            Cue::Version | Cue::Swapped | Cue::Led => {}
        }
    }
}

/// The element id of a link in the line under the heading.
fn link_id(link: Link) -> ElementId {
    ElementId::Name(format!("head-link {link:?}").into())
}

/// What `Effect::Focus` means in the head: the key whose `Kit::focus_handle` gets the focus. None: not here.
pub fn focus_key(focus: Focus) -> Option<Key> {
    match focus {
        Focus::Go => Some(Key::new(&GO.into())),
        Focus::Link(link) => Some(Key::new(&link_id(link))),
        Focus::Tab(_) => None,
    }
}

enum Part {
    Words,
    /// A number that comes in when it changes.
    Tick,
    Link(LinkPiece),
}

/// The pieces as words to be set into lines. `apart`: a sentence and the link behind it stand apart, too.
fn words_of(pieces: &[Piece], apart: bool) -> (Vec<Part>, Vec<Word>) {
    let (mut parts, mut words) = (Vec::new(), Vec::new());
    put_words(pieces, apart, false, &mut parts, &mut words);
    keep_apart(&parts, &mut words);
    (parts, words)
}

/// A plate keeps its own distance from what stands before it, whether or not a space is written there.
fn keep_apart(parts: &[Part], words: &mut [Word]) {
    let look = |part: usize| match &parts[part] {
        Part::Link(link) => Some(link.look()),
        _ => None,
    };
    for i in 1..words.len() {
        let (before, part) = (words[i - 1].part, words[i].part);
        if before == part {
            continue;
        }
        let room = match (look(before), look(part)) {
            (Some(Look::Does(_)), Some(Look::Does(_))) => BESIDE_PLATE,
            (Some(Look::Does(_)), Some(_)) | (Some(_), Some(Look::Does(_))) => BESIDE_ARROW,
            (Some(Look::Does(_)), None) | (None, Some(Look::Does(_))) => AFTER_WORDS,
            _ => continue,
        };
        words[i].lead = room;
        words[i].space = false;
    }
}

fn put_words(pieces: &[Piece], apart: bool, together: bool, parts: &mut Vec<Part>, words: &mut Vec<Word>) {
    // whether a space ends the piece before, and whether a piece stands before this one at all
    let mut space = false;
    for (i, piece) in pieces.iter().enumerate() {
        let part = parts.len();
        let glued = together && i > 0;
        match piece {
            Piece::Text(t)
            | Piece::Strong(t)
            | Piece::Soft(t)
            | Piece::Day(t)
            | Piece::Warn(t)
            | Piece::Tick(t) => {
                let tick = matches!(piece, Piece::Tick(_));
                parts.push(if tick { Part::Tick } else { Part::Words });
                space |= t.starts_with(char::is_whitespace);
                // after a link that has no space behind it, a sentence stands as far off as another link
                let lead = if words.is_empty() || space || tick {
                    0.0
                } else {
                    APART
                };
                for (n, word) in t.split_whitespace().enumerate() {
                    words.push(Word {
                        space: space || n > 0,
                        lead: if n == 0 { lead } else { 0.0 },
                        glued,
                        ..Word::new(part, word)
                    });
                }
                space = t.ends_with(char::is_whitespace);
            }
            Piece::Link(link) => {
                let first = words.is_empty();
                words.push(Word {
                    space,
                    lead: if first || (space && !apart) { 0.0 } else { APART },
                    glued,
                    room: if link.act == Link::Details {
                        copy_room()
                    } else {
                        0.0
                    },
                    extra: kit_look(link.look()).extra(),
                    ..Word::new(part, link.label.clone())
                });
                parts.push(Part::Link(link.clone()));
                space = false;
            }
            Piece::One(l) | Piece::Line(l) => {
                let from = words.len();
                put_words(l, apart, true, parts, words);
                if let Some(first) = words.get_mut(from) {
                    first.space |= space;
                    first.lead = if from == 0 || (space && !apart) {
                        0.0
                    } else {
                        APART
                    };
                    first.glued = glued;
                }
                space = false;
            }
            Piece::Chip(c) => put_words(&c.pieces, apart, together, parts, words),
            Piece::Break => space = true,
        }
    }
}

/// The lines under the heading. Plates that would be torn apart, one beside the sentence and the next below it,
/// all go below it.
fn together(
    words: &[Word],
    room: f32,
    plate: impl Fn(usize) -> bool,
    measure: impl Fn(usize, &str) -> f32 + Copy,
) -> Vec<Vec<Run>> {
    let lines = set(words, room, measure);
    let torn = lines
        .iter()
        .filter(|line| line.iter().any(|run| plate(run.part)))
        .count()
        > 1;
    match words.iter().position(|w| plate(w.part)) {
        Some(first) if torn && first > 0 => {
            let mut lines = set(&words[..first], room, measure);
            lines.extend(set(&words[first..], room, measure));
            lines
        }
        _ => lines,
    }
}

/// Where everything in the head stands, in px of the design.
struct Layout {
    /// The room left of the button.
    left: f32,
    button: f32,
    heading: Vec<String>,
    parts: Vec<Part>,
    sub: Vec<Vec<Run>>,
    /// How far each of those lines stands below where lines of one height would put it.
    down: Vec<f32>,
    height: f32,
}

/// The FPS total, with figures of one width.
const TOTAL: Type = Type::NOTE_TIGHT.even();

/// The words of the total, and whether a piece is its number.
fn total_pieces(main: &MainView) -> impl Iterator<Item = (&String, bool)> {
    main.total.iter().filter_map(|p| match p {
        Piece::Tick(t) => Some((t, true)),
        Piece::Text(t) => Some((t, false)),
        _ => None,
    })
}

fn total_width(kit: &Kit, window: &Window, main: &MainView) -> f32 {
    total_pieces(main).map(|(t, _)| kit.width(window, t, TOTAL)).sum()
}

/// One line whatever it says: the name of a step and how long it takes change under the player's eyes.
fn on_one_line(main: &MainView) -> bool {
    main.state == State::Installing
}

fn sub_type(main: &MainView) -> Type {
    if on_one_line(main) && !main.waits {
        Type::BODY.even()
    } else {
        Type::BODY
    }
}

impl Layout {
    fn of(kit: &Kit, window: &Window, main: &MainView) -> Layout {
        let button = if main.button.hidden {
            0.0
        } else {
            Go::width(kit, window, &main.button)
        };
        let beside = if button > 0.0 { button + GAP } else { 0.0 };
        let left = WIDTH - 2.0 * PAD - beside;
        let heading = if on_one_line(main) {
            vec![main.heading.clone()]
        } else {
            balance(&main.heading, left, |t| kit.width(window, t, Type::HEADING))
        };
        let (parts, words) = words_of(&main.sub, main.state == State::Ask);
        let ty = sub_type(main);
        let total = total_width(kit, window, main);
        let room = left - if total > 0.0 { total + BEFORE_TOTAL } else { 0.0 };
        let room = if on_one_line(main) && !main.waits {
            f32::INFINITY
        } else {
            room
        };
        let measure = |part: usize, t: &str| {
            let ty = match &parts[part] {
                Part::Link(link) => KitLink::words_type(kit_look(link.look()), ty),
                _ => ty,
            };
            kit.width(window, t, ty)
        };
        let plate = |part: usize| matches!(&parts[part], Part::Link(l) if matches!(l.look(), Look::Does(_)));
        let sub = together(&words, room, plate, measure);
        let down = opened(&sub, plate, PLATE_LINES, PLATE_LINES);
        let text = heading.len() as f32 * Type::HEADING.line
            + UNDER
            + sub.len() as f32 * ty.line
            + down.last().copied().unwrap_or(0.0);
        Layout {
            left,
            button,
            heading,
            parts,
            sub,
            down,
            height: TOP + text.max(BUTTON_TOP - TOP + BUTTON_HEIGHT),
        }
    }
}

/// The words of the piece this run begins, over all its lines, and how many lines those are. None for a link, and
/// for a run that goes on with a piece.
fn sentence(at: &Layout, line: usize, run: &Run) -> Option<(String, usize)> {
    if !matches!(at.parts[run.part], Part::Words) {
        return None;
    }
    let same = |other: &&Run| other.part == run.part;
    if at.sub[..line].iter().flatten().any(|other| same(&other)) {
        return None;
    }
    let lines: Vec<&str> = at.sub[line..]
        .iter()
        .filter_map(|runs| runs.iter().find(same))
        .map(|run| run.text.as_str())
        .collect();
    Some((lines.join(" "), lines.len()))
}

/// How far something has come that came in for the `n`th time, 0 to 1. Asks for the pictures it needs.
fn coming(kit: &Kit, window: &Window, key: Key, n: u64, ms: f64) -> Option<f64> {
    let since = kit.since_change(key, n).filter(|since| *since < ms)?;
    window.request_animation_frame();
    Some(since / ms)
}

/// What a number was before, to know which way it went.
#[derive(Default)]
struct Counted {
    was: Option<f64>,
    up: bool,
    turns: u64,
}

/// The number in a text such as "3 changes", "+4.2%" or "−1%".
fn number(t: &str) -> Option<f64> {
    let digits: String = t
        .chars()
        .skip_while(|c| !c.is_ascii_digit())
        .take_while(|c| c.is_ascii_digit() || *c == '.')
        .collect();
    let n: f64 = digits.parse().ok()?;
    Some(if t.starts_with('\u{2212}') || t.starts_with('-') {
        -n
    } else {
        n
    })
}

/// How far a number has come that changed: its share, and from how far below its place (above: below 0). A number
/// that was not there before is simply there.
fn count(id: &'static str, n: Option<f64>, window: &mut Window, cx: &mut App) -> (f32, f32) {
    let kit = Kit::of(cx);
    let (turns, up) = window
        .use_keyed_state(id, cx, |_, _| Counted::default())
        .update(cx, |c, _| {
            if let (Some(was), Some(now)) = (c.was, n)
                && was != now
            {
                c.up = now > was;
                c.turns += 1;
            }
            c.was = n;
            (c.turns, c.up)
        });
    let share = coming(&kit, window, Key::from(id), turns, WORD_MS).map_or(1.0, |k| Bez::OUT.at(k));
    let from = if up { WORD_RISE } else { -WORD_RISE };
    (share as f32, from as f32)
}

/// The colour and the place of the heading: it rises 4 px when it says something else. One that tells of a new pack
/// comes in the accent, stands for a second and cools down.
fn heading_now(kit: &Kit, window: &Window, cues: Cues) -> (Rgba, f32) {
    let ink = col(INK);
    // a pack comes by itself: that shows whatever was pressed last, a key too
    let arrived = kit.since_turn(Key::from("head-arrived"), cues.arrived);
    if let Some(since) = arrived.filter(|since| *since < ARRIVED_MS) {
        window.request_animation_frame();
        let k = since / ARRIVED_MS;
        let there = Bez::OUT.at((k / 0.16).min(1.0)) as f32;
        let cool = ((k - 0.6) / 0.4).clamp(0.0, 1.0) as f32;
        let colour = thinned(mix(col(ACCENT_INK), ink, cool), there);
        return (colour, (1.0 - there) * ARRIVED_RISE);
    }
    let k = coming(kit, window, Key::from("head-heading"), cues.heading, WORD_MS);
    let there = k.map_or(1.0, |k| Bez::OUT.at(k)) as f32;
    (thinned(ink, there), (1.0 - there) * RISE)
}

/// The head, 560 wide, from the foot of the title bar down. Draws `View::main` in all ten states.
#[derive(IntoElement)]
pub struct Head {
    main: Rc<MainView>,
    cues: Cues,
    on: Option<OnAction>,
}

impl Head {
    pub fn new(main: Rc<MainView>) -> Self {
        Self {
            main,
            cues: Cues::default(),
            on: None,
        }
    }

    pub fn cues(mut self, cues: Cues) -> Self {
        self.cues = cues;
        self
    }

    /// Gets what the button and the links ask for; `cx.listener` fits.
    pub fn on(mut self, on: impl Fn(&Action, &mut Window, &mut App) + 'static) -> Self {
        self.on = Some(Rc::new(on));
        self
    }

    /// How high it is. A longer text makes it higher, the button keeps its place.
    pub fn height(kit: &Kit, window: &Window, main: &MainView) -> f32 {
        Layout::of(kit, window, main).height
    }

    /// The room under it: above the tabs, above a panel that stands without tabs, or above the window's foot.
    pub fn room_below(main: &MainView, panel: bool) -> f32 {
        match (main.tabs, panel) {
            (true, _) => 14.0,
            (false, true) => 24.0,
            (false, false) => 28.0,
        }
    }
}

impl RenderOnce for Head {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let kit = Kit::of(cx);
        let main = self.main.clone();
        let at = Layout::of(&kit, window, &main);
        let mut head = div().relative().flex_none().w(z(WIDTH)).h(z(at.height));

        let (colour, down) = heading_now(&kit, window, self.cues);
        let high = at.heading.len() as f32 * Type::HEADING.line;
        let whole = read("head-heading", main.heading.clone()).heading().told();
        head = head.child(over((PAD, TOP), (at.left, high), whole));
        for (i, line) in at.heading.iter().enumerate() {
            let y = TOP + i as f32 * Type::HEADING.line + down;
            let mut line = text(line.clone(), Type::HEADING, colour);
            if on_one_line(&main) {
                // one line for every step, whatever it is called: nothing under it moves
                line = line.w(z(at.left)).truncate();
            }
            head = head.child(spot(PAD, y, line));
        }

        let under = TOP + at.heading.len() as f32 * Type::HEADING.line + UNDER;
        let ty = sub_type(&main);
        let k = coming(&kit, window, Key::from("head-sub"), self.cues.sub, WORD_MS);
        let there = k.map_or(1.0, |k| Bez::OUT.at(k)) as f32;
        let fade = Fade::new(there, BASE);
        let under_now = under + (1.0 - there) * RISE;
        let plain = fade.ink(col(if main.state == State::Done { INK } else { MID }));
        let changes = main.sub.iter().find_map(|p| match p {
            Piece::Link(l) if l.act == Link::Plan => number(&l.label),
            _ => None,
        });
        let changes = count(
            "head-changes",
            changes.filter(|_| main.state == State::Ready),
            window,
            cx,
        );
        let top = |i: usize| i as f32 * ty.line + at.down[i];
        let has_link = |line: &Vec<Run>| line.iter().any(|run| matches!(at.parts[run.part], Part::Link(_)));
        let tops: Vec<f32> = (0..at.sub.len())
            .filter(|i| has_link(&at.sub[*i]))
            .map(top)
            .collect();
        for (i, line) in at.sub.iter().enumerate() {
            for run in line {
                // a sentence is read out where it begins, in one go, also when it goes on in the next line
                if let Some((whole, lines)) = sentence(&at, i, run) {
                    let whole = read(("head-sub", run.part), whole).told();
                    let place = (PAD + run.x, under + i as f32 * ty.line);
                    let size = (at.left - run.x, lines as f32 * ty.line);
                    head = head.child(over(place, size, whole));
                }
                let words: SharedString = run.text.clone().into();
                let (x, y) = (PAD + run.x, under_now + top(i));
                let Part::Link(link) = &at.parts[run.part] else {
                    head = head.child(spot(x, y, text(words, ty, plain)));
                    continue;
                };
                let act = link.act;
                let look = kit_look(link.look());
                let mut link = KitLink::new(link_id(act), words.clone())
                    .look(look)
                    .on_base()
                    .ty(ty)
                    .among(top(i), &tops)
                    .lit(link.expanded == Some(true))
                    .opens(link.expanded)
                    .fade(fade);
                if act == Link::Details {
                    link = link.min_width(copy_room());
                }
                if act == Link::Plan {
                    let letters = words.chars().take_while(char::is_ascii_digit).count();
                    link = link.coming(letters, changes.0, changes.1);
                }
                if let Some(on) = self.on.clone() {
                    link = link.on_click(move |_, window, cx| on(&Action::Flow(Act::Link(act)), window, cx));
                }
                head = head.child(spot(x, y, link));
            }
        }

        let ticks = total_pieces(&main).find(|(_, is_number)| *is_number);
        let ticks = ticks.and_then(|(t, _)| number(t));
        // "about the same FPS" is a number as well: 0
        let total = count(
            "head-fps",
            ticks.or((!main.total.is_empty()).then_some(0.0)),
            window,
            cx,
        );
        if !main.total.is_empty() {
            let width = total_width(&kit, window, &main);
            let mut line = div()
                .id("head-total")
                .relative()
                .w(z(width))
                .h(z(TOTAL.line))
                .tooltip(tip(main.total_tip.clone()));
            let whole: String = total_pieces(&main).map(|(words, _)| words.as_str()).collect();
            let whole = said([whole.trim(), &main.total_tip]);
            line = line.child(read("head-total-read", whole));
            let mut x = 0.0;
            for (words, is_number) in total_pieces(&main) {
                let (there, from) = if is_number { total } else { (1.0, 0.0) };
                let colour = thinned(col(MID), there);
                line = line.child(spot(x, (1.0 - there) * from, text(words.clone(), TOTAL, colour)));
                x += kit.width(window, words, TOTAL);
            }
            // on the baseline of the line before it
            let y = under + Type::BODY.beside(TOTAL, zoom() * screen());
            head = head.child(spot(PAD + at.left - width, y, line));
        }

        if at.button > 0.0 {
            let mut go = Go::new(&main);
            if let Some(on) = self.on {
                go = go.on(on);
            }
            head = head.child(spot(WIDTH - PAD - at.button, BUTTON_TOP, go));
        }
        head
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(pieces: &[Piece], apart: bool, width: f32) -> Vec<Vec<(String, f32)>> {
        let (_, words) = words_of(pieces, apart);
        let lines = set(&words, width, |_, t| t.chars().count() as f32 * 6.0);
        let run = |r: &Run| (r.text.clone(), r.x);
        lines.iter().map(|l| l.iter().map(run).collect()).collect()
    }

    #[test]
    fn words_with_an_arrow_stand_18_px_apart() {
        let two = [
            Piece::link(Link::Changes, "What's new"),
            Piece::link(Link::Plan, "3 changes"),
        ];
        assert_eq!(
            at(&two, false, 400.0),
            [[("What's new".into(), 0.0), ("3 changes".into(), 90.0)]]
        );
        // a sentence without a space at its end is one of them
        let two = [
            Piece::text("Install adds them."),
            Piece::link(Link::Plan, "3 changes"),
        ];
        assert_eq!(at(&two, false, 400.0)[0][1].1, 18.0 * 6.0 + 18.0);
    }

    #[test]
    fn a_link_goes_on_with_its_sentence_but_not_in_a_question() {
        let line = [
            Piece::text("The install then starts by itself. "),
            Piece::link(Link::Hold, "Install later"),
        ];
        // the plate stands 14 px off, space or none
        let end = 34.0 * 6.0;
        assert_eq!(at(&line, false, 900.0)[0][1].1, end + AFTER_WORDS);
        assert_eq!(at(&line, true, 900.0)[0][1].1, end + AFTER_WORDS);
    }

    #[test]
    fn the_ways_out_stay_together() {
        let line = [
            Piece::text("Close Deadlock, then try again. "),
            Piece::One(vec![
                Piece::link(Link::Log, "Open log"),
                Piece::link(Link::Details, "Copy details"),
            ]),
        ];
        // on one line they go on with the sentence
        assert_eq!(at(&line, false, 900.0)[0][1].1, 31.0 * 6.0 + AFTER_WORDS);
        let lines = at(&line, false, 300.0);
        assert_eq!(lines.len(), 2);
        assert_eq!(
            lines[1],
            [("Open log".into(), 0.0), ("Copy details".into(), 76.0)]
        );
        // nothing to click: no line of its own for it
        assert_eq!(
            at(&[line[0].clone(), Piece::One(Vec::new())], false, 300.0).len(),
            1
        );
    }

    #[test]
    fn plates_that_do_not_all_fit_beside_the_sentence_go_below_it() {
        let line = [
            Piece::text("A mod file was in use. "),
            Piece::link(Link::Undo, "Undo this install"),
            Piece::link(Link::Copy, "Copy details"),
        ];
        let (parts, words) = words_of(&line, false);
        let plate = |part: usize| matches!(&parts[part], Part::Link(_));
        let measure = |_: usize, t: &str| t.chars().count() as f32 * 6.0;
        let text = |line: &Vec<Run>| line.iter().map(|r| r.text.clone()).collect::<Vec<_>>();
        let narrow = together(&words, 300.0, plate, measure);
        assert_eq!(narrow.len(), 2);
        assert_eq!(text(&narrow[1]), ["Undo this install", "Copy details"]);
        // room for all of it: one line
        assert_eq!(together(&words, 900.0, plate, measure).len(), 1);
    }

    #[test]
    fn numbers_are_read_from_their_words() {
        assert_eq!(number("3 changes from recommended"), Some(3.0));
        assert_eq!(number("+4.2%"), Some(4.2));
        assert_eq!(number("\u{2212}1%"), Some(-1.0));
        assert_eq!(number("What's new"), None);
    }

    #[test]
    fn every_cue_is_counted_for_itself() {
        let mut cues = Cues::default();
        cues.note(Cue::Heading);
        cues.note(Cue::Heading);
        cues.note(Cue::Finished);
        cues.note(Cue::Swapped);
        let want = Cues {
            heading: 2,
            finished: 1,
            ..Cues::default()
        };
        assert_eq!(cues, want);
    }
}
