//! From steady.js (app 1.3.0): that set goes through every state with texts of every length and looks whether
//! the big button stays in its place. Here is the way it goes: whatever fails, and however often, the window
//! says that and nothing else, and the button leads on. Left to the window's own tests: every place, size and
//! number of lines, and all sentences of trouble.rs (2), which are only measured.

use crate::page::{Ask, Hear, Page};
use crate::pc::{Who, newer, setup, with};
use dlpack_model::State;
use serde_json::{Value, json};

// ---- what can go wrong

const NOTHING: &str = "Nothing was changed";
const NOT_ALL: &str = "Not all files were put back";
const RUNNING: &str = "Close the game, then try again.";
const FULL: &str = "Drive C: is full. Make some room on it, then try again.";
const IN_USE: &str = "Another program is using gameinfo.gi. Most likely Deadlock or Steam is still closing. \
    Wait a moment, then try again.";
const HALF: &str =
    "Some of your game's files are changed now. Close Deadlock and Steam, then undo this install.";
const NO_BACKUP: &str = "The app could not write to its backup folder. Windows' ransomware protection or \
    OneDrive may be blocking it. Allow the app there, then try again.";
const MIXED: &str = "Some of your game's files are changed now. Close Deadlock and Steam, open the backup \
    folder 2026-12-24_10-00-00 and follow HOW TO RESTORE.txt.";
const LONGEST: &str = "Windows did not let the app open user_convars_0_slot0.vcfg in the Steam folder. Close \
    Deadlock and Steam, then try again. If that does not help, restart the PC. And then some more words.";

/// Something that fails: the heading, why, what else the engine says about it, and the links that help.
struct Trouble {
    title: &'static str,
    why: &'static str,
    more: &'static [&'static str],
    links: &'static [&'static str],
}

/// Real sentences by the lines they take beside the button, from one to five.
const SAID: [Trouble; 7] = [
    Trouble {
        title: "Deadlock is running",
        why: RUNNING,
        more: &[],
        links: &["Open log"],
    },
    Trouble {
        title: NOTHING,
        why: FULL,
        more: &["fault"],
        links: &["Open log", "Copy details"],
    },
    Trouble {
        title: NOTHING,
        why: IN_USE,
        more: &["fault"],
        links: &["Open log", "Copy details"],
    },
    Trouble {
        title: NOT_ALL,
        why: HALF,
        more: &["fault", "mixed", "undo"],
        links: &["Undo this install", "Copy details"],
    },
    Trouble {
        title: NOTHING,
        why: NO_BACKUP,
        more: &["fault"],
        links: &["Open log", "Copy details"],
    },
    Trouble {
        title: NOT_ALL,
        why: MIXED,
        more: &["fault", "mixed"],
        links: &["Open backup", "Copy details"],
    },
    Trouble {
        title: NOTHING,
        why: LONGEST,
        more: &["fault"],
        links: &["Open log", "Copy details"],
    },
];

fn reply(trouble: &Trouble) -> Value {
    let mut reply = json!({"ok": false, "title": trouble.title, "why": trouble.why, "notes": []});
    for flag in trouble.more {
        reply[flag] = json!(true);
    }
    reply
}

fn worked() -> Value {
    json!({"ok": true, "title": "", "why": "", "notes": []})
}

fn assert_says(p: &Page, trouble: &Trouble, t: &str) {
    assert_eq!(p.heading(), trouble.title, "{t}");
    assert!(p.sub().starts_with(trouble.why), "{t}: {}", p.sub());
    assert_eq!(p.sub_links(), trouble.links, "{t}");
    assert_eq!(p.button(), "Try again", "{t}");
}

// ---- 1 and 3. an install

/// Presses the big button with the game closed, and the install fails.
fn install_fails(p: &mut Page, trouble: &Trouble, t: &str) {
    p.go().hear(Hear::Game(false));
    assert_eq!(p.state(), State::Installing, "{t}");
    p.hear(Hear::Installed(reply(trouble), None));
    assert_eq!(p.state(), State::Failed, "{t}");
    assert_says(p, trouble, t);
}

/// steady.js 1: an install fails again and again, each text after another one, and is then tried once more
/// and works.
#[test]
fn an_install_can_fail_again_and_again() {
    let mut p = Page::open(Who::Yours);
    for trouble in SAID.iter().chain(SAID[..4].iter().rev()) {
        install_fails(&mut p, trouble, trouble.why);
    }
    p.install(setup(Who::Yours), worked());
    assert_eq!(p.state(), State::Done);
    assert_eq!(p.heading(), "Ready to play");
    assert_eq!(p.button(), "Close");
}

