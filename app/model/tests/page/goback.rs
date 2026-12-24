//! From goback.js (app 1.3.0): undo the last install, take everything out, delete old backups, Steam's own
//! check. Every way in and out, its words, and that nothing starts without a press of its own.
//! Left to the window's own tests: that the panel does not move when the answer arrives and keeps its height
//! (1, 3, 5), that nothing is wider than the window, the colours of the button, the focus and the names for a
//! screen reader (3, 7). Part 8 is about host.js, which calls the engine: only its rule for the bar is here.
//!
//! [`Page::says`] is the text behind a label without the links in it, [`Page::panel_links`] has those.

use crate::page::{Ask, Hear, Page};
use crate::pc::{Who, newer, setup, with};
use dlpack_model::{Panel, State};
use serde_json::{Value, json};

const UNDO: &str = "Undo the last install";
const OUT: &str = "Remove everything";
const TIDY: &str = "Clean up";
const FOLDER: &str = "Open folder";
const OLD: [&str; 6] = [
    "2026-12-11_21-15-40",
    "2026-12-13_10-02-11",
    "2026-12-14_18-40-00",
    "2026-12-17_23-05-59",
    "2026-12-18_08-00-01",
    "2026-12-20_00-07-30",
];

/// What the engine says can be undone, removed and cleaned up, on the PCs of sample-host.js.
fn way(name: &str) -> Value {
    let mut way = json!({
        "undo": {"what": "install", "when": "2026-12-24_03-12-05", "pack": "6.5.0-beta.8", "to": "6.4.0",
            "first": false, "changed": [], "stays": [], "blocked": ""},
        "remove": {"mods": 18, "own": 0, "sol": 0, "solBack": false, "size": 56_000_000},
        "backups": {"count": 12, "bytes": 640_000_000,
            "dir": "A:\\People\\Ann\\Documents\\DeadlockPack backup",
            "old": {"count": 6, "bytes": 336_000_000, "names": OLD, "first": OLD[0], "last": OLD[5]}},
    });
    let many: Vec<String> = (0..40)
        .map(|i| format!("2026-{}-{:02}_12-00-00", if i < 20 { 11 } else { 12 }, i % 20 + 1))
        .collect();
    let other = match name {
        "normal" => json!({}),
        "own" => json!({"remove": {"own": 3}}),
        "sol" => json!({"remove": {"sol": 2_100_000_000_u64}}),
        "solback" => json!({"remove": {"own": 3, "sol": 2_100_000_000_u64, "solBack": true}}),
        "first" => json!({"undo": {"to": "", "first": true}}),
        "same" => json!({"undo": {"to": "6.5.0-beta.8"}}),
        "unknown" => json!({"undo": {"pack": "", "to": ""}}),
        "changed" => json!({"undo": {"changed": ["autoexec.cfg", "video.txt"], "stays": [
            "Project Sol's maps stay as they are now. To get the old ones back, pick them and press Install.",
            "Deadlock was updated since, so the game's own gameinfo.gi stays."]}}),
        "blocked" => json!({"undo": {
            "blocked": "pak05_dir.vpk is another file now, so the last install can't be undone."}}),
        "noundo" => json!({"undo": null}),
        "nothing" => {
            json!({"undo": null, "remove": null, "backups": {"count": 0, "bytes": 0, "old": null}})
        }
        "many" => json!({"backups": {"count": 46, "bytes": 2_600_000_000_u64, "old": {"count": 40,
            "bytes": 2_240_000_000_u64, "names": many, "first": many[0], "last": many[39]}}}),
        "tidy" => json!({"backups": {"count": 6, "bytes": 304_000_000, "old": null}}),
        "one" => json!({"backups": {"count": 7, "bytes": 392_000_000, "old": {"count": 1,
            "bytes": 56_000_000, "names": [OLD[0]], "first": OLD[0], "last": OLD[0]}}}),
        // after "Remove everything"
        "removed" => json!({"undo": {"what": "removal", "pack": "", "to": "6.5.0-beta.8"}, "remove": null}),
        other => panic!("no PC {other:?}"),
    };
    for (part, fields) in other.as_object().unwrap() {
        match fields.as_object() {
            None => way[part] = Value::Null,
            Some(fields) => {
                for (key, value) in fields {
                    way[part][key] = value.clone();
                }
            }
        }
    }
    way
}

fn worked() -> Value {
    json!({"ok": true, "title": "", "why": "", "notes": []})
}

fn failed(why: &str) -> Value {
    json!({"ok": false, "title": "Nothing was changed", "why": why, "notes": []})
}

