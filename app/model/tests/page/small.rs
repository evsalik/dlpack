//! From small.js, the three small changes of app 1.1.0: a typed number that is not allowed says why, "Put
//! mine back" after "Use everything recommended", and "Install later" while an early Install waits for its
//! mods. Left to the window's own tests: that the note is whole and moves nothing, that lists and links keep
//! their place, colours, a click on the slider and the click that leaves a box, the focus (2 and 3), what is
//! typed into the box of the field of view before it is left.

use crate::page::{Ask, Hear, Page, words};
use crate::pc::{Who, setup, with};
use dlpack_model::{Action, Group, Panel, Picks, Side, State};
use serde_json::{Value, json};

// ---- 1. a typed number that is not allowed

const FOV: &str = "1.6 to 3 only";
const SIZE: &str = "480 to 16384 only";

/// The notes about a refused number that are on the screen: the row and the words.
fn refused(p: &Page) -> Vec<(&'static str, String)> {
    let fov = p
        .choices("fov")
        .tune
        .and_then(|t| t.refused)
        .map(|text| ("fov", text));
    let size = p.choices("res").size.and_then(|s| s.refused);
    fov.into_iter().chain(size.map(|text| ("res", text))).collect()
}

fn graphics() -> Page {
    let mut p = Page::open(Who::Yours);
    p.tab(Panel::Graphics);
    assert_eq!(refused(&p), []);
    p
}

/// Graphics with "Custom" picked: 2560 × 1440, the size of the game.
fn custom() -> Page {
    let mut p = graphics();
    p.pick("res", "custom");
    p
}

/// Types into a box of the size and leaves it.
fn size(p: &mut Page, side: Side, text: &str) {
    p.typing(side, text).act(Action::SizeDone(side));
}

/// small.js 1: outside 1.6 to 3 the row says what is allowed, once, and the number from before is back.
#[test]
fn a_refused_field_of_view_says_what_is_allowed() {
    let mut p = graphics();
    for typed in ["103", "1.5", "3.1", "0", "-2", "abc", "3,2"] {
        p.type_fov(typed);
        assert_eq!(refused(&p), [("fov", FOV.to_string())], "{typed}");
        assert_eq!(p.val("fov"), "1.8", "{typed}");
        assert_eq!(p.fov().text, "1.8", "{typed}");
    }
}

/// small.js 1 ("with New"): in a row the player's pack did not have, the note stands in the drawer and "New"
/// beside the name.
#[test]
fn the_note_stands_beside_new() {
    let mut s = setup(Who::Yours);
    let c = s["choices"].as_object_mut().expect("picks");
    c.shift_remove("fov");
    let mut p = Page::with(s);
    p.tab(Panel::Graphics);
    assert_eq!(words(&p.row("fov")), "New");
    p.type_fov("103");
    assert_eq!(words(&p.row("fov")), "New");
    assert_eq!(refused(&p), [("fov", FOV.to_string())]);
    assert_eq!(p.val("fov"), "2.4", "where a new row starts");
}

/// small.js 1: an allowed number, also with a comma, is taken and the note goes; an emptied box says nothing.
#[test]
fn an_allowed_field_of_view_takes_the_note_away() {
    let mut p = graphics();
    for (typed, value) in [("2,8", "2.8"), ("1.6", "1.6"), ("3", "3")] {
        p.type_fov("9").type_fov(typed);
        assert_eq!(refused(&p), [], "{typed}");
        assert_eq!(p.val("fov"), value);
    }
    p.type_fov("");
    assert_eq!(refused(&p), [], "an emptied box");
    assert_eq!(p.val("fov"), "3");
}

/// small.js 1: a click in another row leaves the note, the slider and opening the tab again take it away.
#[test]
fn how_long_the_note_stays() {
    let mut p = graphics();
    p.type_fov("103").pick("preset", "qual");
    assert_eq!(refused(&p).len(), 1, "a click on another row");
    p.act(Action::Fov(2.7));
    assert_eq!(refused(&p), [], "the slider");
    assert_eq!(p.val("fov"), "2.7", "is taken at once");
    p.type_fov("103").tab(Panel::Sound).tab(Panel::Graphics);
    assert_eq!(refused(&p), [], "the tab was opened again");
}

