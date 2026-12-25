//! From e2e-wait.js (app 1.3.0): Install while Deadlock runs, which that set tried with the real engine. Most
//! of it is the engine's (when the game counts as closed, that nothing is written before, that the program
//! ends with its window, that a finished download is used again) or already in wait.rs, which has the look of
//! the wait, "Install later" and the first start. Here is what the whole way adds for the window.

use crate::page::{Ask, Hear, Page};
use crate::pc::{Who, setup};
use dlpack_model::{Panel, State};
use serde_json::{Value, json};

const HEAD: &str = "Close Deadlock first";

fn worked() -> Value {
    json!({"ok": true, "title": "", "why": "", "notes": []})
}

fn installs(asked: &[Ask]) -> usize {
    asked.iter().filter(|a| matches!(a, Ask::Install(_))).count()
}

/// e2e-wait.js 1 and 2: called off, the picks are still there. Pressed again it installs them, and then they
/// are what is in the game.
#[test]
fn what_was_picked_before_the_wait_ends_up_in_the_game() {
    let mut p = Page::open(Who::Yours);
    p.tab(Panel::Map).flip("low");
    p.go().hear(Hear::Game(true));
    assert_eq!(p.heading(), HEAD);
    p.press("Install later");
    assert_eq!(p.state(), State::Ready);
    assert_eq!(p.open_panel(), Some(Panel::Map));
    assert_eq!(p.val("low"), "off");
    p.asked();

    p.go().hear(Hear::Game(true)).hear(Hear::Game(false));
    let asked = p.asked();
    assert_eq!(installs(&asked), 1);
    let picked = asked.iter().find_map(|a| match a {
        Ask::Install(picks) => Some(picks.word("low")),
        _ => None,
    });
    assert_eq!(picked, Some("off"));
    let mut after = setup(Who::Yours);
    after["choices"]["low"] = json!("off");
    p.hear(Hear::Installed(worked(), Some(after))).wait(1000);
    assert_eq!(p.state(), State::Done);
    let was = p.model.was.as_ref().expect("the pack is in the game");
    assert_eq!(was.word("low"), "off");
}

/// e2e-wait.js 6: the game is started while Project Sol downloads. The headline goes from the download to the
/// wait and on, and never says that something is running or that nothing was changed.
#[test]
fn started_during_the_download_of_project_sol() {
    let mut p = Page::open(Who::Yours);
    let mut seen = Vec::new();
    let step = |name: &str, share: f64| Hear::Step(json!({"name": name, "share": share}));
    p.go().hear(Hear::Game(false)).wait(700);
    for news in [
        step("Downloading Project Sol", 0.1),
        step("Downloading Project Sol", 0.6),
        Hear::Installed(
            json!({"ok": false, "title": "Deadlock is running", "why": "Close the game, then try again.",
                "notes": [], "running": true}),
            None,
        ),
        Hear::Game(false),
        step("Adding mods", 0.8),
        Hear::Installed(worked(), Some(setup(Who::Yours))),
    ] {
        p.hear(news).wait(700);
        assert_ne!(p.state(), State::Failed);
        if seen.last() != Some(&p.heading()) {
            seen.push(p.heading());
        }
    }
    let at = |what: &str| seen.iter().position(|h| h == what);
    assert_eq!(at("Downloading Project Sol"), Some(0), "{seen:?}");
    assert_eq!(at(HEAD), Some(1), "{seen:?}");
    assert_eq!(seen.last().map(String::as_str), Some("Ready to play"));
    assert!(
        !seen
            .iter()
            .any(|h| h.contains("is running") || h.contains("Nothing was")),
        "{seen:?}"
    );
    assert_eq!(p.state(), State::Done);
    assert_eq!(installs(&p.asked()), 2, "asked again once the game was closed");
}
