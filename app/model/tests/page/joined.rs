//! From joined.js (app 1.3.0): where the parts of 1.3.0 meet. An undo and a removal wait for Deadlock as an
//! install does, a failed undo has the same help as a failed install, a half install is undone where it
//! failed, and the total FPS, the last picks, a shared setup, the switches and the versions panel stand
//! beside each other. Left to the window's own tests: that every text fits and covers nothing (1 to 4, 7),
//! that the button stays (1, 4), its colour (1), and the way with the keys (1, 3).

use crate::page::{Ask, Hear, Page};
use crate::pc::{Who, setup, with};
use crate::share::code;
use dlpack_model::{Action, Panel, State, View};
use serde_json::{Value, json};

// ---- what the engine says

fn worked() -> Value {
    json!({"ok": true, "title": "", "why": "", "notes": []})
}

/// A reply of something that did not work: `more` adds "fault", "mixed", "nolog", "undo", "running" or a
/// title.
fn failed(why: &str, more: Value) -> Value {
    let mut reply = json!({"ok": false, "title": "Nothing was changed", "why": why, "notes": []});
    for (key, value) in more.as_object().expect("fields") {
        reply[key] = value.clone();
    }
    reply
}

fn game_was_started() -> Value {
    failed(
        "Close the game, then try again.",
        json!({"title": "Deadlock is running", "running": true}),
    )
}

const NOT_ALL: &str = "Not all files were put back";
const HALF: &str =
    "Some of your game's files are changed now. Close Deadlock and Steam, then undo this install.";
const MIXED: &str = "Some of your game's files are changed now. Close Deadlock and Steam, open the backup \
    folder 2026-12-24_10-00-00 and follow HOW TO RESTORE.txt.";

/// An install that stopped halfway and can be undone.
fn halfway() -> Value {
    failed(
        HALF,
        json!({"title": NOT_ALL, "mixed": true, "undo": true, "fault": true}),
    )
}

const BLOCKED: &str = "pak05_dir.vpk is another file now, so the last install can't be undone.";

const FOLDER: &str = "A:\\People\\Ann\\Documents\\DeadlockPack backup";

/// What can be undone, removed and cleaned up on this PC.
fn ways() -> Value {
    json!({
        "undo": {"what": "install", "when": "2026-12-24_03-12-05", "pack": "6.5.0-beta.8", "to": "6.4.0",
            "first": false, "changed": [], "stays": [], "blocked": ""},
        "remove": {"mods": 18, "own": 0, "sol": 0, "solBack": false, "size": 56_000_000},
        "backups": {"count": 12, "bytes": 640_000_000, "dir": FOLDER,
            "old": {"count": 6, "bytes": 336_000_000,
                "first": "2026-12-11_21-15-40", "last": "2026-12-20_00-07-30",
                "names": ["2026-12-11_21-15-40", "2026-12-13_10-02-11", "2026-12-14_18-40-00",
                    "2026-12-17_23-05-59", "2026-12-18_08-00-01", "2026-12-20_00-07-30"]}},
    })
}

/// The same with three own mods in the game.
fn ways_with_own_mods() -> Value {
    let mut ways = ways();
    ways["remove"]["own"] = json!(3);
    ways
}

fn blocked_ways() -> Value {
    let mut ways = ways();
    ways["undo"]["blocked"] = json!(BLOCKED);
    ways
}

/// Nothing of the pack is in the game, and there is no backup.
fn no_ways() -> Value {
    json!({"undo": null, "remove": null,
        "backups": {"count": 0, "bytes": 0, "dir": FOLDER, "old": null}})
}

// ---- the two ways back

#[derive(Debug, Clone, Copy, PartialEq)]
enum Back {
    Undo,
    Removal,
}

const BOTH: [Back; 2] = [Back::Undo, Back::Removal];

impl Back {
    /// The link in the versions panel.
    fn link(self) -> &'static str {
        match self {
            Back::Undo => "Undo the last install",
            Back::Removal => "Remove everything",
        }
    }

    fn waits(self) -> &'static str {
        match self {
            Back::Undo => "The undo then starts by itself. Cancel",
            Back::Removal => "The removal then starts by itself. Cancel",
        }
    }

    fn done(self) -> &'static str {
        match self {
            Back::Undo => "Undone",
            Back::Removal => "The pack is out",
        }
    }

    /// How the engine is asked for it, own mods kept.
    fn ask(self) -> Ask {
        match self {
            Back::Undo => Ask::Undo,
            Back::Removal => Ask::Remove(true),
        }
    }

    /// The setup that is read afterwards.
    fn after(self) -> Value {
        match self {
            Back::Undo => with(setup(Who::Yours), json!({"packInGame": "6.4.0"})),
            Back::Removal => setup(Who::First),
        }
    }
}

/// How often the engine was asked to undo or to remove something.
fn starts(asked: &[Ask]) -> Vec<Ask> {
    let is = |a: &&Ask| matches!(a, Ask::Undo | Ask::Remove(_));
    asked.iter().filter(is).cloned().collect()
}

/// The versions panel with the answer of what is possible.
fn versions(p: &mut Page, ways: Value) {
    p.press_title();
    assert_eq!(p.open_panel(), Some(Panel::About));
    p.hear(Hear::GoingBack(Some(ways)));
}