/// small.js 1: leaving the box with a click on a resolution refuses the number and picks the resolution.
#[test]
fn the_click_that_leaves_the_box_counts() {
    let mut p = graphics();
    p.type_fov("9").pick("res", "1920x1080");
    assert_eq!(refused(&p), [("fov", FOV.to_string())]);
    assert!(p.option("res", "1920x1080").picked);
}

/// small.js 1: a width or height outside 480 to 16384 says so, and the box gets the game's number back.
#[test]
fn a_refused_size_says_what_is_allowed() {
    let mut p = custom();
    for (side, typed) in [
        (Side::Width, "100"),
        (Side::Height, "99999"),
        (Side::Width, "479"),
        (Side::Height, "16385"),
        (Side::Height, "0"),
    ] {
        size(&mut p, side, typed);
        assert_eq!(refused(&p), [("res", SIZE.to_string())], "{side:?} {typed}");
        let boxes = p.choices("res").size.expect("the size boxes");
        assert_eq!((boxes.width.as_str(), boxes.height.as_str()), ("2560", "1440"));
        assert_eq!((p.s().word("cw"), p.s().word("ch")), ("2560", "1440"));
    }
}

/// small.js 1: letters are refused with the same note, though none of them ever stands in the box.
#[test]
fn letters_are_no_size() {
    let mut p = custom();
    size(&mut p, Side::Width, "abc");
    assert_eq!(refused(&p), [("res", SIZE.to_string())]);
    assert_eq!(p.s().word("cw"), "2560");
}

/// small.js 1: an allowed width, the smallest and the largest among them, is taken and the note goes.
#[test]
fn an_allowed_size_takes_the_note_away() {
    let mut p = custom();
    for typed in ["480", "16384", "1728"] {
        size(&mut p, Side::Width, "1");
        size(&mut p, Side::Width, typed);
        assert_eq!(refused(&p), [], "{typed}");
        assert_eq!(p.s().word("cw"), typed);
    }
    size(&mut p, Side::Height, "");
    assert_eq!(refused(&p), [], "an emptied box says nothing");
    assert_eq!(p.s().word("ch"), "1440");
}

/// small.js 1: the note about a size goes as soon as something is typed, and with another resolution.
#[test]
fn typing_a_size_takes_the_note_away() {
    let mut p = custom();
    size(&mut p, Side::Height, "1");
    assert_eq!(refused(&p).len(), 1);
    p.typing(Side::Width, "19");
    assert_eq!(refused(&p), []);
    assert_eq!(p.choices("res").size.expect("the size boxes").width, "19");
    size(&mut p, Side::Width, "1920");
    assert_eq!(p.s().word("cw"), "1920");

    size(&mut p, Side::Height, "1");
    p.pick("res", "keep").pick("res", "custom");
    assert_eq!(refused(&p), [], "another resolution was picked");
}

/// small.js 1: two refused numbers, one after the other: only the last one speaks.
#[test]
fn only_the_last_refused_number_speaks() {
    let mut p = custom();
    p.type_fov("9");
    size(&mut p, Side::Height, "1");
    assert_eq!(refused(&p), [("res", SIZE.to_string())]);
}

// ---- 2. "Use everything recommended", and back

const RECOMMENDED: &str = "Use everything recommended";
const BACK: &str = "Put mine back";
const NOTHING: &str = "0 changes from recommended";
/// What [`changed`] has picked, as the list says it.
const LINES: &str = "Snow None, recommended On the ground | Field of view 1.8, recommended 1.9 to 2.5 | \
                     Draw distance Game's own, recommended 6000 | Off Sound update cap, Abrams skin";

/// Changes in every kind of row: an own mod, a mod, a setting. The list is open.
fn changed() -> Page {
    let mut p = Page::open(Who::Yours);
    p.skin("Abrams skin")
        .switch("Sound update cap")
        .pick("farz", "default");
    p.press("5 changes from recommended");
    p
}

fn old_picks(p: &Page) -> Option<String> {
    p.says("Your old picks")
}

/// Which picks differ, for a message.
fn assert_same_picks(p: &Page, mine: &Picks, what: &str) {
    let (a, b) = (json!(p.s()), json!(mine));
    let differs: Vec<&String> = a
        .as_object()
        .expect("picks")
        .iter()
        .filter(|(k, v)| b.get(k) != Some(v))
        .map(|(k, _)| k)
        .collect();
    assert!(differs.is_empty(), "{what}: {differs:?}");
}

