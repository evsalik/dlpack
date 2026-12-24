//! From states.js (app 1.0.0-beta.4): the first start with its mods still coming in, a lost line, what's new,
//! a pack that arrives while the window is open.
//! Left to the window's own tests: 1 (the shape of the title bar's buttons), 2 (the focus rings), that
//! nothing moves in 3, 4 and 8, the button's place and colour in 5, one line for the heading in 6 to 8, the
//! mustard moment of 8.

use crate::page::{Ask, Entry, Hear, Page, hint, on, switch};
use crate::pc::{Who, changed, newer, setup, with};
use dlpack_model::view::{Hint, RowKey, RowView};
use dlpack_model::{Action, Group, Panel, State};
use serde_json::{Value, json};

/// The mods in the order the pretend server sends them.
const ORDER: [&str; 21] = [
    "Sound update cap",
    "Headshot-only hit flash",
    "Thicker outlines",
    "Flat HP bars",
    "Voice lines",
    "No UI blur",
    "Kill sounds",
    "Vindicta scope",
    "Clean teleporter wall",
    "Sinner's Sacrifice lights fix",
    "Alive counter (R6 style)",
    "Bigger damage numbers",
    "No camera shake",
    "Smooth soul orb glow",
    "Brighter lighting",
    "4:3 menu fixes",
    "HUD++",
    "No air move indicator",
    "No music, quieter guns",
    "Particle Pruning",
    "Low detail map",
];

const GROUPS: [Group; 3] = [Group::Fps, Group::Fix, Group::Qol];

fn pending(from: usize) -> Vec<String> {
    ORDER[from..].iter().map(|n| n.to_string()).collect()
}

/// `n` of the 21 mods are here.
fn getting(n: usize) -> Hear {
    let share = n as f64 / ORDER.len() as f64;
    Hear::Fetch(
        json!({"state": "getting", "share": share, "size": 19_900_000,
            "pending": pending(n), "view": n >= 2}),
        None,
    )
}

fn view(setup: Value) -> Hear {
    Hear::Fetch(json!({"state": "view"}), Some(setup))
}

fn ready(setup: Value) -> Hear {
    Hear::Fetch(json!({"state": "ready"}), Some(setup))
}

fn offline() -> Hear {
    Hear::Fetch(json!({"state": "offline"}), None)
}

/// A first start whose window can be used already: two mods are here, the others are still coming.
fn coming(setup: Value) -> Page {
    let mut p = Page::empty();
    p.hear(getting(0))
        .hear(getting(2))
        .hear(view(setup))
        .hear(getting(2));
    p
}

fn worked() -> Value {
    json!({"ok": true, "title": "", "why": "", "notes": []})
}

/// The setup as it is read after an install of what is picked.
pub fn installed(p: &Page, setup: Value) -> Value {
    let pack = setup["pack"].clone();
    let mut picks = p.s().clone();
    picks.fresh = false;
    with(
        setup,
        json!({"packInGame": pack, "newer": false, "whatsNew": [], "choices": picks}),
    )
}

/// The round arrow is pressed and the server has nothing newer than what is on this PC.
pub fn look_again(p: &mut Page, at: &'static str) {
    p.asked();
    p.press_arrow();
    assert!(p.asked().contains(&Ask::Check));
    p.hear(Hear::Update(json!({"state": "checking"}), at));
    assert_eq!(p.bar(), "Checking");
    p.wait(1000).hear(Hear::Update(json!({"state": "current"}), at));
}

fn count(asked: &[Ask], what: impl Fn(&Ask) -> bool) -> usize {
    asked.iter().filter(|a| what(a)).count()
}

fn installs(asked: &[Ask]) -> usize {
    count(asked, |a| matches!(a, Ask::Install(_)))
}

/// The rows of the open tab that carry the small ring, by name.
fn rings(p: &Page) -> Vec<String> {
    let rows = p.panel().rows;
    rows.into_iter()
        .filter(|r| r.shown && r.coming)
        .map(|r| r.name)
        .collect()
}

/// The rows without what the download changes in them: the ring and the foot line's words about it.
fn quiet(p: &Page) -> Vec<RowView> {
    let rows = p.panel().rows;
    rows.into_iter()
        .map(|r| RowView {
            coming: false,
            hint: Hint::default(),
            ..r
        })
        .collect()
}