/// The question, from the versions panel.
fn question(p: &mut Page, back: Back, ways: Value) {
    versions(p, ways);
    p.press(back.link());
    assert_eq!(p.state(), State::Ask, "{back:?}");
}

/// The whole look while the game has to be closed first. `sub`: what starts then, and the way out.
fn assert_waits(p: &Page, sub: &str, t: &str) {
    assert_eq!(p.heading(), "Close Deadlock first", "{t}");
    assert_eq!(p.sub(), sub, "{t}");
    assert_eq!(p.button(), "Waiting", "{t}");
    assert!(p.waiting(), "{t}: grey and empty");
    assert_eq!(p.state(), State::Installing, "{t}");
    assert_eq!(p.open_panel(), None, "{t}");
}

// ---- 1. an undo and a removal wait for the game

/// joined.js 1: nothing is touched while the game runs. Cancel leads back into the panel where it was asked,
/// with everything as it was, and closing the game then starts nothing.
#[test]
fn cancelled_while_waiting_nothing_starts() {
    for back in BOTH {
        let t = format!("{back:?}");
        let mut p = Page::open(Who::Yours);
        versions(&mut p, ways_with_own_mods());
        let before = p.view();
        p.asked();
        p.press(back.link()).go().hear(Hear::Game(true));
        assert_waits(&p, back.waits(), &t);
        assert_eq!(starts(&p.asked()), [], "{t}: nothing is touched");
        p.press("Cancel");
        assert_eq!(p.state(), State::Ready, "{t}");
        assert_eq!(p.open_panel(), Some(Panel::About), "{t}");
        assert_eq!(p.view(), before, "{t}: back in the panel");
        p.hear(Hear::Game(false)).wait(700);
        assert_eq!(starts(&p.asked()), [], "{t}: called off is called off");
        assert_eq!(p.view(), before, "{t}");
    }
}

/// joined.js 1: Escape does not call the wait off, as with an install. Once the game is closed it starts by
/// itself, and only once.
#[test]
fn starts_by_itself_when_the_game_is_closed() {
    for back in BOTH {
        let t = format!("{back:?}");
        let mut p = Page::open(Who::Yours);
        question(&mut p, back, ways_with_own_mods());
        p.go().hear(Hear::Game(true)).escape();
        assert_waits(&p, back.waits(), &t);
        p.press("Cancel").press(back.link()).go().hear(Hear::Game(true));
        assert_waits(&p, back.waits(), &t);
        p.asked();
        p.hear(Hear::Game(false));
        assert_eq!(starts(&p.asked()), [back.ask()], "{t}: once");
        assert!(!p.waiting(), "{t}: the button is as usual");
        p.hear(Hear::WentBack(worked(), Some(back.after())));
        assert_eq!(p.state(), State::Went, "{t}");
        assert_eq!(p.heading(), back.done());
        assert!(!p.waiting(), "{t}");
        assert_eq!(starts(&p.asked()), [], "{t}: once");
    }
}

/// joined.js 1: the game was started between the question and the first change. The reply says so, this waits
/// again and then tries again.
#[test]
fn started_meanwhile_it_waits_and_tries_again() {
    for back in BOTH {
        let mut p = Page::open(Who::Yours);
        question(&mut p, back, ways());
        p.asked();
        p.go().hear(Hear::Game(false));
        assert_eq!(starts(&p.asked()), [back.ask()]);
        p.hear(Hear::WentBack(game_was_started(), None));
        assert_waits(&p, back.waits(), &format!("{back:?}"));
        assert_eq!(starts(&p.asked()), []);
        p.hear(Hear::Game(false));
        assert_eq!(starts(&p.asked()), [back.ask()], "it asks again");
        p.hear(Hear::WentBack(worked(), Some(back.after())));
        assert_eq!(p.heading(), back.done());
    }
}

/// joined.js 1: the same, but called off then. The panel has everything again, and it works the next time.
#[test]
fn started_meanwhile_and_called_off() {
    for back in BOTH {
        let mut p = Page::open(Who::Yours);
        versions(&mut p, ways_with_own_mods());
        let (lines, links) = (p.lines(), p.panel_links());
        p.press(back.link()).go().hear(Hear::Game(false));
        p.hear(Hear::WentBack(game_was_started(), None)).press("Cancel");
        assert_eq!((p.lines(), p.panel_links()), (lines, links), "{back:?}");
        p.press(back.link()).go().hear(Hear::Game(false));
        p.hear(Hear::WentBack(worked(), Some(back.after())));
        assert_eq!(p.heading(), back.done());
    }
}

/// joined.js 1: what was picked about the own mods still holds after the wait.
#[test]
fn the_choice_about_own_mods_holds_over_the_wait() {
    let mut p = Page::open(Who::Yours);
    question(&mut p, Back::Removal, ways_with_own_mods());
    p.switch_own_mods().asked();
    p.go().hear(Hear::Game(true)).hear(Hear::Game(false));
    assert_eq!(starts(&p.asked()), [Ask::Remove(false)]);
}