/// steady.js 3: waited for the game, called off, waited again, and then the install fails after all.
#[test]
fn waited_for_the_game_and_failed() {
    let mut p = Page::open(Who::Yours);
    p.go().hear(Hear::Game(true));
    assert!(p.waiting());
    p.press("Install later");
    assert_eq!((p.state(), p.button().as_str()), (State::Ready, "Install"));
    p.go().hear(Hear::Game(true)).hear(Hear::Game(false));
    p.hear(Hear::Installed(reply(&SAID[2]), None));
    assert_eq!(p.state(), State::Failed);
    assert_says(&p, &SAID[2], "after the wait");
}

/// steady.js 3: the longest line that stands beside the button during an install.
#[test]
fn the_quiet_line_of_an_install_with_its_time() {
    let mut p = Page::open(Who::Yours);
    p.go().hear(Hear::Game(false));
    p.hear(Hear::Step(
        json!({"name": "Getting the Project Sol maps", "share": 0.4, "left": 59}),
    ));
    assert_eq!(p.sub(), "Keep Deadlock closed. About 59 min left.");
}

// ---- 4. going back

const FOLDER: &str = "A:\\People\\Ann\\Documents\\DeadlockPack backup";

/// What can be undone, removed and cleaned up: three own mods, 12 backups, 6 of them old.
fn ways() -> Value {
    let names = [
        "2026-12-11_21-15-40",
        "2026-12-13_10-02-11",
        "2026-12-14_18-40-00",
    ];
    json!({
        "undo": {"what": "install", "when": "2026-12-24_03-12-05", "pack": "6.5.0-beta.8", "to": "6.4.0",
            "first": false, "changed": [], "stays": [], "blocked": ""},
        "remove": {"mods": 18, "own": 3, "sol": 0, "solBack": false, "size": 56_000_000},
        "backups": {"count": 12, "bytes": 640_000_000, "dir": FOLDER,
            "old": {"count": 3, "bytes": 168_000_000, "names": names, "first": names[0], "last": names[2]}},
    })
}

/// The versions panel, and the question behind one of its links.
fn question(p: &mut Page, link: &str) {
    p.press_title().hear(Hear::GoingBack(Some(ways()))).press(link);
    assert_eq!(p.state(), State::Ask, "{link}");
}

/// steady.js 4: an undo and a removal fail with every text. "Try again" asks the question again each time,
/// and in the end it works.
#[test]
fn an_undo_and_a_removal_can_fail_again_and_again() {
    let undone = with(setup(Who::Yours), json!({"packInGame": "6.4.0"}));
    for (link, asks, button, done, after) in [
        (
            "Undo the last install",
            "Undo the last install?",
            "Undo",
            "Undone",
            undone,
        ),
        (
            "Remove everything",
            "Remove everything?",
            "Remove",
            "The pack is out",
            setup(Who::First),
        ),
    ] {
        let mut p = Page::open(Who::Yours);
        question(&mut p, link);
        // one that leaves files changed is in joined.rs, with its own links
        for trouble in SAID.iter().filter(|t| !t.more.contains(&"mixed")) {
            assert_eq!((p.heading().as_str(), p.button().as_str()), (asks, button));
            p.go().hear(Hear::Game(false));
            p.hear(Hear::WentBack(reply(trouble), None));
            assert_eq!(p.state(), State::Nope, "{link}: {}", trouble.why);
            assert_says(&p, trouble, link);
            p.go().hear(Hear::GoingBack(Some(ways())));
            assert_eq!(p.state(), State::Ask, "{link}: asked again");
        }
        p.go().hear(Hear::Game(false));
        p.hear(Hear::WentBack(worked(), Some(after)));
        assert_eq!(p.state(), State::Went);
        assert_eq!((p.heading().as_str(), p.button().as_str()), (done, "Close"));
    }
}

/// steady.js 4: old backups are deleted with one press, and the versions panel is there again.
#[test]
fn old_backups_are_deleted() {
    let mut p = Page::open(Who::Yours);
    question(&mut p, "Clean up");
    assert_eq!(p.heading(), "Delete 3 old backups?");
    assert_eq!(p.button(), "Delete");
    p.go();
    assert_eq!(p.button(), "Deleting");
    p.hear(Hear::Cleaned(
        json!({"removed": 3, "freed": 168_000_000, "left": 0, "why": ""}),
    ));
    assert_eq!(p.state(), State::Ready);
    assert_eq!(p.button(), "Install");
    assert_eq!(p.open_panel(), Some(dlpack_model::Panel::About));
}

// ---- 5. whatever stands under the heading before

