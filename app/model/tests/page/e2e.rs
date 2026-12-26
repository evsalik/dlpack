//! From e2e.js (up to app 1.3.0): a player's way through the window with the real engine behind it: first
//! install, changes, the mods still coming, a dropped pack, picks that outlast the window, the folder, going
//! back. Here the engine's answers come as JSON, on the real pack 6.6.0 (see `e2e_packs.rs`).
//!
//! Left to the window's own tests: that nothing keeps a style of its own after "What they do" (1). Left to
//! the engine's tests: every comparison of files in the game, the backups and last-picks.json (2 to 9), that
//! a folder is known at the next start (7), which backups may be deleted (9).

use crate::e2e_packs::{first, in_game, picked};
use crate::page::{Ask, Hear, Page, against, note, words};
use crate::pc::with;
use dlpack_model::view::{Control, NoteKind};
use dlpack_model::{Action, Group, Panel, State};
use serde_json::{Value, json};

// ---- what the engine answers. The other e2e sets use it, too

pub fn worked() -> Value {
    json!({"ok": true, "title": "", "why": "", "notes": []})
}

/// The engine's figures for a first install of 6.6.0 with everything recommended, those without a figure left
/// out.
fn first_gain() -> Value {
    json!({"first": true, "change": 0.5178, "total": 0.5178, "changeLow": null, "totalLow": null, "rows": [
        {"name": "Settings", "how": "settings", "avg": 0.15},
        {"name": "Sound update cap", "how": "on", "avg": 0.097},
        {"name": "HUD++", "how": "on", "avg": 0.079},
        {"name": "Particle Pruning", "how": "on", "avg": 0.077},
        {"name": "Brighter lighting", "how": "on", "avg": 0.021},
        {"name": "Low detail map", "how": "on", "avg": 0.014},
        {"name": "No UI blur", "how": "on", "avg": null}]})
}

/// What can be undone after two installs of 6.6.0, with one own mod in the game.
pub fn two_installs() -> Value {
    json!({
        "undo": {"what": "install", "when": "2026-12-24_12-04-41", "pack": "6.6.0", "to": "6.6.0",
            "first": false, "changed": [], "stays": [], "blocked": ""},
        "remove": {"mods": 17, "own": 1, "sol": 0, "solBack": true, "size": 56_717_617},
        "backups": {"count": 2, "bytes": 56_731_917, "dir": "A:\\People\\Ann\\Documents\\DeadlockPack backup",
            "old": null}})
}

/// The same after the first install alone.
pub fn one_install() -> Value {
    let mut ways = two_installs();
    ways["undo"]["to"] = json!("");
    ways["undo"]["first"] = json!(true);
    ways["backups"]["count"] = json!(1);
    ways
}

/// The same after "Remove everything".
pub fn removed() -> Value {
    let mut ways = two_installs();
    ways["undo"]["what"] = json!("removal");
    ways["undo"]["pack"] = json!("");
    ways["remove"] = Value::Null;
    ways
}

/// The panel about versions, with the engine's answer to what can be undone and removed.
pub fn about(p: &mut Page, ways: Value) -> &mut Page {
    if p.open_panel() != Some(Panel::About) {
        p.press_title();
    }
    p.hear(Hear::GoingBack(Some(ways)))
}

/// Presses the big button under a question with the game closed, and lets the engine report that it worked.
pub fn agree(p: &mut Page, after: Value, reply: Value) -> &mut Page {
    p.go()
        .hear(Hear::Game(false))
        .hear(Hear::WentBack(reply, Some(after)))
        .wait(1000)
}

pub fn installs(asked: &[Ask]) -> usize {
    asked.iter().filter(|a| matches!(a, Ask::Install(_))).count()
}

/// What stands behind the label, "" for nothing, and whether the label is there at all.
fn row(p: &Page, label: &str) -> String {
    p.says(label)
        .unwrap_or_else(|| panic!("no {label:?} in {:?}", p.lines()))
}

fn has_line(p: &Page, line: &str) -> bool {
    p.lines().iter().any(|l| l == line)
}

const CHANGES: &str = "This install changes";
const ALREADY: &str = "Your game already has all of this";

// ---- 1. a first install