/// Every tab with settings, and every kind of mod on the Mods tab.
fn everywhere() -> Vec<(Panel, Option<Group>)> {
    let mut all = vec![(Panel::Map, None), (Panel::Graphics, None), (Panel::Sound, None)];
    all.extend(GROUPS.map(|g| (Panel::Mods, Some(g))));
    all
}

fn go_to(p: &mut Page, panel: Panel, group: Option<Group>) {
    match group {
        Some(group) => p.mods(group),
        None => p.tab(panel),
    };
}

// ---- 3. mods come in behind every panel

/// states.js 3: every mod that is still coming has a ring at its row, on whatever tab that row is. The
/// settings on the Graphics tab are no mods.
#[test]
fn mods_on_their_way_have_a_ring() {
    let mut p = Page::open(Who::First);
    p.act(Action::Pending(pending(0)));
    let want: [&[&str]; 6] = [
        &["Lighting", "Low detail map"],
        &[],
        &["Hero voices"],
        &["Sound update cap", "HUD++", "Particle Pruning", "Flat HP bars"],
        &[
            "Bigger damage numbers",
            "Smooth soul orb glow",
            "Vindicta scope",
            "Clean teleporter wall",
            "Sinner's Sacrifice lights fix",
        ],
        &[
            "Headshot-only hit flash",
            "Outline width",
            "Alive counter (R6 style)",
            "No camera shake",
            "No UI blur",
            "No air move indicator",
            "No music, quieter guns",
            "Kill sounds",
            "4:3 menu fixes",
        ],
    ];
    for ((panel, group), want) in everywhere().into_iter().zip(want) {
        go_to(&mut p, panel, group);
        assert_eq!(rings(&p), want, "{panel:?} {group:?}");
    }
}

/// states.js 3: the rings go one after the other and nothing else in the rows changes. When all are here
/// there is none, also after the tab was opened again.
#[test]
fn rings_go_as_the_mods_come_in() {
    for (panel, group) in everywhere() {
        let mut p = Page::open(Who::First);
        p.act(Action::Pending(pending(0)));
        go_to(&mut p, panel, group);
        let (rows, mut left) = (quiet(&p), rings(&p));
        for n in 1..=ORDER.len() {
            p.act(Action::Pending(pending(n)));
            let now = rings(&p);
            assert!(now.iter().all(|r| left.contains(r)), "{panel:?} {n}: {now:?}");
            assert_eq!(quiet(&p), rows, "{panel:?} {n}");
            left = now;
        }
        assert_eq!(left, Vec::<String>::new());
        p.click_tab(panel).click_tab(panel);
        assert_eq!(rings(&p), Vec::<String>::new());
    }
}

// ---- 4. switching a mod that is not here yet

/// states.js 4: a mod that is not here yet can be switched, and only its own row changes.
#[test]
fn a_mod_on_its_way_can_be_switched() {
    let mut p = Page::open(Who::First);
    p.act(Action::Pending(pending(0)));
    for group in GROUPS {
        p.mods(group);
        let mods: Vec<RowView> = p.panel().rows.into_iter().filter(|r| r.shown).collect();
        for before in mods {
            let RowKey::Mod(name) = &before.key else { continue };
            let rows = p.panel().rows;
            p.switch(name);
            let after = p.mod_row(name);
            assert_eq!(on(&after), !on(&before), "{name}");
            assert_eq!(switch(&after).gain, switch(&before).gain, "{name}");
            assert!(after.coming, "{name} is still on its way");
            for (old, new) in rows.iter().zip(p.panel().rows) {
                assert!(
                    old.key == before.key || *old == new,
                    "{name} changes {:?}",
                    new.key
                );
            }
        }
    }
}

