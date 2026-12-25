//! From share.js (app 1.3.0): a setup as a line of text. "Copy setup" and "Paste setup" at the end of "Full
//! list", what a pasted one would change, "Use this setup" and the way back. How the text is made and read is
//! a matter of its own (share codes); the ones below were made by the page, as the page's own check made
//! them.
//! Left to the window's own tests: what stands side by side, that nothing moves, a paste into a number box,
//! where the focus is after a key, the real Ctrl+V.

use crate::finished::after_install;
use crate::page::{Ask, Hear, Page};
use crate::pc::{Who, setup, with};
use dlpack_model::view::Control;
use dlpack_model::{Action, Group, Panel, State};
use serde_json::{Value, json};

/// The setup of this name in codes.txt.
pub fn code(name: &str) -> &'static str {
    let mut lines = include_str!("codes.txt").lines();
    let found = lines.find(|l| l.split_once(": ").is_some_and(|(n, _)| n == name));
    assert!(found.is_some(), "codes.txt has no {name}");
    lines.next().unwrap().trim()
}

/// What no code ever changes, as the last line says it.
pub const REST: &str = "Resolution, processor type, IAD keybind, 4:3 menu fixes, your own mods";
const SHAPE: &str = "4:3 menu fixes";

/// "Paste setup" in "Full list", with this text in the clipboard. None: Windows does not let the app read it.
pub fn paste_setup(p: &mut Page, text: Option<&str>) {
    p.tab(Panel::Full);
    p.asked();
    p.press("Paste setup");
    assert!(p.asked().contains(&Ask::Paste), "the clipboard is read");
    p.paste(text);
    assert_eq!(p.open_panel(), Some(Panel::Paste));
}

/// Every line of a setup that can be used, by its label. A label that is not named here must not be there.
pub fn assert_changes(p: &Page, lines: &[(&str, &str)]) {
    for label in ["Settings", "On", "Off", "Left out", "Stays as it is"] {
        let want = lines.iter().find(|l| l.0 == label).map(|l| l.1);
        assert_eq!(p.says(label).as_deref(), want, "{label}");
    }
}

fn assert_offered(p: &Page, lines: &[(&str, &str)]) {
    assert_eq!(p.lines().first().map(String::as_str), Some("This setup changes"));
    assert_changes(p, lines);
    assert_eq!(p.panel_links(), ["Use this setup", "Leave it"]);
}

fn assert_vals(p: &Page, vals: &[(&str, &str)]) {
    for (id, v) in vals {
        assert_eq!(p.val(id), *v, "{id}");
    }
}

fn can_go_back(p: &mut Page) -> bool {
    p.tab(Panel::Full);
    p.panel_links().iter().any(|l| l == "Put mine back")
}

// ---- 1. where it is

/// share.js 1: nothing about sharing on the tabs with rows.
#[test]
fn no_sharing_on_the_tabs_with_rows() {
    let mut p = Page::open(Who::Mine);
    for panel in Panel::TABS {
        p.tab(panel);
        for row in p.panel().rows {
            let offered = row.name.contains("setup")
                || matches!(&row.control, Control::Aside(t) if t.contains("setup"));
            assert!(!offered, "{panel:?}: {row:?}");
        }
    }
}

/// share.js 1: the two links are the last line of "Full list".
#[test]
fn the_last_line_of_the_full_list() {
    let mut p = Page::open(Who::Mine);
    p.tab(Panel::Full);
    let last = p.lines().last().cloned().unwrap_or_default();
    assert!(last.starts_with("Share"), "{last}");
    assert!(
        p.panel_links()
            .ends_with(&["Copy setup".into(), "Paste setup".into()])
    );
}

// ---- 2. copying

/// The link that copies, whatever it says right now: the one before "Paste setup".
fn copy_link(p: &Page) -> String {
    let links = p.panel_links();
    let at = links
        .iter()
        .position(|l| l == "Paste setup")
        .expect("Paste setup");
    links[at - 1].clone()
}

