//! `--test`: the window driven from outside, for tests. One JSON value a line comes in on the standard input,
//! lines of JSON go out on the standard output. The words are those of the desk's own `examples/drive.rs` in
//! `app/engine`, so that a test written for the desk reads the same here; what only a window has comes on top.
//!
//! In:
//!
//! | | |
//! |---|---|
//! | `{"act": <an Action>}` | the player does this, the JSON `--play` takes after `act:` |
//! | `{"picked": "<folder>"}` | the answer to `pickFolder`, `null` for none: with `--test` no window of Windows opens for it |
//! | `"painted"` | nothing is done: the line that comes back says what is on the screen |
//! | `"close"` | the window's X |
//! | `"view"` | as `"painted"`, and the line that comes back holds the whole `View` under `view` |
//! | `"boxes"` | as `"painted"`, and the line holds under `boxes` every line of text drawn and where (`kit::TextBox`) |
//! | `"spots"` | as `"boxes"`, and the line also holds under `spots` every part that answers the pointer (`kit::Spot`), under `stops` the Tab stops in their order and under `focus` the one that has the keyboard |
//! | `{"clock": "stopped"}`, `{"clock": "running"}` | the clock stands where it is, or runs on from there |
//! | `{"adv": <ms>}` | moves a stopped clock on |
//! | `{"wait": <ms>}` | lets real time pass before the line comes back |
//! | `"rest"` | the line comes back when nothing moves any more, after 10 s at the latest |
//! | `"quit"` | the program ends at once, no line comes back |
//!
//! Out, a line for every line in, in their order, and never before the picture that shows what the line did
//! has been on the screen:
//!
//! ```text
//! {"re": 3, "main": .., "open": .., "picks": .., "asks": [..],
//!  "window": {"width": 840, "height": 573, "x": 860, "y": 40, "scale": 1.5, "design": [560, 382]},
//!  "clock": {"now": 1520.0, "stopped": false}, "moving": true, "drawn": true}
//! ```
//!
//! `acts` comes on top where a click or a key of a real mouse or keyboard did something since the line before: the
//! Actions the window's parts sent, those of `{"act": ..}` not among them.
//!
//! `re` counts the lines that came in, from 1. A line with `"re": null` comes by itself whenever the window
//! shows something new that no line asked for: the first picture, a step of an install. `main`, `open`,
//! `picks` and `asks` are the desk's (`MainView`, the open panel, `Picks`, `Ask`); `asks` holds what the desk
//! asked of the window since the line before. `names` says of every mod of the player's own, by the name the
//! picks know it by, what it is called on the screen and where that name is from. `window` is what the picture was drawn into, in the screen's
//! pixels, and under `design` the size the window is going for in px of the design. `drawn` is false if no
//! picture came within two seconds, as with a window that is minimised. A line that cannot be read gets
//! `{"re": n, "error": ".."}` at once. When nobody writes any more the program does what is left and ends.

use std::collections::VecDeque;
use std::io::{BufRead, Write};
use std::path::PathBuf;
use std::time::{Duration, Instant};

use dlpack_model::Action;
use serde::Deserialize;
use serde_json::{Value, json};

/// A line that came in.
#[derive(Deserialize, Debug, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum In {
    Act(Box<Action>),
    Picked(Option<PathBuf>),
    Painted,
    Close,
    View,
    Boxes,
    Spots,
    Clock(Pace),
    Adv(f64),
    Wait(u64),
    Rest,
    Quit,
}

#[derive(Deserialize, Debug, PartialEq, Clone, Copy)]
#[serde(rename_all = "lowercase")]
pub enum Pace {
    Stopped,
    Running,
}

impl In {
    pub fn read(line: &str) -> Result<In, String> {
        serde_json::from_str(line).map_err(|e| e.to_string())
    }
}

/// No picture for this long: the line goes out without one.
pub const NO_PICTURE: Duration = Duration::from_secs(2);
/// `"rest"` waits this long at most for everything to stand still.
pub const REST_AT_MOST: Duration = Duration::from_secs(10);

/// A line that was done and waits for its picture.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Waiting {
    pub re: usize,
    /// The whole view goes into the answer.
    pub whole: bool,
    /// The boxes of the text drawn go into it too.
    pub boxes: bool,
    /// And the parts that answer the pointer and the keyboard.
    pub spots: bool,
    /// Not before nothing moves any more.
    pub rest: bool,
    /// Not before this moment.
    pub until: Option<Instant>,
    pub since: Instant,
    /// How many pictures had been drawn when the line was done: its answer needs a later one.
    pub picture: u64,
}

impl Waiting {
    pub fn new(re: usize, picture: u64) -> Waiting {
        Waiting {
            re,
            whole: false,
            boxes: false,
            spots: false,
            rest: false,
            until: None,
            since: Instant::now(),
            picture,
        }
    }