/// states.js 4: the foot line of such a mod ends with "Still downloading.", and the foot keeps room for that.
#[test]
fn the_foot_line_says_still_downloading() {
    let mut p = Page::open(Who::First);
    p.act(Action::Pending(pending(0)));
    for (panel, group) in everywhere() {
        go_to(&mut p, panel, group);
        for row in p.panel().rows.into_iter().filter(|r| r.shown) {
            let line = hint(&row);
            assert_eq!(line.ends_with(" Still downloading."), row.coming, "{line}");
            assert!(!row.coming || p.has_room_for(&line), "{line}");
        }
    }
    p.mods(Group::Qol);
    assert_eq!(
        hint(&p.mod_row("Kill sounds")),
        "The Quake announcer, in a female voice, calls first blood and kill streaks instead of the game's \
         own sounds. Nothing on the screen changes. Still downloading."
    );
    p.tab(Panel::Map);
    assert_eq!(
        hint(&p.row("light")),
        "How the streets are lit. Still downloading."
    );
}

// ---- 5. Install before all mods are here

fn assert_waits_for_the_mods(p: &Page, share: &str) {
    assert_eq!(p.state(), State::Installing);
    assert!(p.waiting());
    assert_eq!(p.heading(), "Getting the last mods");
    assert_eq!(p.sub(), "The install then starts by itself. Install later");
    assert_eq!(p.sub_links(), ["Install later"]);
    assert_eq!(p.button(), share);
    assert_eq!(p.bar(), "");
}

/// states.js 5, progress.js "the mods still on their way": pressed early, Install waits for the last mods and
/// then goes on by itself. The heading stays the same all the while and the share never falls.
#[test]
fn pressed_early_it_waits_for_the_mods() {
    let mut p = coming(setup(Who::First));
    p.go();
    assert_waits_for_the_mods(&p, "10%");
    p.hear(getting(10));
    assert_waits_for_the_mods(&p, "48%");
    p.hear(getting(6));
    assert_waits_for_the_mods(&p, "48%");
    for n in 11..=20 {
        p.hear(getting(n));
        assert_eq!(p.heading(), "Getting the last mods", "{n}");
    }
    assert_waits_for_the_mods(&p, "95%");
    assert_eq!(installs(&p.asked()), 0);
    p.hear(getting(21))
        .hear(ready(setup(Who::First)))
        .hear(Hear::Game(false));
    assert_eq!(installs(&p.asked()), 1);
    assert_eq!(p.state(), State::Installing);
    assert!(!p.waiting());
    assert_eq!(p.sub(), "Keep Deadlock closed.");
    let after = installed(&p, setup(Who::First));
    p.hear(Hear::Installed(worked(), Some(after))).wait(1000);
    assert_eq!(p.state(), State::Done);
    assert_eq!(p.button(), "Close");
}

/// states.js 5: the connection goes while Install waits. It says that nothing was changed; "Try again" waits
/// again and then installs.
#[test]
fn connection_lost_while_install_waits() {
    let mut p = coming(setup(Who::First));
    p.go().hear(getting(13)).hear(offline());
    assert_eq!(p.state(), State::Failed);
    assert_eq!(p.heading(), "No connection");
    assert_eq!(
        p.sub(),
        "8 mods are still missing. Your game was not changed.",
        "no log, nothing was installed"
    );
    assert_eq!(p.button(), "Try again");
    assert!(!p.waiting());
    assert_eq!(installs(&p.asked()), 0);

    p.go();
    assert!(p.asked().contains(&Ask::Fetch));
    assert_waits_for_the_mods(&p, "62%");
    p.hear(getting(21))
        .hear(ready(setup(Who::First)))
        .hear(Hear::Game(false));
    assert_eq!(installs(&p.asked()), 1);
    let after = installed(&p, setup(Who::First));
    p.hear(Hear::Installed(worked(), Some(after))).wait(1000);
    assert_eq!(p.state(), State::Done);
    assert_eq!(p.sub(), "Your game now has pack 6.5.0-beta.8");
}

