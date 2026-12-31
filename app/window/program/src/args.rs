//! The command line. What the released app takes means the same here; what is not known is passed over, as
//! there: an older version of the app may start this one with a word of its own.
//!
//! | | |
//! |---|---|
//! | `--pack <folder>` | that folder is the pack |
//! | `--game <folder>` | the game's folder |
//! | `--sandbox <folder>` | a practice folder: nothing outside it is written |
//! | `--open <what>` | pressed as soon as the window is up: `install`, `plan`, `about` or a tab |
//! | `--drawn <file>` | the version that started this one waits for this file |
//! | `--at x,y` | where the window opens, in the screen's pixels |
//! | `--scale <1 to 2>` | draws everything larger, as at a higher scaling of Windows |
//! | `--lang <en, ru>` | the window's language for this start, whatever was chosen |
//!
//! For pictures and tests:
//!
//! | | |
//! |---|---|
//! | `--view <file>` | draws the view in this JSON file. No engine: nothing on this PC is read |
//! | `--views <file>` | writes every view that is drawn into this file, a line of JSON each |
//! | `--timing <file>` | writes when each picture of a movement was made into this file (`timing.rs`) |
//! | `--marks <file>` | writes when each step of the start and of an install happened (`dlpack_engine::marks`) |
//! | `--virtual` | the clock stands still, only `adv` moves it |
//! | `--play "<steps>"` | does things by itself, steps apart by `;`: `act:<an Action as JSON>`, `adv:<ms>`, `wait:<ms>`, `quit` |
//! | `--test` | driven from outside: lines of JSON on the standard input, answers on the standard output (`pipe.rs`) |
//! | `--news <file>` | with `--test` only: shown as the app's changelog and version, so that pictures stay the same |

use std::path::PathBuf;

use dlpack_engine::Start;
use dlpack_model::{Action, View};

#[derive(Clone, Debug)]
pub enum Step {
    Act(Box<Action>),
    /// Moves a stopped clock on, ms.
    Advance(f64),
    /// Real time, ms.
    Wait(u64),
    /// Another view from a JSON file takes the fixed one's place (`--view` only): for a picture of how one
    /// screen follows another without an engine.
    View(Box<View>),
    Quit,
}

impl Step {
    fn parse(step: &str) -> Option<Step> {
        let step = step.trim();
        let (name, value) = step.split_once(':').unwrap_or((step, ""));
        Some(match name {
            "act" => Step::Act(serde_json::from_str(value).ok()?),
            "adv" => Step::Advance(value.parse().ok()?),
            "wait" => Step::Wait(value.parse().ok()?),
            "view" => Step::View(serde_json::from_str(&std::fs::read_to_string(value).ok()?).ok()?),
            "quit" => Step::Quit,
            _ => return None,
        })
    }
}

#[derive(Default)]
pub struct Args {
    pub start: Start,
    pub at: Option<(i32, i32)>,
    /// None: as the screen is.
    pub scale: Option<f32>,
    /// None: as chosen, else as Windows is.
    pub lang: Option<String>,
    pub view: Option<PathBuf>,
    pub views: Option<PathBuf>,
    pub timing: Option<PathBuf>,
    pub marks: Option<PathBuf>,
    pub stopped_clock: bool,
    pub play: Vec<Step>,
    /// Lines on the standard input say what to do.
    pub test: bool,
}

impl Args {
    pub fn read(args: impl IntoIterator<Item = std::ffi::OsString>) -> Args {
        let mut a = Args::default();
        let mut args = args.into_iter().peekable();
        while let Some(arg) = args.next() {
            let Some(name) = arg.to_str() else { continue };
            if name == "--virtual" {
                a.stopped_clock = true;
                continue;
            }
            if name == "--test" {
                a.test = true;
                continue;
            }
            let known = [
                "--pack",
                "--game",
                "--sandbox",
                "--open",
                "--drawn",
                "--at",
                "--scale",
                "--view",
                "--views",
                "--timing",
                "--marks",
                "--play",
                "--lang",
                "--news",
            ];
            if !known.contains(&name) {
                continue;
            }
            let Some(value) = args.next() else { break };
            let path = || Some(PathBuf::from(&value));
            let words = value.to_string_lossy();
            match name {
                "--pack" => a.start.pack = path(),
                "--game" => a.start.options.game = path(),
                "--sandbox" => a.start.options.sandbox = path(),
                "--drawn" => a.start.drawn = path(),
                "--open" => a.start.open = Some(words.into_owned()),
                "--at" => {
                    let mut xy = words.split(',').filter_map(|n| n.trim().parse::<i32>().ok());
                    a.at = xy.next().zip(xy.next());
                }
                "--scale" => a.scale = words.parse().ok().map(|s: f32| s.clamp(1.0, 2.0)),
                "--view" => a.view = path(),
                "--views" => a.views = path(),
                "--timing" => a.timing = path(),
                "--marks" => a.marks = path(),
                "--lang" => a.lang = Some(words.into_owned()),
                "--news" => a.start.news = path(),
                _ => a.play = words.split(';').filter_map(Step::parse).collect(),
            }
        }
        // a released app shows its own version and changelog, whoever starts it
        if !a.test {
            a.start.news = None;
        }
        a
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use dlpack_model::view::Panel;

    fn read(line: &[&str]) -> Args {
        Args::read(line.iter().map(std::ffi::OsString::from))
    }

    #[test]
    fn the_apps_words_mean_what_they_meant() {
        let a = read(&[
            "--sandbox",
            "s",
            "--pack",
            "p",
            "--open",
            "mods",
            "--at",
            "-20, 300",
            "--scale",
            "1.5",
        ]);
        assert_eq!(a.start.options.sandbox, Some("s".into()));
        assert_eq!(a.start.pack, Some("p".into()));
        assert_eq!(a.start.open.as_deref(), Some("mods"));
        assert_eq!(a.at, Some((-20, 300)));
        assert_eq!(a.scale, Some(1.5));
    }

    #[test]
    fn a_word_of_another_version_is_passed_over() {
        let a = read(&["--later", "--drawn", "d", "--bench"]);
        assert_eq!(a.start.drawn, Some("d".into()));
    }

    #[test]
    fn the_pipe_for_tests_takes_no_value() {
        let a = read(&["--test", "--sandbox", "s", "--virtual"]);
        assert!(a.test && a.stopped_clock);
        assert_eq!(a.start.options.sandbox, Some("s".into()));
        assert!(!read(&["--sandbox", "s"]).test);
    }

    #[test]
    fn the_times_of_the_pictures_go_into_the_named_file() {
        assert_eq!(read(&["--timing", "t"]).timing, Some("t".into()));
        assert_eq!(read(&["--sandbox", "s"]).timing, None);
    }

    #[test]
    fn the_marks_go_into_the_named_file() {
        assert_eq!(read(&["--marks", "m"]).marks, Some("m".into()));
        assert_eq!(read(&["--sandbox", "s"]).marks, None);
    }

    #[test]
    fn steps_may_hold_commas_and_colons() {
        let a = read(&[
            "--virtual",
            "--play",
            r#"act:{"toggle":"mods"}; adv:120;act:{"pick":{"id":"light","value":"sol"}};quit"#,
        ]);
        assert!(a.stopped_clock);
        assert!(matches!(&a.play[0], Step::Act(act) if **act == Action::Toggle(Panel::Mods)));
        assert!(matches!(a.play[1], Step::Advance(ms) if ms == 120.0));
        assert!(matches!(&a.play[2], Step::Act(act) if matches!(**act, Action::Pick { .. })));
        assert!(matches!(a.play[3], Step::Quit));
    }
}
