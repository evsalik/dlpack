//! From e2e-errors.js (app 1.3.0): installs, downloads and starts that really fail. That set ran the page
//! against the real engine; here the engine's answers come in as JSON, and only what the window makes of them
//! is checked. Left to the engine's own tests: its sentences and that they name no path (tests/trouble.rs),
//! what "Copy details" copies (tests/details.rs), that the game is as before and that a damaged file is
//! noticed. The words and links of the failed screen itself are in errors.rs.

use crate::page::{Ask, Hear, Page};
use crate::pc::{Who, setup};
use dlpack_model::State;
use serde_json::{Value, json};

const NOT_HANDED_OUT: &str =
    "GitHub did not hand out one of the files (error 404). Try again in a few minutes.";

fn worked() -> Value {
    json!({"ok": true, "title": "", "why": "", "notes": []})
}

fn refused(why: &str, more: Value) -> Value {
    let mut reply =
        json!({"ok": false, "title": "Nothing was changed", "why": why, "notes": [], "fault": true});
    for (key, value) in more.as_object().expect("fields") {
        reply[key] = value.clone();
    }
    reply
}

fn installs(p: &mut Page) -> usize {
    let asked = p.asked();
    asked.iter().filter(|a| matches!(a, Ask::Install(_))).count()
}

fn getting(share: f64, pending: &[&str]) -> Hear {
    Hear::Fetch(
        json!({"state": "getting", "share": share, "size": 19_900_000, "pending": pending, "view": true}),
        None,
    )
}

/// e2e-errors.js, "backup": once the reason is gone, "Try again" in the same window installs.
#[test]
fn try_again_installs() {
    let mut p = Page::open(Who::Yours);
    p.go().hear(Hear::Game(false));
    assert_eq!(installs(&mut p), 1);
    let why = "The app could not write to its backup folder.";
    p.hear(Hear::Installed(refused(why, json!({"nolog": true})), None));
    assert_eq!(p.state(), State::Failed);
    p.install(setup(Who::Yours), worked());
    assert_eq!(installs(&mut p), 1);
    assert_eq!(p.state(), State::Done);
}

/// e2e-errors.js, "refused file": failed twice, the window says what the last install said.
#[test]
fn a_second_failure_says_its_own() {
    let mut p = Page::open(Who::Yours);
    let why = "Windows did not let the app open autoexec.cfg in the game folder. Close Deadlock and Steam, \
               then try again. If that does not help, restart the PC.";
    for (reply, sub) in [
        (
            refused("The first reason.", json!({"nolog": true})),
            "The first reason. Copy details".to_string(),
        ),
        (refused(why, json!({})), format!("{why} Open log Copy details")),
        (
            refused("The third reason.", json!({"fault": false})),
            "The third reason. Open log".to_string(),
        ),
    ] {
        p.go()
            .hear(Hear::Game(false))
            .hear(Hear::Installed(reply, None))
            .wait(400);
        assert_eq!(p.heading(), "Nothing was changed");
        assert_eq!(p.sub(), sub);
    }
}

/// e2e-errors.js, "missing file": the pack saved on this PC was damaged. "Try again" downloads what is
/// missing first and then installs by itself.
#[test]
fn a_damaged_pack_is_downloaded_before_the_next_try() {
    let why = "The pack saved on this PC was damaged. Try again, and the app downloads what it needs first.";
    let mut p = Page::open(Who::Yours);
    p.go().hear(Hear::Game(false)).hear(Hear::Installed(
        refused(why, json!({"refetch": true, "nolog": true})),
        None,
    ));
    assert_eq!(p.sub(), format!("{why} Copy details"), "no log yet");
    p.asked();
    p.go();
    let asked = p.asked();
    assert!(asked.contains(&Ask::Fetch), "{asked:?}");
    assert!(!asked.iter().any(|a| matches!(a, Ask::Install(_))));
    assert_eq!(p.heading(), "Getting the last mods");
    p.hear(getting(0.3, &["HUD++"]));
    p.hear(Hear::Fetch(json!({"state": "ready"}), Some(setup(Who::Yours))));
    p.hear(Hear::Game(false));
    assert_eq!(installs(&mut p), 1);
    p.hear(Hear::Installed(worked(), Some(setup(Who::Yours))))
        .wait(1000);
    assert_eq!(p.state(), State::Done);
}

