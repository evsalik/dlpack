//! From tabs.js (app 1.2.0): the kinds of mod as tabs with a dot, "Full list" as the last tab, the changes
//! from what is recommended on their own, and the earlier versions in one list.
//! Left to the window's own tests: that nothing in the strip moves, sizes and gaps, the line under a tab, the
//! longest list, the scrolling of the versions (all T2), and every check of the ring around what has the
//! focus (T3).

use crate::page::{Page, against, on, words};
use crate::pc::{Who, changed, setup, with};
use dlpack_model::view::RowKey;
use dlpack_model::{Action, Group, Panel};
use serde_json::{Value, json};

const MINE: &str = "Sol version 1.1, recommended 1.2 | Snow None, recommended On the ground | \
    Field of view 1.75, recommended 1.9 to 2.5 | Draw distance Game's own, recommended 6000 | \
    Off Sound update cap";

/// Five things are other than recommended: no snow, which is in the game, and four that were just picked. No
/// tab was opened yet, so every dot is still there.
fn five_changes(setup: Value) -> Page {
    let mut p = Page::with(setup);
    p.type_fov("1.75")
        .pick("solv", "1.1")
        .pick("farz", "default")
        .switch("Sound update cap");
    p
}

fn mine() -> Page {
    five_changes(setup(Who::Mine))
}

/// The kinds of mod with a mustard dot.
fn fresh_groups(p: &Page) -> Vec<String> {
    let tabs = p.groups().tabs.into_iter();
    tabs.filter(|t| t.fresh).map(|t| t.label).collect()
}

// ---- 1. the kinds of mod

/// tabs.js 1: a dot on every tab and every kind of mod with something new in it, and the dot has its words.
/// The Mods tab opens at the kind with the new one.
#[test]
fn a_dot_where_something_is_new() {
    let mut p = mine();
    assert_eq!(p.fresh_tabs(), ["Map", "Mods"]);
    p.tab(Panel::Mods);
    assert_eq!(
        p.fresh_tabs(),
        ["Map", "Mods"],
        "still there while it is looked at"
    );
    assert_eq!(fresh_groups(&p), ["Must-have fixes", "Quality of life"]);
    assert_eq!(p.group_tab(Group::Fix).tip, ["New: Vindicta scope"]);
    assert_eq!(p.group_tab(Group::Qol).tip, ["New: No air move indicator"]);
    assert!(
        p.group_tab(Group::Fix).open,
        "it opens where the first new one is"
    );
}

/// tabs.js 1: exactly one kind is the chosen one, and only its mods are listed.
#[test]
fn one_kind_is_open() {
    let mut p = mine();
    p.tab(Panel::Mods);
    for group in [Group::Fps, Group::Qol, Group::Fix, Group::Qol] {
        p.act(Action::Group(group));
        let open = p.groups().tabs.into_iter().filter(|t| t.open);
        assert_eq!(open.map(|t| t.group).collect::<Vec<_>>(), [group]);
        for row in p.panel().rows.iter().filter(|r| r.shown) {
            assert_eq!(row.group, Some(group), "{}", row.name);
        }
    }
}

/// tabs.js 1: a dot goes when the player moves on from what was new there. The word "New" stays in the row.
#[test]
fn a_dot_goes_when_it_was_seen() {
    let mut p = mine();
    p.mods(Group::Fps);
    assert_eq!(
        fresh_groups(&p),
        ["Quality of life"],
        "the scope was on the screen"
    );
    p.mods(Group::Qol);
    assert_eq!(p.fresh_tabs(), ["Map", "Mods"]);
    p.mods(Group::Fix);
    assert_eq!(fresh_groups(&p), Vec::<String>::new());
    assert_eq!(p.fresh_tabs(), ["Map"], "nothing new is left on the Mods tab");
    assert_eq!(words(&p.mod_row("Vindicta scope")), "New");
    p.click_tab(Panel::Map);
    assert_eq!(p.fresh_tabs(), ["Map"], "it is looked at right now");
    p.click_tab(Panel::Map);
    assert_eq!(p.fresh_tabs(), Vec::<String>::new());
}