/// joined.js 1: a clean-up touches nothing of the game, so it starts at once and asks nobody whether Deadlock
/// runs.
#[test]
fn a_clean_up_does_not_wait() {
    let mut p = Page::open(Who::Yours);
    versions(&mut p, ways());
    p.press("Clean up").asked();
    p.go();
    let asked = p.asked();
    let names = asked.iter().find_map(|a| match a {
        Ask::Clean(names) => Some(names.len()),
        _ => None,
    });
    assert_eq!(names, Some(6));
    assert!(!asked.contains(&Ask::WaitForGame));
    p.hear(Hear::Cleaned(
        json!({"removed": 6, "freed": 336_000_000, "left": 0, "why": ""}),
    ));
    assert_eq!(p.state(), State::Ready);
}

/// joined.js 1: asked from the finished screen, Cancel in the wait leads back to that screen with all that
/// was on it.
#[test]
fn cancel_leads_back_to_the_finished_screen() {
    let mut p = Page::open(Who::Yours);
    p.install(setup(Who::Yours), worked());
    let (lines, links) = (p.lines(), p.panel_links());
    let undo = |p: &mut Page| {
        p.press("Undo this install")
            .hear(Hear::GoingBack(Some(ways())))
            .go();
    };
    undo(&mut p);
    p.hear(Hear::Game(true));
    assert_waits(&p, Back::Undo.waits(), "from the finished screen");
    p.press("Cancel");
    assert_eq!((p.state(), p.open_panel()), (State::Done, Some(Panel::Done)));
    assert_eq!(p.heading(), "Ready to play");
    assert_eq!((p.lines(), p.panel_links()), (lines, links));
    undo(&mut p);
    p.hear(Hear::Game(false));
    p.hear(Hear::WentBack(worked(), Some(Back::Undo.after())));
    assert_eq!(p.heading(), "Undone");
}

// ---- 2. a failed undo has the same help as a failed install

/// An undo from its question on that fails with this reply.
fn undo_fails(p: &mut Page, reply: &Value) {
    p.go()
        .hear(Hear::Game(false))
        .hear(Hear::WentBack(reply.clone(), None));
    assert_eq!(p.state(), State::Nope);
}

/// The words of a failure, exactly the links that help with this one, and "Try again".
fn assert_failed(p: &Page, title: &str, why: &str, links: &[&str]) {
    assert_eq!(p.heading(), title, "{why}");
    assert!(p.sub().starts_with(why), "{}", p.sub());
    assert_eq!(p.sub_links(), links, "{why}");
    assert_eq!(p.button(), "Try again", "{why}");
}

/// joined.js 2: each failure of an undo brings its own help and nothing that is left over from the one
/// before. "Try again" asks the question again, and in the end it works.
#[test]
fn each_failed_undo_has_its_own_help() {
    let nothing = "Nothing was changed";
    let mut p = Page::open(Who::Yours);
    question(&mut p, Back::Undo, ways());
    let full = "Drive C: is full. Make some room on it, then try again.";
    let list: [(&str, &str, Value, &[&str]); 5] = [
        (
            nothing,
            full,
            json!({"fault": true}),
            &["Open log", "Copy details"],
        ),
        (
            nothing,
            "The backup is not complete.",
            json!({"nolog": true}),
            &[],
        ),
        (
            NOT_ALL,
            MIXED,
            json!({"title": NOT_ALL, "mixed": true, "fault": true}),
            &["Open backup", "Copy details"],
        ),
        (nothing, "Something else.", json!({}), &["Open log"]),
        (
            nothing,
            "No log.",
            json!({"nolog": true, "fault": true}),
            &["Copy details"],
        ),
    ];
    for (title, why, more, links) in list {
        undo_fails(&mut p, &failed(why, more));
        assert_failed(&p, title, why, links);
        p.go().hear(Hear::GoingBack(Some(ways())));
        assert_eq!(
            (p.state(), p.open_panel()),
            (State::Ask, Some(Panel::Ask)),
            "asked again"
        );
    }
    p.go().hear(Hear::Game(false));
    p.hear(Hear::WentBack(worked(), Some(Back::Undo.after())));
    assert_eq!(p.heading(), "Undone");
}

/// joined.js 2: the links of a failed undo do what they say, and "Copy details" answers in its own place for
/// a while.
#[test]
fn the_help_of_a_failed_undo_works() {
    let mut p = Page::open(Who::Yours);
    question(&mut p, Back::Undo, ways());
    let why = "Drive C: is full. Make some room on it, then try again.";
    undo_fails(&mut p, &failed(why, json!({"fault": true})));
    p.asked();
    p.press("Open log");
    assert_eq!(p.asked(), [Ask::Open("log")]);
    p.press("Copy details");
    assert_eq!(p.asked(), [Ask::Details(format!("Nothing was changed. {why}"))]);
    p.hear(Hear::Copied(true));
    assert_eq!(p.sub_links(), ["Open log", "Copied"]);
    p.wait(2100);
    assert_eq!(p.sub_links(), ["Open log", "Copy details"]);

    p.go().hear(Hear::GoingBack(Some(ways())));
    undo_fails(
        &mut p,
        &failed(MIXED, json!({"title": NOT_ALL, "mixed": true, "fault": true})),
    );
    p.asked();
    p.press("Open backup");
    assert_eq!(p.asked(), [Ask::Open("backup")]);
}

