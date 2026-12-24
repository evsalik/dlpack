//! From updates.js (app 1.0.0-beta.4): the line about updates in the title bar and in the panel behind the
//! title, a new pack, a new app that restarts by itself or asks, and what a new version tells once.
//! Left to the window's own tests: that nothing moves and the window keeps its height while the lines change
//! (1), that they fit, the turn of the arrow, the version number that rolls over (4), the same with Windows'
//! animation effects off (7).

use crate::page::{Ask, Entry, Hear, Page, hint, words};
use crate::pc::{Who, newer, setup, with};
use crate::states::{installed, look_again};
use dlpack_model::{Group, Panel, State};
use serde_json::{Value, json};

const DAMAGED: &str = "The download of app 1.0.0-beta.5 was damaged, so it was thrown away. Nothing changed.";

fn update(news: Value) -> Hear {
    Hear::Update(news, "12:41")
}

fn checking() -> Hear {
    update(json!({"state": "checking"}))
}

fn new_app(share: f64) -> Hear {
    update(json!({"state": "downloading", "what": "app", "version": "1.0.0-beta.5", "share": share}))
}

/// The new app is downloaded and checked: a restart is all it needs.
fn app_is_here() -> Hear {
    update(json!({"state": "restart", "what": "app", "version": "1.0.0-beta.5"}))
}

fn worked() -> Value {
    json!({"ok": true, "title": "", "why": "", "notes": []})
}

fn count(asked: &[Ask], what: impl Fn(&Ask) -> bool) -> usize {
    asked.iter().filter(|a| what(a)).count()
}

fn restarts(asked: &[Ask]) -> usize {
    count(asked, |a| matches!(a, Ask::Restart(_)))
}

/// What the app says about itself on the first start of 1.0.0-beta.5, after an update from beta.4.
fn after_the_update() -> Value {
    json!({"version": "1.0.0-beta.5", "updatedFrom": "1.0.0-beta.4", "appNews": [
        ["1.0.0-beta.5", ["The mods download on their own, so the app is much smaller.",
            "Every mod has its own version and changelog.",
            "Fixed: the buttons in the title bar changed shape."], "22 Dec"],
        ["1.0.0-beta.4", ["The first version that gets the mods by itself."], "21 Dec"],
    ]})
}

/// The window on the first start of the new version.
fn updated() -> Page {
    let mut p = Page::empty();
    p.about(after_the_update()).load(setup(Who::Yours));
    p
}

// ---- 1. the check on every start

/// updates.js 1: every start looks for updates. The title bar follows it word by word; the heading and
/// Install stay as they are whatever comes of it.
#[test]
fn the_title_bar_follows_the_check() {
    for (news, bar) in [
        (
            json!({"state": "current"}),
            "You have the latest pack, 6.5.0-beta.8",
        ),
        (
            json!({"state": "downloading", "what": "pack", "version": "6.5.0-beta.9", "share": 0.5}),
            "Pack 6.5.0-beta.9 50%",
        ),
        (
            json!({"state": "downloading", "what": "app", "version": "1.0.0-beta.5", "share": 0.07}),
            "New app version 7%",
        ),
        (json!({"state": "offline"}), "No connection"),
        (
            json!({"state": "failed", "what": "app", "why": DAMAGED}),
            "Update failed",
        ),
        (json!({"state": "closed"}), "Updates are off"),
    ] {
        let mut p = Page::open(Who::Yours);
        assert_eq!(count(&p.asked(), |a| *a == Ask::Check), 1, "on every start");
        p.hear(checking());
        assert_eq!(p.bar(), "Checking");
        assert_eq!(p.button(), "Install");
        p.wait(1000).hear(update(news));
        assert_eq!(p.bar(), bar);
        assert_eq!(p.state(), State::Ready);
        assert_eq!(p.heading(), "Your setup is ready");
        assert_eq!(p.button(), "Install", "{bar}: Install is never blocked");
        assert_eq!(p.open_panel(), None);
    }
}

/// updates.js 1: "You have the latest pack" and "Updates are off" go away by themselves, a lost connection
/// stays.
#[test]
fn good_news_goes_away_by_itself() {
    for (state, stays) in [("current", false), ("closed", false), ("offline", true)] {
        let mut p = Page::open(Who::Yours);
        p.hear(update(json!({"state": state})));
        let said = p.bar();
        assert_ne!(said, "", "{state}");
        p.wait(2000);
        assert_eq!(p.bar(), said, "{state}: long enough to read it");
        p.wait(2000);
        assert_eq!(p.bar(), if stays { said.as_str() } else { "" }, "{state}");
    }
}