    /// How long the window may stay without a picture before the answer goes out anyway.
    pub fn patience(&self) -> Duration {
        let asked = self.until.map_or(Duration::ZERO, |until| until - self.since);
        asked + if self.rest { REST_AT_MOST } else { Duration::ZERO } + NO_PICTURE
    }

    /// Whether the answer may go out now that the picture with this number has been on the screen. A picture
    /// that was drawn before the line was done shows nothing of it.
    pub fn due(&self, picture: u64, moving: bool, now: Instant) -> bool {
        if picture <= self.picture || self.until.is_some_and(|until| now < until) {
            return false;
        }
        !(self.rest && moving && now - self.since < REST_AT_MOST)
    }
}

/// What the window was drawn into at the last picture.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Seen {
    /// In the screen's pixels.
    pub width: i32,
    pub height: i32,
    pub x: i32,
    pub y: i32,
    pub scale: f32,
    /// What the window is going for, px of the design.
    pub design: (f32, f32),
    /// The window has the size it is going for.
    pub settled: bool,
}

/// What a line out says beside the desk's words.
pub struct Said<'a> {
    pub re: Option<usize>,
    /// `main`, `open` and `picks`, as the desk's `drive` says them.
    pub desk: Value,
    pub asks: &'a [Value],
    pub seen: Option<Seen>,
    pub now: f64,
    pub stopped: bool,
    pub moving: bool,
    pub drawn: bool,
    /// The whole view, if it was asked for.
    pub view: Option<Value>,
    /// The text drawn and where, if it was asked for.
    pub boxes: Option<Value>,
    /// `spots`, `stops` and `focus`, if they were asked for.
    pub spots: Option<Value>,
    /// What the player did by mouse and keys since the line before.
    pub acts: Vec<Value>,
}

impl Said<'_> {
    pub fn line(self) -> String {
        let mut line = json!({ "re": self.re });
        if let (Some(line), Value::Object(desk)) = (line.as_object_mut(), self.desk) {
            line.extend(desk);
        }
        line["asks"] = json!(self.asks);
        line["window"] = match self.seen {
            Some(seen) => json!({
                "width": seen.width, "height": seen.height, "x": seen.x, "y": seen.y,
                "scale": seen.scale, "design": [seen.design.0, seen.design.1],
            }),
            None => Value::Null,
        };
        line["clock"] = json!({ "now": self.now, "stopped": self.stopped });
        line["moving"] = json!(self.moving);
        line["drawn"] = json!(self.drawn);
        if let Some(view) = self.view {
            line["view"] = view;
        }
        if let Some(boxes) = self.boxes {
            line["boxes"] = boxes;
        }
        if let (Some(line), Some(Value::Object(spots))) = (line.as_object_mut(), self.spots) {
            line.extend(spots);
        }
        if !self.acts.is_empty() {
            line["acts"] = json!(self.acts);
        }
        line.to_string()
    }
}

pub fn error(re: usize, why: &str) -> String {
    json!({ "re": re, "error": why }).to_string()
}

/// The pipe's side of the window: the lines that wait their turn, and the one whose picture is awaited.
pub struct Pipe {
    lines: VecDeque<(usize, String)>,
    heard: usize,
    /// Nobody writes any more.
    pub ended: bool,
    /// The first picture has been on the screen: lines are done from now on.
    pub ready: bool,
    pub waiting: Option<Waiting>,
    /// Something new is shown that no line asked for.
    pub news: bool,
    /// What the desk asked of the window since the last line out.
    pub asks: Vec<Value>,
    /// What came from the window's own parts since the last line out: what a real click or key did.
    pub acts: Vec<Value>,
    pub seen: Option<Seen>,
    /// How many pictures were drawn so far.
    pub pictures: u64,
    out: Out,
}

impl Pipe {
    pub fn new(out: Out) -> Pipe {
        Pipe {
            lines: VecDeque::new(),
            heard: 0,
            ended: false,
            ready: false,
            waiting: None,
            news: false,
            asks: Vec::new(),
            acts: Vec::new(),
            seen: None,
            pictures: 0,
            out,
        }
    }

    /// A line came in. Empty ones do not count.
    pub fn hear(&mut self, line: String) {
        if !line.trim().is_empty() {
            self.heard += 1;
            self.lines.push_back((self.heard, line));
        }
    }

    /// The next line to do, if the one before it has been answered.
    pub fn turn(&mut self) -> Option<(usize, String)> {
        if !self.ready || self.waiting.is_some() {
            return None;
        }
        self.lines.pop_front()
    }

    /// Nothing is left to do and nobody will ask for more.
    pub fn over(&self) -> bool {
        self.ended && self.lines.is_empty() && self.waiting.is_none()
    }

