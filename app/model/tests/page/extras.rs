//! From extras.js (app 1.2.1): the game has dropped the pack, a wrong game folder, and picks from the last
//! start that are not in the game yet.
//! Left to the window's own tests: that Install stays where it is, that the line under the heading is one
//! line with even gaps, that no row moves when the picks are dropped, and the narrow window (part 4).

use crate::page::{Ask, Hear, Page, against, hint};
use crate::pc::{Who, setup, with};
use dlpack_model::view::{Control, NoteKind};
use dlpack_model::{Action, Group, Panel, Picks, State};
use serde_json::{Value, json};

const SHAPE: &str = "4:3 menu fixes";

/// Picks of the last start: four things.
fn last() -> Value {
    json!({"fov": 2.75, "cpu": "4", "mods": {"Kill sounds": false, "No UI blur": false}})
}

/// And as many as nobody has.
fn many() -> Value {
    json!({"fov": 2.75, "cpu": "4", "farz": "default", "see": {"far": "on"}, "voice": 25, "bind": "off",
        "textures": 1, "hide": "off", "mods": {"Sound update cap": false, "HUD++": false,
        "Particle Pruning": false, "Flat HP bars": false, "Kill sounds": false, "No UI blur": false,
        "No camera shake": false}})
}

/// This player with pack 6.6.0. `dropped`: why the game loads none of it ("gameinfo", "mods"), "" when it
/// does.
fn pc(who: Who, dropped: &str, last: Value) -> Value {
    let mut pc = with(
        setup(who),
        json!({"pack": "6.6.0", "packInGame": "6.6.0", "lastPicks": last}),
    );
    if who == Who::First {
        pc["packInGame"] = json!("");
    }
    if !dropped.is_empty() {
        pc["choices"]["dropped"] = json!(dropped);
    }
    pc
}

fn worked() -> Value {
    json!({"ok": true, "title": "", "why": "", "notes": []})
}

/// What the engine reads after everything that is picked in `p` was installed.
fn installed(p: &Page, before: &Value) -> Value {
    let mut after = before.clone();
    let mut picks = p.s().clone();
    let size = p.pack().label(&picks, "res");
    picks.now = size.clone();
    picks.fresh = false;
    picks.dropped = None;
    picks.set("res", "keep");
    let gone: Vec<String> = picks
        .skins
        .iter()
        .filter(|(_, on)| !**on)
        .map(|(name, _)| name.clone())
        .collect();
    picks.skins.retain(|_, on| *on);
    after["choices"] = serde_json::to_value(&picks).unwrap();
    after["now"] = json!(size);
    after["packInGame"] = before["pack"].clone();
    after["lastPicks"] = Value::Null;
    let skins = after["skins"].as_array_mut().unwrap();
    skins.retain(|k| !gone.iter().any(|name| k["name"] == json!(name)));
    after
}

/// What was handed over to be kept for the next start since the last look, oldest first. None: there is
/// nothing to keep any more.
fn kept(p: &mut Page) -> Vec<Option<Value>> {
    p.wait(500);
    p.asked()
        .into_iter()
        .filter_map(|a| match a {
            Ask::Keep(picks) => Some(picks),
            _ => None,
        })
        .collect()
}

// ---- 1. the heading and the line under it

