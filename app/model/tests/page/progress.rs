//! From progress.js (app 1.2.1): what the window says while an install runs. It plays what the installer
//! sends; its texts are pinned by app/shell/tests/progress.rs.
//! Left to the window's own tests: that nothing beside the button moves, the 0.18 s of a new step, that the
//! longest step fits on one line, at every scale of Windows. "The mods still on their way" is in states.rs,
//! 5.

use crate::page::{Hear, Page};
use crate::pc::{Who, setup, with};
use dlpack_model::State;
use serde_json::json;
use std::collections::BTreeSet;

/// A step's name, the share of the whole install at its start and end, and how long it takes, ms.
type Step = (&'static str, f64, f64, u64);

const SAVED: &[Step] = &[
    ("Checking Project Sol", 0.0, 0.0, 700),
    ("Backing up your files", 0.0, 0.0, 100),
    ("Installing the mods", 0.024, 0.024, 700),
    ("Writing your settings", 0.056, 0.08, 60),
    ("Writing Sol's Midtown map", 0.08, 0.71, 5000),
    ("Writing Sol's Hideout map", 0.71, 0.96, 1500),
    ("Checking the installed files", 0.96, 0.96, 700),
    ("Cleaning up", 0.988, 1.0, 250),
];
const DOWNLOAD: &[Step] = &[
    ("Downloading Project Sol", 0.0, 0.8, 4000),
    ("Backing up your files", 0.8, 0.8, 80),
    ("Installing the mods", 0.812, 0.812, 700),
    ("Writing your settings", 0.828, 0.84, 60),
    ("Writing Sol's Midtown map", 0.84, 0.94, 1500),
    ("Checking the installed files", 0.98, 0.98, 700),
    ("Cleaning up", 0.994, 1.0, 250),
];
const MOVED: &[Step] = &[
    ("Moving Sol's download", 0.0, 0.0, 800),
    ("Removing Sol's maps", 0.08, 0.96, 700),
    ("Putting your files back", 0.98, 0.98, 800),
];
/// A map a later pack may bring.
const LONG: &[Step] = &[("Writing Sol's Some Very Long New Map Name map", 0.1, 0.9, 1200)];
const RUNS: [&[Step]; 4] = [SAVED, DOWNLOAD, MOVED, LONG];

/// One look at the window, every 50 ms.
struct Look {
    at: u64,
    heading: String,
    share: u32,
}

/// An install has just been started, with the game closed.
fn started(practice: bool) -> Page {
    let mut p = Page::with(with(setup(Who::Yours), json!({"practice": practice})));
    p.go().hear(Hear::Game(false));
    p
}

fn step(name: &str, share: f64, left: Option<u32>) -> Hear {
    Hear::Step(match left {
        Some(left) => json!({"name": name, "share": share, "left": left}),
        None => json!({"name": name, "share": share}),
    })
}

fn share(p: &Page) -> u32 {
    let text = p.button();
    let number = text.strip_suffix('%').and_then(|n| n.parse().ok());
    number.unwrap_or_else(|| panic!("{text:?} is no share"))
}

/// Plays a run as the installer reports it, a share every 100 ms, and looks at the window all the while.
fn play(p: &mut Page, steps: &[Step]) -> Vec<Look> {
    let (mut film, mut at) = (Vec::new(), 0);
    for &(name, from, to, ms) in steps {
        for t in (0..ms).step_by(100) {
            p.hear(step(name, from + (to - from) * t as f64 / ms as f64, None));
            for _ in 0..2 {
                film.push(Look {
                    at,
                    heading: p.heading(),
                    share: share(p),
                });
                assert_eq!(p.state(), State::Installing);
                assert_eq!(p.sub(), "Keep Deadlock closed.");
                assert_eq!(p.bar(), "");
                assert!(!p.tabs_shown());
                p.wait(50);
                at += 50;
            }
        }
    }
    film
}

/// The headings of a film one after the other, each with the time it stood there.
fn headings(film: &[Look]) -> Vec<(String, u64)> {
    let mut all: Vec<(String, u64)> = Vec::new();
    for look in film {
        if all.last().is_none_or(|(name, _)| *name != look.heading) {
            all.push((look.heading.clone(), look.at));
        }
    }
    let end = film.last().map_or(0, |l| l.at);
    let starts: Vec<u64> = all.iter().map(|a| a.1).skip(1).chain([end]).collect();
    all.into_iter()
        .zip(starts)
        .map(|((name, from), to)| (name, to - from))
        .collect()
}

/// progress.js, every run: the heading names the step. Every step that takes a while is named, each name can
/// be read before the next one comes, and there is never a number in it. The heading, the quiet line and the
/// title bar don't show a second share, only the big button has one.
#[test]
fn the_heading_names_the_step() {
    for steps in RUNS {
        let mut p = started(false);
        let named = headings(&play(&mut p, steps));
        for (name, _) in &named {
            assert!(steps.iter().any(|s| s.0 == name), "{name}");
            assert!(!name.chars().any(|c| c.is_ascii_digit()), "{name}");
        }
        for (name, _, _, _) in steps.iter().filter(|s| s.3 > 650) {
            assert!(named.iter().any(|n| n.0 == *name), "{name} in {named:?}");
        }
        for (name, ms) in &named[..named.len() - 1] {
            assert!(*ms >= 600, "{name} stood there for {ms} ms");
        }
    }
}

/// progress.js, every run: a step that is over before it could be read is left out.
#[test]
fn a_quick_step_is_left_out() {
    let mut p = started(false);
    p.hear(step("Backing up your files", 0.0, None)).wait(100);
    p.hear(step("Installing the mods", 0.1, None)).wait(100);
    p.hear(step("Writing your settings", 0.2, None)).wait(100);
    assert_eq!(p.heading(), "Backing up your files");
    p.wait(500);
    assert_eq!(p.heading(), "Writing your settings");
}

/// progress.js, every run: the share on the big button never falls, and goes on during the longest step.
#[test]
fn the_share_never_falls() {
    for steps in RUNS {
        let mut p = started(false);
        let film = play(&mut p, steps);
        for two in film.windows(2) {
            assert!(two[0].share <= two[1].share, "at {} ms", two[1].at);
        }
        let longest = steps.iter().max_by_key(|s| s.3).unwrap();
        let during = film.iter().filter(|l| l.heading == longest.0);
        let shares: BTreeSet<u32> = during.map(|l| l.share).collect();
        assert!(
            longest.1 == longest.2 || shares.len() > 8,
            "{}: {shares:?}",
            longest.0
        );
    }
}

/// progress.js, every run: a new app that is being downloaded meanwhile does not show its own share.
#[test]
fn one_share_only() {
    let app = |share: f64| {
        let news = json!({"state": "downloading", "what": "app", "version": "9.0.0", "share": share});
        Hear::Update(news, "12:41")
    };
    let mut p = Page::open(Who::Yours);
    p.hear(app(0.4));
    assert_eq!(p.bar(), "New app version 40%");
    p.go().hear(Hear::Game(false));
    p.hear(step("Installing the mods", 0.1, None))
        .hear(app(0.5))
        .wait(400);
    assert_eq!(p.bar(), "");
    assert_eq!(p.button(), "10%");
}

/// progress.js "timed": the time left stands behind the quiet line and goes with the download.
#[test]
fn the_time_left_goes_with_the_download() {
    let mut p = started(false);
    for (left, text) in [
        (None, "Keep Deadlock closed."),
        (Some(89), "Keep Deadlock closed. About 89 min left."),
        (Some(12), "Keep Deadlock closed. About 12 min left."),
        (Some(1), "Keep Deadlock closed. About 1 min left."),
        (Some(0), "Keep Deadlock closed. Less than a minute left."),
    ] {
        p.hear(step("Downloading Project Sol", 0.3, left)).wait(700);
        assert_eq!(p.heading(), "Downloading Project Sol");
        assert_eq!(p.sub(), text);
    }
    p.hear(step("Installing the mods", 0.81, None));
    assert_eq!(p.sub(), "Keep Deadlock closed.");
}

/// progress.js "hours": from 90 minutes on it counts in hours.
#[test]
fn a_long_time_is_told_in_hours() {
    let mut p = started(false);
    for (left, text) in [
        (90, "About 2 hours left."),
        (1439, "About 24 hours left."),
        (3, "About 3 min left."),
    ] {
        p.hear(step("Downloading Project Sol", 0.3, Some(left)));
        assert_eq!(p.sub(), format!("Keep Deadlock closed. {text}"));
    }
}

/// progress.js "a download that stands still": without news the time left goes after ten seconds, and comes
/// back with the next news.
#[test]
fn the_time_left_goes_when_the_download_stands_still() {
    let mut p = started(false);
    let news = || step("Downloading Project Sol", 0.3, Some(3));
    p.hear(news()).wait(8500);
    assert_eq!(p.sub(), "Keep Deadlock closed. About 3 min left.");
    p.wait(2500);
    assert_eq!(p.sub(), "Keep Deadlock closed.");
    p.hear(news());
    assert_eq!(p.sub(), "Keep Deadlock closed. About 3 min left.");
}

/// progress.js: a practice copy says that the game is not touched, in fewer words while there is a time left.
#[test]
fn a_practice_copy_has_its_own_line() {
    let mut p = started(true);
    assert_eq!(p.sub(), "A practice copy. Your game is not touched.");
    p.hear(step("Downloading Project Sol", 0.3, Some(0)));
    assert_eq!(p.sub(), "A practice copy. Less than a minute left.");
    p.hear(step("Downloading Project Sol", 0.3, None));
    assert_eq!(p.sub(), "A practice copy. Your game is not touched.");
}

/// progress.js "the title bar's download": the words before the share stay the same from the first to the
/// last.
#[test]
fn the_title_bar_counts_behind_the_same_words() {
    let mut p = Page::open(Who::Yours);
    for (share, text) in [
        (0.01, "1%"),
        (0.09, "9%"),
        (0.1, "10%"),
        (0.55, "55%"),
        (0.99, "99%"),
        (1.0, "100%"),
    ] {
        p.hear(Hear::Update(
            json!({"state": "downloading", "what": "app", "version": "9.0.0", "share": share}),
            "12:41",
        ));
        assert_eq!(p.bar(), format!("New app version {text}"));
    }
}