/// e2e-errors.js, "first download": a file is missing on the server. The window that is already there says
/// so, "Try again" goes on with the download, and then Install is back.
#[test]
fn the_download_goes_on_after_a_failure() {
    let mut p = Page::empty();
    p.hear(getting(0.2, &["HUD++", "Particle Pruning"]));
    p.hear(Hear::Fetch(json!({"state": "view"}), Some(setup(Who::First))));
    assert_eq!(p.heading(), "Ready to install");
    p.hear(Hear::Fetch(
        json!({"state": "failed", "why": NOT_HANDED_OUT}),
        None,
    ));
    assert_eq!(p.state(), State::Ready);
    assert!(p.tabs_shown());
    assert_eq!(p.heading(), "The download failed");
    assert_eq!(p.sub(), format!("{NOT_HANDED_OUT} Copy details"));
    assert_eq!(p.button(), "Try again");
    p.asked();
    p.go();
    assert_eq!(p.button(), "Checking");
    let asked = p.asked();
    assert!(asked.contains(&Ask::Fetch), "{asked:?}");
    assert!(!asked.contains(&Ask::WaitForGame), "that press installs nothing");
    p.hear(Hear::Fetch(json!({"state": "ready"}), Some(setup(Who::First))));
    assert_eq!(p.heading(), "Ready to install");
    assert_eq!(p.button(), "Install");
    p.install(setup(Who::Yours), worked());
    assert_eq!(p.state(), State::Done);
}

/// e2e-errors.js, "first download": Install was pressed early and waits for the mods. When they fail, so does
/// the install, and it says that the game was not touched.
#[test]
fn an_install_that_waits_for_the_mods_fails_with_them() {
    let mut p = Page::empty();
    p.hear(Hear::Fetch(json!({"state": "view"}), Some(setup(Who::First))));
    p.hear(getting(0.5, &["HUD++"]));
    p.go();
    assert_eq!(p.heading(), "Getting the last mods");
    p.hear(Hear::Fetch(
        json!({"state": "failed", "why": NOT_HANDED_OUT}),
        None,
    ));
    assert_eq!(p.state(), State::Failed);
    assert_eq!(p.heading(), "The download failed");
    assert_eq!(
        p.sub(),
        format!("{NOT_HANDED_OUT} Your game was not changed. Copy details")
    );
    assert_eq!(p.button(), "Try again");
    assert_eq!(installs(&mut p), 0);
}

/// e2e-errors.js, "damaged pack": the saved pack can't be read at the start. The window says so and offers
/// only the details: no button, no tabs.
#[test]
fn a_pack_that_can_not_be_read_at_the_start() {
    let why = "The app's copy of the pack was damaged, so it was thrown away. Close the app and open it \
               again, then it gets a new one.";
    let mut p = Page::empty();
    p.cannot_read(why);
    assert_eq!(p.heading(), "The pack could not be read");
    assert_eq!(p.sub(), format!("{why} Copy details"));
    assert_eq!(p.sub_links(), ["Copy details"]);
    assert_eq!(p.button(), "", "nothing to press");
    assert!(!p.tabs_shown());
    p.asked();
    p.press("Copy details");
    assert_eq!(
        p.asked(),
        [Ask::Details(format!("The pack could not be read. {why}"))]
    );
    p.hear(Hear::Copied(true));
    assert_eq!(p.sub_links(), ["Copied"]);
}

/// e2e-errors.js, "update": new mods that could not be downloaded, after a check that found nothing newer.
#[test]
fn new_mods_that_could_not_be_downloaded() {
    let why = "The new mods were not downloaded. GitHub did not hand out one of the files (error 503). Try \
               again in a few minutes. Nothing changed.";
    let mut p = Page::open(Who::Yours);
    p.hear(Hear::Update(json!({"state": "current"}), "12:40"))
        .wait(1000);
    p.press_title();
    p.hear(Hear::Update(
        json!({"state": "failed", "what": "pack", "version": "6.5.0-beta.9", "why": why}),
        "12:41",
    ));
    assert_eq!(p.says("Updates").as_deref(), Some(why));
    assert_eq!(p.panel_links()[..2], ["Try again", "Copy details"]);
    p.asked();
    p.press("Try again");
    assert!(p.asked().contains(&Ask::Check));
}