/// states.js 5: the connection goes while the player is still picking. The tab stays open, no ring turns any
/// more, and the big button becomes "Try again". When the line is back, everything goes on with the same
/// picks.
#[test]
fn connection_lost_behind_the_window() {
    let mut p = coming(setup(Who::First));
    p.mods(Group::Fps).switch("Particle Pruning");
    p.hear(getting(13));
    assert_eq!(p.bar(), "Mods 62%");
    assert!(!rings(&p).is_empty());
    p.hear(offline());
    assert_eq!(p.state(), State::Ready);
    assert_eq!(p.heading(), "No connection");
    assert_eq!(p.sub(), "8 mods are still missing.");
    assert_eq!(p.button(), "Try again");
    assert_eq!(p.bar(), "");
    assert_eq!(p.open_panel(), Some(Panel::Mods));
    assert_eq!(rings(&p), Vec::<String>::new());

    p.go();
    assert_eq!(p.button(), "Checking");
    p.wait(700).hear(offline());
    assert_eq!(p.heading(), "Still no connection");
    assert_eq!(p.button(), "Try again");

    p.go().wait(700).hear(getting(14));
    assert_eq!(p.heading(), "Ready to install");
    assert_eq!(p.button(), "Install");
    assert_eq!(p.bar(), "Mods 67%");
    p.asked();
    p.hear(getting(21)).hear(ready(setup(Who::First)));
    assert!(!p.s().has("Particle Pruning"), "the pick is kept");
    assert_eq!(p.open_panel(), Some(Panel::Mods));
    assert!(p.asked().contains(&Ask::Check), "now it looks for updates");
    p.hear(Hear::Update(json!({"state": "checking"}), "12:41"))
        .wait(1000)
        .hear(Hear::Update(json!({"state": "current"}), "12:41"));
    assert_eq!(p.bar(), "You have the latest pack, 6.5.0-beta.8");
}

/// states.js 5: a player with an older pack in the game. The new one is not called ready while it still comes
/// in; then it is, and what was picked meanwhile and what the game has are both kept.
#[test]
fn an_older_pack_in_the_game_while_the_mods_come() {
    let mine = with(
        setup(Who::Yours),
        json!({"packInGame": "6.5.0-beta.7", "newer": true}),
    );
    let mut p = coming(mine.clone());
    p.tab(Panel::Map).pick("snow", "falling");
    assert_eq!(p.heading(), "Your setup is ready");
    assert_eq!(p.sub_links(), ["2 changes from recommended"]);
    p.hear(getting(21));
    assert_eq!(p.heading(), "Your setup is ready");
    p.hear(ready(mine));
    assert_eq!(p.heading(), "Pack 6.5.0-beta.8 is ready");
    assert_eq!(p.sub_links(), ["What's new", "2 changes from recommended"]);
    assert_eq!(p.val("snow"), "falling");
    assert_eq!(p.val("fov"), "1.8");
}

// ---- 6. the very first start

/// states.js 6: without a connection there is nothing to show but that. The big button and the round arrow
/// both try again, answer at once, and a second press meanwhile does nothing.
#[test]
fn first_start_without_a_connection() {
    let mut p = Page::empty();
    p.hear(getting(0)).hear(offline());
    assert_eq!(p.state(), State::Nonet);
    assert_eq!(p.heading(), "No connection");
    assert_eq!(p.sub(), "The first start needs one to get the mods.");
    assert_eq!(p.button(), "Try again");
    assert_eq!(p.bar(), "");
    assert!(!p.tabs_shown());
    let presses: [fn(&mut Page) -> &mut Page; 2] = [Page::go, Page::press_arrow];
    for press in presses {
        p.asked();
        press(&mut p);
        assert_eq!(p.button(), "Checking");
        press(&mut p);
        assert_eq!(count(&p.asked(), |a| *a == Ask::Fetch), 1);
        p.wait(700).hear(offline());
        assert_eq!(p.heading(), "Still no connection");
        assert_eq!(p.button(), "Try again");
    }
    p.go()
        .wait(700)
        .hear(getting(0))
        .hear(getting(2))
        .hear(view(setup(Who::First)))
        .hear(getting(2));
    assert_eq!(p.state(), State::Ready);
    assert_eq!(p.heading(), "Ready to install");
    assert_eq!(p.button(), "Install");
    assert!(p.tabs_shown());
}

/// states.js 6: "Try again" answers so fast that nobody could read "Checking": the word stays for a moment.
#[test]
fn an_answer_that_comes_at_once_does_not_flicker() {
    let mut p = Page::empty();
    p.hear(getting(0)).hear(offline());
    p.go().hear(offline()).wait(200);
    assert_eq!(p.button(), "Checking");
    p.wait(700);
    assert_eq!(p.heading(), "Still no connection");
}

