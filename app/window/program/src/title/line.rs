//! What the title bar says about updates, in front of the round arrow. News fades in, good news fades away once
//! it has been read, and while something is downloaded only the number changes.

use dlpack_kit::gpui::{App, Window, div, prelude::*};
use dlpack_kit::motion::{Bez, WORD_MS};
use dlpack_kit::{BASE, Fade, Key, Kit, Link, Look, MID, Place, Placed, Type, col, text, words as told, z};
use dlpack_model::Action;
use dlpack_model::flow::text::{Piece, plain};
use dlpack_model::flow::{Act, Link as Linked, MainView, State};
use dlpack_text::kit_look;

use crate::screen::Send;

const LINE: Type = Type::SMALL;
/// How long the line takes to fade once it has been read, ms.
const BYE_MS: f64 = 300.0;
/// Where the words end: 4 px before the arrow's button.
const END: f32 = 430.0;
/// Between the version and the line there is at least this much room.
const APART: f32 = 8.0;
/// The plate behind a link with an arrow reaches this far beside it: the bar must not take a press there for
/// itself. The arrow's button begins 4 px right of the line.
const BEHIND: (f32, f32) = (8.0, 4.0);
/// The room of "100%", so that the words before it stand still.
const SHARE_ROOM: f32 = 2.66 * LINE.size;
/// The one sentence that says the same in fewer words when it does not fit beside a long version.
const LONG: &str = "You have the latest pack,";
const SHORT: &str = "Latest pack,";

/// What was said last, and when it came.
#[derive(Default)]
pub struct Said {
    last: Option<Last>,
    /// When it came as news and began to fade in.
    came: Option<f64>,
}

struct Last {
    up: String,
    state: State,
    words: String,
    bye: bool,
}

/// The words of the line without the share of a download, which is no news.
fn words(main: &MainView) -> String {
    let all = plain(&main.title.line);
    match split_share(main) {
        Some((words, _)) => words.to_string(),
        None => all,
    }
}

/// "New app version " and "47%".
fn split_share(main: &MainView) -> Option<(&str, &str)> {
    match main.title.line.as_slice() {
        [Piece::Text(line)] if main.title.up == "downloading" && line.ends_with('%') => {
            Some(line.split_at(line.rfind(' ')? + 1))
        }
        _ => None,
    }
}

impl Said {
    /// `keys`: the last thing pressed was a key, then news is there at once.
    pub fn heard(&mut self, main: &MainView, now: f64, keys: bool) {
        let next = Last {
            up: main.title.up.clone(),
            state: main.state,
            words: words(main),
            bye: main.title.bye,
        };
        // when an install begins or ends the line is said anew, and that is no news about updates
        let news = self.last.as_ref().is_some_and(|last| {
            last.state == next.state
                && (last.up != next.up || last.words != next.words || last.bye && !next.bye)
        });
        if news {
            self.came = (!keys && !next.words.is_empty()).then_some(now);
        }
        self.last = Some(next);
    }

    /// How far news has faded in, 0 to 1. None: it is all there.
    fn coming(&self, now: f64) -> Option<f32> {
        let share = (now - self.came?) / WORD_MS;
        (share < 1.0).then(|| Bez::OUT.at(share.max(0.0)) as f32)
    }
}

/// Words of the line that stand together.
#[derive(Clone, Debug, PartialEq)]
struct Part {
    words: String,
    /// The words before they were cut, for a screen reader.
    whole: String,
    link: Option<Linked>,
    /// How that link looks.
    look: Option<Look>,
    /// The share of a download: its figures are all as wide as each other.
    share: bool,
    /// How much room it has. The words are at its left end, or behind a plate's edge.
    room: f32,
}

/// The line in its parts, no wider than `room`. `width` measures words, with figures of one width or not.
fn set(main: &MainView, room: f32, width: impl Fn(&str, bool) -> f32) -> Vec<Part> {
    let part = |words: &str, link: Option<(Linked, Look)>| Part {
        words: words.to_string(),
        whole: words.trim().to_string(),
        link: link.map(|(act, _)| act),
        look: link.map(|(_, look)| look),
        share: false,
        room: width(words, false) + link.map_or(0.0, |(_, look)| look.extra()),
    };
    let mut parts = Vec::new();
    if let Some((words, share)) = split_share(main) {
        parts.push(part(words, None));
        parts.push(Part {
            words: share.to_string(),
            whole: share.to_string(),
            link: None,
            look: None,
            share: true,
            room: width(share, true).max(SHARE_ROOM),
        });
    } else {
        flat(&main.title.line, &mut |piece| {
            parts.push(match piece {
                Piece::Link(link) => {
                    // "Pack 6.7.0 is ready" leads back to the settings, though "Change something" is a plate
                    let look = match link.act {
                        Linked::Again => Look::Goes,
                        _ => kit_look(link.look()),
                    };
                    part(&link.label, Some((link.act, look)))
                }
                other => part(&plain(std::slice::from_ref(other)), None),
            });
        });
    }
    let all = |parts: &[Part]| parts.iter().map(|part| part.room).sum::<f32>();
    if all(&parts) > room
        && let [one] = parts.as_mut_slice()
        && let Some(pack) = one.words.strip_prefix(LONG)
    {
        *one = part(&format!("{SHORT}{pack}"), None);
    }
    let over = all(&parts) - room;
    if over > 0.0
        && let Some(first) = parts.first_mut()
    {
        // only the words are cut: the plate or the arrow keep their room
        let extra = first.look.map_or(0.0, Look::extra);
        let left = first.room - extra - over;
        first.words = cut(&first.words, left, |words| width(words, false));
        first.room = width(&first.words, false) + extra;
    }
    parts
}