/// e2e.js 1: "What they do" shows the pack's line under every mod.
#[test]
fn what_they_do_shows_the_packs_lines() {
    let setup = first("6.6.0");
    let line = |name: &str| {
        let mods = setup["mods"].as_array().unwrap();
        let m = mods.iter().find(|m| m["name"] == name).expect(name);
        m["tip"].as_str().unwrap().to_string()
    };
    let mut p = Page::with(setup.clone());
    p.tab(Panel::Mods).act(Action::What);
    assert!(p.groups().telling);
    // the Hideout fix is a row of the window's own among them
    let rows = p.panel().rows.into_iter();
    let rows: Vec<_> = rows
        .filter(|r| r.group.is_some() && r.name != "Hideout fix")
        .collect();
    assert_eq!(rows.len(), 18);
    for r in rows {
        let name = if r.name == "Outline width" {
            "Thicker outlines"
        } else {
            &r.name
        };
        let what = r.what.as_ref().expect(name);
        assert_eq!(what.text, line(name));
        assert!(!what.always, "{name}: only while it is open");
    }
}

/// e2e.js 1: everything is new, so "Full list" names it all and has no part for what changes.
#[test]
fn full_list_before_a_first_install() {
    let mut p = Page::with(first("6.6.0"));
    p.tab(Panel::Full);
    assert!(
        !has_line(&p, CHANGES) && !has_line(&p, ALREADY),
        "{:?}",
        p.lines()
    );
    for (label, text) in [
        ("FPS", against("+52%").as_str()),
        (
            "More FPS",
            "HUD++, Flat HP bars, Particle Pruning, Sound update cap",
        ),
        (
            "Map",
            "Lighting Brighter | Low detail map On | Snow On the ground | Hideout fix On",
        ),
        (
            "Graphics",
            "Resolution 3840×2160, kept | Refresh rate 144 Hz, kept | Field of view 2.4 | \
             Preset Competitive | Processor type Auto | Draw distance 6000",
        ),
        ("Sound and keys", "Hero voices 100%"),
    ] {
        assert_eq!(row(&p, label), text, "{label}");
    }
    for gone in ["Config files", "Backup"] {
        assert_eq!(p.says(gone), None, "{gone}");
    }
}

/// e2e.js 1 (and e2e-example.js, which is this alone): the first install works.
#[test]
fn a_first_install_works() {
    let mut p = Page::with(first("6.6.0"));
    let mut reply = worked();
    reply["gain"] = first_gain();
    p.install(in_game("6.6.0"), reply);
    assert_eq!(p.state(), State::Done);
    assert_eq!(p.heading(), "Ready to play");
    assert_eq!(p.sub(), "Your game now has pack 6.6.0");
    assert_eq!(p.button(), "Close");
    let figure = p.figure().expect("a figure");
    assert_eq!(figure.number, "+52%");
    assert_eq!(figure.bars.len(), 6, "a mod without a figure is no line");
    assert_eq!(figure.bars[0].name, "Settings");
    assert_eq!(figure.bars[0].gain, "about +15%");
}

// ---- 2. opened again

/// e2e.js 2: a field of view of 5 is refused, says why, and changes nothing. The next good number ends that.
#[test]
fn a_field_of_view_of_5_is_refused() {
    let mut p = Page::with(in_game("6.6.0"));
    p.tab(Panel::Graphics).type_fov("5");
    let limits = note(&p.row("fov"), NoteKind::Limits).expect("a note");
    assert_eq!(limits.text, "1.6 to 3 only");
    assert_eq!(p.val("fov"), "2.4");
    assert_eq!(p.fov().text, "2.4");
    p.type_fov("2.6");
    assert_eq!(p.val("fov"), "2.6");
    assert_eq!(words(&p.row("fov")), "");
}

/// The game has 6.6.0; the field of view is changed and HUD++ switched off.
fn changed() -> Page {
    let mut p = Page::with(in_game("6.6.0"));
    p.tab(Panel::Graphics)
        .type_fov("2.6")
        .mods(Group::Fps)
        .switch("HUD++");
    p
}