/// The game after an undo or a removal: it has this pack, "" for none.
fn game_with(pack: &str) -> Value {
    let who = if pack.is_empty() { Who::First } else { Who::Yours };
    let changed = !pack.is_empty() && pack != "6.5.0-beta.8";
    with(setup(who), json!({"packInGame": pack, "newer": changed}))
}

/// The window on one of those PCs. What it asks for at every start is out of the way.
fn start(name: &str) -> Page {
    let who = if name == "nothing" { Who::First } else { Who::Yours };
    let mut p = Page::open(who);
    p.asked();
    p
}

/// The same with the versions panel open and the engine's answer in it.
fn about(name: &str) -> Page {
    let mut p = start(name);
    p.press_title().hear(Hear::GoingBack(Some(way(name))));
    p.asked();
    p
}

fn row(p: &Page, label: &str) -> String {
    p.says(label)
        .unwrap_or_else(|| panic!("no {label:?} in {:?}", p.lines()))
}

/// The links of the two rows "Backups" and "Go back". The panel has others above them.
fn ways(p: &Page) -> Vec<String> {
    let all = p.panel_links();
    all.into_iter()
        .filter(|l| [FOLDER, TIDY, UNDO, OUT, "Undo the removal"].contains(&l.as_str()))
        .collect()
}

/// The things asked for that change the game, the backups or Steam, or prepare that.
fn deeds(p: &mut Page) -> Vec<Ask> {
    let deed = |a: &Ask| {
        matches!(
            a,
            Ask::Install(_) | Ask::Undo | Ask::Remove(_) | Ask::Clean(_) | Ask::SteamCheck | Ask::WaitForGame
        )
    };
    p.asked().into_iter().filter(deed).collect()
}

/// Presses the big button with the game closed, and lets the engine answer. Says what the engine was asked to
/// do.
fn agree(p: &mut Page, reply: Value, after: Option<Value>) -> Vec<Ask> {
    p.go().hear(Hear::Game(false));
    let asked = deeds(p).into_iter().filter(|a| *a != Ask::WaitForGame).collect();
    p.hear(Hear::WentBack(reply, after)).wait(1000);
    asked
}

/// An install has just worked: the finished screen.
fn finished() -> Page {
    let mut p = Page::open(Who::Yours);
    let mut reply = worked();
    reply["gain"] = json!({"first": false, "change": 0.021, "total": 0.49, "changeLow": null,
        "totalLow": null, "rows": [{"name": "Brighter lighting", "how": "on", "avg": 0.021}]});
    p.install(setup(Who::Yours), reply);
    assert_eq!(p.state(), State::Done);
    assert!(p.figure().is_some());
    p.asked();
    p
}

// ---- 1. the two rows at the end of the versions panel

/// goback.js 1: both rows are there before the answer, which only fills them. Looking changes nothing.
#[test]
fn the_rows_are_there_before_the_answer() {
    for name in ["normal", "own", "noundo", "nothing", "many", "tidy", "blocked"] {
        let mut p = start(name);
        p.press_title();
        assert_eq!(p.asked(), [Ask::GoingBack], "{name}");
        assert_eq!(row(&p, "Backups"), "", "{name}");
        assert_eq!(row(&p, "Go back"), "", "{name}");
        assert!(ways(&p).is_empty(), "{name}");
        p.hear(Hear::GoingBack(Some(way(name))));
        assert_ne!(row(&p, "Backups"), "", "{name}");
        assert!(p.asked().is_empty(), "{name}: looking does nothing");
        let heading = match name {
            "nothing" => "Ready to install",
            _ => "Your setup is ready",
        };
        assert_eq!(p.heading(), heading, "{name}");
    }
}

/// goback.js 1: what is possible is asked when the panel opens, not before, and each time again.
#[test]
fn asked_each_time_the_panel_opens() {
    let mut p = Page::open(Who::Yours);
    assert!(!p.asked().contains(&Ask::GoingBack));
    for time in ["first", "second"] {
        p.press_title();
        assert_eq!(p.asked(), [Ask::GoingBack], "{time}");
        p.hear(Hear::GoingBack(Some(way("normal")))).press_title();
        assert!(p.asked().is_empty(), "{time}: closed");
    }
}

/// goback.js 1 and 6: what the two rows say and offer on each PC. What can't be done has no link.
#[test]
fn the_rows_say_what_is_possible() {
    for (name, backups, back, links) in [
        (
            "normal",
            "12 backups, 640 MB",
            "24 Dec, 03:12",
            vec![FOLDER, TIDY, UNDO, OUT],
        ),
        (
            "blocked",
            "12 backups, 640 MB",
            "pak05_dir.vpk is another file now, so the last install can't be undone.",
            vec![FOLDER, TIDY, OUT],
        ),
        ("noundo", "12 backups, 640 MB", "", vec![FOLDER, TIDY, OUT]),
        (
            "nothing",
            "None yet",
            "Nothing of the pack is in the game.",
            vec![],
        ),
        (
            "tidy",
            "6 backups, 304 MB",
            "24 Dec, 03:12",
            vec![FOLDER, UNDO, OUT],
        ),
        (
            "many",
            "46 backups, 2.6 GB",
            "24 Dec, 03:12",
            vec![FOLDER, TIDY, UNDO, OUT],
        ),
    ] {
        let p = about(name);
        assert_eq!(row(&p, "Backups"), backups, "{name}");
        assert_eq!(row(&p, "Go back"), back, "{name}");
        assert_eq!(ways(&p), links, "{name}");
    }
}