/// updates.js 1: a second press of the round arrow while it still checks or downloads does nothing. The
/// answer to a press is said again, also when the line had gone.
#[test]
fn a_second_press_while_checking_does_nothing() {
    let mut p = Page::open(Who::Yours);
    p.hear(update(json!({"state": "current"}))).wait(4000);
    p.asked();
    p.press_arrow().hear(checking()).press_arrow().press_arrow();
    assert_eq!(count(&p.asked(), |a| *a == Ask::Check), 1);
    p.wait(1000).hear(update(json!({"state": "current"})));
    assert_eq!(p.bar(), "You have the latest pack, 6.5.0-beta.8");
    p.press_arrow().hear(checking()).wait(1000).hear(new_app(0.2));
    p.asked();
    p.press_arrow();
    assert_eq!(
        count(&p.asked(), |a| *a == Ask::Check),
        0,
        "nor while it downloads"
    );
}

/// updates.js 1: without a connection the panel says that the app works all the same, and an install does.
#[test]
fn offline_the_app_works() {
    let mut p = Page::open(Who::Yours);
    p.hear(update(json!({"state": "offline"}))).press_title();
    assert_eq!(
        p.says("Updates").as_deref(),
        Some("No connection at 12:41. The app works with the pack it has.")
    );
    p.tab(Panel::Map);
    let after = installed(&p, setup(Who::Yours));
    p.install(after, worked());
    assert_eq!(p.heading(), "Ready to play");
}

/// updates.js 1: when nobody may read the pack's page, the panel says why there are no updates.
#[test]
fn updates_are_off_says_why() {
    let mut p = Page::open(Who::Yours);
    p.hear(update(json!({"state": "closed"}))).press_title();
    assert_eq!(
        p.says("Updates").as_deref(),
        Some(
            "The pack's page on GitHub is still private, so the app can't check yet. It works with \
             the pack it has."
        )
    );
}

/// updates.js 1: "Update failed" is a link to the reason. "Try again" there checks again, and the line in the
/// panel goes along with the title bar.
#[test]
fn a_failed_update_says_why_and_tries_again() {
    let mut p = Page::open(Who::Yours);
    p.hear(new_app(0.6)).hear(update(
        json!({"state": "failed", "what": "app", "version": "1.0.0-beta.5", "why": DAMAGED}),
    ));
    assert_eq!(p.bar_links(), ["Update failed"]);
    p.press("Update failed");
    assert_eq!(p.open_panel(), Some(Panel::About));
    let says = p.says("Updates").unwrap();
    assert!(says.starts_with(DAMAGED), "{says}");
    p.asked();
    p.press("Try again");
    assert!(p.asked().contains(&Ask::Check));
    p.hear(checking());
    assert_eq!(p.bar(), "Checking");
    assert_eq!(p.says("Updates").as_deref(), Some("Checking now."));
    p.wait(1000).hear(new_app(0.07));
    assert_eq!(
        p.says("Updates").as_deref(),
        Some("Downloading app 1.0.0-beta.5, 7%.")
    );
}

// ---- 2. a new pack

/// updates.js 2: a new pack brings "What's new" under the heading, beside the changes. Picking goes on as
/// always, also after another check. The rest of part 2 is in states.rs: "downloaded is not installed".
#[test]
fn picking_goes_on_with_a_new_pack() {
    let mut p = Page::open(Who::Yours);
    p.arrives(newer(setup(Who::Yours), "6.5.0-beta.9", 0..1), "12:41");
    assert_eq!(p.sub_links(), ["What's new", "2 changes from recommended"]);
    look_again(&mut p, "12:45");
    p.tab(Panel::Map).pick("snow", "ground");
    assert_eq!(p.sub_links(), ["What's new", "1 change from recommended"]);
    assert_eq!(p.heading(), "Pack 6.5.0-beta.9 is ready");
}

/// After parity, 5: once the downloaded pack is installed, nothing says any more that an update was downloaded.
#[test]
#[ignore = "after parity: an installed update is no longer announced"]
fn after_parity_an_installed_pack_is_no_longer_announced() {
    let new = newer(setup(Who::Yours), "6.5.0-beta.9", 0..1);
    let mut p = Page::open(Who::Yours);
    p.arrives(new.clone(), "12:05");
    let after = installed(&p, new);
    p.install(after, worked()).press("Change something");
    assert_eq!(p.state(), State::Ready);
    assert!(!p.bar().contains("downloaded"), "{}", p.bar());
    p.press_title();
    let says = p.says("Updates").unwrap_or_default();
    assert!(!says.contains("downloaded"), "{says}");
}