/// states.js 6: until the setup can be read, the big button shows how far the download is. Then the window
/// can be used, and the title bar says how far the rest is.
#[test]
fn first_start_shows_the_download() {
    let mut p = Page::empty();
    p.hear(getting(0)).hear(getting(1));
    assert_eq!(p.state(), State::Getting);
    assert_eq!(p.heading(), "Getting the mods");
    assert_eq!(p.sub(), "Only the first time, about 20 MB.");
    assert_eq!(p.button(), "5%");
    assert_eq!(p.bar(), "");
    p.hear(getting(2)).hear(view(setup(Who::First))).hear(getting(2));
    assert_eq!(p.state(), State::Ready);
    assert_eq!(p.heading(), "Ready to install");
    assert_eq!(p.button(), "Install");
    assert_eq!(p.bar(), "Mods 10%");
}

// ---- 7. what's new

fn entry(name: &str, version: &str, lines: &[&str]) -> Entry {
    Entry {
        name: name.into(),
        version: version.into(),
        new: false,
        lines: lines.iter().map(|l| l.to_string()).collect(),
    }
}

/// The changed mods, as "What's new" lists them.
fn changed_mods(news: std::ops::Range<usize>) -> Vec<Entry> {
    let all = [
        entry(
            "HUD++",
            "v4",
            &[
                "Works with the newest Deadlock update.",
                "The unit frames are right again at 4:3.",
            ],
        ),
        entry(
            "Particle Pruning",
            "v3",
            &["Works with the newest Deadlock update."],
        ),
        entry("Smooth soul orb glow", "v2", &["Uses fewer particles."]),
    ];
    all[news].to_vec()
}

/// states.js 7: "What's new" lists only what the next install brings: the changed mods with all their lines,
/// then the pack's own versions since the one in the game. The link shuts it again.
#[test]
fn whats_new_lists_what_the_install_brings() {
    let versions = [
        entry("Pack", "6.5.0-beta.10", &["Smoother frames on the new map."]),
        entry(
            "Pack",
            "6.5.0-beta.9",
            &["HUD++ no longer stops the newest Deadlock at the start."],
        ),
    ];
    for (pack, news, since) in [
        ("6.5.0-beta.8", 0..3, &versions[2..]),
        ("6.5.0-beta.8", 0..1, &versions[2..]),
        ("6.5.0-beta.9", 0..1, &versions[1..]),
        ("6.5.0-beta.10", 0..3, &versions[..]),
    ] {
        let mut p = Page::open(Who::Yours);
        p.arrives(newer(setup(Who::Yours), pack, news.clone()), "12:41");
        p.press("What's new");
        assert_eq!(p.open_panel(), Some(Panel::Changes));
        let want = [changed_mods(news), since.to_vec()].concat();
        assert_eq!(p.entries(), want, "{pack}");
        p.press("What's new");
        assert_eq!(p.open_panel(), None);
    }
}

/// states.js 7: the panel behind the title shows the newest version of the app and of the pack; the older
/// ones come with "Earlier versions".
#[test]
fn earlier_versions_are_behind_a_link() {
    let mut p = Page::open(Who::Yours);
    p.arrives(newer(setup(Who::Yours), "6.5.0-beta.9", 0..1), "12:41");
    p.press_title();
    let packs = |p: &Page| -> Vec<String> {
        let all = p.entries().into_iter().filter(|e| e.name == "Pack");
        all.map(|e| e.version).collect()
    };
    assert_eq!(packs(&p), ["6.5.0-beta.9"]);
    p.press("Earlier versions");
    assert_eq!(packs(&p), ["6.5.0-beta.9", "6.5.0-beta.8", "6.5.0-beta.7"]);
}