/// steady.js 5: from each kind of setup an install can fail, and then the window speaks of that alone.
#[test]
fn an_install_can_fail_from_every_kind_of_setup() {
    let last = json!({"snow": "falling", "fov": 2.4});
    let dropped = |how: &str, last: Value| {
        let mut pc = with(setup(Who::Mine), json!({"lastPicks": last}));
        pc["choices"]["dropped"] = json!(how);
        pc
    };
    for (t, heading, pc) in [
        (
            "switched off",
            "The pack is switched off",
            dropped("gameinfo", Value::Null),
        ),
        (
            "mods gone",
            "The pack's mods are gone",
            dropped("mods", Value::Null),
        ),
        (
            "switched off, last picks",
            "The pack is switched off",
            dropped("gameinfo", last.clone()),
        ),
        (
            "last picks",
            "Your last picks are back",
            with(setup(Who::Mine), json!({"lastPicks": last})),
        ),
        (
            "a new pack",
            "Pack 6.5.0-beta.9 is ready",
            newer(setup(Who::Yours), "6.5.0-beta.9", 0..1),
        ),
        ("changes", "The pack is in your game", setup(Who::Mine)),
        ("as recommended", "The pack is in your game", setup(Who::Same)),
        ("first install", "Ready to install", setup(Who::First)),
        (
            "Project Sol is old",
            "The pack is in your game",
            with(setup(Who::Yours), json!({"solStale": true})),
        ),
    ] {
        let mut p = Page::with(pc);
        // a game that holds all that is picked is offered it again; the others have rows it has never had
        let button = if t == "as recommended" {
            "Install again"
        } else {
            "Install"
        };
        assert_eq!(
            (p.heading().as_str(), p.button().as_str()),
            (heading, button),
            "{t}"
        );
        install_fails(&mut p, &SAID[4], t);
    }
}

// ---- 6. the first start

/// steady.js 6: no connection, then a download that fails with one reason after the other. Each stays to be
/// read while "Try again" is under way, and in the end the mods come and the setup is there.
#[test]
fn the_first_download_can_fail_again_and_again() {
    let mut p = Page::empty();
    p.hear(Hear::Fetch(json!({"state": "offline"}), None));
    assert_eq!(p.state(), State::Nonet);
    assert_eq!(p.heading(), "No connection");
    let mut before = "The first start needs one to get the mods.".to_string();
    assert_eq!(p.sub(), before);
    for trouble in &SAID[1..] {
        assert_eq!(p.button(), "Try again");
        p.asked();
        p.go();
        assert!(p.asked().contains(&Ask::Fetch));
        assert_eq!(p.button(), "Checking");
        assert!(p.sub().starts_with(&before), "{} stays", p.sub());
        p.hear(Hear::Fetch(json!({"state": "failed", "why": trouble.why}), None))
            .wait(700);
        assert_eq!(p.state(), State::Nonet);
        assert_eq!(p.heading(), "The download failed");
        assert!(p.sub().starts_with(trouble.why), "{}", p.sub());
        assert_eq!(p.sub_links(), ["Copy details"]);
        before = trouble.why.to_string();
    }
    let getting = json!({"state": "getting", "share": 0.4, "pending": ["HUD++"], "size": 20_000_000});
    p.go().hear(Hear::Fetch(getting, None));
    assert_eq!(p.state(), State::Getting);
    assert_eq!(p.heading(), "Getting the mods");
    assert_eq!(p.button(), "40%");
    p.hear(Hear::Fetch(json!({"state": "ready"}), Some(setup(Who::Yours))));
    assert_eq!(p.state(), State::Ready);
    assert_eq!(
        (p.heading().as_str(), p.button().as_str()),
        ("The pack is in your game", "Install")
    );
}

/// steady.js 6: no game was found. A folder that is not the game's says why, one after the other, until the
/// right one is picked.
#[test]
fn the_wrong_folder_again_and_again() {
    let mut p = Page::with(with(setup(Who::Yours), json!({"found": false, "choices": null})));
    assert_eq!(p.state(), State::Lost);
    assert_eq!(p.heading(), "Deadlock not found");
    assert_eq!(
        p.sub(),
        "In Steam: right-click Deadlock, Manage, Browse local files. That is the folder."
    );
    for trouble in &SAID {
        p.asked();
        p.go();
        assert_eq!(p.asked(), [Ask::ChooseFolder]);
        p.hear(Hear::Folder(Err(trouble.why)));
        assert_eq!(p.state(), State::Lost);
        assert_eq!(p.heading(), "Deadlock not found");
        assert_eq!(p.sub(), trouble.why);
        assert_eq!(p.button(), "Choose folder");
    }
    p.go().hear(Hear::Folder(Ok(Some(setup(Who::Yours)))));
    assert_eq!((p.state(), p.button().as_str()), (State::Ready, "Install"));
    assert_eq!(p.heading(), "The pack is in your game");
}