/// extras.js 1: every mix of a pack that is switched off, picks from the last start and a new pack, in one
/// line. The FPS total only stands there when there is room for it.
#[test]
fn the_heading_says_what_happened() {
    let mine = Who::Mine;
    let not_known = |who| {
        with(
            pc(who, "gameinfo", Value::Null),
            json!({"packInGame": "", "newer": true}),
        )
    };
    let new = with(
        pc(mine, "", many()),
        json!({"packInGame": "6.5.0", "newer": true}),
    );
    for (name, pc, heading, sub, total) in [
        (
            "dropped",
            pc(mine, "gameinfo", Value::Null),
            "The pack is switched off",
            "Usual after a game update. Install puts it back. 2 changes from recommended",
            None,
        ),
        (
            "mods gone",
            pc(mine, "mods", Value::Null),
            "The pack's mods are gone",
            "Install adds them. 2 changes from recommended",
            None,
        ),
        (
            "dropped, all as recommended",
            pc(Who::Same, "gameinfo", Value::Null),
            "The pack is switched off",
            "Usual after a game update. Install puts it back.",
            None,
        ),
        (
            "dropped, a newer pack too",
            not_known(mine),
            "The pack is switched off",
            "Usual after a game update. Install puts it back. 2 changes from recommended",
            None,
        ),
        (
            "dropped, last picks",
            pc(mine, "gameinfo", last()),
            "The pack is switched off",
            "Usual after a game update. Install puts it back. Drop last picks 4 changes",
            None,
        ),
        (
            "mods gone, many last picks",
            pc(mine, "mods", many()),
            "The pack's mods are gone",
            "Install adds them. Drop last picks 13 changes",
            None,
        ),
        (
            "last picks",
            pc(mine, "", last()),
            "Your last picks are back",
            "Drop them 4 changes",
            Some("about +49% FPS"),
        ),
        (
            "many last picks",
            pc(mine, "", many()),
            "Your last picks are back",
            "Drop them 13 changes",
            Some("about +6.8% FPS"),
        ),
        (
            "last picks and a new pack",
            new,
            "Pack 6.6.0 is ready",
            "What's new Drop last picks",
            Some("about +6.8% FPS"),
        ),
        (
            "before the first install",
            pc(Who::First, "", last()),
            "Ready to install",
            "Drop last picks 3 changes",
            Some("about +52% FPS"),
        ),
    ] {
        let p = Page::with(pc);
        assert_eq!(p.heading(), heading, "{name}");
        assert_eq!(p.sub(), sub, "{name}");
        assert_eq!(p.total().as_deref(), total, "{name}");
    }
}

/// extras.js 1: while the game loads none of the pack, the title bar does not claim that you have it.
#[test]
fn the_title_bar_claims_nothing_while_the_pack_is_off() {
    for dropped in ["gameinfo", "mods"] {
        let mut p = Page::with(pc(Who::Mine, dropped, Value::Null));
        p.hear(Hear::Update(json!({"state": "checking"}), "12:41"))
            .wait(1000);
        p.hear(Hear::Update(json!({"state": "current"}), "12:41"));
        assert_eq!(p.bar(), "Pack 6.6.0 is the latest", "{dropped}");
    }
}

fn without_a_game() -> Page {
    let none = json!({"found": false, "choices": null, "path": ""});
    Page::with(with(setup(Who::Yours), none))
}

/// extras.js 1: the wrong folder was picked: the window says why it is not the game's, and closing the folder
/// window without a choice leaves that there.
#[test]
fn a_wrong_game_folder_says_why() {
    for why in [
        "\"steamapps\" is not Deadlock's folder: there is no game\\citadel in it.",
        "The game's files are missing in \"Deadlock\". Install Deadlock in Steam first.",
    ] {
        let mut p = without_a_game();
        assert_eq!(p.state(), State::Lost);
        assert_eq!(
            p.sub(),
            "In Steam: right-click Deadlock, Manage, Browse local files. That is the folder."
        );
        p.asked();
        p.go();
        assert!(p.asked().contains(&Ask::ChooseFolder));
        p.hear(Hear::Folder(Err(why)));
        assert_eq!(p.heading(), "Deadlock not found");
        assert_eq!(p.sub(), why);
        p.go().hear(Hear::Folder(Ok(None)));
        assert_eq!(p.sub(), why, "nothing was picked");
    }
}

/// extras.js 1: the name of a folder stays plain text.
#[test]
fn a_folder_name_stays_plain_text() {
    let mut p = without_a_game();
    let why = "\"<b>x</b>\" is not it.";
    p.go().hear(Hear::Folder(Err(why)));
    assert_eq!(p.sub(), why);
}

// ---- 2. the game has dropped the pack

/// extras.js 2: nothing of the pack counts as being in the game, and what is picked stays.
#[test]
fn a_dropped_pack_is_not_in_the_game() {
    for dropped in ["gameinfo", "mods"] {
        let p = Page::with(pc(Who::Mine, dropped, Value::Null));
        assert_eq!(p.model.was, None, "{dropped}");
        assert_eq!(p.val("light"), "sol", "{dropped}");
        assert!(p.s().has("Kill sounds"), "{dropped}");
    }
}