/// joined.js 2: an install fails with every help there is, then an undo with next to nothing, then an install
/// with none at all: each has only its own. The title leads out of a failed undo.
#[test]
fn from_one_kind_of_failure_to_the_other() {
    let mut p = Page::open(Who::Yours);
    let install = |p: &mut Page, reply: Value| {
        p.go().hear(Hear::Game(false)).hear(Hear::Installed(reply, None));
        assert_eq!(p.state(), State::Failed);
    };
    let all = json!({"title": NOT_ALL, "mixed": true, "fault": true});
    install(&mut p, failed(MIXED, all));
    assert_failed(&p, NOT_ALL, MIXED, &["Open backup", "Copy details"]);
    question(&mut p, Back::Undo, ways());
    undo_fails(&mut p, &failed("Short.", json!({})));
    assert_failed(&p, "Nothing was changed", "Short.", &["Open log"]);
    p.press_title();
    assert_eq!((p.state(), p.open_panel()), (State::Ready, Some(Panel::About)));
    install(&mut p, failed("Short.", json!({"nolog": true})));
    assert_failed(&p, "Nothing was changed", "Short.", &[]);
}

// ---- 3. a half install is undone where it failed

/// An install that stops halfway.
fn half_installed() -> Page {
    let mut p = Page::open(Who::Yours);
    p.go()
        .hear(Hear::Game(false))
        .hear(Hear::Installed(halfway(), None));
    assert_half(&p, "it failed");
    p
}

fn assert_half(p: &Page, t: &str) {
    assert_eq!((p.state(), p.open_panel()), (State::Failed, None), "{t}");
    assert_failed(p, NOT_ALL, HALF, &["Undo this install", "Copy details"]);
}

/// The backup of that half install is what can be undone now: with the same pack before and after.
fn half_ways() -> Value {
    let mut ways = ways();
    ways["undo"]["when"] = json!("2026-12-24_04-00-00");
    ways["undo"]["to"] = json!("6.5.0-beta.8");
    ways
}

/// Its link leads to the question. What is possible is asked first.
fn half_question(p: &mut Page) {
    p.press("Undo this install")
        .hear(Hear::GoingBack(Some(half_ways())));
    assert_eq!(p.state(), State::Ask);
}

/// joined.js 3: the link only asks, and says which install it is. Cancel, Escape and Cancel in a wait for the
/// game all lead back to the failed screen, word for word.
#[test]
fn every_way_out_leads_back_to_the_half_install() {
    let mut p = half_installed();
    let before: View = p.view();
    p.asked();
    half_question(&mut p);
    assert_eq!(p.heading(), "Undo the last install?");
    assert_eq!(p.sub(), "From 24 Dec, 04:00 Cancel");
    assert_eq!(starts(&p.asked()), [], "only a question");
    p.press("Cancel");
    assert_half(&p, "Cancel");
    assert_eq!(p.view(), before);
    half_question(&mut p);
    p.escape();
    assert_half(&p, "Escape");
    half_question(&mut p);
    p.go().hear(Hear::Game(true));
    assert_waits(&p, Back::Undo.waits(), "half");
    p.press("Cancel");
    assert_half(&p, "after a wait");
}

/// joined.js 3: the undo fails, too, and has its own words. Cancel afterwards still leads to the first ones.
#[test]
fn a_failed_undo_does_not_replace_the_words_of_the_half_install() {
    let mut p = half_installed();
    half_question(&mut p);
    let why = "The backup is damaged.";
    undo_fails(&mut p, &failed(why, json!({"fault": true})));
    assert_failed(&p, "Nothing was changed", why, &["Open log", "Copy details"]);
    p.go().hear(Hear::GoingBack(Some(half_ways()))).press("Cancel");
    assert_half(&p, "the first words again");
}

/// joined.js 3: undone, "Change something" leads to the settings, and Install works again.
#[test]
fn a_half_install_is_undone_and_installed_again() {
    let mut p = half_installed();
    p.asked();
    half_question(&mut p);
    p.go().hear(Hear::Game(false));
    assert_eq!(starts(&p.asked()), [Ask::Undo]);
    p.hear(Hear::WentBack(worked(), Some(setup(Who::Yours))));
    assert_eq!(p.heading(), "Undone");
    p.press("Change something");
    assert_eq!((p.state(), p.open_panel()), (State::Ready, None));
    assert_eq!(p.button(), "Install");
    p.install(setup(Who::Yours), worked());
    assert_eq!(p.state(), State::Done);
}

/// joined.js 3: it can no longer be undone. That is said where it failed, with the backup in the place of the
/// undo.
#[test]
fn a_half_install_that_can_no_longer_be_undone() {
    let mut p = half_installed();
    p.press("Undo this install")
        .hear(Hear::GoingBack(Some(blocked_ways())));
    assert_eq!(p.state(), State::Failed);
    let why = format!("{BLOCKED} Follow HOW TO RESTORE.txt in the backup folder.");
    assert_failed(&p, NOT_ALL, &why, &["Open backup", "Copy details"]);
    p.asked();
    p.press("Open backup");
    assert_eq!(p.asked(), [Ask::Open("backup")]);
}

// ---- 4. one line under the heading, whatever meets there