/// share.js 2: a click puts one line of letters and digits into the clipboard, short enough for a chat, and
/// changes no pick.
#[test]
fn copying_gives_one_line_for_a_chat() {
    let mut p = Page::open(Who::Mine);
    let before = p.s().clone();
    p.tab(Panel::Full).press("Copy setup");
    let asked = p.asked();
    let code = asked.iter().find_map(|a| match a {
        Ask::Copy(text) => Some(text.clone()),
        _ => None,
    });
    let code = code.expect("a text for the clipboard");
    let rest = code.strip_prefix("DLP1").expect("it starts with DLP1");
    assert!((60..=130).contains(&rest.len()), "{code}");
    assert!(rest.chars().all(|c| c.is_ascii_alphanumeric()), "{code}");
    assert_eq!(p.s(), &before);
    p.hear(Hear::Copied(true));
    p.press("Paste setup").paste(Some(&code));
    assert_eq!(
        p.says("Paste setup").as_deref(),
        Some("You already have this setup picked.")
    );
}

/// share.js 2: the link says "Copied" for a moment, longer when it is pressed again, and "Not copied" when
/// Windows refuses.
#[test]
fn the_link_answers_for_a_moment() {
    let mut p = Page::open(Who::Mine);
    p.tab(Panel::Full).press("Copy setup").hear(Hear::Copied(true));
    assert_eq!(copy_link(&p), "Copied");
    p.wait(1000).press("Copied").hear(Hear::Copied(true)).wait(900);
    assert_eq!(copy_link(&p), "Copied", "pressed again: from the start");
    p.wait(900);
    assert_eq!(copy_link(&p), "Copy setup");
    p.press("Copy setup").hear(Hear::Copied(false));
    assert_eq!(copy_link(&p), "Not copied");
    p.wait(1600);
    assert_eq!(copy_link(&p), "Copy setup");
}

// ---- 3. nothing to use

/// share.js 3: the own setup, with words around it, is recognised, and "Close" leads back to the list.
#[test]
fn the_own_setup_is_recognised() {
    let mut p = Page::open(Who::Mine);
    let before = p.s().clone();
    paste_setup(&mut p, Some(&format!("look: {}", code("own"))));
    assert_eq!(
        p.says("Paste setup").as_deref(),
        Some("You already have this setup picked.")
    );
    assert_eq!(p.panel_links(), ["Close"]);
    p.press("Close");
    assert_eq!(p.open_panel(), Some(Panel::Full));
    assert_eq!(p.s(), &before);
}

/// share.js 3: what is no whole setup says why. "Try again" is only there where it helps, and reads the
/// clipboard again.
#[test]
fn what_is_no_setup_says_why() {
    const NONE: &str = "There is no setup in the clipboard. Copy the line your friend sent, then try again.";
    const CUT: &str = "This setup is incomplete. Copy the whole line again.";
    let cut = &code("own")[..code("own").len() - 3];
    let mistyped = format!("{}Q{}Q", &code("own")[..40], &code("own")[41..]);
    let later = format!("DLP2{}", &code("own")[4..]);
    let mut p = Page::open(Who::Mine);
    let before = p.s().clone();
    for (text, says, again) in [
        (Some("hello"), NONE, true),
        (Some(""), NONE, true),
        (Some(cut), CUT, true),
        (Some(&mistyped), CUT, true),
        (
            Some(&later),
            "This setup is from a newer app. Update the app first.",
            false,
        ),
        (None, "Press Ctrl+V to paste the setup.", false),
    ] {
        paste_setup(&mut p, text);
        assert_eq!(p.says("Paste setup").as_deref(), Some(says));
        assert_eq!(
            p.panel_links().contains(&"Try again".to_string()),
            again,
            "{says}"
        );
        if again {
            p.asked();
            p.press("Try again");
            assert!(p.asked().contains(&Ask::Paste), "{says}");
            p.paste(Some("x"));
            assert_eq!(p.says("Paste setup").as_deref(), Some(NONE));
        }
    }
    assert_eq!(p.s(), &before, "none of this touches the picks");
}

// ---- 4. and 5. a friend's setup

const FRIEND_LINES: [(&str, &str); 3] = [
    (
        "Settings",
        "Outline width from 1x to 2x | Lighting from Project Sol to Brighter | \
         Field of view from 1.8 to 2.12 | Preset from Competitive to Balanced | Hero voices from 100% to 50%",
    ),
    ("Off", "Low detail map, Hideout fix, HUD++, Vindicta scope"),
    ("Stays as it is", REST),
];