/// extras.js 2: so no row has a mark for what is in the game or the word "New", and the foot line doesn't
/// speak of the game either.
#[test]
fn a_dropped_pack_leaves_no_marks() {
    let mut p = Page::with(pc(Who::Mine, "gameinfo", Value::Null));
    for tab in [Panel::Map, Panel::Graphics, Panel::Sound, Panel::Mods] {
        p.tab(tab);
        let panel = p.panel();
        assert!(!panel.rows.is_empty(), "{tab:?}");
        assert!(!p.legend().contains("In your game now"), "{tab:?}");
        for row in &panel.rows {
            let name = &row.name;
            assert!(!row.notes.iter().any(|n| n.kind == NoteKind::New), "{name}");
            assert!(!hint(row).contains("In your game"), "{name}: {}", hint(row));
            match &row.control {
                Control::Choice(c) => {
                    for o in &c.options {
                        assert!(!o.in_game, "{name}: {}", o.label);
                        assert!(!o.hint.line().contains("In your game"), "{name}: {}", o.label);
                    }
                }
                Control::Slider(s) => assert_eq!(s.marks.ring, None, "{name}"),
                Control::Fov(f) => assert_eq!(f.marks.ring, None, "{name}"),
                _ => {}
            }
        }
    }
}

/// extras.js 2: the full list then only lists. It doesn't say what an install would change.
#[test]
fn the_full_list_claims_nothing_about_a_dropped_pack() {
    let mut p = Page::with(pc(Who::Mine, "gameinfo", Value::Null));
    p.tab(Panel::Full);
    assert_eq!(p.says("FPS"), Some(against("+49%")));
    let lines = p.lines().join("\n");
    assert!(!lines.contains("already has"), "{lines}");
    assert!(!lines.contains("This install changes"), "{lines}");
}

/// extras.js 2: after Install all is well: the setup is ready and in the game.
#[test]
fn install_puts_a_dropped_pack_back() {
    let before = pc(Who::Mine, "gameinfo", Value::Null);
    let mut p = Page::with(before.clone());
    let after = installed(&p, &before);
    p.install(after, worked());
    assert_eq!(p.state(), State::Done);
    p.press("Change something");
    assert_eq!(p.heading(), "The pack is in your game");
    assert!(p.model.was.is_some());
    assert_eq!(p.s().dropped.as_deref().unwrap_or(""), "");
}

// ---- 3. picks that are not in the game yet

/// extras.js 3: only what was picked is kept for the next start, once, and nothing when it is picked back.
#[test]
fn only_what_was_picked_is_kept() {
    let mut p = Page::with(pc(Who::Same, "", Value::Null));
    assert_eq!(kept(&mut p), [], "nothing picked, nothing kept");
    p.mods(Group::Qol).switch("No UI blur").tab(Panel::Graphics);
    assert_eq!(kept(&mut p), [Some(json!({"mods": {"No UI blur": false}}))]);
    p.tab(Panel::Map);
    assert_eq!(kept(&mut p), [], "opening a tab keeps nothing again");
    p.mods(Group::Qol).switch("No UI blur");
    assert_eq!(kept(&mut p), [None], "picked back");
}

/// extras.js 3: the picks of the last start are back at the next one, on top of what is in the game.
#[test]
fn the_last_picks_are_back() {
    let p = Page::with(pc(Who::Mine, "", last()));
    assert_eq!(p.val("fov"), "2.75");
    assert_eq!(p.val("cpu"), "4");
    assert!(!p.s().has("No UI blur"));
    assert!(!p.s().has("Kill sounds"));
    let was = p.model.was.as_ref().expect("the pack is in the game");
    assert_eq!(was.fov(), 1.8);
    assert!(was.has("No UI blur"));
}

/// extras.js 3: "Drop them" goes back to what is in the game, forgets the picks, and leaves the open tab as
/// it is.
#[test]
fn the_last_picks_can_be_dropped() {
    let mut p = Page::with(pc(Who::Mine, "", last()));
    p.mods(Group::Qol);
    let rows = p.seen();
    kept(&mut p);
    p.press("Drop them");
    assert_eq!(p.val("fov"), "1.8");
    assert!(p.s().has("No UI blur"));
    assert_eq!(p.heading(), "The pack is in your game");
    assert_eq!(p.sub(), "2 changes from recommended");
    assert_eq!(kept(&mut p).last(), Some(&None));
    assert_eq!(p.open_panel(), Some(Panel::Mods));
    assert_eq!(p.seen(), rows);
}

/// extras.js 3: what can no longer be picked, or never could, is left out. When nothing is left, it is
/// forgotten.
#[test]
fn last_picks_that_no_longer_exist_are_left_out() {
    let odd = json!({"fov": 9, "light": "moon", "cw": "19", "ch": "x", "textures": 7, "preset": "comp",
        "mods": {"Gone": true, "No UI blur": "yes"}, "options": {"Gone": "a"}, "skins": {"Gone": false},
        "own": {"fps": true}, "odd": {"a": 1}, "fresh": true, "dropped": "mods"});
    let mut p = Page::with(pc(Who::Mine, "", odd));
    let plain = Page::with(pc(Who::Mine, "", Value::Null));
    assert_eq!(p.heading(), "The pack is in your game");
    assert_eq!(p.s(), plain.s());
    assert_eq!(kept(&mut p).last(), Some(&None));
}

