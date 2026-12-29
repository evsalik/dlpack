//! From wait.js (app 1.3.0): Install while Deadlock runs waits until it is closed and then installs by itself.
//! Left to the window's own tests: that the link and the words fit, colours, that nothing moves (1), the focus (5).

use crate::page::{Ask, Hear, Page};
use crate::pc::{Who, newer, setup, with};
use dlpack_model::{Group, Panel, State};
use serde_json::{Value, json};

fn worked() -> Value {
    json!({"ok": true, "title": "", "why": "", "notes": []})
}

fn game_was_started() -> Value {
    json!({"ok": false, "title": "Deadlock is running", "why": "Close the game, then try again.", "notes": [],
        "running": true})
}

/// The whole look while the game has to be closed first.
fn assert_waits(p: &Page) {
    assert_eq!(p.state(), State::Installing);
    assert!(p.waiting());
    assert_eq!(p.heading(), "Close Deadlock first");
    assert_eq!(p.sub(), "The install then starts by itself. Install later");
    assert_eq!(p.sub_links(), ["Install later"]);
    assert_eq!(p.button(), "Waiting", "no share, nobody knows how long");
    assert!(!p.tabs_shown());
    assert_eq!(p.bar(), "", "nothing else to press");
    assert_eq!(p.open_panel(), None);
}

fn installs(asked: &[Ask]) -> usize {
    asked.iter().filter(|a| matches!(a, Ask::Install(_))).count()
}

/// Presses Install while the game runs.
fn install_with_the_game_open(p: &mut Page) {
    p.go();
    assert!(p.asked().contains(&Ask::WaitForGame));
    p.hear(Hear::Game(true));
}

/// wait.js 1: it waits, and installs what was picked as soon as the game is closed, once.
#[test]
fn installs_when_the_game_is_closed() {
    let mut p = Page::open(Who::Yours);
    p.tab(Panel::Map).pick("snow", "falling");
    install_with_the_game_open(&mut p);
    assert_waits(&p);
    p.wait(1200);
    assert_waits(&p);
    assert_eq!(installs(&p.asked()), 0);
    p.hear(Hear::Game(false));
    let asked = p.asked();
    assert_eq!(installs(&asked), 1);
    let picked = asked.iter().find_map(|a| match a {
        Ask::Install(picks) => Some(picks.word("snow")),
        _ => None,
    });
    assert_eq!(picked, Some("falling"));
    p.hear(Hear::Step(json!({"name": "Adding mods", "share": 0.2})));
    assert!(!p.waiting());
    assert_eq!(p.sub(), "Keep Deadlock closed.");
    assert!(p.button().ends_with('%'), "{}", p.button());
    p.hear(Hear::Installed(worked(), Some(setup(Who::Yours))))
        .wait(1000);
    assert_eq!(p.state(), State::Done);
    assert_eq!(installs(&p.asked()), 0, "once");
}

/// wait.js 2: "Install later" leads back to the open tab with the same picks, nothing is installed when the game
/// closes, and Install works again.
#[test]
fn install_later_leads_back() {
    for (tab, group) in [
        (None, None),
        (Some(Panel::Map), None),
        (Some(Panel::Mods), Some(Group::Qol)),
        (Some(Panel::Graphics), None),
    ] {
        let mut p = Page::open(Who::Yours);
        p.tab(Panel::Map).pick("snow", "falling");
        match (tab, group) {
            (None, _) => p.click_tab(Panel::Map),
            (Some(_), Some(group)) => p.mods(group),
            (Some(tab), None) => p.tab(tab),
        };
        let (mut before, picks) = (p.view(), p.s().clone());
        install_with_the_game_open(&mut p);
        assert_waits(&p);
        p.press("Install later");
        // the wait stood in the tab's place: what was new on it has been on the screen by now, so its dot is gone
        // (the page's `meet`). The word "New" stays in the row
        for tab in before.tabs.iter_mut().filter(|t| t.open) {
            tab.fresh = false;
            // the Hideout fix is new in another kind of mod than the one open
            let unseen = |line: &str| group.is_some() && line == "New: Hideout fix";
            tab.tip.retain(|line| !line.starts_with("New: ") || unseen(line));
            tab.fresh = tab.tip.iter().any(|line| line.starts_with("New: "));
        }
        assert!(p.asked().contains(&Ask::StopWaiting));
        assert_eq!(p.state(), State::Ready);
        assert_eq!(p.button(), "Install");
        assert_eq!(p.open_panel(), tab);
        assert_eq!(p.view(), before, "{tab:?}: everything as it was");
        assert_eq!(p.s(), &picks);
        p.hear(Hear::Game(false)).wait(900);
        assert_eq!(p.state(), State::Ready, "called off is called off");
        assert_eq!(installs(&p.asked()), 0);
        install_with_the_game_open(&mut p);
        assert_waits(&p);
        p.hear(Hear::Game(false));
        assert_eq!(installs(&p.asked()), 1);
    }
}

/// wait.js 2: pressed and called off in a hurry, it still waits, and installs once.
#[test]
fn pressed_and_called_off_in_a_hurry() {
    let mut p = Page::open(Who::Yours);
    for _ in 0..4 {
        p.go().hear(Hear::Game(true)).press("Install later");
    }
    p.go().go().hear(Hear::Game(true));
    assert_waits(&p);
    p.hear(Hear::Game(false));
    assert_eq!(installs(&p.asked()), 1);
}