/// goback.js 1: when the engine can't say what is possible, the folder can still be opened.
#[test]
fn what_is_possible_could_not_be_read() {
    let mut p = start("normal");
    p.press_title().hear(Hear::GoingBack(None));
    assert_eq!(row(&p, "Go back"), "That could not be read just now.");
    assert_eq!(row(&p, "Backups"), "");
    assert_eq!(ways(&p), [FOLDER]);
}

/// goback.js 1: "Open folder" opens the backup folder.
#[test]
fn the_backup_folder_opens() {
    let mut p = about("normal");
    p.press(FOLDER);
    assert_eq!(p.asked(), [Ask::Open("backup")]);
}

/// goback.js 1: an answer that comes after the panel was closed does not open it again.
#[test]
fn an_answer_after_the_panel_is_closed() {
    let mut p = start("normal");
    p.press_title()
        .press_title()
        .hear(Hear::GoingBack(Some(way("normal"))));
    assert_eq!(p.state(), State::Ready);
    assert_eq!(p.open_panel(), None);
}

/// goback.js 1: opened twice, the newest answer counts, also when the older one comes after it.
#[test]
fn the_newest_answer_wins() {
    let mut p = start("normal");
    p.press_title().press_title().press_title();
    p.hear_look(2, Some(way("noundo")))
        .hear_look(1, Some(way("normal")));
    assert_eq!(row(&p, "Go back"), "");
    assert_eq!(ways(&p), [FOLDER, TIDY, OUT]);
}

// ---- 2. the question about an undo

/// goback.js 2: the question says what goes out and what comes back, for every kind of last install, and
/// nothing happens before the press.
#[test]
fn the_question_about_an_undo() {
    for (name, out, back) in [
        (
            "normal",
            "Pack 6.5.0-beta.8",
            "Pack 6.4.0, with your picks from then",
        ),
        ("first", "Pack 6.5.0-beta.8", "The game without the pack"),
        (
            "same",
            "Your picks from that install",
            "Your picks from before, still with pack 6.5.0-beta.8",
        ),
        (
            "unknown",
            "What that install put in",
            "What was in the game before",
        ),
        (
            "changed",
            "Pack 6.5.0-beta.8",
            "Pack 6.4.0, with your picks from then",
        ),
    ] {
        let mut p = about(name);
        p.press(UNDO);
        assert_eq!(p.state(), State::Ask, "{name}");
        assert_eq!(p.open_panel(), Some(Panel::Ask), "{name}");
        assert_eq!(p.heading(), "Undo the last install?", "{name}");
        assert_eq!(p.sub(), "From 24 Dec, 03:12 Cancel", "{name}");
        assert_eq!(p.sub_links(), ["Cancel"], "{name}");
        assert_eq!(p.button(), "Undo", "{name}");
        assert_eq!(row(&p, "Goes out"), out, "{name}");
        assert_eq!(row(&p, "Comes back"), back, "{name}");
        if name != "changed" {
            assert_eq!(p.says("Changed since"), None, "{name}");
            assert_eq!(p.says("Not undone"), None, "{name}");
        }
        assert!(p.asked().is_empty(), "{name}: nothing before the press");
    }
}

/// goback.js 2: files that were changed since that install, and what an undo leaves as it is, are named.
#[test]
fn the_question_names_what_changed_since() {
    let mut p = about("changed");
    p.press(UNDO);
    assert_eq!(
        row(&p, "Changed since"),
        "autoexec.cfg, video.txt. What they hold now goes to the backup."
    );
    assert_eq!(
        row(&p, "Not undone"),
        "Project Sol's maps stay as they are now. To get the old ones back, pick them and press Install. | \
         Deadlock was updated since, so the game's own gameinfo.gi stays."
    );
}

// ---- 3. the way out of a question