/// After parity, 6: when an even newer pack comes out during a download, the title bar names that one. The page
/// changed only the share.
#[test]
#[ignore = "after parity: the title bar follows the version"]
fn after_parity_the_version_can_change_during_a_download() {
    let coming = |version: &str, share: f64| {
        update(json!({"state": "downloading", "what": "pack", "version": version, "share": share}))
    };
    let mut p = Page::open(Who::Yours);
    p.hear(coming("6.5.0-beta.9", 0.5));
    assert_eq!(p.bar(), "Pack 6.5.0-beta.9 50%");
    p.hear(coming("6.5.0-beta.10", 0.1));
    assert_eq!(p.bar(), "Pack 6.5.0-beta.10 10%");
}

// ---- 3. Install pressed while the pack is still coming

/// updates.js 3: what is on the screen is installed, the title bar is silent meanwhile. The new pack waits
/// until the install is over, and is one click away from the finished screen.
#[test]
fn a_pack_that_comes_during_an_install_waits() {
    let coming = |share: f64| {
        update(json!({"state": "downloading", "what": "pack", "version": "6.5.0-beta.9", "share": share}))
    };
    let mut p = Page::open(Who::Yours);
    p.hear(coming(0.1));
    assert_eq!(p.bar(), "Pack 6.5.0-beta.9 10%");
    p.go().hear(Hear::Game(false));
    let after = installed(&p, setup(Who::Yours));
    p.hear(Hear::Step(json!({"name": "Installing the mods", "share": 0.3})))
        .hear(coming(1.0))
        .arrives(newer(after.clone(), "6.5.0-beta.9", 0..1), "12:42");
    assert_eq!(p.state(), State::Installing);
    assert_eq!(p.bar(), "");
    assert_eq!(p.pack().pack, "6.5.0-beta.8", "not swapped during an install");
    p.hear(Hear::Installed(worked(), Some(after))).wait(500);
    assert_eq!(p.heading(), "Ready to play");
    assert_eq!(p.sub(), "Your game now has pack 6.5.0-beta.8");
    assert_eq!(p.pack().pack, "6.5.0-beta.8", "the finished screen is read first");
    p.wait(500);
    assert_eq!(p.bar(), "Pack 6.5.0-beta.9 is ready");
    assert_eq!(p.heading(), "Ready to play", "the finished screen stays");
    p.press("Pack 6.5.0-beta.9 is ready");
    assert_eq!(p.heading(), "Pack 6.5.0-beta.9 is ready");
    assert_eq!(p.bar(), "Pack 6.5.0-beta.9 downloaded");
}

// ---- 4. a new app, and nobody has touched the window

/// updates.js 4: then the app restarts into the new version by itself, once.
#[test]
fn an_untouched_window_restarts_by_itself() {
    let mut p = Page::open(Who::Yours);
    p.hear(checking()).wait(1000).hear(new_app(0.5));
    assert_eq!(restarts(&p.asked()), 0);
    p.hear(app_is_here());
    assert_eq!(p.bar(), "Restarting");
    p.wait(1000);
    assert_eq!(restarts(&p.asked()), 1);
}

/// updates.js 4: the first start of the new version opens with what is new in it, this one time. Install is
/// still there, and the foot line says where to find the text again.
#[test]
fn a_new_version_shows_what_is_new_once() {
    let mut p = updated();
    assert_eq!(p.pack().version, "1.0.0-beta.5");
    assert_eq!(p.open_panel(), Some(Panel::News));
    assert_eq!(count(&p.asked(), |a| *a == Ask::Seen), 1);
    assert_eq!(
        p.lines(),
        [
            "The app is now 1.0.0-beta.5",
            "The mods download on their own, so the app is much smaller.",
            "Every mod has its own version and changelog.",
            "Fixed: the buttons in the title bar changed shape.",
        ]
    );
    assert_eq!(
        p.text_foot(),
        "To read this again, click Deadlock Pack at the top."
    );
    assert_eq!(p.heading(), "Your setup is ready");
    assert_eq!(p.button(), "Install");
    p.hear(update(json!({"state": "current"})));
    assert_eq!(p.bar(), "You have the latest pack, 6.5.0-beta.8");
    assert_eq!(p.open_panel(), Some(Panel::News), "the check does not shut it");

    let mut about = after_the_update();
    about["updatedFrom"] = json!("");
    let mut p = Page::empty();
    p.about(about).load(setup(Who::Yours));
    assert_eq!(p.open_panel(), None, "not on the next start");
    assert_eq!(count(&p.asked(), |a| *a == Ask::Seen), 0);
}

