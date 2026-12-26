//! From foot.js (app 1.1.1): "What they do" on the Mods tab opens and closes the line under every mod's name.
//! Nearly all of that set measures the pictures while the rows move and is left to the window's own tests:
//! the last line keeps its room and its letters, the window fits the page at the end and is never left too
//! tall, on slow screens, at three scales, with a window that does not follow, and on a screen too low for
//! all of it. What stays here is which lines there are, before, after, and when another kind of mod is opened
//! in between.

use crate::page::Page;
use crate::pc::{Who, setup, with};
use dlpack_model::{Action, Group, Panel};
use serde_json::json;

fn told(p: &Page) -> bool {
    p.groups().telling
}

/// The explanations of the mods that can be seen, and whether they always stand there.
fn explanations(p: &Page) -> Vec<(String, bool)> {
    let rows = p.panel().rows.into_iter().filter(|r| r.shown);
    rows.filter_map(|r| r.what).map(|w| (w.text, w.always)).collect()
}

/// foot.js "open", "close" and "turn": one click opens it, the next closes it, however quickly they follow,
/// in each kind of mod.
#[test]
fn what_they_do_opens_and_closes() {
    for group in [Group::Fps, Group::Fix, Group::Qol] {
        let mut p = Page::open(Who::Yours);
        p.mods(group);
        assert!(!told(&p), "{group:?}: closed at first");
        for clicks in 1..=6 {
            p.act(Action::What);
            assert_eq!(told(&p), clicks % 2 == 1, "{group:?} after {clicks} clicks");
            assert!(p.group_tab(group).open, "{group:?} stays open");
        }
    }
}

/// foot.js "open": every mod of the kind that is open has its line then, and none of them stands there
/// otherwise.
#[test]
fn every_mod_has_its_line() {
    let mut p = Page::open(Who::Yours);
    p.mods(Group::Fps).act(Action::What);
    let lines = [
        "Updates positional sound less often. Not audible.",
        "CompLock's faster HUD, with 4:3 fixes.",
        "Warnings stay; glow, smoke and sparks go.",
        "Flat bars, yellow for enemies, with a large HP number.",
    ];
    assert_eq!(explanations(&p), lines.map(|l| (l.to_string(), false)));
    for (group, count) in [(Group::Fix, 6), (Group::Qol, 9)] {
        p.act(Action::Group(group));
        let all = explanations(&p);
        assert_eq!(all.len(), count, "{group:?}");
        assert!(all.iter().all(|(text, always)| !text.is_empty() && !always));
    }
}

/// foot.js "switch": another kind of mod, opened in the middle of it or later, leaves it open or closed as it
/// is.
#[test]
fn another_kind_of_mod_leaves_it_as_it_is() {
    let mut p = Page::open(Who::Yours);
    p.mods(Group::Fps);
    for (clicks, open) in [(1, true), (1, false), (2, false), (1, true)] {
        for _ in 0..clicks {
            p.act(Action::What);
        }
        for group in [Group::Fix, Group::Qol, Group::Fps] {
            p.act(Action::Group(group));
            assert_eq!(told(&p), open, "{group:?}");
        }
    }
}

/// The line at the foot is as high as the longest thing it can say on the tab, or the window cuts it. An own
/// mod that starts off says why, which is several lines.
#[test]
fn the_foot_keeps_room_for_what_an_own_mod_says() {
    let why = "Off to start with: it changes the minimap, the health bars and the scoreboard the way an older \
               Deadlock build had them, so parts of the screen would be missing or in the wrong place.";
    let mut pc = with(
        setup(Who::Yours),
        json!({"skins": [
            {"name": "Wraith skin", "file": "pak60", "note": ""},
            {"name": "Mina skin", "file": "pak61", "note": "", "why": why, "recommended": false},
        ]}),
    );
    pc["choices"]["skins"] = json!({"Wraith skin": true, "Mina skin": false});
    let mut p = Page::with(pc);
    p.tab(Panel::Yours);
    let off = format!("{why} Moves to the backup.");
    for flips in 0..3 {
        for row in p.panel().rows {
            let line = row.hint.line();
            assert!(p.has_room_for(&line), "no room after {flips} clicks for {line:?}");
        }
        // switched on and off again it says something else, and the window keeps its height
        assert!(p.has_room_for(&off) && p.has_room_for("Moves to the backup."));
        p.act(Action::Skin("Mina skin".into()));
    }
}