/// The volume, a typed size and an own mod that goes, as the engine hands them back.
fn numbers() -> Value {
    json!({"voice": 25, "res": "custom", "cw": "1280", "ch": "960", "skins": {"Ivy skin": false},
        "files": {"Ivy skin": "pak51"}})
}

fn has_numbers(p: &Page) -> bool {
    p.val("voice") == "25"
        && p.pack().label(p.s(), "res") == "1280×960"
        && p.s().skins.get("Ivy skin") == Some(&false)
}

/// extras.js 3: numbers, a typed size and an own mod come back, too, also after "Use everything recommended"
/// was taken back.
#[test]
fn numbers_a_typed_size_and_an_own_mod_come_back() {
    let mut p = Page::with(pc(Who::Mine, "", numbers()));
    assert!(has_numbers(&p), "{:?}", p.s());
    p.press("3 changes").press("Use everything recommended");
    assert!(!has_numbers(&p));
    p.press("Put mine back");
    assert!(has_numbers(&p), "{:?}", p.s());
}

/// extras.js 3: an install ends them: nothing is kept any more, and the heading says nothing about them.
#[test]
fn an_install_ends_the_last_picks() {
    let before = pc(Who::Mine, "", numbers());
    let mut p = Page::with(before.clone());
    let after = installed(&p, &before);
    p.install(after, worked());
    assert_eq!(p.state(), State::Done);
    assert_eq!(kept(&mut p).last(), Some(&None));
    p.press("Change something");
    assert_eq!(p.heading(), "The pack is in your game");
}

/// extras.js 3: before the first install the 4:3 mod goes with the resolution. Then only the resolution was
/// picked.
#[test]
fn a_mod_that_follows_the_resolution_is_no_pick() {
    let mut p = Page::with(pc(Who::First, "", Value::Null));
    p.tab(Panel::Graphics).pick("res", "1440x1080");
    assert!(p.s().has(SHAPE));
    assert_eq!(kept(&mut p).last(), Some(&Some(json!({"res": "1440x1080"}))));
}

/// extras.js 3: it also follows a resolution that came back from the last start, and goes on following.
#[test]
fn it_follows_a_resolution_from_the_last_start() {
    let mut p = Page::with(pc(Who::First, "", json!({"res": "1440x1080"})));
    assert!(p.s().has(SHAPE));
    p.tab(Panel::Graphics).pick("res", "keep");
    assert!(!p.s().has(SHAPE));
}

/// extras.js 3: switched by hand at the last start, it stays.
#[test]
fn switched_by_hand_at_the_last_start_it_stays() {
    let mut p = Page::with(pc(Who::First, "", json!({"mods": {SHAPE: true}})));
    p.tab(Panel::Graphics).pick("res", "1920x1080");
    assert!(p.s().has(SHAPE));
}

/// extras.js 3: a restart into a new version brings its own picks. They are all of them, so those of the last
/// start don't count.
#[test]
fn the_picks_of_a_restart_win() {
    let mut picks: Picks = Page::with(pc(Who::Mine, "", last())).s().clone();
    picks.set("fov", 1.9);
    let mut p = Page::empty();
    p.load_after_restart(pc(Who::Mine, "", last()), picks);
    assert_eq!(p.val("fov"), "1.9");
    assert_eq!(p.heading(), "The pack is in your game");
}

/// extras.js 3: on a PC whose mods are still to be downloaded they come back once there is something to read,
/// once: what is picked meanwhile stays when the last mods arrive.
#[test]
fn the_last_picks_come_back_with_the_first_mods() {
    let mut p = Page::empty();
    let read = pc(Who::Yours, "", last());
    p.hear(Hear::Fetch(json!({"state": "view"}), Some(read.clone())));
    assert_eq!(p.state(), State::Ready);
    assert_eq!(p.val("fov"), "2.75");
    p.tab(Panel::Graphics).act(Action::Fov(2.0));
    p.hear(Hear::Fetch(json!({"state": "ready"}), Some(read)));
    assert_eq!(p.val("fov"), "2");
    assert!(!p.s().has("Kill sounds"));
}