/// Picks of the last start that were not installed: four changes from what is recommended with the two of
/// `Who::Mine`.
fn last_picks() -> Value {
    json!({"fov": 2.75, "cpu": "4", "mods": {"Kill sounds": false, "No UI blur": false}})
}

fn many_last_picks() -> Value {
    let mods = [
        "Sound update cap",
        "HUD++",
        "Particle Pruning",
        "Flat HP bars",
        "Kill sounds",
        "No UI blur",
        "No camera shake",
    ];
    let mods: Value = mods.iter().map(|m| (m.to_string(), json!(false))).collect();
    json!({"fov": 2.75, "cpu": "4", "farz": "default", "voice": 25, "bind": "off", "textures": 1,
        "hide": "off", "mods": mods})
}

/// Pack 6.6.0 on this PC. `dropped`: why the game loads none of it, "" when it does.
fn pc(who: Who, dropped: &str, last: Value, fields: Value) -> Value {
    let base = json!({"pack": "6.6.0", "packInGame": "6.6.0", "lastPicks": last});
    let mut pc = with(with(setup(who), base), fields);
    if !dropped.is_empty() {
        pc["choices"]["dropped"] = json!(dropped);
    }
    pc
}

/// One scene: a name, the PC, the heading, what the line says before its links, the links, the total in
/// points, and whether that total stands beside the line.
type Scene = (
    &'static str,
    Value,
    &'static str,
    &'static str,
    &'static [&'static str],
    &'static str,
    bool,
);

fn scenes() -> Vec<Scene> {
    let none = Value::Null;
    let new = || json!({"packInGame": "6.5.0", "newer": true});
    let back = "Your last picks are back";
    let (off, gone) = ("The pack is switched off", "The pack's mods are gone");
    vec![
        (
            "last picks",
            pc(Who::Mine, "", last_picks(), json!({})),
            back,
            "",
            &["Drop them", "4 changes"],
            "+49%",
            true,
        ),
        (
            "many last picks",
            pc(Who::Mine, "", many_last_picks(), json!({})),
            back,
            "",
            &["Drop them", "12 changes"],
            "+14%",
            true,
        ),
        (
            "last picks, first install",
            pc(Who::First, "", many_last_picks(), json!({"packInGame": ""})),
            "Ready to install",
            "",
            &["Drop last picks", "11 changes"],
            "+16%",
            true,
        ),
        (
            "a new pack",
            pc(Who::Mine, "", none.clone(), new()),
            "Pack 6.6.0 is ready",
            "",
            &["What's new", "2 changes from recommended"],
            "+49%",
            false,
        ),
        (
            "a new pack and last picks",
            pc(Who::Mine, "", many_last_picks(), new()),
            "Pack 6.6.0 is ready",
            "",
            &["What's new", "Drop last picks", "12 changes"],
            "+14%",
            false,
        ),
        (
            "switched off",
            pc(Who::Mine, "gameinfo", none.clone(), json!({})),
            off,
            "Install puts it back.",
            &["2 changes from recommended"],
            "+49%",
            false,
        ),
        (
            "switched off, last picks",
            pc(Who::Mine, "gameinfo", many_last_picks(), json!({})),
            off,
            "Install puts it back.",
            &["Drop last picks", "12 changes"],
            "+14%",
            false,
        ),
        (
            "mods gone",
            pc(Who::Mine, "mods", many_last_picks(), json!({})),
            gone,
            "Install adds them.",
            &["Drop last picks", "12 changes"],
            "+14%",
            false,
        ),
        (
            "all as recommended",
            pc(Who::Same, "", none, json!({})),
            "Your setup is ready",
            "20 mods, recommended settings",
            &[],
            "+52%",
            true,
        ),
    ]
}

/// joined.js 4: beside two other things the changes are only counted, and beside news or a pack that is
/// switched off the total gives up its place.
#[test]
fn what_stands_under_the_heading() {
    for (t, pc, heading, words, links, total, beside) in scenes() {
        let p = Page::with(pc);
        assert_eq!(p.heading(), heading, "{t}");
        assert!(p.sub().starts_with(words), "{t}: {}", p.sub());
        assert_eq!(p.sub_links(), links, "{t}");
        let wanted = beside.then(|| format!("about {total} FPS"));
        assert_eq!(p.total(), wanted, "{t}");
    }
}

/// joined.js 4: the same figure is the first line of "Full list", also where it has no room above.
#[test]
fn the_total_is_the_first_line_of_the_full_list() {
    for (t, pc, .., total, _) in scenes() {
        let mut p = Page::with(pc);
        p.click_tab(Panel::Full);
        assert_eq!(
            p.says("FPS"),
            Some(format!("About {total} against the plain game")),
            "{t}"
        );
        assert!(p.lines()[0].starts_with("FPS"), "{t}: {}", p.lines()[0]);
    }
}

/// What the engine was asked to keep for the next start, the last time. None: nothing was said about it.
fn kept(p: &mut Page) -> Option<Option<Value>> {
    p.asked().into_iter().rev().find_map(|a| match a {
        Ask::Keep(picks) => Some(picks),
        _ => None,
    })
}