/// tabs.js 1: something else that is new brings the dot back, and names only that. What was seen stays seen.
#[test]
fn another_new_thing_brings_the_dot_back() {
    let mut p = mine();
    p.mods(Group::Fps).mods(Group::Qol).mods(Group::Fps);
    p.click_tab(Panel::Map).click_tab(Panel::Map);
    assert_eq!(p.fresh_tabs(), Vec::<String>::new());
    // as when a newer pack comes in with a mod that is not in the game yet
    let was = p.model.was.as_mut().expect("the pack is in the game");
    was.mods.remove("HUD++");
    assert_eq!(p.fresh_tabs(), ["Mods"]);
    assert_eq!(
        p.tab_view(Panel::Mods).tip,
        ["New: HUD++", "Sound update cap off"]
    );
}

// ---- 2. the two links beside them

/// tabs.js 2: "All off" switches every mod of the open kind off and is "All on" then, and the other way
/// round.
#[test]
fn all_off_and_all_on() {
    let mut p = mine();
    p.tab(Panel::Mods);
    let fixes = |p: &Page| -> Vec<bool> {
        let rows = p.panel().rows.into_iter();
        rows.filter(|r| r.shown && matches!(r.key, RowKey::Mod(_)))
            .map(|r| on(&r))
            .collect()
    };
    assert_eq!(p.groups().all.label, "All off");
    p.act(Action::GroupAll);
    assert_eq!(p.groups().all.label, "All on");
    assert_eq!(fixes(&p), [false; 5]);
    assert!(p.s().has("HUD++"), "another kind stays as it is");
    p.act(Action::GroupAll);
    assert_eq!(p.groups().all.label, "All off");
    assert_eq!(fixes(&p), [true; 5]);
}

// ---- 3. "changes from recommended" on its own, "Full list" as the last tab

/// tabs.js 3 and 4: "Full list" is the last tab. Opened, it is the one that is lit; without own mods it
/// stays.
#[test]
fn full_list_is_the_last_tab() {
    let labels = |p: &Page| -> Vec<String> {
        let tabs = p.view().tabs.into_iter();
        tabs.filter(|t| !t.hidden).map(|t| t.label).collect()
    };
    let mut p = mine();
    assert_eq!(
        labels(&p),
        [
            "Map",
            "Graphics",
            "Sound and keys",
            "Mods",
            "Your mods",
            "Full list"
        ]
    );
    p.click_tab(Panel::Full);
    let open = p.view().tabs.into_iter().filter(|t| t.open);
    assert_eq!(open.map(|t| t.label).collect::<Vec<_>>(), ["Full list"]);

    let mut none = with(setup(Who::Mine), json!({"skins": []}));
    none["choices"]["skins"] = json!({});
    assert_eq!(
        labels(&Page::with(none)),
        ["Map", "Graphics", "Sound and keys", "Mods", "Full list"]
    );
}

/// tabs.js 3: the link under the heading leads to the changes and nothing else. "Use everything recommended"
/// puts "Put mine back" in its place, and both are counted under the heading.
#[test]
fn the_plan_has_only_the_changes() {
    let mut p = mine();
    p.press("5 changes from recommended");
    assert_eq!(p.open_panel(), Some(Panel::Plan));
    assert_eq!(p.says("Your picks").as_deref(), Some(MINE));
    for label in ["More FPS", "Backup", "Config files", "This install changes"] {
        assert_eq!(p.says(label), None, "{label}");
    }
    assert_eq!(p.panel_links(), ["Use everything recommended"]);

    p.press("Use everything recommended");
    assert_eq!(p.sub(), "0 changes from recommended");
    assert_eq!(p.says("Your picks"), None);
    assert_eq!(p.says("Your old picks").as_deref(), Some(MINE));
    assert_eq!(p.panel_links(), ["Put mine back"]);

    p.press("Put mine back");
    assert_eq!(p.sub(), "5 changes from recommended");
    assert_eq!(p.says("Your picks").as_deref(), Some(MINE));
}

/// tabs.js 3: the full list says what the install changes and then what stays, and nothing twice.
#[test]
fn the_full_list_says_everything_once() {
    let mut p = mine();
    p.tab(Panel::Full);
    let lines = p.lines();
    assert_eq!(lines[0], format!("FPS: {}", against("+32%")));
    assert_eq!(lines[1], "This install changes");
    assert!(lines.iter().any(|l| l == "The rest stays as it is"));
    assert_eq!(p.says("Your picks"), None);
    let all = lines.join("\n");
    for name in [
        "Vindicta scope",
        "Sound update cap",
        "Field of view",
        "Hideout fix",
        "HUD++",
        "Project Sol",
    ] {
        assert_eq!(all.matches(name).count(), 1, "{name} in {all}");
    }
}