/// e2e.js 2: what an install changes stands at the top of "Full list", and only there.
#[test]
fn full_list_says_what_an_install_changes() {
    let mut p = Page::with(in_game("6.6.0"));
    p.tab(Panel::Full);
    assert!(has_line(&p, ALREADY) && !has_line(&p, CHANGES));
    let mut p = changed();
    p.tab(Panel::Full);
    assert!(has_line(&p, CHANGES) && !has_line(&p, ALREADY));
    assert_eq!(row(&p, "Settings"), "Field of view from 2.4 to 2.6");
    assert_eq!(row(&p, "Off"), "HUD++");
    let lines = p.lines();
    let rest = lines
        .iter()
        .position(|l| l == "The rest stays as it is")
        .expect("the rest");
    for line in &lines[rest..] {
        assert!(
            !line.contains("HUD++") && !line.contains("Field of view"),
            "{line}"
        );
    }
}

/// e2e.js 2: the picks, everything recommended with the old picks kept, and "Put mine back".
#[test]
fn recommended_and_mine_again() {
    const MINE: &str = "Field of view 2.6, recommended 1.9 to 2.5 | Off HUD++";
    let mut p = changed();
    p.press("2 changes from recommended");
    assert_eq!(row(&p, "Your picks"), MINE);
    p.press("Use everything recommended");
    assert_eq!(p.val("fov"), "2.4");
    assert!(p.s().has("HUD++"));
    assert_eq!(p.says("Your picks"), None);
    assert_eq!(row(&p, "Your old picks"), MINE);
    assert_eq!(
        p.sub(),
        "0 changes from recommended",
        "still the way back to them"
    );
    p.press("Put mine back");
    assert_eq!(p.val("fov"), "2.6");
    assert!(!p.s().has("HUD++"));
    assert_eq!(row(&p, "Your picks"), MINE);
    assert_eq!(p.says("Your old picks"), None);
}

/// e2e.js 2: the finished screen lists what was changed, with and without a figure.
#[test]
fn the_finished_screen_lists_the_changes() {
    let mut p = changed();
    let mut reply = worked();
    reply["gain"] = json!({"first": false, "change": -0.0732, "total": 0.4067, "changeLow": null,
        "totalLow": null, "rows": [{"name": "HUD++", "how": "off", "avg": -0.0732}]});
    let after = picked(in_game("6.6.0"), json!({"fov": 2.6, "mods": {"HUD++": false}}));
    p.install(after, reply);
    let bars = p.figure().expect("a figure").bars;
    let lines: Vec<(&str, &str, &str)> = bars
        .iter()
        .map(|b| (b.name.as_str(), b.word.as_str(), b.gain.as_str()))
        .collect();
    assert_eq!(
        lines,
        [
            ("HUD++", "off", "−7.3%"),
            ("Field of view", "from 2.4 to 2.6", "")
        ]
    );
}

// ---- 3 and 4. Install is pressed while the mods are still coming

/// A first start. The setup can be read already, a share of the mods is here.
fn still_coming(share: f64) -> Page {
    let mut p = Page::empty();
    p.hear(Hear::Fetch(json!({"state": "view"}), Some(first("6.6.0"))));
    p.hear(getting(share));
    p
}

fn getting(share: f64) -> Hear {
    Hear::Fetch(
        json!({"state": "getting", "share": share, "size": 19_900_000, "pending": ["HUD++"]}),
        None,
    )
}

fn all_here() -> Hear {
    Hear::Fetch(json!({"state": "ready"}), Some(first("6.6.0")))
}

/// e2e.js 3: pressed early, it waits for the mods. "Install later" leads back to the open tab, the title bar
/// goes on saying how far they are, and nothing is installed by itself when they are here.
#[test]
fn install_later_while_the_mods_are_coming() {
    let mut p = still_coming(0.3);
    p.tab(Panel::Sound).go();
    assert_eq!(p.heading(), "Getting the last mods");
    assert_eq!(p.sub(), "The install then starts by itself. Install later");
    assert_eq!(p.button(), "30%");
    p.press("Install later");
    assert_eq!(p.state(), State::Ready);
    assert_eq!(p.open_panel(), Some(Panel::Sound));
    assert_eq!(p.bar(), "Mods 30%");
    p.hear(getting(0.5));
    assert_eq!(p.bar(), "Mods 50%");
    p.hear(all_here()).wait(3000);
    assert_eq!(p.bar(), "");
    assert_eq!(installs(&p.asked()), 0);
    assert_eq!(p.state(), State::Ready);
    assert_eq!(p.button(), "Install");
    p.install(in_game("6.6.0"), worked());
    assert_eq!(installs(&p.asked()), 1);
    assert_eq!(p.state(), State::Done);
}

