//! From e2e-settings.js (app 1.3.0): what the finished screen of "Remove everything" says about the graphics
//! settings. Which of the sentences it is, and that every video.txt is as it was, is the engine's part and
//! stays in its tests: the window shows what it is told, or nothing.

use crate::e2e::{about, agree, one_install, worked};
use crate::e2e_packs::{first, in_game};
use crate::page::Page;
use dlpack_model::State;
use serde_json::{Value, json};

/// The finished screen of a removal after which the engine says this.
fn removed_with(notes: Value) -> Page {
    let mut p = Page::with(in_game("6.6.0"));
    about(&mut p, one_install()).press("Remove everything");
    let mut reply = worked();
    reply["notes"] = notes;
    agree(&mut p, first("6.6.0"), reply);
    assert_eq!(p.state(), State::Went);
    assert_eq!(p.heading(), "The pack is out");
    p
}

/// e2e-settings.js, the cases with a sentence: it stands there word for word, once.
#[test]
fn a_removal_says_what_became_of_the_graphics_settings() {
    for said in [
        "Your graphics settings from before the pack are back. A Steam account that had none of its own then \
         has none again.",
        "The game picks its graphics settings anew at the next start: there was no backup of yours from \
         before the pack.",
    ] {
        let lines = removed_with(json!([said])).lines();
        assert_eq!(lines.iter().filter(|l| *l == said).count(), 1, "{lines:?}");
    }
}

/// e2e-settings.js, the cases without: not a word about them.
#[test]
fn a_removal_without_news_says_nothing_about_the_graphics_settings() {
    let p = removed_with(json!([]));
    let all = format!("{} {} {}", p.heading(), p.sub(), p.lines().join(" "));
    assert!(!all.contains("graphics settings"), "{all}");
}