/// tabs.js 3: Escape closes the full list.
#[test]
fn escape_closes_the_full_list() {
    let mut p = mine();
    p.tab(Panel::Full).escape();
    assert_eq!(p.open_panel(), None);
}

/// tabs.js 3: with nothing to change the list says so in one heading, and the line under the heading has
/// words instead of a link.
#[test]
fn nothing_to_change_is_said() {
    let mut p = Page::open(Who::Same);
    assert_eq!(p.sub(), "20 mods, and 3 of your own stay");
    assert_eq!(p.sub_links(), Vec::<String>::new());
    p.tab(Panel::Full);
    let lines = p.lines();
    assert_eq!(
        lines[..2],
        [
            format!("FPS: {}", against("+52%")).as_str(),
            "Your game already has all of this"
        ]
    );
    for heading in ["This install changes", "The rest stays as it is"] {
        assert!(!lines.iter().any(|l| l == heading), "{heading}");
    }
}

/// tabs.js 3: own mods without a name of their own are one entry for each kind, with their files counted
/// together.
#[test]
fn unnamed_own_mods_are_one_entry_a_kind() {
    let names = [
        "HUD + other files, 10 files",
        "HUD, 1 file",
        "HUD, 3 files",
        "HUD, 3 files 2",
        "Ivy skin",
    ];
    let skins: Vec<Value> = names
        .iter()
        .map(|n| json!({"name": n, "file": n, "note": ""}))
        .collect();
    let mut first = with(setup(Who::First), json!({"skins": skins}));
    for name in names {
        first["choices"]["skins"][name] = json!(true);
    }
    let mut p = Page::with(first);
    for name in names {
        p.skin(name);
    }
    p.tab(Panel::Full);
    assert_eq!(
        p.says("To the backup").as_deref(),
        Some("HUD + other files (10 files), HUD (7 files), Ivy skin")
    );
}

/// tabs.js 3: before a first install it is one list without headings, and says what is kept of the picture.
#[test]
fn a_first_install_has_one_list_without_headings() {
    let mut p = Page::open(Who::First);
    p.tab(Panel::Full);
    let lines = p.lines();
    for heading in [
        "This install changes",
        "The rest stays as it is",
        "Your game already has all of this",
    ] {
        assert!(!lines.iter().any(|l| l == heading), "{heading}");
    }
    let graphics = p.says("Graphics").expect("the settings of the Graphics tab");
    assert!(
        graphics.starts_with("Resolution 1920×1080, kept | Refresh rate 144 Hz, kept"),
        "{graphics}"
    );
    assert_eq!(
        p.says("Config files").as_deref(),
        Some("About +15% FPS by themselves, part of the total above")
    );
}

// ---- 4. a dot on every tab with a change

/// tabs.js 4: every tab with a change or something new has its dot, also beside a newer pack. "Sound and
/// keys", where nothing is recommended, and "Full list" have none.
#[test]
fn a_dot_on_every_tab_with_a_change() {
    let one: Vec<Value> = changed().as_array().unwrap()[..1].to_vec();
    let newpack = with(
        setup(Who::Mine),
        json!({"pack": "6.5.0", "packInGame": "6.4.0", "newer": true, "whatsNew": one}),
    );
    for setup in [setup(Who::Mine), newpack] {
        let mut p = five_changes(setup);
        p.skin("Ivy skin");
        assert_eq!(p.mine_tabs(), ["Map", "Graphics", "Mods", "Your mods"]);
        assert_eq!(p.fresh_tabs(), ["Map", "Mods"]);
        for (panel, tip) in [
            (
                Panel::Map,
                &["New: Hideout fix", "Sol version: 1.1", "Snow: None"][..],
            ),
            (
                Panel::Graphics,
                &["Field of view: 1.75", "Draw distance: Game's own"],
            ),
            (Panel::Sound, &[]),
            (
                Panel::Mods,
                &[
                    "New: Vindicta scope",
                    "New: No air move indicator",
                    "Sound update cap off",
                ],
            ),
            (Panel::Yours, &["Ivy skin off"]),
            (Panel::Full, &[]),
        ] {
            assert_eq!(p.tab_view(panel).tip, tip, "{panel:?}");
        }
    }
}

// ---- 6. the versions

/// The panel about versions, with these changelogs of the app and the pack: (version, day), newest first.
fn versions_of(app: &[(&str, &str)], pack: &[(&str, &str)]) -> Page {
    let list = |l: &[(&str, &str)]| -> Value {
        l.iter()
            .map(|(version, day)| json!([version, ["One line."], day]))
            .collect()
    };
    let mut p = Page::empty();
    p.about_app(app[0].0, list(app))
        .load(with(setup(Who::Mine), json!({"changelog": list(pack)})))
        .press_title();
    p
}