/// e2e.js 4: called off and pressed again while still waiting: one install, when the mods are here.
#[test]
fn off_and_on_again_installs_once() {
    let mut p = still_coming(0.3);
    p.go().press("Install later").go();
    assert_eq!(installs(&p.asked()), 0);
    p.hear(all_here()).hear(Hear::Game(false));
    assert_eq!(installs(&p.asked()), 1);
    p.hear(Hear::Installed(worked(), Some(in_game("6.6.0"))))
        .wait(1500);
    assert_eq!(p.state(), State::Done);
    assert_eq!(installs(&p.asked()), 0);
}

// ---- 5. the game drops the pack

/// The picks of a player who changed some things.
fn own_picks() -> Value {
    json!({"fov": 2.2, "farz": "default", "voice": 50, "snow": "off", "mods": {"Vindicta scope": false}})
}

/// The game loads none of the pack: "gameinfo", Valve's file is back; "mods", the pack's files are gone.
fn dropped(why: &str, picks: Value) -> Value {
    let setup = with(in_game("6.6.0"), json!({"packInGame": ""}));
    picked(picked(setup, picks), json!({"dropped": why}))
}

const DROPPED: [(&str, &str, &str); 2] = [
    (
        "gameinfo",
        "The pack is switched off",
        "Usual after a game update. Install puts it back.",
    ),
    ("mods", "The pack's mods are gone", "Install adds them."),
];

/// e2e.js 5: the heading and the line under it say so, and the picks are still counted.
#[test]
fn the_window_says_that_the_game_dropped_the_pack() {
    for (why, heading, line) in DROPPED {
        let p = Page::with(dropped(why, json!({})));
        assert_eq!(p.heading(), heading);
        assert_eq!(p.sub(), line);
        let p = Page::with(dropped(why, own_picks()));
        assert_eq!(p.heading(), heading);
        assert!(p.sub().starts_with(line), "{}", p.sub());
        assert_eq!(p.sub_links(), ["3 changes from recommended"]);
        assert_eq!(p.total(), None, "no room for it");
    }
    let p = Page::with(first("6.6.0"));
    assert_eq!(
        p.heading(),
        "Ready to install",
        "a first install says nothing of it"
    );
}

/// e2e.js 5: neither the title bar nor "Full list" claims that the game has any of it.
#[test]
fn nothing_claims_that_a_dropped_pack_is_in_the_game() {
    for (why, ..) in DROPPED {
        let mut p = Page::with(dropped(why, own_picks()));
        p.hear(Hear::Update(json!({"state": "current"}), "12:41"));
        assert_eq!(p.bar(), "Pack 6.6.0 is the latest", "{why}");
        p.tab(Panel::Full);
        assert!(!has_line(&p, CHANGES) && !has_line(&p, ALREADY), "{why}");
    }
}

/// e2e.js 5: the picks are all there, and no mark says "in your game now".
#[test]
fn a_dropped_pack_leaves_the_picks_and_no_marks() {
    for (why, ..) in DROPPED {
        let mut p = Page::with(dropped(why, own_picks()));
        for (id, value) in [
            ("fov", "2.2"),
            ("farz", "default"),
            ("voice", "50"),
            ("snow", "off"),
        ] {
            assert_eq!(p.val(id), value, "{why}: {id}");
        }
        assert!(!p.s().has("Vindicta scope"), "{why}");
        // something else than was in the game everywhere, or there would be nothing to mark
        p.tab(Panel::Graphics)
            .type_fov("2.9")
            .pick("farz", "6000")
            .tab(Panel::Sound)
            .act(Action::Slide {
                id: "voice".into(),
                step: 0,
            });
        for panel in [Panel::Map, Panel::Graphics, Panel::Sound, Panel::Mods] {
            p.tab(panel);
            for r in p.panel().rows {
                let marked = match &r.control {
                    Control::Choice(c) => c.options.iter().any(|o| o.in_game),
                    Control::Slider(s) => s.marks.ring.is_some(),
                    Control::Fov(f) => f.marks.ring.is_some(),
                    _ => false,
                };
                assert!(!marked, "{why}: {}", r.name);
            }
            assert!(!p.legend().contains("In your game now"), "{why}");
        }
    }
}