/// share.js 4: a friend's setup says line by line what it would change and what stays. Until "Use this setup"
/// nothing is picked, and "Leave it" leads back to the list.
#[test]
fn a_friends_setup_is_only_shown() {
    let mut p = Page::open(Who::Mine);
    let before = p.s().clone();
    paste_setup(
        &mut p,
        Some(&format!("take mine \"{}\" its good", code("friend"))),
    );
    assert_offered(&p, &FRIEND_LINES);
    assert_eq!(p.s(), &before);
    p.press("Leave it");
    assert_eq!(p.open_panel(), Some(Panel::Full));
    assert_eq!(p.s(), &before);
}

/// share.js 5: "Use this setup" picks it and keeps the list. It is not installed yet; the player's
/// resolution, keybind, processor type and 4:3 mod stay.
#[test]
fn use_this_setup_picks_it() {
    let mut p = Page::open(Who::Mine);
    let was = p.model.was.clone();
    paste_setup(&mut p, Some(code("friend")));
    p.press("Use this setup");
    assert_eq!(
        p.lines().first().map(String::as_str),
        Some("Picked. Now press Install")
    );
    assert_changes(&p, &FRIEND_LINES);
    assert_eq!(p.panel_links(), ["Put mine back"]);
    let picked = [
        ("light", "brighter"),
        ("thick", "2"),
        ("fov", "2.12"),
        ("textures", "2"),
        ("filter", "a4"),
    ];
    let switched = [("voice", "50"), ("low", "off"), ("hide", "off")];
    assert_vals(&p, &picked);
    assert_vals(&p, &switched);
    assert!(!p.s().has("HUD++") && !p.s().has("Vindicta scope"));
    assert_vals(&p, &[("res", "keep"), ("bind", "on"), ("cpu", "auto")]);
    assert!(p.s().has(SHAPE));
    assert_eq!((p.state(), &p.model.was), (State::Ready, &was), "not installed");
}

/// share.js 5: "Put mine back" brings every pick back and offers the setup again.
#[test]
fn put_mine_back_offers_it_again() {
    let mut p = Page::open(Who::Mine);
    let before = p.s().clone();
    paste_setup(&mut p, Some(code("friend")));
    p.press("Use this setup").press("Put mine back");
    assert_eq!(p.s(), &before);
    assert_offered(&p, &FRIEND_LINES);
}

/// share.js 5: the way back is in "Full list", too. What the setup had changed comes back, also when it was
/// changed again since; a resolution picked meanwhile stays. It is there once.
#[test]
fn put_mine_back_from_the_full_list() {
    let mut p = Page::open(Who::Mine);
    paste_setup(&mut p, Some(code("friend")));
    p.press("Use this setup");
    p.tab(Panel::Graphics).type_fov("2.9").pick("res", "1440x1080");
    assert!(can_go_back(&mut p));
    p.press("Put mine back");
    assert_vals(&p, &[("fov", "1.8"), ("light", "sol"), ("res", "1440x1080")]);
    assert!(p.s().has("HUD++"));
    assert_eq!(p.open_panel(), Some(Panel::Paste), "and shows the setup again");
    assert!(!can_go_back(&mut p), "only once");
}

// ---- 6. several, and what else puts picks aside

/// share.js 6: two setups tried one after the other: the second counts, and "mine" is what was there before
/// both.
#[test]
fn mine_is_from_before_the_first_of_two() {
    let mut p = Page::open(Who::Mine);
    let before = p.s().clone();
    paste_setup(&mut p, Some(code("try one")));
    p.press("Use this setup");
    paste_setup(&mut p, Some(code("try two")));
    assert_offered(
        &p,
        &[
            (
                "Settings",
                "Outline width from 1x to 2x | Field of view from 2.2 to 2.3 | Hero voices from 25% to 100%",
            ),
            ("Off", "Kill sounds"),
            ("Stays as it is", REST),
        ],
    );
    p.press("Use this setup");
    assert_vals(&p, &[("voice", "100"), ("fov", "2.3")]);
    p.press("Put mine back");
    assert_eq!(p.s(), &before);
}

