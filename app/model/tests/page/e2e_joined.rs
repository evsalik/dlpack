//! From e2e-joined.js (app 1.3.0): where undo, "Remove everything", the wait for Deadlock, the words after a
//! failure, shared setups and the Start menu meet. The engine's answers come as JSON, on the real pack 6.6.0.
//!
//! Left to the engine's tests: every comparison of files, that the details name nobody and what they hold
//! besides the window's words (2, 3), the words of each failure and that they name no path (2), the entry in
//! the Start menu itself (5). That a held or locked file stops an install in the middle is theirs, too.

use crate::e2e::{about, agree, installs, one_install, removed, two_installs, worked};
use crate::e2e_packs::{first, in_game, picked};
use crate::page::{Ask, Hear, Page};
use crate::pc::with;
use crate::share::code;
use dlpack_model::{Group, Panel, State, Val};
use serde_json::{Value, json};

fn failed(title: &str, why: &str) -> Value {
    json!({"ok": false, "title": title, "why": why, "notes": [], "fault": true})
}

fn row(p: &Page, label: &str) -> String {
    p.says(label)
        .unwrap_or_else(|| panic!("no {label:?} in {:?}", p.lines()))
}

// ---- 1. Deadlock runs when Undo or Remove is pressed

/// The three ways back: the link, what the engine is asked for, the word for it, the setup before and what is
/// possible.
fn ways_back() -> [(&'static str, Ask, &'static str, Value, Value); 3] {
    [
        (
            "Undo the last install",
            Ask::Undo,
            "undo",
            in_game("6.6.0"),
            two_installs(),
        ),
        (
            "Remove everything",
            Ask::Remove(true),
            "removal",
            in_game("6.6.0"),
            two_installs(),
        ),
        ("Undo the removal", Ask::Undo, "undo", first("6.6.0"), removed()),
    ]
}

fn assert_waits(p: &Page, word: &str) {
    assert_eq!(p.state(), State::Installing);
    assert_eq!(p.heading(), "Close Deadlock first");
    assert_eq!(p.sub(), format!("The {word} then starts by itself. Cancel"));
    assert_eq!(p.sub_links(), ["Cancel"]);
    assert_eq!(p.button(), "Waiting");
}

/// e2e-joined.js 1: each waits until Deadlock is closed, asks the engine for nothing meanwhile, and then goes
/// on by itself.
#[test]
fn going_back_waits_for_the_game() {
    for (link, ask, word, setup, ways) in ways_back() {
        let mut p = Page::with(setup);
        about(&mut p, ways).press(link);
        p.asked();
        p.go().hear(Hear::Game(true)).wait(2500);
        assert_waits(&p, word);
        assert!(!p.asked().contains(&ask), "{link}");
        p.hear(Hear::Game(false));
        assert!(p.asked().contains(&ask), "{link}");
        p.hear(Hear::WentBack(worked(), Some(in_game("6.6.0"))))
            .wait(1000);
        assert_eq!(p.state(), State::Went, "{link}");
    }
}

/// e2e-joined.js 1: called off, it stays off when the game is closed. The window is where the question was
/// asked, and it can be asked again.
#[test]
fn going_back_is_called_off() {
    for (link, ask, word, setup, ways) in ways_back() {
        let mut p = Page::with(setup);
        about(&mut p, ways.clone()).press(link);
        p.asked();
        p.go().hear(Hear::Game(true)).press("Cancel");
        assert!(p.asked().contains(&Ask::StopWaiting), "{link}");
        assert_eq!(p.state(), State::Ready, "{link}");
        assert_eq!(p.open_panel(), Some(Panel::About), "{link}");
        p.hear(Hear::Game(false)).wait(5000);
        assert_eq!(p.state(), State::Ready, "{link}");
        assert!(!p.asked().contains(&ask), "{link}");
        about(&mut p, ways).press(link).go().hear(Hear::Game(true));
        assert_waits(&p, word);
    }
}

// ---- 2. an undo or a removal that is stopped