/// states.js 7: a mod the player's pack did not have is marked "New", and names and texts of the pack stay
/// plain text.
#[test]
fn a_new_mod_is_marked_and_names_stay_text() {
    let mut new = newer(setup(Who::Yours), "6.5.0-beta.8", 0..0);
    new["mods"].as_array_mut().unwrap().push(json!({
        "name": "Brand <b>new", "group": "qol", "tip": "x", "fps": "", "tab": "mods", "about": "",
        "start": true, "recommended": true, "at": [],
    }));
    new["whatsNew"] = json!([{"name": "Brand <b>new", "version": "1", "lines": ["<i>x</i>"]}]);
    let mut p = Page::open(Who::Yours);
    p.arrives(new, "12:41");
    assert_eq!(p.heading(), "Brand <b>new v1 is ready");
    assert_eq!(p.bar(), "Brand <b>new v1 downloaded");
    p.press("What's new");
    let want = Entry {
        new: true,
        ..entry("Brand <b>new", "v1", &["<i>x</i>"])
    };
    assert_eq!(p.entries(), [want]);
}

/// states.js 7: mods changed and the pack's version did not. One mod is called by its name when that is
/// short, others are counted; the version the player has already is never called new.
#[test]
fn updated_mods_of_the_same_pack() {
    for (news, heading, bar, done) in [
        (
            0..1,
            "HUD++ v4 is ready",
            "HUD++ v4 downloaded",
            "Your game now has HUD++ v4",
        ),
        (
            2..3,
            "1 mod update is ready",
            "1 mod update downloaded",
            "Your game now has the latest mods",
        ),
        (
            0..3,
            "3 mod updates are ready",
            "3 mod updates downloaded",
            "Your game now has the latest mods",
        ),
    ] {
        let new = newer(setup(Who::Yours), "6.5.0-beta.8", news);
        let mut p = Page::open(Who::Yours);
        p.arrives(new.clone(), "12:41");
        assert_eq!(p.heading(), heading);
        assert_eq!(p.bar(), bar);
        p.press_title();
        let updates = p.says("Updates").unwrap();
        assert_eq!(
            updates,
            format!("{bar} at 12:41. Not in your game until you press Install.")
        );
        look_again(&mut p, "12:45");
        assert_eq!(p.bar(), "The latest mods are downloaded");
        assert_eq!(p.heading(), heading, "still waiting");
        let after = installed(&p, new);
        p.install(after, worked());
        assert_eq!(p.state(), State::Done);
        assert_eq!(p.sub(), done);
        p.press("Change something");
        assert_eq!(p.heading(), "Your setup is ready", "nothing waits any more");
    }
}

/// states.js 7: the server only had an older answer. That is not "the latest": it says when it was last sure,
/// or when to try again.
#[test]
fn an_older_answer_from_the_server() {
    let stale = || Hear::Update(json!({"state": "current", "stale": true}), "12:46");
    let mut p = Page::open(Who::Yours);
    p.hear(Hear::Update(json!({"state": "current"}), "12:41"));
    p.hear(stale());
    assert_eq!(p.bar(), "Last checked at 12:41");
    p.press_title();
    assert_eq!(
        p.says("Updates").as_deref(),
        Some("GitHub gave an older answer. Last checked at 12:41.")
    );

    let mut p = Page::open(Who::Yours);
    p.hear(stale());
    assert_eq!(p.bar(), "Try again in 5 minutes");
    p.press_title();
    assert_eq!(
        p.says("Updates").as_deref(),
        Some("GitHub gave an older answer. Try again in five minutes.")
    );
}

// ---- 8. a pack has arrived

/// states.js 8: a pack comes in, also in the place of one that was waiting already, and whatever tab is open.
/// The heading and the title bar name its version, the tab stays, and the title bar falls silent after some
/// seconds.
#[test]
fn an_arrived_pack_is_named() {
    let waiting = || newer(setup(Who::Yours), "6.5.0-beta.9", 0..1);
    for (start, before, pack, news, tab) in [
        (
            setup(Who::Yours),
            "Your setup is ready",
            "6.5.0-beta.9",
            0..1,
            None,
        ),
        (
            waiting(),
            "Pack 6.5.0-beta.9 is ready",
            "6.5.0-beta.10",
            0..3,
            None,
        ),
        (
            setup(Who::Yours),
            "Your setup is ready",
            "6.5.0-beta.9",
            0..1,
            Some(Panel::Map),
        ),
        (
            waiting(),
            "Pack 6.5.0-beta.9 is ready",
            "6.5.0-beta.10",
            0..3,
            Some(Panel::Mods),
        ),
    ] {
        let mut p = Page::with(start);
        if let Some(tab) = tab {
            p.tab(tab);
        }
        assert_eq!(p.heading(), before);
        p.arrives(newer(setup(Who::Yours), pack, news), "12:41");
        assert_eq!(p.heading(), format!("Pack {pack} is ready"));
        assert_eq!(p.bar(), format!("Pack {pack} downloaded"));
        assert_eq!(p.open_panel(), tab);
        p.wait(5000);
        assert_eq!(p.bar(), format!("Pack {pack} downloaded"));
        p.wait(2000);
        assert_eq!(p.bar(), "");
        assert_eq!(p.heading(), format!("Pack {pack} is ready"), "that stays");
    }
}