/// e2e.js 5: Install puts it back, and all is well then.
#[test]
fn install_puts_a_dropped_pack_back() {
    for (why, ..) in DROPPED {
        let mut p = Page::with(dropped(why, own_picks()));
        p.install(picked(in_game("6.6.0"), own_picks()), worked());
        assert_eq!(p.state(), State::Done);
        p.press("Change something");
        assert_eq!(p.heading(), "The pack is in your game", "{why}");
        assert_eq!(p.val("fov"), "2.2");
    }
}

// ---- 6. picks outlast the window until they are installed

/// The picks the engine was asked to keep, oldest first.
fn kept(asked: Vec<Ask>) -> Vec<Option<Value>> {
    let keep = |a| match a {
        Ask::Keep(picks) => Some(picks),
        _ => None,
    };
    asked.into_iter().filter_map(keep).collect()
}

/// e2e.js 6: what was picked is kept, and only that. Nothing picked: nothing kept. That the file is written once,
/// after a moment without clicks, is up to the engine's side.
#[test]
fn picks_are_kept() {
    let mut p = Page::with(in_game("6.6.0"));
    p.wait(3000);
    assert!(kept(p.asked()).iter().all(Option::is_none));
    p.tab(Panel::Graphics)
        .type_fov("2.7")
        .mods(Group::Qol)
        .switch("No UI blur");
    assert_eq!(
        kept(p.asked()).pop(),
        Some(Some(json!({"fov": 2.7, "mods": {"No UI blur": false}})))
    );
    p.wait(700);
    assert_eq!(kept(p.asked()), [], "handed over once");
}

/// e2e.js 6: closing right after a click keeps that one, too, before the window goes.
#[test]
fn closing_at_once_keeps_the_last_click() {
    let mut p = Page::with(in_game("6.6.0"));
    p.wait(700).asked();
    p.mods(Group::Qol).switch("No camera shake");
    // closing is the engine's: it writes what it was handed and only then goes
    assert_eq!(
        kept(p.asked()),
        [Some(json!({"mods": {"No camera shake": false}}))]
    );
}

fn with_last(setup: Value, picks: Value) -> Value {
    with(setup, json!({"lastPicks": picks}))
}

/// e2e.js 6: the next start has them, while the game is still what it was. "Drop them" ends them for good.
#[test]
fn the_next_start_has_the_last_picks() {
    let last = json!({"fov": 2.7, "mods": {"No UI blur": false, "No camera shake": false}});
    let mut p = Page::with(with_last(in_game("6.6.0"), last));
    assert_eq!(p.heading(), "Your last picks are back");
    assert_eq!(p.sub_links(), ["Drop them", "3 changes"]);
    assert_eq!(p.val("fov"), "2.7");
    assert!(!p.s().has("No UI blur") && !p.s().has("No camera shake"));
    p.tab(Panel::Full);
    assert_eq!(row(&p, "Settings"), "Field of view from 2.4 to 2.7");
    assert_eq!(row(&p, "Off"), "No camera shake, No UI blur");
    p.wait(700).asked();
    p.press("Drop them").wait(700);
    assert_eq!(p.heading(), "The pack is in your game");
    assert_eq!(p.sub(), "17 mods, recommended settings");
    assert_eq!(p.val("fov"), "2.4");
    assert!(p.s().has("No UI blur"));
    assert_eq!(kept(p.asked()), [None]);
}