/// goback.js 3: Cancel, Escape and the title lead back to the versions panel, and nothing was done.
#[test]
fn a_question_can_be_left() {
    for link in [UNDO, OUT, TIDY] {
        for how in ["Cancel", "Escape", "title"] {
            let mut p = about("own");
            p.press(link);
            assert_eq!(p.state(), State::Ask, "{link}");
            match how {
                "Cancel" => p.press("Cancel"),
                "Escape" => p.escape(),
                _ => p.press_title(),
            };
            assert_eq!(p.state(), State::Ready, "{link} {how}");
            assert_eq!(p.open_panel(), Some(Panel::About), "{link} {how}");
            assert_eq!(p.button(), "Install", "{link} {how}");
            assert!(deeds(&mut p).is_empty(), "{link} {how}: nothing was done");
        }
    }
}

// ---- 4. undo to the end

/// goback.js 4: while the undo runs, Escape and the title do nothing.
#[test]
fn an_undo_can_not_be_left_while_it_runs() {
    let mut p = about("normal");
    p.press(UNDO).go();
    assert_eq!(deeds(&mut p), [Ask::WaitForGame], "first: is the game closed?");
    p.hear(Hear::Game(false));
    assert_eq!(deeds(&mut p), [Ask::Undo]);
    for how in ["", "Escape", "title"] {
        match how {
            "" => &mut p,
            "Escape" => p.escape(),
            _ => p.press_title(),
        };
        assert_eq!(p.state(), State::Installing, "{how}");
        assert_eq!(p.open_panel(), None, "{how}");
        assert_eq!(p.sub(), "Keep Deadlock closed.", "{how}");
    }
    assert!(deeds(&mut p).is_empty());
}

/// goback.js 4: undone. "Change something" shows the setup as it is in the game now.
#[test]
fn undone() {
    let mut p = about("normal");
    p.press(UNDO);
    assert_eq!(
        agree(&mut p, worked(), Some(game_with("6.4.0"))),
        [Ask::Undo],
        "once"
    );
    assert_eq!(p.state(), State::Went);
    assert_eq!(p.open_panel(), Some(Panel::Went));
    assert_eq!(p.heading(), "Undone");
    assert_eq!(p.sub(), "Your game has pack 6.4.0 again");
    assert_eq!(
        p.panel_links(),
        ["Your old files are in the backup", "Change something"]
    );
    assert_eq!(p.button(), "Close");
    p.press("Change something");
    assert_eq!(p.state(), State::Ready);
    assert_eq!(p.open_panel(), None);
    assert_eq!(p.pack().pack_in_game, "6.4.0", "the game was read again");
    assert_eq!(p.heading(), "Pack 6.5.0-beta.8 is ready");
}

/// goback.js 4: undoing the first install leaves the game without the pack. "Close" closes the app.
#[test]
fn undone_the_first_install() {
    let mut p = about("first");
    p.press(UNDO);
    agree(&mut p, worked(), Some(game_with("")));
    assert_eq!(p.heading(), "Undone");
    assert_eq!(p.sub(), "The game is as it was before the pack");
    p.asked();
    p.go();
    assert_eq!(p.asked(), [Ask::Close]);
}

/// goback.js 4: when nobody noted which pack was there before, the words claim none.
#[test]
fn undone_to_an_unknown_pack() {
    let mut p = about("unknown");
    p.press(UNDO);
    agree(&mut p, worked(), Some(game_with("6.4.0")));
    assert_eq!(p.sub(), "Your game is as it was before");
}

/// goback.js 4: the finished screen offers it, too. Escape leads back to that screen with its figure, and the
/// second time it is done.
#[test]
fn undo_from_the_finished_screen() {
    let mut p = finished();
    let before = p.view();
    assert!(p.panel_links().contains(&"Undo this install".to_string()));
    p.press("Undo this install");
    assert_eq!(p.asked(), [Ask::GoingBack], "first: is it possible?");
    p.hear(Hear::GoingBack(Some(way("normal"))));
    assert_eq!(p.heading(), "Undo the last install?");
    p.escape();
    assert_eq!(p.state(), State::Done);
    assert_eq!(p.open_panel(), Some(Panel::Done));
    assert_eq!(p.heading(), "Ready to play");
    assert_eq!(p.view(), before, "everything as it was");
    p.press("Undo this install")
        .hear(Hear::GoingBack(Some(way("normal"))));
    p.asked();
    assert_eq!(agree(&mut p, worked(), Some(game_with("6.4.0"))), [Ask::Undo]);
    assert_eq!(p.heading(), "Undone");
}

/// goback.js 4: when that install can't be undone, the reason takes the link's place on the finished screen.
#[test]
fn the_finished_screen_says_why_not() {
    let blocked = "pak05_dir.vpk is another file now, so the last install can't be undone.";
    for (answer, why) in [(Some(way("blocked")), blocked), (None, "This can't be undone.")] {
        let mut p = finished();
        p.press("Undo this install").hear(Hear::GoingBack(answer));
        assert_eq!(p.state(), State::Done);
        assert_eq!(p.open_panel(), Some(Panel::Done));
        assert!(p.lines().join(" ").contains(why), "{:?}", p.lines());
        assert_eq!(
            p.panel_links(),
            ["Your old files are in the backup", "Change something"]
        );
    }
}