fn worked() -> Value {
    json!({"ok": true, "title": "", "why": "", "notes": []})
}

/// The PC with these picks in the game.
fn installed(picks: &Picks) -> Value {
    with(setup(Who::Yours), json!({"choices": picks}))
}

/// What the window asked to install since the last look.
fn installs(p: &mut Page) -> Vec<Picks> {
    let asked = p.asked().into_iter();
    asked
        .filter_map(|a| match a {
            Ask::Install(picks) => Some(*picks),
            _ => None,
        })
        .collect()
}

/// small.js 2: the old picks stay on the list, line by line, with the way back, and all of them come back.
#[test]
fn recommended_and_all_of_it_back() {
    let mut p = changed();
    let mine = p.s().clone();
    assert_eq!(p.says("Your picks").as_deref(), Some(LINES));
    assert_eq!(p.panel_links(), [RECOMMENDED]);

    p.press(RECOMMENDED);
    assert_eq!(p.changes(), 0);
    assert!(p.s().skins.values().all(|kept| *kept));
    assert_eq!(p.sub(), NOTHING);
    assert_eq!(p.says("Your picks"), None);
    assert_eq!(old_picks(&p).as_deref(), Some(LINES), "the same lines");
    assert_eq!(p.panel_links(), [BACK]);

    p.press(BACK);
    assert_same_picks(&p, &mine, "all of it is back");
    assert_eq!(p.says("Your picks").as_deref(), Some(LINES));
    assert_eq!(old_picks(&p), None);
    assert_eq!(p.panel_links(), [RECOMMENDED]);
}

/// small.js 2 ("Enter works each time"): there and back as often as one likes.
#[test]
fn there_and_back_several_times() {
    let mut p = changed();
    let mine = p.s().clone();
    for _ in 0..3 {
        p.press(RECOMMENDED);
        assert_ne!(p.s(), &mine);
        p.press(BACK);
        assert_same_picks(&p, &mine, "back");
    }
}

/// [`changed`], everything recommended, then two new picks: a field of view and an outline width.
fn new_picks_after_recommended() -> Page {
    let mut p = changed();
    p.press(RECOMMENDED).tab(Panel::Graphics);
    assert_eq!(p.fov().text, "2.4", "the tab shows what is recommended");
    p.type_fov("2.9").pick("thick", "1.5");
    p.press("2 changes from recommended");
    p
}

/// small.js 2: with new picks both lists are there, the new one first. Every old line comes back as it stood
/// there, a new pick in another row stays.
#[test]
fn new_picks_beside_the_old_ones() {
    let before = changed().s().clone();
    let mut p = new_picks_after_recommended();
    assert_eq!(
        p.says("Your picks").as_deref(),
        Some("Outline width 1.5x, recommended 1x | Field of view 2.9, recommended 1.9 to 2.5")
    );
    assert_eq!(old_picks(&p).as_deref(), Some(LINES));
    assert_eq!(p.panel_links(), [RECOMMENDED, BACK]);
    p.press(BACK);
    let mut mine = before;
    mine.set("thick", "1.5");
    assert_same_picks(&p, &mine, "the old lines and the new width");
}

/// small.js 2 ("recommended twice"): everything is kept, and of two picks in one row the newest.
#[test]
fn recommended_twice_keeps_the_newest() {
    let mut mine = changed().s().clone();
    let mut p = new_picks_after_recommended();
    p.press(RECOMMENDED);
    assert_eq!(
        old_picks(&p).as_deref(),
        Some(
            "Outline width 1.5x, recommended 1x | Snow None, recommended On the ground | \
             Field of view 2.9, recommended 1.9 to 2.5 | Draw distance Game's own, recommended 6000 | \
             Off Sound update cap, Abrams skin"
        )
    );
    assert_eq!(p.says("Your picks"), None);
    p.press(BACK);
    mine.set("thick", "1.5");
    mine.set("fov", 2.9);
    assert_same_picks(&p, &mine, "all of it");
}

