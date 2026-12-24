//! From e2e-share.js (app 1.3.0), which copied setups on one made-up PC and pasted them on another, with the
//! real engine and pack: what the window shows, picks and asks the engine for. That the same files are in
//! both games afterwards is the engine's part, thousands of random codes there and back are the share code's
//! own test.

use crate::finished::after_install;
use crate::page::{Ask, Hear, Page};
use crate::pc::{Who, setup};
use crate::share::{REST, assert_changes, code, paste_setup};
use dlpack_model::{Panel, Picks};

/// The friend's code as it comes out of a chat: words around it, and broken into two lines.
fn from_a_chat() -> String {
    format!(
        "yo take mine:\r\n{}\r\n{}\r\nits good",
        &code("friend")[..50],
        &code("friend")[50..]
    )
}

fn installed(p: &mut Page) -> Picks {
    p.asked();
    p.go().hear(Hear::Game(false));
    let found = p.asked().into_iter().find_map(|a| match a {
        Ask::Install(picks) => Some(*picks),
        _ => None,
    });
    found.expect("an install")
}

/// e2e-share.js, the four pairs of PCs: a code broken into lines is read whole. Nothing of it is left out,
/// nothing is picked yet, and it names what is the player's own.
#[test]
fn a_code_broken_into_lines_is_read() {
    let mut p = Page::open(Who::Mine);
    let before = p.s().clone();
    paste_setup(&mut p, Some(&from_a_chat()));
    assert_eq!(p.lines().first().map(String::as_str), Some("This setup changes"));
    assert_eq!(p.says("Left out"), None);
    assert_eq!(p.says("Stays as it is").as_deref(), Some(REST));
    assert_eq!(p.s(), &before, "only shown");
}

/// e2e-share.js, the four pairs of PCs: Install gets the friend's picks, with the player's own resolution,
/// keybind and own mods.
#[test]
fn install_gets_the_friends_picks_and_the_own_resolution() {
    let mut p = Page::open(Who::Mine);
    p.tab(Panel::Graphics).pick("res", "1920x1080");
    let own = p.s().clone();
    paste_setup(&mut p, Some(&from_a_chat()));
    p.press("Use this setup");
    let picked = p.s().clone();
    let sent = installed(&mut p);
    assert_eq!(sent, picked);
    assert_eq!((sent.word("light"), sent.word("thick")), ("brighter", "2"));
    assert_eq!(sent.fov(), 2.12);
    assert!(!sent.has("HUD++"));
    for id in ["res", "bind", "cpu"] {
        assert_eq!(sent.get(id), own.get(id), "{id} is the player's own");
    }
    assert_eq!(sent.skins, own.skins);
}

/// e2e-share.js, the four pairs of PCs: opened again after the install, all of it is read back from the game,
/// so the same code brings nothing new.
#[test]
fn after_the_install_it_is_the_own_setup() {
    let mut p = Page::open(Who::Mine);
    paste_setup(&mut p, Some(code("friend")));
    p.press("Use this setup");
    let mut p = Page::with(after_install(&p, &setup(Who::Mine)));
    assert_eq!(p.val("bind"), "on", "the own keybind");
    paste_setup(&mut p, Some(code("friend")));
    assert_eq!(
        p.says("Paste setup").as_deref(),
        Some("You already have this setup picked.")
    );
}

/// e2e-share.js, "the code of a first install": on a PC with other picks it leads back to what a first
/// install gives.
#[test]
fn the_code_of_a_first_install_leads_back_to_it() {
    let mut p = Page::open(Who::Mine);
    paste_setup(&mut p, Some(code("first install")));
    assert_changes(
        &p,
        &[
            (
                "Settings",
                "Lighting from Project Sol to Brighter | Snow from None to On the ground | \
                 Field of view from 1.8 to 2.4",
            ),
            ("Off", "No music, quieter guns, Kill sounds"),
            ("Stays as it is", REST),
        ],
    );
    p.press("Use this setup");
    let first = Page::open(Who::First);
    let ids = [
        "flash", "thick", "light", "low", "snow", "hide", "fov", "preset", "farz", "voice",
    ];
    for id in ids {
        assert_eq!(p.val(id), first.val(id), "{id}");
    }
    for m in p.pack().mods.iter().filter(|m| m.at.is_empty()) {
        assert_eq!(p.s().has(&m.name), first.s().has(&m.name), "{}", m.name);
    }
}