/// goback.js 8: a failed undo leaves the finished screen's figure alone.
#[test]
fn a_failed_undo_keeps_the_figure() {
    let mut p = finished();
    let before = p.view();
    p.press("Undo this install")
        .hear(Hear::GoingBack(Some(way("normal"))));
    agree(&mut p, failed("Close Deadlock, then try again."), None);
    p.go().hear(Hear::GoingBack(Some(way("normal")))).press("Cancel");
    assert_eq!(p.view(), before);
}

/// goback.js 8: the bar never goes back, whatever share the engine names.
#[test]
fn the_bar_never_goes_back() {
    let mut p = about("normal");
    p.press(OUT).go().hear(Hear::Game(false));
    for (name, share) in [("One", 0.5), ("Two", 0.3)] {
        p.hear(Hear::Step(json!({"name": name, "share": share})))
            .wait(400);
        assert_eq!(p.heading(), name);
        assert_eq!(p.button(), "50%", "{name}");
        assert!((p.filled().expect("a bar") - 0.5).abs() < 1e-9, "{name}");
    }
}

// ---- 5. remove everything

/// goback.js 5: the question says what goes and what stays. Without own mods there is no switch for them.
#[test]
fn the_question_about_a_removal() {
    let mut p = about("normal");
    p.press(OUT);
    assert_eq!(p.heading(), "Remove everything?");
    assert_eq!(p.sub(), "The whole pack leaves the game Cancel");
    assert_eq!(p.button(), "Remove");
    assert_eq!(row(&p, "Goes out"), "18 mods and all settings of the pack");
    assert_eq!(
        row(&p, "Stays"),
        "Your keybinds and your own lines in autoexec.cfg"
    );
    assert_eq!(
        row(&p, "Backup"),
        "A copy of about 56 MB is made first, so you can undo this"
    );
    assert_eq!(p.says("Project Sol"), None);
    assert_eq!(p.says("Your mods"), None);
    assert_eq!(p.keeps_own_mods(), None);
}

/// The pack was taken out of the game of [`way`]'s PC. `check`: Steam should look at the files.
fn removed(name: &str, check: bool) -> Page {
    let mut p = about(name);
    p.press(OUT);
    let mut reply = worked();
    reply["check"] = json!(check);
    assert_eq!(
        agree(&mut p, reply, Some(game_with(""))),
        [Ask::Remove(true)],
        "Steam is not started by itself"
    );
    assert_eq!(p.state(), State::Went);
    assert_eq!(p.heading(), "The pack is out");
    p
}

const AFTER_REMOVAL: [&str; 3] = [
    "Let Steam check the game files too",
    "Your old files are in the backup",
    "Undo",
];

/// goback.js 5: the pack is out. Steam's check is offered, not started.
#[test]
fn the_pack_is_out() {
    let p = removed("normal", false);
    assert_eq!(p.sub(), "The game is as Valve ships it");
    assert_eq!(
        row(&p, "Optional"),
        "Steam puts changed game files back. It may take a few minutes."
    );
    assert_eq!(p.panel_links(), AFTER_REMOVAL);
    assert_eq!(p.button(), "Close");
}

/// goback.js 5: Steam's check starts by its own press, once, and the link says what happens now.
#[test]
fn steam_checks_when_told_to() {
    let mut p = removed("normal", false);
    p.press(AFTER_REMOVAL[0]);
    assert_eq!(p.asked(), [Ask::SteamCheck]);
    p.hear(Hear::Steam(Ok(())));
    assert_eq!(
        row(&p, "Optional"),
        "Steam is checking now. You can close this app. | \
         Steam puts changed game files back. It may take a few minutes."
    );
    assert_eq!(p.panel_links(), AFTER_REMOVAL[1..], "only once");
}

/// goback.js 5: when Steam could not be started, the reason stands there.
#[test]
fn steam_could_not_be_started() {
    let mut p = removed("normal", false);
    p.press(AFTER_REMOVAL[0])
        .hear(Hear::Steam(Err("Steam could not be started.")));
    assert!(row(&p, "Optional").starts_with("Steam could not be started."));
}

