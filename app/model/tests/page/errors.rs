//! From errors.js (app 1.3.0): what the window says when something goes wrong, which links help, and the
//! answer to "Copy details".
//! Left to the window's own tests: how many lines it takes, that the links stand beside each other inside the
//! window, that nothing moves while a link says "Copied", the keys and the focus (1 to 4). That the engine's
//! sentences are short and name no path is checked where they are made, in the shell's tests/trouble.rs.

use crate::page::{Ask, Hear, Page};
use crate::pc::Who;
use dlpack_model::State;
use serde_json::{Value, json};

/// One of the longest sentences, as trouble.rs makes them.
const BACKUP: &str = "The app could not write to its backup folder. Windows' ransomware protection or \
                      OneDrive may be blocking it. Allow the app there, then try again.";
const NOT_HANDED_OUT: &str =
    "GitHub did not hand out one of the files (error 404). Try again in a few minutes.";

/// An install that ends with this answer of the engine.
fn fail(p: &mut Page, why: &str, more: Value) {
    let mut reply =
        json!({"ok": false, "title": "Nothing was changed", "why": why, "notes": [], "fault": true});
    for (key, value) in more.as_object().expect("fields") {
        reply[key] = value.clone();
    }
    p.go()
        .hear(Hear::Game(false))
        .hear(Hear::Installed(reply, None))
        .wait(400);
    assert_eq!(p.state(), State::Failed);
}

fn failed(why: &str) -> Page {
    let mut p = Page::open(Who::Yours);
    fail(&mut p, why, json!({}));
    p.asked();
    p
}

fn details(asked: Vec<Ask>) -> Vec<String> {
    asked
        .into_iter()
        .filter_map(|a| match a {
            Ask::Details(said) => Some(said),
            _ => None,
        })
        .collect()
}

// ---- 1. the failed screen

/// errors.js 1: the engine's title and reason, "Try again", and the links that help: the log unless there is
/// none, the backup folder when files were left changed, the details only for a fault.
#[test]
fn the_failed_screen() {
    let longest = "Windows did not let the app read pak06_dir.vpk, one of its own files. An antivirus \
                   program may be blocking it, or the drive. Allow the app there, then try again. \
                   More words here.";
    let mixed = "Some of your game's files are changed now. Close Deadlock and Steam, open the backup folder \
                 2026-12-24_10-00-00 and follow HOW TO RESTORE.txt.";
    for (why, more, links) in [
        (BACKUP, json!({}), vec!["Open log", "Copy details"]),
        (longest, json!({}), vec!["Open log", "Copy details"]),
        (
            "Drive C: is full. Make some room on it, then try again.",
            json!({}),
            vec!["Open log", "Copy details"],
        ),
        (BACKUP, json!({"nolog": true}), vec!["Copy details"]),
        (
            mixed,
            json!({"title": "Not all files were put back", "mixed": true}),
            vec!["Open backup", "Copy details"],
        ),
        (
            "Deadlock is running. Close it, then try again.",
            json!({"fault": false}),
            vec!["Open log"],
        ),
    ] {
        let mut p = Page::open(Who::Yours);
        let title = more["title"]
            .as_str()
            .unwrap_or("Nothing was changed")
            .to_string();
        fail(&mut p, why, more);
        assert_eq!(p.heading(), title, "{why}");
        assert_eq!(p.sub(), format!("{why} {}", links.join(" ")));
        assert_eq!(p.sub_links(), links, "{why}");
        assert_eq!(p.button(), "Try again", "{why}");
    }
}

/// errors.js 1: "Open log" opens the log, "Open backup" the backup folder.
#[test]
fn the_first_link_opens_it() {
    for (mixed, link, what) in [(false, "Open log", "log"), (true, "Open backup", "backup")] {
        let mut p = Page::open(Who::Yours);
        fail(&mut p, BACKUP, json!({"mixed": mixed}));
        p.asked();
        p.press(link);
        assert_eq!(p.asked(), [Ask::Open(what)]);
    }
}

// ---- 2. "Copy details"