/// e2e.js 6: picks that can't be picked any more are left out, one by one. With none left it is a start like
/// any other, and nothing is kept any longer.
#[test]
fn last_picks_that_no_longer_exist_are_dropped() {
    let last = json!({"fov": 9, "light": "moon", "cw": "19", "mods": {"Gone": true, "No UI blur": "x"},
        "options": {"Gone": "a"}, "skins": {"Mine": false}, "own": {"x": true}, "preset": "comp",
        "nonsense": {"a": 1}});
    let mut p = Page::with(with_last(in_game("6.6.0"), last));
    let untouched = Page::with(in_game("6.6.0"));
    assert_eq!(p.heading(), "The pack is in your game");
    assert_eq!(p.changes(), 0);
    assert_eq!(p.val("light"), "brighter");
    assert_eq!(p.val("cw"), untouched.val("cw"));
    assert_eq!(p.s().mods, untouched.s().mods);
    p.wait(700);
    assert_eq!(kept(p.asked()), [None]);
}

/// e2e.js 6: a dropped pack and picks of the last start at once, and before a first install: the link is
/// shorter there. An install ends them.
#[test]
fn last_picks_and_a_dropped_pack() {
    let last = json!({"fov": 2.8});
    let mut p = Page::with(with_last(dropped("gameinfo", json!({})), last.clone()));
    assert_eq!(p.heading(), "The pack is switched off");
    assert!(
        p.sub()
            .starts_with("Usual after a game update. Install puts it back."),
        "{}",
        p.sub()
    );
    assert_eq!(p.sub_links(), ["Drop last picks", "1 change"]);
    assert_eq!(p.val("fov"), "2.8");
    p.install(picked(in_game("6.6.0"), json!({"fov": 2.8})), worked())
        .wait(700);
    assert_eq!(kept(p.asked()).last(), Some(&None));
    p.press("Change something");
    assert_eq!(p.heading(), "The pack is in your game");
    assert_eq!(p.sub(), "1 change from recommended");
    assert_eq!(p.val("fov"), "2.8");

    let p = Page::with(with_last(first("6.6.0"), last));
    assert_eq!(p.heading(), "Ready to install");
    assert_eq!(p.sub_links(), ["Drop last picks", "1 change"]);
    assert_eq!(p.val("fov"), "2.8");
}

// ---- 7. the folder

const NOT_IT: &str = "\"Skins\" is not Deadlock's folder: there is no game\\citadel in it.";
const LEFT: &str = "The game's files are missing in \"Deadlock\". Install Deadlock in Steam first.";

fn lost() -> Page {
    Page::with(with(
        first("6.6.0"),
        json!({"found": false, "choices": null, "path": "", "now": "", "hz": 0}),
    ))
}

/// e2e.js 7: without a game the window asks for the folder. A wrong one says why, and the right one ends it.
#[test]
fn a_wrong_folder_says_why() {
    let mut p = lost();
    assert_eq!(p.state(), State::Lost);
    assert_eq!(p.heading(), "Deadlock not found");
    assert_eq!(
        p.sub(),
        "In Steam: right-click Deadlock, Manage, Browse local files. That is the folder."
    );
    assert_eq!(p.button(), "Choose folder");
    for why in [NOT_IT, LEFT] {
        p.asked();
        p.go();
        assert!(p.asked().contains(&Ask::ChooseFolder));
        p.hear(Hear::Folder(Err(why)));
        assert_eq!(p.heading(), "Deadlock not found");
        assert_eq!(p.sub(), why);
        assert_eq!(p.button(), "Choose folder");
    }
    p.go().hear(Hear::Folder(Ok(Some(first("6.6.0")))));
    assert_eq!(p.state(), State::Ready);
    assert_eq!(p.heading(), "Ready to install");
}

/// e2e.js 7: the same under "Game folder", where the right one stays. The words are gone when it is opened
/// again.
#[test]
fn a_wrong_folder_in_the_panel_about_versions() {
    const PATH: &str = "A:\\Games\\Deadlock";
    let mut p = Page::with(first("6.6.0"));
    p.press_title();
    assert_eq!(row(&p, "Game folder"), PATH);
    p.press("Change").hear(Hear::Folder(Err(NOT_IT)));
    assert_eq!(row(&p, "Game folder"), format!("{PATH} | {NOT_IT}"));
    assert_eq!(p.state(), State::Ready);
    assert_eq!(p.heading(), "Ready to install");
    p.press_title().press_title();
    assert_eq!(row(&p, "Game folder"), PATH);
}