/// small.js 2 ("picked again by hand"): then there is nothing left to put back.
#[test]
fn picked_again_by_hand() {
    let mut p = changed();
    p.press(RECOMMENDED);
    p.pick("snow", "off")
        .pick("farz", "default")
        .switch("Sound update cap")
        .skin("Abrams skin")
        .type_fov("1.8");
    assert_eq!(p.says("Your picks").as_deref(), Some(LINES));
    assert_eq!(old_picks(&p), None);
    assert_eq!(p.panel_links(), [RECOMMENDED]);
}

/// small.js 2 ("it lasts"): the way back is still there after the panel was closed and updates were looked
/// for. An install ends it.
#[test]
fn the_way_back_lasts_until_the_install() {
    let mut p = changed();
    p.press(RECOMMENDED).press(NOTHING);
    assert_eq!(p.open_panel(), None);
    p.press_arrow()
        .hear(Hear::Update(json!({"state": "checking"}), "12:41"))
        .wait(1200)
        .hear(Hear::Update(json!({"state": "current"}), "12:41"))
        .wait(1200);
    p.press(NOTHING);
    assert_eq!(old_picks(&p).as_deref(), Some(LINES));

    p.asked();
    p.go().hear(Hear::Game(false));
    let went_in = installs(&mut p);
    assert_eq!(went_in.len(), 1);
    assert_eq!(went_in[0].fov(), 2.4, "the recommended setup is installed");
    p.hear(Hear::Installed(worked(), Some(installed(&went_in[0]))))
        .wait(1000);
    assert_eq!(p.state(), State::Done);
    p.press("Change something");
    assert_eq!(p.sub(), "20 mods, and 3 of your own stay");
    assert_eq!(p.sub_links(), Vec::<String>::new(), "nothing to put back");
}

/// small.js 2: an install that did not work leaves the way back.
#[test]
fn a_failed_install_leaves_the_way_back() {
    let mut p = changed();
    p.press(RECOMMENDED).go().hear(Hear::Game(false));
    let failed = json!({"ok": false, "title": "", "why": "Close it.", "notes": []});
    p.hear(Hear::Installed(failed, None));
    assert_eq!(p.state(), State::Failed);
    p.click_tab(Panel::Map);
    p.press(NOTHING);
    assert_eq!(old_picks(&p).as_deref(), Some(LINES));
}

/// small.js 2: with nothing changed there is no link and nothing is offered.
#[test]
fn nothing_changed_nothing_offered() {
    let p = Page::open(Who::First);
    assert_eq!(p.sub(), "17 mods, recommended settings");
    assert_eq!(p.sub_links(), Vec::<String>::new());
}

// ---- the first start: the window is there, the last mods still come in

const COMING: [&str; 2] = ["HUD++", "Particle Pruning"];

fn getting(share: f64, pending: &[&str]) -> Hear {
    let news =
        json!({"state": "getting", "share": share, "size": 19_900_000, "pending": pending, "view": true});
    Hear::Fetch(news, None)
}

fn all_here(p: &mut Page) {
    p.hear(getting(1.0, &[]));
    p.hear(Hear::Fetch(json!({"state": "ready"}), Some(setup(Who::First))));
}

/// A first start with half of the mods on this PC, and falling snow picked.
fn first_start() -> Page {
    let mut p = Page::empty();
    p.hear(Hear::Fetch(json!({"state": "view"}), Some(setup(Who::First))));
    p.hear(getting(0.5, &COMING));
    p.tab(Panel::Map).pick("snow", "falling");
    assert_eq!(p.state(), State::Ready);
    p.asked();
    p
}

/// small.js 2 ("the last mods came in"): the way back is still there then, and works.
#[test]
fn the_last_mods_leave_the_way_back() {
    let mut p = first_start();
    p.press("1 change from recommended").press(RECOMMENDED);
    assert_eq!(p.val("snow"), "ground");
    all_here(&mut p);
    p.press(BACK);
    assert_eq!(p.val("snow"), "falling");
}

// ---- 3. "Install later"

/// The look while an Install that was pressed early waits for its mods.
fn assert_waits_for_mods(p: &Page) {
    assert_eq!(p.state(), State::Installing);
    assert!(p.waiting());
    assert_eq!(p.heading(), "Getting the last mods");
    assert_eq!(p.sub(), "The install then starts by itself. Install later");
    assert_eq!(p.sub_links(), ["Install later"]);
}