const HELD: &str = "Another program is using gameinfo.gi. Close it, then try again.";
const REFUSED: &str =
    "Windows did not let the app change gameinfo.gi. Close Deadlock and Steam, then try again.";

/// e2e-joined.js 2: nothing was changed, and the engine's words say what to do. "Copy details" has what the
/// window says, "Try again" asks the question again, Cancel leads back, and then it works.
#[test]
fn going_back_is_stopped() {
    for why in [HELD, REFUSED] {
        for (link, question) in [
            ("Undo the last install", "Undo the last install?"),
            ("Remove everything", "Remove everything?"),
        ] {
            let mut p = Page::with(in_game("6.6.0"));
            about(&mut p, two_installs()).press(link);
            p.go()
                .hear(Hear::Game(false))
                .hear(Hear::WentBack(failed("Nothing was changed", why), None));
            assert_eq!(p.state(), State::Nope);
            assert_eq!(p.heading(), "Nothing was changed");
            assert!(p.sub().starts_with(why), "{}", p.sub());
            assert_eq!(p.sub_links(), ["Open log", "Copy details"]);
            assert_eq!(p.button(), "Try again");
            p.asked();
            p.press("Copy details");
            assert_eq!(p.asked(), [Ask::Details(format!("Nothing was changed. {why}"))]);
            p.go().hear(Hear::GoingBack(Some(two_installs())));
            assert_eq!(p.state(), State::Ask);
            assert_eq!(p.heading(), question);
            p.press("Cancel");
            assert_eq!(p.state(), State::Ready);
            assert_eq!(p.heading(), "The pack is in your game");
            about(&mut p, two_installs()).press("Undo the last install");
            agree(&mut p, in_game("6.6.0"), worked());
            assert_eq!(p.state(), State::Went);
        }
    }
}

// ---- 3. an install that fails in the middle and can't put everything back

const MIXED: &str = "Not all files were put back";
const LOCKED: &str = "Windows did not let the app change the addons folder.";

fn mixed(undo: bool) -> Value {
    let mut reply = failed(MIXED, LOCKED);
    reply["mixed"] = json!(true);
    reply["undo"] = json!(undo);
    reply
}

/// e2e-joined.js 3: the failed screen offers the undo of just that install. Cancel leads back to the same
/// words; the undo ends it, and the next install works.
#[test]
fn a_failed_install_is_undone() {
    let mut p = Page::with(first("6.6.0"));
    p.go()
        .hear(Hear::Game(false))
        .hear(Hear::Installed(mixed(true), None));
    let assert_failed = |p: &Page| {
        assert_eq!(p.state(), State::Failed);
        assert_eq!(p.heading(), MIXED);
        assert!(p.sub().starts_with(LOCKED), "{}", p.sub());
        assert!(!p.sub().contains("RESTORE"), "{}", p.sub());
        assert_eq!(p.sub_links(), ["Undo this install", "Copy details"]);
    };
    assert_failed(&p);
    p.press("Undo this install")
        .hear(Hear::GoingBack(Some(one_install())));
    assert_eq!(p.state(), State::Ask);
    assert_eq!(p.heading(), "Undo the last install?");
    assert_eq!(row(&p, "Comes back"), "The game without the pack");
    p.press("Cancel");
    assert_failed(&p);
    p.press("Undo this install")
        .hear(Hear::GoingBack(Some(one_install())));
    agree(&mut p, first("6.6.0"), worked());
    assert_eq!(p.heading(), "Undone");
    assert_eq!(p.sub(), "The game is as it was before the pack");
    p.press("Change something");
    assert_eq!(p.heading(), "Ready to install");
    p.install(in_game("6.6.0"), worked());
    assert_eq!(p.state(), State::Done);
}

/// e2e-joined.js 3: where that install can't be undone, the backup is offered instead.
#[test]
fn a_failed_install_without_an_undo() {
    let mut p = Page::with(first("6.6.0"));
    p.go()
        .hear(Hear::Game(false))
        .hear(Hear::Installed(mixed(false), None));
    assert_eq!(p.heading(), MIXED);
    assert_eq!(p.sub_links(), ["Open backup", "Copy details"]);
}