// ---- 8. undo

/// e2e.js 8: on a PC without the pack there is nothing to go back to.
#[test]
fn nothing_to_go_back_to() {
    let mut p = Page::with(first("6.6.0"));
    let mut ways = removed();
    ways["undo"] = Value::Null;
    ways["backups"] = json!({"count": 0, "bytes": 0, "dir": "A:\\People\\Ann\\Documents\\DeadlockPack backup",
        "old": null});
    about(&mut p, ways);
    assert_eq!(row(&p, "Backups"), "None yet");
    assert_eq!(row(&p, "Go back"), "Nothing of the pack is in the game.");
}

/// e2e.js 8: the question names what goes and what comes, and nothing about files that the install left
/// alone. Cancel asks the engine for nothing.
#[test]
fn undo_asks_first() {
    let mut p = Page::with(picked(in_game("6.6.0"), json!({"fov": 2.6})));
    about(&mut p, two_installs());
    p.asked();
    p.press("Undo the last install");
    assert_eq!(p.state(), State::Ask);
    assert_eq!(p.heading(), "Undo the last install?");
    assert_eq!(p.button(), "Undo");
    assert_eq!(row(&p, "Goes out"), "Your picks from that install");
    assert_eq!(
        row(&p, "Comes back"),
        "Your picks from before, still with pack 6.6.0"
    );
    assert_eq!(p.lines().len(), 2, "{:?}", p.lines());
    p.press("Cancel");
    assert_eq!(p.state(), State::Ready);
    assert_eq!(p.open_panel(), Some(Panel::About), "where it was asked");
    assert_eq!(p.val("fov"), "2.6");
    let asked = p.asked();
    assert!(
        !asked.contains(&Ask::Undo) && !asked.contains(&Ask::WaitForGame),
        "{asked:?}"
    );
}

/// e2e.js 8: undone. The window then shows the picks of then, and the next one to undo is the first install. The
/// pack was the same before and after, so nothing says that it is back.
#[test]
fn undone_twice() {
    let mut p = Page::with(picked(in_game("6.6.0"), json!({"fov": 2.6})));
    about(&mut p, two_installs()).press("Undo the last install");
    agree(&mut p, in_game("6.6.0"), worked());
    assert_eq!(p.state(), State::Went);
    assert_eq!(p.heading(), "Undone");
    assert_eq!(p.sub(), "Your game is as it was before");
    p.press("Change something");
    assert_eq!(p.heading(), "The pack is in your game");
    assert_eq!(p.val("fov"), "2.4");

    about(&mut p, one_install()).press("Undo the last install");
    assert_eq!(row(&p, "Goes out"), "Pack 6.6.0");
    assert_eq!(row(&p, "Comes back"), "The game without the pack");
    agree(&mut p, first("6.6.0"), worked());
    assert_eq!(p.heading(), "Undone");
    assert_eq!(p.sub(), "The game is as it was before the pack");
    p.press("Change something");
    assert_eq!(p.heading(), "Ready to install");
}

// ---- 9. old backups, and everything out

/// e2e.js 9: cleaning up asks first, says how much it frees, and the panel then says what is left.
#[test]
fn old_backups_are_cleaned_up() {
    let names = [
        "2026-01-02_10-00-00",
        "2026-01-03_10-00-00",
        "2026-01-04_10-00-00",
    ];
    let mut nine = one_install();
    nine["backups"]["count"] = json!(9);
    nine["backups"]["bytes"] = json!(80_717_617);
    nine["backups"]["old"] = json!({"count": 3, "bytes": 9_000_000, "names": names, "first": names[0],
        "last": names[2]});
    let mut six = one_install();
    six["backups"]["count"] = json!(6);
    six["backups"]["bytes"] = json!(71_717_617);

    let mut p = Page::with(in_game("6.6.0"));
    about(&mut p, nine);
    assert_eq!(row(&p, "Backups"), "9 backups, 81 MB");
    p.press("Clean up");
    assert_eq!(p.heading(), "Delete 3 old backups?");
    assert_eq!(p.sub(), "Frees 9 MB Cancel");
    assert_eq!(p.button(), "Delete");
    assert_eq!(row(&p, "Stays"), "The first backup and the newest ones, 6 in all");
    p.asked();
    p.go();
    let clean = Ask::Clean(names.map(String::from).to_vec());
    assert!(p.asked().contains(&clean));
    p.hear(Hear::Cleaned(
        json!({"removed": 3, "freed": 9_000_000, "left": 0, "why": ""}),
    ));
    p.hear(Hear::GoingBack(Some(six)));
    assert_eq!(p.state(), State::Ready);
    assert_eq!(p.open_panel(), Some(Panel::About));
    assert_eq!(row(&p, "Backups"), "6 backups, 72 MB. 9 MB freed");
}