/// share.js 6: after "Use everything recommended" in between, mine still comes back.
#[test]
fn mine_comes_back_after_everything_recommended() {
    let mut p = Page::open(Who::Mine);
    paste_setup(&mut p, Some(code("try two")));
    p.press("Use this setup")
        .press("2 changes from recommended")
        .press("Use everything recommended");
    assert_vals(&p, &[("fov", "2.3"), ("thick", "1")]);
    assert!(can_go_back(&mut p));
    p.press("Put mine back");
    assert_vals(&p, &[("fov", "1.8"), ("thick", "1")]);
    assert!(p.s().has("Kill sounds"));
}

/// share.js 6: installed is installed: there is nothing to put back any more.
#[test]
fn after_an_install_nothing_is_put_back() {
    let mut p = Page::open(Who::Mine);
    paste_setup(&mut p, Some(code("try two")));
    p.press("Use this setup");
    assert!(can_go_back(&mut p));
    let after = after_install(&p, &setup(Who::Mine));
    p.install(after, json!({"ok": true, "title": "", "why": "", "notes": []}));
    assert_eq!(p.state(), State::Done);
    p.press("Change something");
    assert!(!can_go_back(&mut p));
}

/// share.js 6: picks that "Use everything recommended" had put aside before are still there after a setup was
/// tried and taken back.
#[test]
fn picks_put_aside_before_are_kept() {
    let mut p = Page::open(Who::Mine);
    p.press("2 changes from recommended")
        .press("Use everything recommended");
    let recommended = p.s().clone();
    paste_setup(&mut p, Some(code("wide outlines")));
    assert_offered(
        &p,
        &[
            ("Settings", "Outline width from 1x to 2x"),
            ("Stays as it is", REST),
        ],
    );
    p.press("Use this setup").press("Put mine back");
    assert_eq!(p.s(), &recommended);
    p.press("0 changes from recommended");
    assert_eq!(
        p.says("Your old picks").as_deref(),
        Some("Snow None, recommended On the ground | Field of view 1.8, recommended 1.9 to 2.5")
    );
    p.press("Put mine back");
    assert_vals(&p, &[("fov", "1.8"), ("snow", "off")]);
}

// ---- 7. what can't be taken over

/// share.js 7: picks of a newer pack are counted and said to be from there. A row whose choice this pack does
/// not have stays as it is, by its name.
#[test]
fn picks_of_a_newer_pack_are_left_out() {
    let mut p = Page::open(Who::Mine);
    paste_setup(&mut p, Some(code("newer pack")));
    assert_offered(
        &p,
        &[
            ("Settings", "Field of view from 1.8 to 2"),
            (
                "Left out",
                "3 picks from the newer pack 6.6.0. Yours is 6.5.0-beta.8.",
            ),
            (
                "Stays as it is",
                "Outline width, resolution, processor type, IAD keybind, 4:3 menu fixes, your own mods",
            ),
        ],
    );
}

/// share.js 7: a mod that is gone from the pack, and the rest is what is picked already.
#[test]
fn a_mod_that_is_gone_is_left_out() {
    let mut p = Page::open(Who::Mine);
    paste_setup(&mut p, Some(code("gone mod")));
    assert_eq!(
        p.says("Paste setup").as_deref(),
        Some("You already have the rest of this setup picked.")
    );
    assert_eq!(
        p.says("Left out").as_deref(),
        Some("1 pick your pack doesn't have.")
    );
    assert_eq!(p.panel_links(), ["Close"]);
}

/// share.js 7: mods the code says nothing about stay: up to four by name, more are counted.
#[test]
fn what_the_code_does_not_know_stays() {
    for (code, first) in [
        (code("without two"), "Sound update cap, HUD++"),
        (code("without eight"), "8 picks that are not in this setup"),
    ] {
        let mut p = Page::open(Who::Mine);
        paste_setup(&mut p, Some(code));
        let stays =
            format!("{first}, resolution, processor type, IAD keybind, 4:3 menu fixes, your own mods");
        assert_offered(
            &p,
            &[
                ("Settings", "Field of view from 1.8 to 2"),
                ("Stays as it is", &stays),
            ],
        );
    }
}

