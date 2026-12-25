//! From startmenu.js and e2e-startmenu.js (app 1.3.0): the line about the Start menu in the panel behind the
//! title, when it is there and what it says. What the engine does with the entry is tested in
//! app/shell/tests/shortcut.rs.
//! Left to the window's own tests: that the line and its link stay in their place, and the keyboard.

use crate::page::{Ask, Hear, Page};
use crate::pc::{Who, setup, with};
use crate::states::installed;
use dlpack_model::{Panel, State};
use serde_json::json;

const IN: &str = "Deadlock Pack is in there.";
const OUT: &str = "Deadlock Pack is not in there.";

/// The panel behind the title is open on a PC where the app is ("in") or isn't ("out") in the Start menu.
fn panel(menu: Option<&'static str>) -> Page {
    let mut p = Page::open(Who::Same);
    p.hear(Hear::StartMenu(menu)).press_title();
    p.asked();
    p
}

fn assert_says(p: &Page, words: &str, link: &str) {
    assert_eq!(p.says("Start menu").as_deref(), Some(words));
    let links = p.panel_links();
    let there: Vec<&String> = links
        .iter()
        .filter(|l| *l == "Remove" || *l == "Add it")
        .collect();
    assert_eq!(there, [link]);
}

/// startmenu.js "in, taken out, put back": the line says whether the app is in there and offers the other
/// way. It follows the line about the game folder.
#[test]
fn says_whether_the_app_is_in_there() {
    let mut p = panel(Some("in"));
    assert_says(&p, IN, "Remove");
    let lines = p.lines();
    let folder = lines.iter().position(|l| l.starts_with("Game folder")).unwrap();
    assert!(lines[folder + 1].starts_with("Start menu"), "{lines:?}");

    p.press("Remove");
    assert_eq!(p.asked(), [Ask::StartMenu(false)]);
    p.hear(Hear::StartMenu(Some("out")));
    assert_says(&p, OUT, "Add it");

    p.press("Add it");
    assert_eq!(p.asked(), [Ask::StartMenu(true)]);
    p.hear(Hear::StartMenu(Some("in")));
    assert_says(&p, IN, "Remove");
}

/// startmenu.js "it is still so when the panel is opened again".
#[test]
fn it_is_remembered() {
    let mut p = panel(Some("in"));
    p.press("Remove").hear(Hear::StartMenu(Some("out")));
    p.press_title().press_title();
    assert_says(&p, OUT, "Add it");
}

/// startmenu.js "Windows says no", e2e-startmenu.js "Windows says no": the words say so, and the link stays
/// the same and can be pressed again.
#[test]
fn windows_says_no() {
    let mut p = panel(Some("out"));
    p.press("Add it").hear(Hear::StartMenuDenied);
    assert_says(&p, "Windows did not allow that.", "Add it");
    p.press("Add it").hear(Hear::StartMenu(Some("in")));
    assert_says(&p, IN, "Remove");
}

/// startmenu.js "the panel was shut before the answer came": it stays shut and knows the answer.
#[test]
fn shut_before_the_answer_came() {
    let mut p = panel(Some("in"));
    p.press("Remove").press_title();
    p.hear(Hear::StartMenu(Some("out")));
    assert_eq!(p.open_panel(), None);
    p.press_title();
    assert_says(&p, OUT, "Add it");
}

/// startmenu.js "where the app has no say", e2e-startmenu.js "not ours" and "practice": no such line, the
/// rest of the panel is as always.
#[test]
fn no_line_where_the_app_has_no_say() {
    let p = panel(None);
    assert_eq!(p.says("Start menu"), None);
    let links = p.panel_links();
    assert!(!links.iter().any(|l| l == "Remove" || l == "Add it"), "{links:?}");
    assert!(p.says("Game folder").is_some());
}

/// startmenu.js "also when Deadlock was not found".
#[test]
fn also_without_a_game() {
    let lost = with(setup(Who::Yours), json!({"found": false, "choices": null}));
    let mut p = Page::with(lost);
    p.hear(Hear::StartMenu(Some("out"))).press_title();
    assert_eq!(p.state(), State::Lost);
    assert_says(&p, OUT, "Add it");
}

/// e2e-startmenu.js "the first install makes the entry": the panel knows it afterwards. Taken out by the
/// player, it is still out after the next install.
#[test]
fn the_panel_knows_what_an_install_made() {
    let worked = || json!({"ok": true, "title": "", "why": "", "notes": []});
    let mut p = Page::open(Who::First);
    p.hear(Hear::StartMenu(Some("out"))).press_title();
    assert_says(&p, OUT, "Add it");
    let after = installed(&p, setup(Who::First));
    p.install(after.clone(), worked())
        .hear(Hear::StartMenu(Some("in")));
    p.press_title();
    assert_eq!(p.open_panel(), Some(Panel::About));
    assert_says(&p, IN, "Remove");
    p.press("Remove").hear(Hear::StartMenu(Some("out")));
    // Install rests while the game holds all that is picked: change something first
    p.tab(Panel::Map).flip("hide");
    p.install(after, worked()).hear(Hear::StartMenu(Some("out")));
    p.press_title();
    assert_says(&p, OUT, "Add it");
}