/// e2e.js 9: everything out, and the own mods stay. Steam's check is recommended when nobody knows whether
/// the gameinfo.gi is the right one, and only starts with a press.
#[test]
fn everything_out_but_the_own_mods() {
    let mut p = Page::with(in_game("6.6.0"));
    about(&mut p, one_install()).press("Remove everything");
    assert_eq!(p.heading(), "Remove everything?");
    assert_eq!(row(&p, "Your mods"), "They stay and keep loading");
    p.asked();
    p.go().hear(Hear::Game(false));
    assert!(p.asked().contains(&Ask::Remove(true)));
    let mut reply = worked();
    reply["check"] = json!(true);
    p.hear(Hear::WentBack(reply, Some(first("6.6.0")))).wait(1000);
    assert_eq!(p.state(), State::Went);
    assert_eq!(p.heading(), "The pack is out");
    assert_eq!(p.sub(), "Only your own mods load now");
    assert!(!p.asked().contains(&Ask::SteamCheck));
    assert!(p.says("Recommended").is_some());
    p.press("Let Steam check the game files");
    assert_eq!(p.asked(), [Ask::SteamCheck]);
    p.hear(Hear::Steam(Err("Not in a practice run.")));
    let steam = row(&p, "Recommended");
    assert!(steam.starts_with("Not in a practice run."), "{steam}");
}

/// e2e.js 9: the next start offers nothing back in its heading, but the removal can be undone, and then all
/// is as before.
#[test]
fn the_removal_is_undone() {
    let mut p = Page::with(first("6.6.0"));
    assert_eq!(p.heading(), "Ready to install");
    assert_eq!(p.sub(), "17 mods, recommended settings");
    about(&mut p, removed());
    let links = p.panel_links();
    assert!(links.iter().any(|l| l == "Undo the removal"), "{links:?}");
    assert!(!links.iter().any(|l| l == "Remove everything"), "{links:?}");
    p.press("Undo the removal");
    assert_eq!(p.heading(), "Undo the removal?");
    assert_eq!(row(&p, "Comes back"), "Pack 6.6.0, with your picks");
    agree(&mut p, in_game("6.6.0"), worked());
    assert_eq!(p.heading(), "Undone");
    assert_eq!(p.sub(), "The pack is back in your game");
    p.press("Change something");
    assert_eq!(p.heading(), "The pack is in your game");
}

/// e2e.js 9: a switched off pack can be taken out as well, here with the own mods. The way back starts right
/// there and leads to the pack as it was: switched off.
#[test]
fn a_dropped_pack_goes_out_with_the_own_mods() {
    let mut p = Page::with(dropped("gameinfo", json!({})));
    assert_eq!(p.heading(), "The pack is switched off");
    about(&mut p, one_install())
        .press("Remove everything")
        .switch_own_mods();
    assert_eq!(row(&p, "Your mods"), "They go to the backup too");
    p.asked();
    p.go().hear(Hear::Game(false));
    assert!(p.asked().contains(&Ask::Remove(false)));
    p.hear(Hear::WentBack(worked(), Some(first("6.6.0")))).wait(1000);
    assert_eq!(p.heading(), "The pack is out");
    assert_eq!(p.sub(), "The game is as Valve ships it");
    p.press("Undo").hear(Hear::GoingBack(Some(removed())));
    assert_eq!(p.heading(), "Undo the removal?");
    agree(&mut p, dropped("gameinfo", json!({})), worked());
    assert_eq!(p.sub(), "The pack is back in your game");
    p.press("Change something");
    assert_eq!(p.heading(), "The pack is switched off");
}