/// share.js 7: Project Sol where it can't be picked is left out and says so, without a word about its
/// colours.
#[test]
fn no_project_sol_on_this_pc() {
    let mut setup = with(setup(Who::Mine), json!({"sol": false}));
    setup["choices"]["light"] = json!("game");
    let mut p = Page::with(setup);
    paste_setup(&mut p, Some(code("sol")));
    assert_offered(
        &p,
        &[
            ("Settings", "Field of view from 1.8 to 2"),
            ("Left out", "Project Sol can't be picked on this PC right now."),
            (
                "Stays as it is",
                "Lighting, resolution, processor type, IAD keybind, 4:3 menu fixes, your own mods",
            ),
        ],
    );
    p.press("Use this setup");
    assert_vals(&p, &[("light", "game"), ("fov", "2")]);
}

/// share.js 7: when Project Sol is not in the game yet, it says that it is a large download.
#[test]
fn project_sol_says_that_it_is_a_download() {
    let mut p = Page::open(Who::First);
    paste_setup(&mut p, Some(code("sol for first")));
    assert_offered(
        &p,
        &[
            (
                "Settings",
                "Lighting from Brighter to Project Sol, a download of 1 GB | \
                 Sol colours from Sol's own to Vibrant",
            ),
            (
                "Stays as it is",
                "Resolution, processor type, IAD keybind, 4:3 menu fixes, FPS limit, your own mods",
            ),
        ],
    );
}

// ---- 8. a first install

/// share.js 8: the 4:3 mod goes on following the player's own resolution, whatever the code was made with,
/// also after "Put mine back". It stays a first install.
#[test]
fn the_shape_mod_goes_on_following_the_resolution() {
    let mut p = Page::open(Who::First);
    paste_setup(&mut p, Some(code("shape on")));
    assert_eq!(p.says("On").as_deref(), Some("Kill sounds"));
    p.press("Use this setup");
    assert!(!p.s().has(SHAPE), "off at 16:9");
    p.tab(Panel::Graphics).pick("res", "1440x1080");
    assert!(p.s().has(SHAPE), "on at 4:3");
    p.tab(Panel::Full).press("Put mine back");
    assert!(p.s().has(SHAPE));
    assert_vals(&p, &[("fov", "2.4"), ("res", "1440x1080")]);
    assert!(p.s().fresh);
}

// ---- 9. Ctrl+V

/// share.js 9: Ctrl+V on any tab opens what it would change. Escape leads back to that tab without a pick;
/// from no tab, or from a panel that is no tab, it closes.
#[test]
fn ctrl_v_anywhere_and_escape_back() {
    let mut p = Page::open(Who::Mine);
    let before = p.s().clone();
    for from in [Some(Panel::Map), Some(Panel::Full), None] {
        if let Some(open) = p.open_panel() {
            p.click_tab(open);
        }
        if let Some(panel) = from {
            p.tab(panel);
        }
        p.paste(Some(code("voices")));
        assert_offered(
            &p,
            &[
                ("Settings", "Hero voices from 100% to 25%"),
                ("Stays as it is", REST),
            ],
        );
        p.escape();
        assert_eq!(p.open_panel(), from);
        assert_eq!(p.s(), &before);
    }
    p.press("2 changes from recommended");
    assert_eq!(p.open_panel(), Some(Panel::Plan));
    p.paste(Some(code("voices"))).escape();
    assert_eq!(p.open_panel(), None, "from another panel: closed");
}

/// share.js 9: not during an install.
#[test]
fn nothing_is_pasted_during_an_install() {
    let mut p = Page::open(Who::Mine);
    p.go().hear(Hear::Game(false)).paste(Some(code("voices")));
    assert_eq!((p.state(), p.open_panel()), (State::Installing, None));
}

/// share.js 9: on the finished screen a pasted setup opens over the choices, and Escape closes it.
#[test]
fn pasted_on_the_finished_screen() {
    let mut p = Page::open(Who::Mine);
    let after = after_install(&p, &setup(Who::Mine));
    p.install(after, json!({"ok": true, "title": "", "why": "", "notes": []}));
    p.paste(Some(code("voices")));
    assert_eq!((p.state(), p.open_panel()), (State::Ready, Some(Panel::Paste)));
    assert_eq!(p.heading(), "The pack is in your game");
    p.escape();
    assert_eq!(p.open_panel(), None);
}

// ---- 10. the first start, no game, a new pack, names