    pub fn say(&mut self, line: String) {
        self.out.say(line);
    }

    /// Everything said so far is written before this returns, or half a second has passed.
    pub fn finish(&mut self) {
        self.out.finish();
    }
}

/// The standard output, written from a thread of its own: a reader that is slow never holds the window.
pub struct Out {
    lines: Option<std::sync::mpsc::Sender<String>>,
    done: std::sync::mpsc::Receiver<()>,
}

impl Out {
    pub fn to(mut to: impl Write + std::marker::Send + 'static) -> Out {
        let (lines, said) = std::sync::mpsc::channel::<String>();
        let (finished, done) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            for line in said {
                // nobody reads any more: the rest is dropped
                if writeln!(to, "{line}").and_then(|()| to.flush()).is_err() {
                    break;
                }
            }
            let _ = finished.send(());
        });
        Out {
            lines: Some(lines),
            done,
        }
    }

    pub fn stdout() -> Out {
        Out::to(std::io::stdout())
    }

    fn say(&mut self, line: String) {
        if let Some(lines) = &self.lines {
            let _ = lines.send(line);
        }
    }

    fn finish(&mut self) {
        if self.lines.take().is_some() {
            let _ = self.done.recv_timeout(Duration::from_millis(500));
        }
    }
}

/// What the thread that reads the standard input hands over.
pub enum Heard {
    Line(String),
    /// Nobody writes any more, or there is no input at all.
    End,
}

/// Reads the standard input on a thread of its own, so that the window never waits for it.
pub fn listen() -> async_channel::Receiver<Heard> {
    let (to, heard) = async_channel::unbounded();
    std::thread::spawn(move || {
        for line in std::io::stdin().lock().lines().map_while(Result::ok) {
            if to.send_blocking(Heard::Line(line)).is_err() {
                return;
            }
        }
        let _ = to.send_blocking(Heard::End);
    });
    heard
}

#[cfg(test)]
mod tests {
    use super::*;
    use dlpack_model::view::Panel;
    use std::sync::{Arc, Mutex};