/// wait.js 3: nobody sees that look when the game doesn't run.
#[test]
fn no_trace_of_waiting_when_the_game_is_closed() {
    let mut p = Page::open(Who::Yours);
    p.go();
    for step in 0..3 {
        assert_ne!(p.heading(), "Close Deadlock first", "step {step}");
        assert_ne!(p.button(), "Waiting", "step {step}");
        assert!(!p.waiting(), "step {step}");
        match step {
            0 => p.hear(Hear::Game(false)),
            _ => p.hear(Hear::Step(json!({"name": "Backing up your files", "share": 0.1}))),
        };
    }
    p.hear(Hear::Installed(worked(), Some(setup(Who::Yours))))
        .wait(1000);
    assert_eq!(p.state(), State::Done);
}

/// wait.js 4: started while the install was still downloading: it waits again by itself, without a failed screen,
/// can be called off, and goes on when the game is closed.
#[test]
fn started_during_the_download_it_waits_again() {
    let mut p = Page::open(Who::Yours);
    p.tab(Panel::Sound).go().hear(Hear::Game(false));
    assert_eq!(installs(&p.asked()), 1);
    p.hear(Hear::Step(
        json!({"name": "Getting the Project Sol maps", "share": 0.4}),
    ));
    p.hear(Hear::Installed(game_was_started(), None));
    assert_waits(&p);
    p.press("Install later");
    assert_eq!(p.state(), State::Ready);
    assert_eq!(p.open_panel(), Some(Panel::Sound));

    p.go()
        .hear(Hear::Game(false))
        .hear(Hear::Installed(game_was_started(), None));
    assert_waits(&p);
    p.asked();
    p.hear(Hear::Game(false));
    assert_eq!(installs(&p.asked()), 1, "it asks for the install again");
    p.hear(Hear::Installed(worked(), Some(setup(Who::Yours))))
        .wait(1000);
    assert_eq!(p.state(), State::Done);
}

/// wait.js 5: a second press and Escape do nothing while it waits.
#[test]
fn a_second_press_and_escape_do_nothing() {
    let mut p = Page::open(Who::Yours);
    install_with_the_game_open(&mut p);
    p.go().escape();
    assert_waits(&p);
    assert_eq!(installs(&p.asked()), 0);
}

/// wait.js 6: a new app that arrives meanwhile neither restarts the window nor is offered before the wait is over.
#[test]
fn a_new_app_does_not_end_the_wait() {
    let mut p = Page::open(Who::Yours);
    install_with_the_game_open(&mut p);
    p.hear(Hear::Update(
        json!({"state": "restart", "what": "app", "version": "1.0.0-beta.5"}),
        "12:41",
    ));
    assert_waits(&p);
    let restarts = |asked: Vec<Ask>| asked.iter().filter(|a| matches!(a, Ask::Restart(_))).count();
    assert_eq!(restarts(p.asked()), 0);
    p.press("Install later");
    assert_eq!(restarts(p.asked()), 0);
    assert_eq!(p.bar_links(), ["Restart to update the app"], "now it is offered");
}

/// wait.js 6: new mods that arrive meanwhile are the ones that are installed.
#[test]
fn a_new_pack_is_the_one_that_goes_in() {
    let arrives = |p: &mut Page| {
        let new = newer(setup(Who::Yours), "6.5.0-beta.9", 0..1);
        p.arrives(new, "12:41");
    };
    let mut p = Page::open(Who::Yours);
    install_with_the_game_open(&mut p);
    arrives(&mut p);
    assert_waits(&p);
    p.hear(Hear::Game(false));
    let after = with(
        setup(Who::Yours),
        json!({"pack": "6.5.0-beta.9", "packInGame": "6.5.0-beta.9"}),
    );
    p.hear(Hear::Installed(worked(), Some(after))).wait(1000);
    assert_eq!(p.sub(), "Your game now has pack 6.5.0-beta.9");

    let mut p = Page::open(Who::Yours);
    install_with_the_game_open(&mut p);
    arrives(&mut p);
    p.press("Install later");
    assert_eq!(p.state(), State::Ready);
    assert_eq!(p.heading(), "Pack 6.5.0-beta.9 is ready");
}

/// wait.js 7: on a first start the last mods come first, then the game is asked about. Called off, the check for
/// updates that had to wait runs.
#[test]
fn first_start_waits_for_the_mods_and_then_for_the_game() {
    let mut p = Page::empty();
    let getting = |share: f64, pending: &[&str]| {
        Hear::Fetch(
            json!({"state": "getting", "share": share, "size": 19_900_000, "pending": pending, "view": true}),
            None,
        )
    };
    p.hear(Hear::Fetch(json!({"state": "view"}), Some(setup(Who::First))));
    p.hear(getting(0.5, &["HUD++", "Particle Pruning"]));
    p.go();
    assert_eq!(p.heading(), "Getting the last mods");
    p.asked();
    p.hear(getting(1.0, &[]));
    p.hear(Hear::Fetch(json!({"state": "ready"}), Some(setup(Who::First))));
    p.hear(Hear::Game(true));
    assert_waits(&p);
    p.press("Install later");
    assert_eq!(p.state(), State::Ready);
    assert_eq!(p.button(), "Install");
    let asked = p.asked();
    assert_eq!(installs(&asked), 0);
    assert!(asked.contains(&Ask::Check), "the check for updates runs now");
    p.go().hear(Hear::Game(true)).hear(Hear::Game(false));
    assert_eq!(installs(&p.asked()), 1, "then once");
}