/// The versions that are listed, from the top down.
fn versions(p: &Page) -> Vec<String> {
    let lines = p.lines();
    let labels = lines.iter().filter_map(|l| l.split_once(": ")).map(|l| l.0);
    labels
        .filter(|l| l.starts_with("App ") || l.starts_with("Pack "))
        .map(String::from)
        .collect()
}

fn has_earlier(p: &Page) -> bool {
    p.panel_links().iter().any(|l| l == "Earlier versions")
}

/// The app's and the pack's changelog as sample-host.js has them for 1.2.0.
fn history() -> Page {
    versions_of(
        &[
            ("1.2.0", "27 Dec"),
            ("1.1.0", "24 Dec"),
            ("1.0.0", "23 Dec"),
            ("1.0.0-beta.4", "22 Dec"),
        ],
        &[
            ("6.5.0", "23 Dec"),
            ("6.4.0", "20 Dec"),
            ("6.3.0-beta.2", "17 Dec, beta"),
            ("6.2.0", "14 Dec"),
        ],
    )
}

/// tabs.js 6: the newest app and the newest pack are there, "Earlier versions" adds the others by the day
/// they came out. The next time the panel opens the link is back.
#[test]
fn earlier_versions() {
    let mut p = history();
    assert_eq!(versions(&p), ["App 1.2.0", "Pack 6.5.0"]);
    assert!(has_earlier(&p));
    p.press("Earlier versions");
    assert_eq!(
        versions(&p),
        [
            "App 1.2.0",
            "Pack 6.5.0",
            "App 1.1.0",
            "App 1.0.0",
            "App 1.0.0-beta.4",
            "Pack 6.4.0",
            "Pack 6.3.0-beta.2",
            "Pack 6.2.0"
        ]
    );
    assert!(!has_earlier(&p));
    p.escape().press_title();
    assert_eq!(versions(&p), ["App 1.2.0", "Pack 6.5.0"]);
    assert!(has_earlier(&p));
}

/// tabs.js 6: the days have no year, and the order is still right over the end of one.
#[test]
fn versions_are_in_order_over_new_year() {
    let mut p = versions_of(
        &[("9", "9 Jan"), ("8", "2 Jan"), ("7", "28 Dec")],
        &[("b", "5 Jan"), ("a", "30 Dec"), ("9a", "24 Dec")],
    );
    p.press("Earlier versions");
    assert_eq!(
        versions(&p),
        ["App 9", "Pack b", "App 8", "Pack a", "App 7", "Pack 9a"]
    );
}

/// tabs.js 6: of an app and a pack of the same day the app comes first. "beta" behind the day changes
/// nothing.
#[test]
fn the_app_comes_first_on_the_same_day() {
    let mut p = versions_of(
        &[("3", "23 Dec"), ("2", "23 Dec"), ("1", "20 Dec")],
        &[("c", "23 Dec, beta"), ("b", "23 Dec"), ("a", "21 Dec, beta")],
    );
    p.press("Earlier versions");
    assert_eq!(
        versions(&p),
        ["App 3", "Pack c", "App 2", "Pack b", "Pack a", "App 1"]
    );
}

/// tabs.js 6: a version without a day counts as old as the next one in its list; without any day the app
/// comes first.
#[test]
fn a_version_without_a_day() {
    let mut p = versions_of(
        &[("2", "24 Dec"), ("1", "22 Dec"), ("0", "20 Dec")],
        &[("c", "25 Dec"), ("b", ""), ("a", "21 Dec")],
    );
    p.press("Earlier versions");
    assert_eq!(
        versions(&p),
        ["App 2", "Pack c", "App 1", "Pack b", "Pack a", "App 0"]
    );

    let mut p = versions_of(&[("2", ""), ("1", "")], &[("c", "")]);
    p.press("Earlier versions");
    assert_eq!(versions(&p), ["App 2", "Pack c", "App 1"]);
}

/// tabs.js 6: with nothing earlier there is no link.
#[test]
fn no_link_without_earlier_versions() {
    let p = versions_of(&[("1.2.0", "27 Dec")], &[]);
    assert_eq!(versions(&p), ["App 1.2.0"]);
    assert!(!has_earlier(&p));
}