/// share.js 10: while there is no pack yet, no connection or no game, nothing opens.
#[test]
fn nothing_is_pasted_before_there_is_a_pack_and_a_game() {
    let getting =
        json!({"state": "getting", "share": 0.05, "size": 19_900_000, "pending": [], "view": false});
    for (first, state) in [
        (getting, State::Getting),
        (json!({"state": "offline"}), State::Nonet),
    ] {
        let mut p = Page::empty();
        p.hear(Hear::Fetch(first, None)).paste(Some(code("voices")));
        assert_eq!((p.state(), p.open_panel()), (state, None));
    }
    let mut p = Page::with(with(setup(Who::Mine), json!({"found": false})));
    p.paste(Some("x"));
    assert_eq!((p.state(), p.open_panel()), (State::Lost, None));
}

/// share.js 10: a setup that was used while the last mods were still coming stays when they are here, and so
/// does the way back.
#[test]
fn the_last_mods_keep_the_picks_and_the_way_back() {
    let mut p = Page::empty();
    let getting = |share: f64| {
        let pending = ["HUD++", "Particle Pruning"];
        let state =
            json!({"state": "getting", "share": share, "size": 19_900_000, "pending": pending, "view": true});
        Hear::Fetch(state, None)
    };
    p.hear(getting(0.1));
    p.hear(Hear::Fetch(json!({"state": "view"}), Some(setup(Who::Mine))));
    p.hear(getting(0.5));
    paste_setup(&mut p, Some(code("voices without hud")));
    p.press("Use this setup");
    p.hear(Hear::Fetch(json!({"state": "ready"}), Some(setup(Who::Mine))));
    assert_vals(&p, &[("voice", "25")]);
    assert!(!p.s().has("HUD++"));
    assert_eq!(p.panel_links(), ["Put mine back"]);
    p.press("Put mine back");
    assert_vals(&p, &[("voice", "100")]);
    assert!(p.s().has("HUD++") && !p.s().fresh);
}

/// share.js 10: a new pack arrives while a pasted setup is open: it is read again, with what that pack has.
#[test]
fn a_new_pack_reads_the_pasted_setup_again() {
    let mut p = Page::open(Who::Mine);
    paste_setup(&mut p, Some(code("new mod")));
    assert_offered(
        &p,
        &[
            ("Settings", "Hero voices from 100% to 25%"),
            (
                "Left out",
                "1 pick from the newer pack 6.6.0. Yours is 6.5.0-beta.8.",
            ),
            ("Stays as it is", REST),
        ],
    );
    let scope = named("New scope", false);
    let mut new = with(setup(Who::Mine), json!({"pack": "6.6.0", "newer": true}));
    new["mods"].as_array_mut().expect("mods").push(scope);
    p.arrives(new, "10:00");
    assert_eq!(p.open_panel(), Some(Panel::Paste));
    assert_offered(
        &p,
        &[
            ("Settings", "Hero voices from 100% to 25%"),
            ("On", "New scope"),
            ("Stays as it is", REST),
        ],
    );
}

/// share.js 10: the same when something was picked since: it says what the setup changes against the picks of
/// now.
#[test]
fn a_pasted_setup_is_compared_with_the_picks_of_now() {
    let mut p = Page::open(Who::Mine);
    p.tab(Panel::Sound).act(Action::Slide {
        id: "voice".into(),
        step: 1,
    });
    paste_setup(&mut p, Some(code("voices")));
    assert_eq!(p.says("Settings").as_deref(), Some("Hero voices from 50% to 25%"));
}

/// A mod for the pack's list, as the engine describes one.
fn named(name: &str, start: bool) -> Value {
    json!({"name": name, "group": Group::Qol.id(), "tip": "", "fps": "", "tab": "mods", "about": "",
        "start": start, "recommended": null, "at": []})
}

/// share.js, the last part: names from the pack stay plain text.
#[test]
fn names_stay_plain_text() {
    let mut setup = setup(Who::Mine);
    let name = "<img src=x>";
    setup["mods"]
        .as_array_mut()
        .expect("mods")
        .push(named(name, false));
    setup["choices"]["mods"][name] = json!(false);
    let mut p = Page::with(setup);
    paste_setup(&mut p, Some(code("odd name")));
    assert_offered(&p, &[("On", name), ("Stays as it is", REST)]);
}