/// updates.js 4: "Close" and Escape shut the news.
#[test]
fn the_news_can_be_shut() {
    let mut p = updated();
    p.press("Close");
    assert_eq!(p.open_panel(), None);
    assert_eq!(p.state(), State::Ready);
    let mut p = updated();
    p.escape();
    assert_eq!(p.open_panel(), None);
}

/// updates.js 4: it can be read again behind the title, with the earlier versions of the app and the pack in
/// one list, by the day they came out.
#[test]
fn the_news_can_be_read_again() {
    let entry = |name: &str, version: &str, lines: &[&str]| Entry {
        name: name.into(),
        version: version.into(),
        new: false,
        lines: lines.iter().map(|l| l.to_string()).collect(),
    };
    let newest = [
        entry(
            "App",
            "1.0.0-beta.5",
            &[
                "The mods download on their own, so the app is much smaller.",
                "Every mod has its own version and changelog.",
                "Fixed: the buttons in the title bar changed shape.",
            ],
        ),
        entry("Pack", "6.5.0-beta.8", &["Outline width: 1x, 1.5x or 2x."]),
    ];
    let earlier = [
        entry(
            "App",
            "1.0.0-beta.4",
            &["The first version that gets the mods by itself."],
        ),
        entry("Pack", "6.5.0-beta.7", &["Hideout fix: on or off."]),
    ];
    let mut p = updated();
    p.escape().press_title();
    assert_eq!(p.open_panel(), Some(Panel::About));
    assert_eq!(p.entries(), newest);
    p.press("Earlier versions");
    assert_eq!(p.entries(), [newest, earlier].concat());
}

// ---- 5. a new app while the window is in use

/// updates.js 5: then nothing restarts by itself. The title bar asks, the open tab stays, and the restart
/// takes what is picked along.
#[test]
fn a_window_in_use_is_asked_first() {
    let mut p = Page::open(Who::Yours);
    p.hear(new_app(0.5)).touch();
    p.tab(Panel::Map).pick("light", "brighter");
    p.hear(app_is_here()).wait(900);
    assert_eq!(restarts(&p.asked()), 0);
    assert_eq!(p.bar_links(), ["Restart to update the app"]);
    assert_eq!(p.open_panel(), Some(Panel::Map));
    p.press("Restart to update the app");
    let asked = p.asked();
    assert_eq!(restarts(&asked), 1);
    let taken = asked.iter().find_map(|a| match a {
        Ask::Restart(picks) => Some(picks.as_ref()),
        _ => None,
    });
    assert_eq!(taken, Some(p.s()));
    assert!(p.s().is("light", "brighter"));
}

/// updates.js 5: the picks that came along are there after the restart and count as changes. What is in the
/// game is still what was read from it.
#[test]
fn picks_survive_the_restart() {
    let mut old = Page::open(Who::Yours);
    old.tab(Panel::Map).pick("light", "brighter");
    let mut p = Page::empty();
    p.load_after_restart(setup(Who::Yours), old.s().clone());
    assert_eq!(p.val("light"), "brighter");
    let was = p.model.was.as_ref().expect("the pack is in the game");
    assert!(was.is("light", "sol"));
    assert_eq!(p.changes(), 2);
    p.tab(Panel::Map);
    assert!(p.option("light", "brighter").picked);
    assert!(p.option("light", "sol").in_game);
}

/// updates.js 5: a key counts as use, too. During an install the restart and the round arrow are out of reach
/// and the title opens nothing; afterwards the link is back.
#[test]
fn no_restart_during_an_install() {
    let mut p = Page::open(Who::Yours);
    p.hear(new_app(0.5)).touch().hear(app_is_here()).wait(900);
    let asked = p.asked();
    assert_eq!(restarts(&asked), 0, "keys count as use");
    p.go().hear(Hear::Game(false));
    p.hear(Hear::Step(json!({"name": "Backing up your files", "share": 0.1})));
    assert_eq!(p.bar(), "");
    assert_eq!(p.bar_links(), Vec::<String>::new());
    p.press_title();
    assert_eq!(p.state(), State::Installing);
    assert_eq!(p.open_panel(), None);
    let after = installed(&p, setup(Who::Yours));
    p.hear(Hear::Installed(worked(), Some(after))).wait(1000);
    assert_eq!(p.heading(), "Ready to play");
    assert_eq!(p.bar_links(), ["Restart to update the app"]);
    let asked = p.asked();
    assert_eq!(restarts(&asked), 0);
    assert_eq!(count(&asked, |a| matches!(a, Ask::Install(_))), 1);
}