/// goback.js 5: a removal can be undone from its finished screen. Escape leads back there, with what Steam
/// does still said.
#[test]
fn a_removal_can_be_undone() {
    let mut p = removed("normal", false);
    p.press(AFTER_REMOVAL[0]).hear(Hear::Steam(Ok(())));
    p.press("Undo").hear(Hear::GoingBack(Some(way("removed"))));
    assert_eq!(p.heading(), "Undo the removal?");
    assert_eq!(p.says("Goes out"), None);
    assert_eq!(row(&p, "Comes back"), "Pack 6.5.0-beta.8, with your picks");
    p.escape();
    assert_eq!(p.state(), State::Went);
    assert_eq!(p.open_panel(), Some(Panel::Went));
    assert_eq!(p.heading(), "The pack is out");
    assert!(row(&p, "Optional").starts_with("Steam is checking now."));
    p.press("Undo").hear(Hear::GoingBack(Some(way("removed"))));
    p.asked();
    assert_eq!(
        agree(&mut p, worked(), Some(game_with("6.5.0-beta.8"))),
        [Ask::Undo]
    );
    assert_eq!(p.heading(), "Undone");
    assert_eq!(p.sub(), "The pack is back in your game");
}

/// goback.js 5: with own mods in the game the question has a switch for them, on at first, and a line that
/// says what happens to them.
#[test]
fn own_mods_stay_unless_switched_off() {
    let mut p = about("own");
    p.press(OUT);
    assert_eq!(p.keeps_own_mods(), Some(true));
    assert_eq!(row(&p, "Your mods"), "They stay and keep loading");
    p.switch_own_mods();
    assert_eq!(p.keeps_own_mods(), Some(false));
    assert_eq!(row(&p, "Your mods"), "They go to the backup too");
    p.switch_own_mods();
    assert_eq!(p.keeps_own_mods(), Some(true));
    assert_eq!(agree(&mut p, worked(), Some(game_with(""))), [Ask::Remove(true)]);
    assert_eq!(p.sub(), "Only your own mods load now");
    assert_eq!(
        row(&p, "Optional"),
        "Steam puts changed game files back. It may take a few minutes. Your own mods stop loading then."
    );
}

/// goback.js 5: switched off, the own mods go, too, and nothing is said about them afterwards.
#[test]
fn own_mods_go_when_switched_off() {
    let mut p = about("solback");
    p.press(OUT).switch_own_mods();
    assert_eq!(agree(&mut p, worked(), Some(game_with(""))), [Ask::Remove(false)]);
    assert_eq!(p.sub(), "The game is as Valve ships it");
    assert!(!row(&p, "Optional").contains("stop loading"));
}

/// goback.js 5: Project Sol's maps are not copied. The question says whether they can come back without a
/// download.
#[test]
fn the_question_names_the_maps_of_project_sol() {
    for (name, says) in [
        (
            "solback",
            "Its maps, 2.1 GB, are not copied. The saved download can bring them back.",
        ),
        (
            "sol",
            "Its maps, 2.1 GB, are not copied. Getting them back means a new download.",
        ),
    ] {
        let mut p = about(name);
        p.press(OUT);
        assert_eq!(row(&p, "Project Sol"), says, "{name}");
    }
}

/// goback.js 5: the gameinfo.gi that was put in may be from an older version of the game. Then Steam's check
/// is recommended, and still not started by itself.
#[test]
fn steam_is_recommended_when_gameinfo_may_be_old() {
    let says = "gameinfo.gi may be from an older version of the game. Steam then puts the right one in. It \
                may take a few minutes.";
    for (name, sub, more) in [
        ("normal", "One step left: let Steam check the files", ""),
        (
            "own",
            "Only your own mods load now",
            " Your own mods stop loading then.",
        ),
    ] {
        let p = removed(name, true);
        assert_eq!(p.sub(), sub, "{name}");
        assert_eq!(p.says("Optional"), None, "{name}");
        assert_eq!(row(&p, "Recommended"), format!("{says}{more}"), "{name}");
        assert_eq!(
            p.panel_links(),
            [
                "Let Steam check the game files",
                "Your old files are in the backup",
                "Undo"
            ],
            "{name}"
        );
    }
}

/// goback.js 5: what the engine has to say about a removal that worked stands there word for word.
#[test]
fn notes_of_a_removal_stay_plain_text() {
    let mut p = about("normal");
    p.press(OUT);
    let mut reply = worked();
    reply["notes"] = json!(["One <file> was already gone."]);
    agree(&mut p, reply, Some(game_with("")));
    assert_eq!(p.state(), State::Went);
    let lines = p.lines().join(" ");
    assert!(lines.contains("One <file> was already gone."), "{lines}");
}

// ---- 6. old backups