/// states.js 8, updates.js 2: downloaded is not installed. The panel behind the title and the round arrow say
/// so until the install, and after it nothing waits any more.
#[test]
fn downloaded_is_not_installed() {
    for (pack, news) in [("6.5.0-beta.9", 0..1), ("6.5.0-beta.10", 0..3)] {
        let new = newer(setup(Who::Yours), pack, news);
        let mut p = Page::open(Who::Yours);
        p.arrives(new.clone(), "12:41").press_title();
        assert_eq!(
            p.says("Updates").unwrap(),
            format!(
                "Pack {pack} downloaded at 12:41. Your game has pack 6.5.0-beta.8 until you press Install."
            )
        );
        look_again(&mut p, "12:45");
        assert_eq!(p.bar(), format!("Pack {pack} is the latest"));
        assert_eq!(p.heading(), format!("Pack {pack} is ready"), "still waiting");
        let after = installed(&p, new);
        p.install(after, worked());
        assert_eq!(p.sub(), format!("Your game now has pack {pack}"));
        let links = p.panel_links();
        for link in ["Your old files are in the backup", "Change something"] {
            assert!(links.iter().any(|l| l == link), "{link} in {links:?}");
        }
        p.press("Change something");
        assert_eq!(p.heading(), "Your setup is ready");
        look_again(&mut p, "12:50");
        assert_eq!(p.bar(), format!("You have the latest pack, {pack}"));
        p.press_title();
        assert_eq!(
            p.says("Updates").unwrap(),
            format!("Nothing newer than pack {pack}, checked at 12:50.")
        );
    }
}

/// states.js 8: a pack that comes in on the finished screen does not take that screen away. The title bar
/// offers it with a link.
#[test]
fn a_pack_arrives_on_the_finished_screen() {
    let mut p = Page::open(Who::Yours);
    let after = installed(&p, setup(Who::Yours));
    p.install(after.clone(), worked());
    p.arrives(newer(after, "6.5.0-beta.10", 0..1), "12:41");
    assert_eq!(p.state(), State::Done);
    assert_eq!(p.heading(), "Ready to play");
    assert_eq!(p.bar(), "Pack 6.5.0-beta.10 is ready");
    p.press("Pack 6.5.0-beta.10 is ready");
    assert_eq!(p.state(), State::Ready);
    assert_eq!(p.heading(), "Pack 6.5.0-beta.10 is ready");
    assert_eq!(p.bar(), "Pack 6.5.0-beta.10 downloaded");
}

/// After parity, 1: the finished screen is about what was installed, also when a newer pack arrives there. The page
/// took that pack's name.
#[test]
#[ignore = "after parity: the finished screen names the pack in the game"]
fn after_parity_the_finished_screen_keeps_its_pack() {
    let mut p = Page::open(Who::Yours);
    let after = installed(&p, setup(Who::Yours));
    p.install(after.clone(), worked());
    p.arrives(newer(after, "6.5.0-beta.9", 0..1), "12:41");
    assert_eq!(p.state(), State::Done);
    assert_eq!(p.sub(), "Your game now has pack 6.5.0-beta.8");
}

/// The three changed mods of the made-up PC are what the tests above expect of "What's new".
#[test]
fn the_expected_news_is_what_the_engine_sends() {
    let sent = changed();
    for (sent, want) in sent.as_array().unwrap().iter().zip(changed_mods(0..3)) {
        assert_eq!(sent["name"], json!(want.name));
        assert_eq!(format!("v{}", sent["version"].as_str().unwrap()), want.version);
        assert_eq!(sent["lines"], json!(want.lines));
    }
}