/// joined.js 4: "Drop them" brings the longer words back, and the figure with them. The picks are forgotten.
#[test]
fn drop_them_brings_the_words_back() {
    let mut last = last_picks();
    last["see"] = json!({"far": "on"});
    let mut p = Page::with(pc(Who::Mine, "", last, json!({})));
    assert_eq!(p.sub_links(), ["Drop them", "5 changes"]);
    assert_eq!(p.total().as_deref(), Some("about +41% FPS"));
    p.press("Drop them");
    assert_eq!(p.sub(), "2 changes from recommended");
    assert_eq!(p.total().as_deref(), Some("about +49% FPS"));
    assert_eq!(kept(&mut p), Some(None), "and forgotten");
}

/// joined.js 4: of the four switches for what the pack hides only "Small things far away" has a figure.
#[test]
fn only_far_things_cost_a_known_part() {
    let mut p = Page::open(Who::Mine);
    p.tab(Panel::Graphics).act(Action::Fine);
    let before = p.pack().config_fps(p.s());
    p.flip("see-far");
    assert_eq!(p.pack().config_fps(p.s()), before - 6.0);
    for id in ["see-heroes", "see-effects", "see-glow"] {
        p.flip(id);
        assert_eq!(p.val(id), "on");
        assert_eq!(p.pack().config_fps(p.s()), before - 6.0, "{id} has no figure");
    }
}

/// joined.js 4: the total counts the four switches as the finished screen does: after the install it is the
/// same.
#[test]
fn the_total_is_the_same_after_the_install() {
    let base = pc(Who::Mine, "", Value::Null, json!({}));
    let mut p = Page::with(base.clone());
    p.tab(Panel::Graphics).act(Action::Fine);
    assert_eq!(p.total().as_deref(), Some("about +49% FPS"));
    for id in ["see-far", "see-heroes", "see-effects", "see-glow"] {
        p.flip(id);
        assert_eq!(p.total().as_deref(), Some("about +41% FPS"), "{id}");
    }
    let mut after = base;
    after["choices"] = serde_json::to_value(p.s()).expect("the picks");
    p.install(after, worked()).press("Change something");
    assert_eq!(p.sub(), "6 changes from recommended");
    assert_eq!(
        p.total().as_deref(),
        Some("about +41% FPS"),
        "all four on, after the install"
    );
}

// ---- 5. a shared setup beside the last picks and the switches

fn with_last_picks() -> Page {
    Page::with(pc(Who::Mine, "", last_picks(), json!({})))
}

/// The three picks of the code that are others.
fn has_the_code(p: &Page) -> bool {
    p.val("voice") == "25" && p.val("see-far") == "on" && !p.s().has("HUD++")
}

/// joined.js 5: a pasted setup is only a question at first, and names the switch like any other pick.
#[test]
fn a_shared_setup_is_a_question_first() {
    let mut p = with_last_picks();
    let mine = p.s().clone();
    p.paste(Some(code("last picks")));
    assert_eq!(p.open_panel(), Some(Panel::Paste));
    assert_eq!(
        p.says("Settings").as_deref(),
        Some("Hero voices from 100% to 25%")
    );
    assert_eq!(p.says("On").as_deref(), Some("Small things far away"));
    assert_eq!(p.says("Off").as_deref(), Some("HUD++"));
    assert_eq!(p.s(), &mine, "only a question");
    assert_eq!(p.sub_links(), ["Drop them", "4 changes"]);
}

/// joined.js 5: used, the total follows and the picks are kept for the next start. "Put mine back" brings
/// back the setup with its total, that is kept instead, and the last picks can still be dropped.
#[test]
fn a_shared_setup_is_used_and_taken_back() {
    let mut p = with_last_picks();
    let mine = p.s().clone();
    assert_eq!(p.total().as_deref(), Some("about +49% FPS"));
    p.paste(Some(code("last picks"))).asked();
    p.press("Use this setup");
    assert!(has_the_code(&p));
    assert_eq!(p.total().as_deref(), Some("about +31% FPS"), "the total follows");
    let keeps = kept(&mut p).flatten().expect("kept for the next start");
    assert_eq!(keeps["voice"].as_f64(), Some(25.0));
    assert_eq!(keeps["see"], json!({"far": "on"}));

    p.press("Put mine back");
    assert_eq!(p.s(), &mine);
    assert_eq!(p.total().as_deref(), Some("about +49% FPS"));
    let keeps = kept(&mut p).flatten().expect("kept, too");
    assert_eq!(keeps["mods"], last_picks()["mods"]);
    assert_eq!(keeps.get("voice"), None);
    assert_eq!(p.sub_links(), ["Drop them", "4 changes"]);
}

/// joined.js 5: used, then the last picks dropped: nothing of either stays.
#[test]
fn drop_them_drops_the_shared_setup_too() {
    let mut p = with_last_picks();
    p.paste(Some(code("last picks"))).press("Use this setup");
    p.asked();
    p.press("Drop them");
    assert_eq!(p.val("voice"), "100");
    assert_eq!(p.val("see-far"), "off");
    assert_eq!(p.val("fov"), "1.8");
    let untouched = Page::with(pc(Who::Mine, "", Value::Null, json!({})));
    assert_eq!(p.s(), untouched.s(), "as it is in the game");
    assert_eq!(kept(&mut p), Some(None), "nothing is kept");
}