/// errors.js 2: it hands over what the window says, and answers in the link's own words for a while: two
/// seconds when it worked, four when Windows did not allow it. Everything else stays as it is.
#[test]
fn copy_details_answers_in_the_link() {
    for (copied, says, stays) in [(true, "Copied", 2000), (false, "Could not copy", 4000)] {
        let mut p = failed(BACKUP);
        let before = p.view();
        p.press("Copy details");
        assert_eq!(details(p.asked()), [format!("Nothing was changed. {BACKUP}")]);
        p.hear(Hear::Copied(copied));
        assert_eq!(p.sub_links(), ["Open log", says]);
        p.wait(stays - 100);
        assert_eq!(p.sub_links(), ["Open log", says]);
        assert_eq!(p.heading(), "Nothing was changed");
        p.wait(300);
        assert_eq!(p.sub_links(), ["Open log", "Copy details"]);
        assert_eq!(p.view(), before);
    }
}

/// errors.js 2: a second click while the link still says so starts the time again.
#[test]
fn a_second_click_starts_the_time_again() {
    let mut p = failed(BACKUP);
    p.press("Copy details").hear(Hear::Copied(true)).wait(1500);
    p.press("Copied").hear(Hear::Copied(true)).wait(1000);
    assert_eq!(p.sub_links(), ["Open log", "Copied"]);
    p.wait(1400);
    assert_eq!(p.sub_links(), ["Open log", "Copy details"]);
    assert_eq!(details(p.asked()).len(), 2);
}

/// errors.js 2: a new failure starts with the link's own words, also while the last answer would still stand
/// there.
#[test]
fn a_new_failure_starts_with_its_own_words() {
    let mut p = failed(BACKUP);
    p.press("Copy details").hear(Hear::Copied(true));
    fail(&mut p, BACKUP, json!({}));
    assert_eq!(p.sub_links(), ["Open log", "Copy details"]);
    p.wait(2600);
    assert_eq!(p.sub_links(), ["Open log", "Copy details"]);
}

// ---- 3. an update that failed

/// errors.js 3: the versions panel says why, offers to try again, and its "Copy details" hands over that
/// line.
#[test]
fn an_update_that_failed() {
    let why =
        "App 2.0.0 was not downloaded. The download was damaged, so it was thrown away. Nothing changed.";
    let news = json!({"state": "failed", "what": "app", "version": "2.0.0", "why": why});
    let mut p = Page::open(Who::Yours);
    p.hear(Hear::Update(json!({"state": "current"}), "12:40"))
        .wait(1200);
    p.hear(Hear::Update(news, "12:41")).press_title();
    assert_eq!(p.says("Updates").as_deref(), Some(why));
    assert_eq!(p.panel_links()[..2], ["Try again", "Copy details"]);
    p.asked();
    p.press("Copy details");
    assert_eq!(details(p.asked()), [why]);
    p.hear(Hear::Copied(true));
    assert_eq!(p.panel_links()[..2], ["Try again", "Copied"]);
    assert_eq!(p.says("Updates").as_deref(), Some(why));
}

/// errors.js 3: having no connection is no fault, so there are no details to copy.
#[test]
fn no_connection_for_an_update_is_no_fault() {
    let mut p = Page::open(Who::Yours);
    p.hear(Hear::Update(json!({"state": "offline"}), "12:41"))
        .press_title();
    assert_eq!(
        p.says("Updates").as_deref(),
        Some("No connection at 12:41. The app works with the pack it has.")
    );
    assert!(!p.panel_links().contains(&"Copy details".to_string()));
}

// ---- 4. the first download

/// errors.js 4: a first start without a connection has no details to copy.
#[test]
fn a_first_start_without_a_connection() {
    let mut p = Page::empty();
    p.hear(Hear::Fetch(json!({"state": "offline"}), None));
    assert_eq!(p.state(), State::Nonet);
    assert_eq!(p.heading(), "No connection");
    assert_eq!(p.sub(), "The first start needs one to get the mods.");
    assert!(p.sub_links().is_empty());
    assert_eq!(p.button(), "Try again");
}

/// errors.js 4: a first download that failed has them, and hands over the title and the reason.
#[test]
fn a_first_download_that_failed() {
    let mut p = Page::empty();
    p.hear(Hear::Fetch(
        json!({"state": "failed", "why": NOT_HANDED_OUT}),
        None,
    ));
    assert_eq!(p.state(), State::Nonet);
    assert_eq!(p.heading(), "The download failed");
    assert_eq!(p.sub(), format!("{NOT_HANDED_OUT} Copy details"));
    p.asked();
    p.press("Copy details");
    assert_eq!(
        details(p.asked()),
        [format!("The download failed. {NOT_HANDED_OUT}")]
    );
    p.hear(Hear::Copied(true));
    assert_eq!(p.sub_links(), ["Copied"]);
}