// ---- 7. odd cases

/// updates.js 7: after several versions at once, everything since the old one is shown. When the old one is
/// not in the list, only the newest.
#[test]
fn news_since_the_version_it_came_from() {
    for (from, news, want) in [
        (
            "7.0.0",
            json!([
                ["7.1.0", ["Third."], ""],
                ["7.0.1", ["Second."], ""],
                ["7.0.0", ["First."], ""]
            ]),
            vec!["The app is now 7.1.0", "Third.", "Second."],
        ),
        (
            "6.9.0",
            json!([["7.1.0", ["Third."], ""]]),
            vec!["The app is now 7.1.0", "Third."],
        ),
    ] {
        let mut p = Page::empty();
        p.about(json!({"version": "7.1.0", "updatedFrom": from, "appNews": news}))
            .load(setup(Who::Yours));
        assert_eq!(p.lines(), want, "from {from}");
    }
}

/// The pack with a mod nobody has yet.
fn with_a_brand_new_mod(mut setup: Value) -> Value {
    setup["mods"].as_array_mut().unwrap().push(json!({
        "name": "Brand new mod", "group": "qol", "tip": "Does something new.", "fps": "", "tab": "mods",
        "about": "", "start": true, "recommended": true, "at": [],
    }));
    setup
}

/// updates.js 7: a mod the player's pack did not have starts as on a first install, and its row says that it
/// is new.
#[test]
fn a_mod_the_pack_did_not_have_says_it_is_new() {
    let mut p = Page::with(with_a_brand_new_mod(setup(Who::Yours)));
    assert!(p.s().has("Brand new mod"));
    p.mods(Group::Qol);
    let row = p.mod_row("Brand new mod");
    assert_eq!(words(&row), "New");
    assert_eq!(hint(&row), "Does something new. New in the pack.");
}

/// updates.js 7: a new pack comes in while its tab is open. What was picked stays, and the new mod joins the
/// list, switched on.
#[test]
fn a_new_mod_joins_the_open_tab() {
    let mut p = Page::open(Who::Yours);
    p.tab(Panel::Graphics)
        .type_fov("1.9")
        .mods(Group::Qol)
        .switch("Kill sounds");
    p.arrives(
        with_a_brand_new_mod(newer(setup(Who::Yours), "6.5.0-beta.9", 0..0)),
        "12:41",
    );
    assert!(p.s().has("Brand new mod"));
    assert!(!p.s().has("Kill sounds"));
    assert_eq!(p.val("fov"), "1.9");
    assert!(!p.s().fresh);
    assert_eq!(p.open_panel(), Some(Panel::Mods));
    assert!(p.mod_row("Brand new mod").shown);
    assert_eq!(words(&p.mod_row("Brand new mod")), "New");
}

/// updates.js 7: a new app that did not start says so with its reason, and text from outside stays plain
/// text.
#[test]
fn the_reason_is_plain_text() {
    let mut p = Page::open(Who::Yours);
    p.touch();
    for why in ["7.1.0 did not start, so 7.0.0 is back.", "<b>x</b>"] {
        p.hear(update(
            json!({"state": "failed", "what": "app", "version": "7.1.0", "why": why}),
        ));
        assert_eq!(p.bar(), "Update failed");
        if p.open_panel() != Some(Panel::About) {
            p.press("Update failed");
        }
        let says = p.says("Updates").unwrap();
        assert!(says.starts_with(why), "{says}");
        let links = p.panel_links();
        assert!(links.iter().any(|l| l == "Try again"), "{links:?}");
    }
}

/// updates.js 7: Deadlock was not found. The panel behind the title opens and shuts without changing that; a
/// folder that is the game's leads on.
#[test]
fn not_found_stays_not_found() {
    let lost = with(setup(Who::Yours), json!({"found": false, "choices": null}));
    let mut p = Page::with(lost);
    assert_eq!(p.state(), State::Lost);
    p.press_title();
    assert_eq!(p.open_panel(), Some(Panel::About));
    assert_eq!(p.heading(), "Deadlock not found");
    p.escape();
    assert_eq!(p.open_panel(), None);
    assert_eq!(p.state(), State::Lost);
    p.asked();
    p.go();
    assert_eq!(p.asked(), [Ask::ChooseFolder]);
    p.hear(Hear::Folder(Ok(Some(setup(Who::Yours)))));
    assert_eq!(p.heading(), "Your setup is ready");
}