/// small.js 3: "Install later" leads back to the settings as they were, with the same picks. The download
/// goes on in the title bar, nothing is installed when it is done, and Install then installs once.
#[test]
fn install_later_while_the_mods_come_in() {
    for (tab, group) in [
        (None, None),
        (Some(Panel::Map), None),
        (Some(Panel::Mods), Some(Group::Qol)),
        (Some(Panel::Plan), None),
    ] {
        let mut p = first_start();
        match (tab, group) {
            (None, _) => p.click_tab(Panel::Map),
            (Some(Panel::Plan), _) => p.press("1 change from recommended"),
            (Some(_), Some(group)) => p.mods(group),
            (Some(tab), None) => p.tab(tab),
        };
        assert_eq!(p.open_panel(), tab);
        let (before, mine) = (p.view(), p.s().clone());
        p.go();
        assert_waits_for_mods(&p);
        assert_eq!(p.button(), "50%", "how far the mods are");

        p.press("Install later");
        assert_eq!(p.state(), State::Ready, "{tab:?}");
        assert!(!p.waiting());
        assert_eq!(p.button(), "Install");
        assert_eq!(p.open_panel(), tab);
        assert_eq!(p.view().rows, before.rows, "{tab:?}: the same rows");
        assert_eq!(p.view().tabs, before.tabs, "{tab:?}: the same tabs");
        assert_same_picks(&p, &mine, "called off");
        assert_eq!(p.bar(), "Mods 50%");
        p.hear(getting(0.8, &COMING[1..]));
        assert_eq!(p.bar(), "Mods 80%", "the download goes on");

        all_here(&mut p);
        p.wait(1500);
        assert_eq!(p.state(), State::Ready);
        assert_eq!(p.button(), "Install");
        assert_eq!(installs(&mut p), [], "called off is called off");
        assert_same_picks(&p, &mine, "everything is here");

        p.go().hear(Hear::Game(false));
        let went_in = installs(&mut p);
        assert_eq!(went_in.len(), 1, "once");
        assert!(went_in[0].is("snow", "falling"));
    }
}

/// small.js 3 ("called off and pressed again"): however often and quickly, it installs once.
#[test]
fn called_off_and_pressed_again() {
    let mut p = first_start();
    for _ in 0..5 {
        p.go().press("Install later");
    }
    p.go();
    assert_waits_for_mods(&p);
    all_here(&mut p);
    p.hear(Hear::Game(false));
    assert_eq!(installs(&mut p).len(), 1);
}

/// small.js 3 ("not offered once it installs"): as soon as the install itself runs, the link is gone.
#[test]
fn no_later_once_it_installs() {
    let mut p = first_start();
    p.go();
    assert_waits_for_mods(&p);
    all_here(&mut p);
    p.hear(Hear::Game(false));
    assert_eq!(p.state(), State::Installing);
    assert!(!p.waiting());
    assert_eq!(p.sub(), "Keep Deadlock closed.");
    assert_eq!(p.sub_links(), Vec::<String>::new());
}

/// small.js 3 ("a lost connection ends the wait"): it says what is missing and that the game was not changed.
#[test]
fn a_lost_connection_ends_the_wait() {
    let mut p = first_start();
    p.go().hear(Hear::Fetch(json!({"state": "offline"}), None));
    assert_eq!(p.state(), State::Failed);
    assert_eq!(p.heading(), "No connection");
    assert_eq!(p.sub(), "2 mods are still missing. Your game was not changed.");
    assert_eq!(p.sub_links(), Vec::<String>::new());
    assert_eq!(installs(&mut p), []);
}

/// small.js 3 ("called off, then no connection"): the player is still in the settings, and can try again.
#[test]
fn called_off_and_then_no_connection() {
    let mut p = first_start();
    p.go().press("Install later");
    p.hear(Hear::Fetch(json!({"state": "offline"}), None));
    assert_eq!(p.state(), State::Ready);
    assert_eq!(p.heading(), "No connection");
    assert_eq!(p.sub(), "2 mods are still missing.");
    assert_eq!(p.button(), "Try again");
    assert!(p.tabs_shown());
    assert_eq!(installs(&mut p), []);
}