/// The pieces of a line one after the other, those inside others too.
fn flat(pieces: &[Piece], out: &mut impl FnMut(&Piece)) {
    for piece in pieces {
        match piece {
            Piece::One(inner) | Piece::Line(inner) => flat(inner, out),
            Piece::Chip(chip) => flat(&chip.pieces, out),
            other => out(other),
        }
    }
}

/// As much of the words as fits, and "…".
fn cut(words: &str, room: f32, width: impl Fn(&str) -> f32) -> String {
    let ends = words.char_indices().map(|(at, _)| at).rev();
    ends.map(|at| format!("{}\u{2026}", words[..at].trim_end()))
        .find(|short| width(short) <= room)
        .unwrap_or_default()
}

/// `title_end`: where the version ends, px of the design. None while there is nothing to see.
pub fn line(
    said: &Said,
    main: &MainView,
    title_end: f32,
    send: &Send,
    window: &mut Window,
    cx: &mut App,
) -> Option<Placed> {
    if main.title.hidden || main.title.line.is_empty() {
        return None;
    }
    let kit = Kit::of(cx);
    let coming = said.coming(kit.now());
    if coming.is_some() {
        window.request_animation_frame();
    }
    let read = if main.title.bye { 0.0 } else { 1.0 };
    let read = kit.tween(Key::from("title-line"), read, BYE_MS, Bez::EASE, coming.is_some());
    let there = coming.unwrap_or(1.0) * read;
    if main.title.bye && there == 0.0 {
        // read and gone: the bar can be dragged there again
        return None;
    }
    let fade = Fade::new(there, BASE);
    let style = |even: bool| if even { LINE.even() } else { LINE };
    let parts = set(main, END - title_end - APART, |words, even| {
        kit.width(window, words, style(even))
    });
    let wide: f32 = parts.iter().map(|part| part.room).sum();
    let mut line = div()
        .id("title-line")
        // Windows takes a press on the bar for itself, to move the window: not one on a link
        .occlude()
        .absolute()
        .left(z(END - wide - BEHIND.0))
        .w(z(wide + BEHIND.0 + BEHIND.1))
        .h(z(LINE.line));
    let mut left = 0.0;
    for (n, part) in parts.into_iter().enumerate() {
        let place = div().absolute().left(z(BEHIND.0 + left)).top(z(0.0));
        left += part.room;
        line = line.child(match part.link {
            Some(act) => {
                let send = send.clone();
                place.child(
                    Link::new(("title-link", n), part.words)
                        .look(part.look.unwrap_or(Look::Goes))
                        .on_base()
                        .ty(LINE)
                        .fade(fade)
                        .on_click(move |_, window, cx| send(Action::Flow(Act::Link(act)), window, cx)),
                )
            }
            // not the share of a download: it would be read out at every step
            None if !part.share => place
                .child(told(("title-words", n), part.whole).told())
                .child(text(part.words, style(false), fade.ink(col(MID)))),
            None => place.child(text(part.words, style(part.share), fade.ink(col(MID)))),
        });
    }
    Some(line.at(super::TEXT_TOP))
}

#[cfg(test)]
mod tests {
    use super::*;
    use dlpack_model::flow::TitleView;

    fn main(up: &str, line: Vec<Piece>) -> MainView {
        let title = TitleView {
            up: up.into(),
            line,
            ..TitleView::default()
        };
        MainView {
            state: State::Ready,
            title,
            ..MainView::default()
        }
    }

    #[test]
    fn a_plate_takes_its_room_and_only_its_words_are_cut() {
        let restart = main(
            "restart",
            vec![Piece::link(Linked::Restart, "Restart to update the app")],
        );
        let parts = set(&restart, 900.0, width);
        assert_eq!(parts[0].room, 25.0 * 6.0 + 20.0);
        let cut = set(&restart, 100.0, width);
        assert!(cut[0].words.ends_with('\u{2026}'));
        assert!(cut[0].room <= 100.0 && cut[0].room > 80.0);
        let ready = main("pack", vec![Piece::link(Linked::Again, "Pack 6.8.0 is ready")]);
        assert_eq!(set(&ready, 900.0, width)[0].look, Some(Look::Goes));
    }