// ---- 4. a friend's setup, with switches

/// The friend's picks: three of the four switches on, another field of view, quieter voices, one mod off.
fn friends() -> Value {
    json!({"fov": 2.35, "voice": 50, "see": {"far": "on", "heroes": "on", "effects": "off", "glow": "on"},
        "mods": {"No UI blur": false}})
}

/// The window on the friend's PC, with these picks made and not installed.
fn friend() -> Page {
    let mut p = Page::with(first("6.6.0"));
    p.tab(Panel::Graphics).type_fov("2.35");
    for id in ["see-far", "see-heroes", "see-glow"] {
        p.flip(id);
    }
    p.tab(Panel::Sound).pick("voice", Val::Num(50.0));
    p.mods(Group::Qol).switch("No UI blur");
    p
}

/// e2e-joined.js 4: "Copy setup" gives the same line as the page did.
#[test]
fn a_setup_with_switches_is_copied() {
    let mut p = friend();
    p.asked();
    p.tab(Panel::Full).press("Copy setup");
    assert!(
        p.asked()
            .contains(&Ask::Copy(code("friend of the joined checks").into()))
    );
}

/// e2e-joined.js 4: pasted, it says what it would change, the switches by their names, and leaves nothing
/// out.
#[test]
fn a_pasted_setup_says_what_it_changes() {
    let mut p = Page::with(in_game("6.6.0"));
    p.paste(Some(code("friend of the joined checks")));
    assert_eq!(p.open_panel(), Some(Panel::Paste));
    assert_eq!(p.lines()[0], "This setup changes");
    assert_eq!(
        row(&p, "Settings"),
        "Field of view from 2.4 to 2.35 | Hero voices from 100% to 50%"
    );
    assert_eq!(
        row(&p, "On"),
        "Small things far away, Full hero models, Trooper and boss glow"
    );
    assert_eq!(row(&p, "Off"), "No UI blur");
    assert_eq!(p.says("Left out"), None);
}

/// e2e-joined.js 4: used, the switches are picked, and all of it is kept for the next start.
#[test]
fn a_pasted_setup_is_used_and_kept() {
    let mut p = Page::with(in_game("6.6.0"));
    p.paste(Some(code("friend of the joined checks"))).asked();
    p.press("Use this setup").wait(700);
    let see = |id: &str| p.s().see[id].clone();
    assert_eq!(
        ["far", "heroes", "effects", "glow"].map(see),
        ["on", "on", "off", "on"]
    );
    assert_eq!((p.val("fov"), p.val("voice")), ("2.35".into(), "50".into()));
    let kept = json!({"fov": 2.35, "voice": 50, "see": {"far": "on", "heroes": "on", "glow": "on"},
        "mods": {"No UI blur": false}});
    let asked = p.asked().into_iter().find_map(|a| match a {
        Ask::Keep(picks) => picks,
        _ => None,
    });
    // as numbers: 50 and 50.0 are the same pick
    let typed = |v: Value| serde_json::from_value::<dlpack_model::Picks>(v).unwrap();
    assert_eq!(asked.map(typed), Some(typed(kept.clone())));

    let p = Page::with(with(in_game("6.6.0"), json!({"lastPicks": kept})));
    assert_eq!(p.heading(), "Your last picks are back");
    assert_eq!(p.sub_links(), ["Drop them", "4 changes"]);
}

/// e2e-joined.js 4: installed and undone, the picks are the player's own again. Nothing is left of the pasted
/// setup or of the kept picks.
#[test]
fn a_pasted_setup_is_installed_and_undone() {
    let mut p = Page::with(in_game("6.6.0"));
    let mine = p.s().clone();
    p.paste(Some(code("friend of the joined checks")))
        .press("Use this setup");
    let mut reply = worked();
    reply["gain"] = json!({"first": false, "change": -0.05, "total": 0.44, "changeLow": null,
        "totalLow": null, "rows": [{"name": "Small things far away", "how": "settings", "avg": -0.052}]});
    p.install(picked(in_game("6.6.0"), friends()), reply);
    let bars = p.figure().expect("a figure").bars;
    assert_eq!(bars[0].name, "Small things far away");
    p.press("Undo this install")
        .hear(Hear::GoingBack(Some(two_installs())));
    agree(&mut p, in_game("6.6.0"), worked());
    assert_eq!(p.state(), State::Went);
    p.press("Change something");
    assert_eq!(p.s(), &mine);
    assert_eq!(p.open_panel(), None);
    assert_eq!(p.heading(), "The pack is in your game");
    assert_eq!(p.sub(), "17 mods, recommended settings");
}