/// After parity, 2: with its picks gone, the panel no longer says that the shared setup is picked. The page left
/// "Picked. Now press Install" and "Put mine back" there.
#[test]
#[ignore = "after parity: Drop them ends a shared setup"]
fn after_parity_drop_them_ends_the_shared_setup_in_the_panel() {
    let mut p = with_last_picks();
    p.paste(Some(code("last picks"))).press("Use this setup");
    assert!(p.lines().iter().any(|l| l.contains("Picked.")), "{:?}", p.lines());
    p.press("Drop them");
    assert!(
        !p.lines().iter().any(|l| l.contains("Picked.")),
        "{:?}",
        p.lines()
    );
    assert!(!p.panel_links().contains(&"Put mine back".to_string()));
}

/// joined.js 5: Ctrl+V does nothing here: no picks change, and the screen stays.
fn paste_does_nothing(p: &mut Page, t: &str) {
    let (view, picks) = (p.view(), p.s().clone());
    p.paste(Some(code("last picks"))).wait(200);
    assert_eq!(p.view(), view, "Ctrl+V {t}");
    assert_eq!(p.s(), &picks, "the picks {t}");
}

/// joined.js 5: Ctrl+V does nothing on a question, while an install or an undo waits, and during an undo.
#[test]
fn paste_does_nothing_in_the_middle_of_something() {
    let mut p = Page::open(Who::Yours);
    versions(&mut p, ways());
    for link in ["Undo the last install", "Remove everything", "Clean up"] {
        p.press(link);
        assert_eq!(p.state(), State::Ask);
        paste_does_nothing(&mut p, link);
        p.press("Cancel");
    }
    p.press_title().go().hear(Hear::Game(true));
    paste_does_nothing(&mut p, "while an install waits");
    p.press("Install later");
    question(&mut p, Back::Undo, ways());
    p.go().hear(Hear::Game(true));
    paste_does_nothing(&mut p, "while an undo waits");
    p.hear(Hear::Game(false));
    p.hear(Hear::Step(
        json!({"name": "Putting your files back", "share": 0.5}),
    ));
    paste_does_nothing(&mut p, "during an undo");
}

/// joined.js 5: on the last screen Ctrl+V opens the question as always.
#[test]
fn paste_works_again_on_the_last_screen() {
    let mut p = Page::open(Who::Yours);
    question(&mut p, Back::Undo, ways());
    p.go().hear(Hear::Game(false));
    p.hear(Hear::WentBack(worked(), Some(Back::Undo.after())));
    p.paste(Some(code("last picks")));
    assert_eq!((p.state(), p.open_panel()), (State::Ready, Some(Panel::Paste)));
}

// ---- 6. an update that arrives while something waits

/// New mods, then a new app, both while the game has to be closed. `sub`: what waits. Neither changes the
/// look, and the title bar offers nothing that would press the wait away.
fn updates_arrive(p: &mut Page, sub: &str) {
    p.arrives(
        with(setup(Who::Yours), json!({"pack": "6.6.0", "newer": true})),
        "12:00",
    );
    assert_waits(p, sub, "a pack during the wait");
    assert_eq!(p.bar(), "");
    p.hear(Hear::Update(
        json!({"state": "restart", "what": "app", "version": "1.4.0"}),
        "12:01",
    ));
    assert_waits(p, sub, "an app during the wait");
    assert_eq!(p.bar(), "");
    assert!(p.bar_links().is_empty());
}

/// joined.js 6: while an undo waits. Called off, the restart is offered, and the undo still works.
#[test]
fn updates_during_the_wait_of_an_undo() {
    let mut p = Page::open(Who::Yours);
    question(&mut p, Back::Undo, ways());
    p.go().hear(Hear::Game(true));
    updates_arrive(&mut p, Back::Undo.waits());
    p.press("Cancel");
    assert_eq!(p.bar_links(), ["Restart to update the app"]);
    assert_eq!((p.state(), p.open_panel()), (State::Ready, Some(Panel::About)));
    p.press("Undo the last install").go().hear(Hear::Game(false));
    p.hear(Hear::WentBack(worked(), Some(Back::Undo.after())));
    assert_eq!(p.heading(), "Undone");
}

/// joined.js 6: while an install waits. Called off, the restart is offered, and the heading names the new
/// pack.
#[test]
fn updates_during_the_wait_of_an_install() {
    let mut p = Page::open(Who::Yours);
    p.go().hear(Hear::Game(true));
    updates_arrive(&mut p, "The install then starts by itself. Install later");
    p.press("Install later");
    assert_eq!(p.bar_links(), ["Restart to update the app"]);
    assert_eq!(p.heading(), "Pack 6.6.0 is ready");
}

// ---- 7. the versions panel with every row at once

/// The versions panel of a PC where the app is in the Start menu.
fn all_versions(who: Who, ways: Value) -> Page {
    let mut p = Page::open(who);
    p.hear(Hear::StartMenu(Some("in")));
    versions(&mut p, ways);
    p
}