    fn told(up: &str, words: &str) -> MainView {
        main(up, vec![Piece::text(words)])
    }

    /// Every letter 6 wide, a figure of a share 7.
    fn width(words: &str, even: bool) -> f32 {
        words.chars().count() as f32 * if even { 7.0 } else { 6.0 }
    }

    fn words_in(main: &MainView, room: f32) -> Vec<String> {
        set(main, room, width)
            .into_iter()
            .map(|part| part.words)
            .collect()
    }

    #[test]
    fn news_fades_in_and_the_share_of_a_download_only_changes() {
        let mut said = Said::default();
        said.heard(&told("", ""), 0.0, false);
        said.heard(&told("checking", "Checking"), 100.0, false);
        assert_eq!(said.coming(100.0), Some(0.0));
        assert!(said.coming(190.0).is_some_and(|share| share > 0.9 && share < 1.0));
        assert_eq!(said.coming(280.0), None);
        said.heard(&told("downloading", "Pack 6.8.0 0%"), 1000.0, false);
        assert!(said.coming(1000.0).is_some());
        said.heard(&told("downloading", "Pack 6.8.0 1%"), 1300.0, false);
        assert_eq!(said.coming(1300.0), None);
        // another version came out meanwhile: other words
        said.heard(&told("downloading", "Pack 6.8.1 2%"), 1400.0, false);
        assert!(said.coming(1400.0).is_some());
        // the first picture of the window has nothing that comes in
        let mut said = Said::default();
        said.heard(&told("checking", "Checking"), 0.0, false);
        assert_eq!(said.coming(0.0), None);
    }

    #[test]
    fn after_a_key_and_with_an_install_the_line_is_there_at_once() {
        let mut said = Said::default();
        said.heard(&told("checking", "Checking"), 0.0, false);
        said.heard(&told("offline", "No connection"), 900.0, true);
        assert_eq!(said.coming(900.0), None);
        let ready = told("pack", "Pack 6.8.0 downloaded");
        said.heard(&ready, 2000.0, false);
        let mut done = main("pack", vec![Piece::link(Linked::Again, "Pack 6.8.0 is ready")]);
        done.state = State::Done;
        said.heard(&done, 9000.0, false);
        assert_eq!(said.coming(9000.0), None);
    }

    #[test]
    fn a_line_that_had_faded_comes_back_with_the_same_words() {
        let mut said = Said::default();
        let mut offline = told("closed", "Updates are off");
        offline.title.bye = true;
        said.heard(&offline, 0.0, false);
        offline.title.bye = false;
        said.heard(&offline, 50.0, false);
        assert_eq!(said.coming(50.0), Some(0.0));
        // fading away is no news
        offline.title.bye = true;
        said.heard(&offline, 3050.0, false);
        assert_eq!(said.coming(3050.0), None);
    }

    #[test]
    fn the_words_before_a_share_stand_still() {
        let wide = |words: &str| -> f32 {
            let parts = set(&told("downloading", words), 900.0, width);
            assert_eq!(parts[0].words, "New app version ");
            parts.iter().map(|part| part.room).sum()
        };
        assert_eq!(wide("New app version 1%"), wide("New app version 100%"));
        assert_eq!(wide("New app version 47%"), 16.0 * 6.0 + SHARE_ROOM);
        // a share is one only while something is downloaded
        assert_eq!(words_in(&told("current", "About 5%"), 900.0), ["About 5%"]);
    }

    #[test]
    fn a_line_that_does_not_fit_gets_shorter() {
        let latest = told("current", "You have the latest pack, 6.10.0");
        assert_eq!(words_in(&latest, 192.0), ["You have the latest pack, 6.10.0"]);
        assert_eq!(words_in(&latest, 191.0), ["Latest pack, 6.10.0"]);
        assert_eq!(words_in(&latest, 60.0), ["Latest pa\u{2026}"]);
        // the share stays, the words in front of it give way
        let down = told("downloading", "Pack 6.10.0-beta.10 47%");
        assert_eq!(words_in(&down, 96.0), ["Pack 6.10\u{2026}", "47%"]);
        // and a link stays one
        let again = main("pack", vec![Piece::link(Linked::Again, "Pack 6.8.0 is ready")]);
        let parts = set(&again, 66.0, width);
        assert_eq!(
            (parts[0].words.as_str(), parts[0].link),
            ("Pack 6.8\u{2026}", Some(Linked::Again))
        );
        assert_eq!(cut("Pack", 1.0, |words| width(words, false)), "");
    }
}