// ---- 5. everything out, the Start menu, and a pasted setup that brings it back

/// e2e-joined.js 5: the panel has the Start menu and the ways back at once. After a removal, the next start
/// still says that the app is in the Start menu.
#[test]
fn the_start_menu_stays_after_a_removal() {
    const IN: &str = "Deadlock Pack is in there.";
    let mut p = Page::with(in_game("6.6.0"));
    p.hear(Hear::StartMenu(Some("in")));
    about(&mut p, one_install());
    assert_eq!(row(&p, "Start menu"), IN);
    assert!(p.says("Go back").is_some());
    p.asked();
    p.press("Remove everything");
    let mut reply = worked();
    reply["check"] = json!(true);
    agree(&mut p, first("6.6.0"), reply);
    assert_eq!(p.heading(), "The pack is out");
    let asked = p.asked();
    assert!(!asked.iter().any(|a| matches!(a, Ask::StartMenu(_))), "{asked:?}");
    let mut p = Page::with(first("6.6.0"));
    p.hear(Hear::StartMenu(Some("in")));
    assert_eq!(p.heading(), "Ready to install");
    about(&mut p, removed());
    assert_eq!(row(&p, "Start menu"), IN);
}

/// e2e-joined.js 5: without any own mod in the game, one step may be left after a removal, or the game is as
/// shipped.
#[test]
fn what_is_left_after_a_removal_without_own_mods() {
    for (check, line) in [
        (true, "One step left: let Steam check the files"),
        (false, "The game is as Valve ships it"),
    ] {
        let mut ways = one_install();
        ways["remove"]["own"] = json!(0);
        let mut p = Page::with(in_game("6.6.0"));
        about(&mut p, ways).press("Remove everything");
        assert_eq!(p.says("Your mods"), None);
        let mut reply = worked();
        reply["check"] = json!(check);
        agree(&mut p, first("6.6.0"), reply);
        assert_eq!(p.sub(), line);
    }
}

/// e2e-joined.js 5: a pasted setup can be used and installed on a game without the pack.
#[test]
fn a_pasted_setup_before_a_first_install() {
    let mut p = Page::with(first("6.6.0"));
    p.paste(Some(code("friend of the joined checks")));
    assert_eq!(p.lines()[0], "This setup changes");
    p.press("Use this setup").asked();
    p.go().hear(Hear::Game(false));
    assert_eq!(installs(&p.asked()), 1);
    p.hear(Hear::Installed(
        worked(),
        Some(picked(in_game("6.6.0"), friends())),
    ))
    .wait(1000);
    assert_eq!(p.state(), State::Done);
}

/// e2e-joined.js 5: taken out of the Start menu by hand, an undo does not ask for the entry again.
#[test]
fn an_undo_does_not_bring_the_start_menu_back() {
    let mut p = Page::with(in_game("6.6.0"));
    p.hear(Hear::StartMenu(Some("in")));
    about(&mut p, one_install());
    p.asked();
    p.press("Remove");
    assert_eq!(p.asked(), [Ask::StartMenu(false)]);
    p.hear(Hear::StartMenu(Some("out")));
    assert_eq!(row(&p, "Start menu"), "Deadlock Pack is not in there.");
    p.press("Undo the last install");
    agree(&mut p, first("6.6.0"), worked());
    assert_eq!(p.state(), State::Went);
    let asked = p.asked();
    assert!(!asked.iter().any(|a| matches!(a, Ask::StartMenu(_))), "{asked:?}");
}