/// joined.js 7: game folder, Start menu, backups and going back stand below each other in this order,
/// whatever is possible on this PC. Escape leads out.
#[test]
fn the_versions_panel_has_every_row() {
    let last = ["Game folder", "Start menu", "Backups", "Go back"];
    for (who, ways, backups) in [
        (Who::Yours, many_ways(), "46 backups, 2.6 GB"),
        (Who::Yours, blocked_ways(), "12 backups, 640 MB"),
        (Who::First, no_ways(), "None yet"),
    ] {
        let mut p = all_versions(who, ways);
        let lines = p.lines();
        let label = |l: &String| last.into_iter().find(|name| l.starts_with(&format!("{name}: ")));
        let rows: Vec<&str> = lines.iter().filter_map(label).collect();
        assert_eq!(rows, last, "{backups}");
        assert!(
            p.says("Backups").is_some_and(|t| t.starts_with(backups)),
            "{backups}"
        );
        p.escape();
        assert_eq!((p.state(), p.open_panel()), (State::Ready, None), "{backups}");
    }
}

/// So many backups that they are counted and not listed.
fn many_ways() -> Value {
    let mut ways = ways();
    ways["backups"]["count"] = json!(46);
    ways["backups"]["bytes"] = json!(2_600_000_000_u64);
    ways["backups"]["old"]["bytes"] = json!(2_240_000_000_u64);
    ways
}

/// joined.js 7: what the two last rows offer. An undo that is blocked says why in its place, and with nothing
/// of the pack in the game there is nothing to press.
#[test]
fn what_the_rows_for_going_back_offer() {
    let links = |p: &Page| -> Vec<String> {
        let all = [
            "Open folder",
            "Clean up",
            "Undo the last install",
            "Remove everything",
        ];
        let is = |l: &String| all.contains(&l.as_str());
        p.panel_links().into_iter().filter(is).collect()
    };
    let p = all_versions(Who::Yours, many_ways());
    assert_eq!(
        links(&p),
        [
            "Open folder",
            "Clean up",
            "Undo the last install",
            "Remove everything"
        ]
    );
    let p = all_versions(Who::Yours, blocked_ways());
    assert_eq!(links(&p), ["Open folder", "Clean up", "Remove everything"]);
    assert!(p.says("Go back").is_some_and(|t| t.starts_with(BLOCKED)));
    let p = all_versions(Who::First, no_ways());
    assert_eq!(links(&p), Vec::<String>::new());
    assert_eq!(
        p.says("Go back").as_deref(),
        Some("Nothing of the pack is in the game.")
    );
}

/// joined.js 7: out of the Start menu, its row says so and offers the way back. The rows below it stay.
#[test]
fn out_of_the_start_menu() {
    let mut p = all_versions(Who::Yours, many_ways());
    assert!(
        p.says("Start menu")
            .is_some_and(|t| t.starts_with("Deadlock Pack is in there."))
    );
    p.asked();
    p.press("Remove");
    assert_eq!(p.asked(), [Ask::StartMenu(false)]);
    p.hear(Hear::StartMenu(Some("out")));
    let row = p.says("Start menu").expect("the row stays");
    assert!(row.starts_with("Deadlock Pack is not in there."), "{row}");
    let links = p.panel_links();
    assert!(links.iter().any(|l| l == "Add it"), "{links:?}");
    assert!(links.iter().any(|l| l == "Undo the last install"), "{links:?}");
}

// ---- 8. after "Remove everything" the window starts afresh

/// joined.js 8: whatever was going on before, last picks, picks set aside, a shared setup: after the removal
/// it is as before the first install, and nothing of it can be brought back or is kept.
#[test]
fn after_a_removal_the_window_starts_afresh() {
    let mut p = Page::with(with(setup(Who::Yours), json!({"lastPicks": last_picks()})));
    p.hear(Hear::StartMenu(Some("in")));
    p.press("4 changes").press("Use everything recommended");
    p.paste(Some(code("last picks"))).press("Use this setup");
    assert!(
        p.panel_links().iter().any(|l| l == "Put mine back"),
        "a used setup"
    );
    question(&mut p, Back::Removal, ways());
    p.go().hear(Hear::Game(false));
    p.hear(Hear::WentBack(worked(), Some(setup(Who::First))));
    assert_eq!(p.state(), State::Went);
    assert_eq!(p.total(), None, "no total on the last screen");

    let mut gone = ways();
    gone["remove"] = Value::Null;
    gone["undo"]["what"] = json!("removal");
    gone["undo"]["pack"] = json!("");
    gone["undo"]["to"] = json!("6.5.0-beta.8");
    versions(&mut p, gone);
    assert_eq!(p.heading(), "Ready to install", "as before the first install");
    assert_eq!(p.sub(), "17 mods, recommended settings");
    let menu = p.says("Start menu").expect("the Start menu is left alone");
    assert!(menu.starts_with("Deadlock Pack is in there."), "{menu}");

    p.click_tab(Panel::Full);
    assert_eq!(
        p.panel_links(),
        ["Copy setup", "Paste setup"],
        "no setup to put back"
    );
    assert_eq!(
        p.sub_links(),
        Vec::<String>::new(),
        "no last picks and none set aside"
    );
    assert_eq!(kept(&mut p), Some(None), "nothing is kept");
    assert_eq!(p.total().as_deref(), Some("about +52% FPS"));
    assert_eq!(
        p.says("FPS").as_deref(),
        Some("About +52% against the plain game")
    );
}