/// goback.js 6: the question names every backup that goes, and what stays.
#[test]
fn the_question_about_old_backups() {
    let mut p = about("normal");
    p.press(TIDY);
    assert_eq!(p.heading(), "Delete 6 old backups?");
    assert_eq!(p.sub(), "Frees 336 MB Cancel");
    assert_eq!(p.button(), "Delete");
    let goes = row(&p, "Goes");
    let mut at = 0;
    for day in [
        "11 Dec, 21:15",
        "13 Dec, 10:02",
        "14 Dec, 18:40",
        "17 Dec, 23:05",
        "18 Dec, 08:00",
        "20 Dec, 00:07",
    ] {
        at += goes[at..]
            .find(day)
            .unwrap_or_else(|| panic!("{day} in its place in {goes}"));
    }
    assert_eq!(row(&p, "Stays"), "The first backup and the newest ones, 6 in all");
    assert_eq!(
        row(&p, "Folder"),
        "A:\\People\\Ann\\Documents\\DeadlockPack backup | Nothing else in there is touched"
    );
    assert!(p.asked().is_empty(), "nothing yet");
}

/// goback.js 6: more than eight are counted instead of named, and one is not "backups".
#[test]
fn many_old_backups_and_one() {
    let mut p = about("many");
    p.press(TIDY);
    assert_eq!(p.heading(), "Delete 40 old backups?");
    assert_eq!(row(&p, "Goes"), "40 backups from 1 Nov to 20 Dec");
    let mut p = about("one");
    p.press(TIDY);
    assert_eq!(p.heading(), "Delete 1 old backup?");
    assert_eq!(row(&p, "Goes"), "11 Dec, 21:15");
}

/// goback.js 6: while it deletes there is no way out. Afterwards the panel says what was freed, once.
#[test]
fn old_backups_are_deleted() {
    let mut p = about("normal");
    p.press(TIDY).go();
    assert_eq!(p.asked(), [Ask::Clean(OLD.map(String::from).to_vec())]);
    assert_eq!(p.button(), "Deleting");
    p.escape();
    assert_eq!(p.state(), State::Ask);
    assert_eq!(p.open_panel(), Some(Panel::Ask));
    p.hear(Hear::Cleaned(
        json!({"removed": 6, "freed": 336_000_000, "left": 0, "why": ""}),
    ));
    assert_eq!(p.state(), State::Ready);
    assert_eq!(p.open_panel(), Some(Panel::About));
    assert_eq!(p.asked(), [Ask::GoingBack], "what is there now?");
    p.hear(Hear::GoingBack(Some(way("tidy"))));
    assert_eq!(row(&p, "Backups"), "6 backups, 304 MB. 336 MB freed");
    assert_eq!(ways(&p), [FOLDER, UNDO, OUT]);
    p.press_title()
        .press_title()
        .hear(Hear::GoingBack(Some(way("tidy"))));
    assert_eq!(row(&p, "Backups"), "6 backups, 304 MB", "said once");
    p.asked();
    assert_eq!(p.button(), "Install");
    p.go();
    assert_eq!(deeds(&mut p), [Ask::WaitForGame], "Install works again");
}

/// goback.js 6: when nothing could be deleted, the panel says why.
#[test]
fn old_backups_could_not_be_deleted() {
    let mut p = about("one");
    p.press(TIDY).go().hear(Hear::Cleaned(
        json!({"removed": 0, "freed": 0, "left": 1, "why": "The folder is open somewhere."}),
    ));
    p.hear(Hear::GoingBack(Some(way("one"))));
    assert_eq!(p.state(), State::Ready);
    assert_eq!(p.open_panel(), Some(Panel::About));
    assert_eq!(
        row(&p, "Backups"),
        "7 backups, 392 MB. nothing freed. The folder is open somewhere."
    );
}

/// After parity, 10: the same as a sentence of its own, with a capital letter. Takes the place of
/// `old_backups_could_not_be_deleted`.
#[test]
#[ignore = "after parity: Nothing freed with a capital letter"]
fn after_parity_old_backups_could_not_be_deleted_is_a_sentence() {
    let mut p = about("one");
    p.press(TIDY).go().hear(Hear::Cleaned(
        json!({"removed": 0, "freed": 0, "left": 1, "why": "The folder is open somewhere."}),
    ));
    p.hear(Hear::GoingBack(Some(way("one"))));
    assert_eq!(
        row(&p, "Backups"),
        "7 backups, 392 MB. Nothing freed. The folder is open somewhere."
    );
}

/// After parity, 11: undoing an install that only changed picks brings no pack back, the game had it all along. The
/// page said "Your game has pack 6.5.0-beta.8 again".
#[test]
#[ignore = "after parity: an undo within one pack"]
fn after_parity_undone_within_the_same_pack() {
    let mut p = about("same");
    p.press(UNDO);
    agree(&mut p, worked(), Some(game_with("6.5.0-beta.8")));
    assert_eq!(p.heading(), "Undone");
    assert_eq!(p.sub(), "Your game is as it was before");
}