    #[test]
    fn the_desks_words_mean_the_same() {
        assert_eq!(
            In::read(r#"{"act":{"toggle":"mods"}}"#),
            Ok(In::Act(Box::new(Action::Toggle(Panel::Mods))))
        );
        assert_eq!(
            In::read(r#"{"picked":"B:\\Games\\Deadlock"}"#),
            Ok(In::Picked(Some(PathBuf::from("B:\\Games\\Deadlock"))))
        );
        assert_eq!(In::read(r#"{"picked":null}"#), Ok(In::Picked(None)));
        assert_eq!(In::read(r#""painted""#), Ok(In::Painted));
        assert_eq!(In::read(r#""close""#), Ok(In::Close));
    }

    #[test]
    fn the_windows_own_words() {
        assert_eq!(In::read(r#""view""#), Ok(In::View));
        assert_eq!(In::read(r#""boxes""#), Ok(In::Boxes));
        assert_eq!(In::read(r#""spots""#), Ok(In::Spots));
        assert_eq!(In::read(r#"{"clock":"stopped"}"#), Ok(In::Clock(Pace::Stopped)));
        assert_eq!(In::read(r#"{"clock":"running"}"#), Ok(In::Clock(Pace::Running)));
        assert_eq!(In::read(r#"{"adv":120}"#), Ok(In::Adv(120.0)));
        assert_eq!(In::read(r#"{"adv":4.5}"#), Ok(In::Adv(4.5)));
        assert_eq!(In::read(r#"{"wait":300}"#), Ok(In::Wait(300)));
        assert_eq!(In::read(r#""rest""#), Ok(In::Rest));
        assert_eq!(In::read(r#""quit""#), Ok(In::Quit));
        assert!(In::read(r#"{"press":"mods"}"#).is_err());
        assert!(In::read("mods").is_err());
    }

    #[test]
    fn a_line_out_begins_as_the_desks_does() {
        let asks = [json!("readClipboard")];
        let said = Said {
            re: Some(3),
            desk: json!({"main": {"h1": "Ready to install"}, "open": "mods", "picks": {}}),
            asks: &asks,
            seen: Some(Seen {
                width: 840,
                height: 573,
                x: 860,
                y: 40,
                scale: 1.5,
                design: (560.0, 382.0),
                settled: true,
            }),
            now: 1520.0,
            stopped: false,
            moving: true,
            drawn: true,
            view: None,
            boxes: None,
            spots: None,
            acts: Vec::new(),
        };
        assert_eq!(
            said.line(),
            concat!(
                r#"{"re":3,"main":{"h1":"Ready to install"},"open":"mods","picks":{},"asks":["readClipboard"],"#,
                r#""window":{"width":840,"height":573,"x":860,"y":40,"scale":1.5,"design":[560.0,382.0]},"#,
                r#""clock":{"now":1520.0,"stopped":false},"moving":true,"drawn":true}"#
            )
        );
    }

    #[test]
    fn news_has_no_number_and_the_whole_view_comes_last() {
        let said = Said {
            re: None,
            desk: json!({"main": null, "open": null, "picks": null}),
            asks: &[],
            seen: None,
            now: 0.0,
            stopped: true,
            moving: false,
            drawn: false,
            view: Some(json!({"tabs": []})),
            boxes: None,
            spots: None,
            acts: Vec::new(),
        };
        assert_eq!(
            said.line(),
            concat!(
                r#"{"re":null,"main":null,"open":null,"picks":null,"asks":[],"window":null,"#,
                r#""clock":{"now":0.0,"stopped":true},"moving":false,"drawn":false,"view":{"tabs":[]}}"#
            )
        );
        assert_eq!(error(2, "no such word"), r#"{"re":2,"error":"no such word"}"#);
    }

    fn pipe() -> (Pipe, Arc<Mutex<Vec<u8>>>) {
        #[derive(Clone)]
        struct Kept(Arc<Mutex<Vec<u8>>>);
        impl Write for Kept {
            fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
                self.0.lock().expect("the written bytes").extend_from_slice(bytes);
                Ok(bytes.len())
            }

            fn flush(&mut self) -> std::io::Result<()> {
                Ok(())
            }
        }
        let written = Arc::new(Mutex::new(Vec::new()));
        (Pipe::new(Out::to(Kept(written.clone()))), written)
    }

    #[test]
    fn lines_are_done_one_at_a_time_and_only_once_a_picture_was_there() {
        let (mut pipe, _) = pipe();
        pipe.hear(r#""view""#.into());
        pipe.hear("   ".into());
        pipe.hear(r#""rest""#.into());
        // no picture yet
        assert_eq!(pipe.turn(), None);
        pipe.ready = true;
        assert_eq!(pipe.turn(), Some((1, r#""view""#.into())));
        pipe.waiting = Some(Waiting::new(1, 0));
        // the first one's picture is not there yet
        assert_eq!(pipe.turn(), None);
        pipe.waiting = None;
        // the empty line was not counted
        assert_eq!(pipe.turn(), Some((2, r#""rest""#.into())));
        assert_eq!(pipe.turn(), None);
    }

    #[test]
    fn it_is_over_when_the_input_ended_and_everything_was_answered() {
        let (mut pipe, _) = pipe();
        pipe.ready = true;
        pipe.hear(r#""painted""#.into());
        pipe.ended = true;
        assert!(!pipe.over());
        let (re, _) = pipe.turn().expect("the line");
        pipe.waiting = Some(Waiting::new(re, 0));
        assert!(!pipe.over());
        pipe.waiting = None;
        assert!(pipe.over());
    }

    #[test]
    fn an_answer_waits_for_a_picture_drawn_after_its_line() {
        let begun = Instant::now();
        // seven pictures had been drawn when the line was done
        let waiting = Waiting::new(1, 7);
        // the seventh was drawn before it: it shows nothing of it
        assert!(!waiting.due(7, false, begun));
        // any later one will do, also while something moves
        assert!(waiting.due(8, true, begun));
        assert_eq!(waiting.patience(), NO_PICTURE);
    }

    #[test]
    fn an_answer_waits_for_its_time_and_for_rest() {
        let begun = Instant::now();
        let mut waiting = Waiting::new(1, 0);
        waiting.since = begun;
        waiting.until = Some(begun + Duration::from_millis(300));
        assert!(!waiting.due(1, false, begun + Duration::from_millis(299)));
        assert!(waiting.due(1, false, begun + Duration::from_millis(300)));
        assert_eq!(waiting.patience(), Duration::from_millis(300) + NO_PICTURE);

        let mut rest = Waiting::new(2, 0);
        rest.since = begun;
        rest.rest = true;
        assert!(!rest.due(1, true, begun + Duration::from_secs(1)));
        assert!(rest.due(1, false, begun + Duration::from_secs(1)));
        // it never waits for ever
        assert!(rest.due(1, true, begun + REST_AT_MOST));
        assert_eq!(rest.patience(), REST_AT_MOST + NO_PICTURE);
    }

    #[test]
    fn what_was_said_is_written_before_the_end() {
        let (mut pipe, written) = pipe();
        pipe.say("one".into());
        pipe.say("two".into());
        pipe.finish();
        assert_eq!(&*written.lock().expect("the written bytes"), b"one\ntwo\n");
        // after the end nothing is written, and nothing breaks
        pipe.say("three".into());
        pipe.finish();
        assert_eq!(written.lock().expect("the written bytes").len(), 8);
    }
}