// ---- 7. what goes wrong, and what comes in between

/// goback.js 7: a failure changed nothing. "Try again" asks the question again and never installs.
#[test]
fn try_again_asks_again() {
    for (link, title, deed) in [
        (UNDO, "Undo the last install?", Ask::Undo),
        (OUT, "Remove everything?", Ask::Remove(true)),
    ] {
        let mut p = about("normal");
        p.press(link);
        let first = agree(&mut p, failed("Close Deadlock, then try again."), None);
        assert_eq!(first, std::slice::from_ref(&deed));
        assert_eq!(p.state(), State::Nope, "{link}");
        assert_eq!(p.heading(), "Nothing was changed", "{link}");
        assert_eq!(p.sub(), "Close Deadlock, then try again. Open log", "{link}");
        assert_eq!(p.button(), "Try again", "{link}");
        p.asked();
        p.press("Open log");
        assert_eq!(p.asked(), [Ask::Open("log")], "{link}");
        p.go();
        assert_eq!(p.asked(), [Ask::GoingBack], "{link}: is it still possible?");
        p.hear(Hear::GoingBack(Some(way("normal"))));
        assert_eq!(p.state(), State::Ask, "{link}");
        assert_eq!(p.heading(), title, "{link}");
        assert!(p.asked().is_empty(), "{link}: nothing before the press");
        assert_eq!(
            agree(&mut p, worked(), Some(game_with(""))),
            [deed],
            "{link}: no install"
        );
        assert_eq!(p.state(), State::Went, "{link}");
    }
}

/// goback.js 8: an undo that ended in a fault offers the details, as a failed install does.
#[test]
fn a_fault_offers_the_details() {
    let mut p = about("normal");
    p.press(UNDO);
    let reply = json!({"ok": false, "title": "Nothing was changed", "why": "no", "fault": true});
    agree(&mut p, reply, None);
    assert_eq!(p.state(), State::Nope);
    assert_eq!(p.sub_links(), ["Open log", "Copy details"]);
}

/// goback.js 7: when there is nothing to undo any more, "Try again" leads back to the versions panel.
#[test]
fn nothing_to_undo_any_more() {
    let mut p = about("normal");
    p.press(UNDO);
    agree(&mut p, failed("x"), None);
    p.go().hear(Hear::GoingBack(Some(way("noundo"))));
    assert_eq!(p.state(), State::Ready);
    assert_eq!(p.open_panel(), Some(Panel::About));
}

/// goback.js 7: Cancel looks at the files again. When the player asks again at once and undoes the install,
/// that look can answer after the undo, with the files from before it: then it must not be taken.
#[test]
fn a_look_from_before_the_undo_is_not_taken() {
    let mut p = start("normal");
    p.press_title().hear_look(1, Some(way("normal")));
    p.press(UNDO).press("Cancel");
    p.asked();
    p.press(UNDO);
    assert_eq!(p.state(), State::Ask, "the first answer still counts");
    agree(&mut p, worked(), Some(game_with("6.4.0")));
    assert_eq!(p.state(), State::Went);
    p.hear_look(2, Some(way("normal")));
    p.press("Change something");
    p.asked();
    p.press_title();
    assert_eq!(p.asked(), [Ask::GoingBack]);
    assert!(ways(&p).is_empty(), "nothing is known yet: {:?}", ways(&p));
    p.hear_look(3, Some(way("first"))).press(UNDO);
    assert_eq!(row(&p, "Comes back"), "The game without the pack");
}

/// goback.js 7: two presses in a hurry are one.
#[test]
fn two_presses_are_one() {
    let mut p = about("normal");
    p.press(UNDO).go().go().hear(Hear::Game(false));
    assert_eq!(deeds(&mut p), [Ask::WaitForGame, Ask::Undo]);
    let mut p = about("normal");
    p.press(TIDY).go().go();
    assert_eq!(deeds(&mut p).len(), 1);
}

/// goback.js 7: a new pack that arrives during the question leaves it as it is, with the switch.
#[test]
fn a_new_pack_leaves_the_question_alone() {
    let mut p = about("own");
    p.press(OUT).switch_own_mods();
    p.arrives(newer(setup(Who::Yours), "6.5.0-beta.9", 0..1), "12:00");
    assert_eq!(p.state(), State::Ask);
    assert_eq!(p.heading(), "Remove everything?");
    assert_eq!(p.keeps_own_mods(), Some(false));
    assert_eq!(row(&p, "Your mods"), "They go to the backup too");
}

/// goback.js 7: there are no tabs during a question.
#[test]
fn no_tabs_during_a_question() {
    let mut p = about("own");
    assert!(p.tabs_shown());
    p.press(OUT);
    assert!(!p.tabs_shown());
}
