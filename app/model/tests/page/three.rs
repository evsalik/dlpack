//! From three.js (app 1.1.0): "What they do" on the Mods tab, and what an install changes, before it in the
//! full list and after it on the finished screen.
//! Left to the window's own tests: the whole movement of part 1 (frames, turning round, quick clicks, the low
//! screen) and the light on a row of part 2 (T2); opening by keyboard and the focus (T3).

use crate::page::{Page, hint, on, words};
use crate::pc::{Who, newer, setup};
use dlpack_model::view::RowView;
use dlpack_model::{Action, Group, Panel, Val};
use serde_json::{Value, json};

// ---- 1. "What they do"

/// The rows of the kind of mod that is open.
fn listed(p: &Page) -> Vec<RowView> {
    p.panel().rows.into_iter().filter(|r| r.shown).collect()
}

/// The Mods tab of somebody who uses the pack, at one kind.
fn mods(group: Group) -> Page {
    let mut p = Page::open(Who::Yours);
    p.mods(group);
    p
}

/// three.js 1: it is closed at the start. Every mod has a line, which is only seen while it is open.
#[test]
fn closed_at_the_start_and_a_line_for_every_mod() {
    for (group, count) in [(Group::Fps, 4), (Group::Fix, 5), (Group::Qol, 9)] {
        let mut p = mods(group);
        assert!(!p.groups().telling);
        assert_eq!(p.groups().what.label, "What they do");
        let rows = listed(&p);
        assert_eq!(rows.len(), count, "{group:?}");
        for row in rows {
            let what = row.what.unwrap_or_else(|| panic!("{} has no line", row.name));
            assert!(!what.always && !what.text.is_empty(), "{}", row.name);
        }
        p.act(Action::What);
        assert!(p.groups().telling);
        p.act(Action::What);
        assert!(!p.groups().telling);
    }
}

/// three.js 1: the lines themselves. A row of choices has its mod's line, not the text of the row.
#[test]
fn the_lines_are_the_mods_own() {
    let lines = |group| -> Vec<(String, String)> {
        let rows = listed(&mods(group)).into_iter();
        rows.map(|r| (r.name, r.what.expect("a line").text)).collect()
    };
    let want = |l: &[(&str, &str)]| -> Vec<(String, String)> {
        l.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect()
    };
    assert_eq!(
        lines(Group::Qol)[..4],
        want(&[
            ("Headshot-only hit flash", "Body hits never flash, headshots do."),
            ("Outline width", "Thicker outlines. DX11 only."),
            (
                "Alive counter (R6 style)",
                "Shows \"4 v 3\" for 4 s when a hero dies or respawns."
            ),
            (
                "No camera shake",
                "No screen shake from abilities, bosses and objectives."
            ),
        ])
    );
    assert_eq!(
        lines(Group::Fix),
        want(&[
            (
                "Bigger damage numbers",
                "A third bigger, and clear of the crosshair and HP bars."
            ),
            ("Smooth soul orb glow", "The glow stays visible at high FPS."),
            ("Vindicta scope", "A plain round scope with thin crosshair lines."),
            ("Clean teleporter wall", "A simpler teleporter model."),
            (
                "Sinner's Sacrifice lights fix",
                "Fixes the lights on Sinner's Sacrifice machines."
            ),
        ])
    );
}

/// three.js 1: a switch works while the lines are open, and its row says what is recommended.
#[test]
fn a_switch_works_while_they_are_open() {
    let mut p = mods(Group::Qol);
    p.act(Action::What).switch("No UI blur");
    let row = p.mod_row("No UI blur");
    assert!(!on(&row));
    assert_eq!(words(&row), "recommended on");
    assert!(p.groups().telling);
}

/// three.js 1: the foot has the pack's longer text, open or not, and a choice still explains itself. The link
/// says what it does now.
#[test]
fn the_foot_has_the_longer_text() {
    let long = "Takes out 29 screen shakes: hero abilities such as Dynamo's Singularity and Lash's Ground \
        Strike, and the deaths of the big bosses. The abilities themselves look the same, only the shaking \
        is gone.";
    let mut p = mods(Group::Qol);
    assert_eq!(p.groups().what.hint.line(), "Explains every mod under its name.");
    assert_eq!(hint(&p.mod_row("No camera shake")), long);
    p.act(Action::What);
    assert_eq!(p.groups().what.hint.line(), "Hides the explanations.");
    assert_eq!(hint(&p.mod_row("No camera shake")), long);
    assert_eq!(
        p.option("thick", "2").hint.line(),
        "About four times the game's own width, softer edges. DX11 only."
    );
}

/// three.js 1: a mod without a longer text has its line at the foot, but not while it stands under the name.
#[test]
fn the_foot_does_not_repeat_the_line() {
    let mut short = setup(Who::Yours);
    for m in short["mods"].as_array_mut().expect("mods") {
        m["about"] = json!("");
    }
    let mut p = Page::with(short);
    p.mods(Group::Fps);
    assert_eq!(
        hint(&p.mod_row("HUD++")),
        "CompLock's faster HUD, with 4:3 fixes."
    );
    p.act(Action::What);
    assert_eq!(hint(&p.mod_row("HUD++")), "");
}

/// three.js 1: it stays open for the other kinds and after a look at another tab, where nothing of it is
/// seen.
#[test]
fn it_stays_open_for_the_other_kinds() {
    let mut p = mods(Group::Qol);
    p.act(Action::What).act(Action::Group(Group::Fix));
    assert!(p.groups().telling);
    assert_eq!(listed(&p).len(), 5);
    p.tab(Panel::Map);
    assert_eq!(p.panel().groups, None);
    for row in listed(&p) {
        assert!(row.what.is_none_or(|w| w.always), "{}", row.name);
    }
    p.tab(Panel::Mods);
    assert!(p.groups().telling);
    assert!(p.group_tab(Group::Fix).open);
}

// ---- 3. what this install changes

const CHANGES: &str = "This install changes";
const STAYS: &str = "The rest stays as it is";
const NOTHING: &str = "Your game already has all of this";
const NEW: &str = "New: Hideout fix, No air move indicator";

/// The headings of the full list.
fn headings(p: &Page) -> Vec<String> {
    let lines = p.lines().into_iter();
    lines
        .filter(|l| [CHANGES, STAYS, NOTHING].contains(&l.as_str()))
        .collect()
}

/// What the full list says the install changes, label by label.
fn changes(p: &Page) -> Vec<String> {
    let labels = ["Settings", "New", "On", "Off", "Updated", "To the backup"].into_iter();
    labels
        .filter_map(|l| p.says(l).map(|t| format!("{l}: {t}")))
        .collect()
}

/// The lines of the finished screen: "Brighter lighting on +2.1%", and "and 21 more" when there are too many.
fn finished(p: &Page) -> Vec<String> {
    let figure = p.figure().expect("the figure");
    let bars = figure.bars.into_iter().map(|b| [b.name, b.word, b.gain]);
    let mut out: Vec<String> = bars
        .map(|b| {
            b.into_iter()
                .filter(|t| !t.is_empty())
                .collect::<Vec<_>>()
                .join(" ")
        })
        .collect();
    out.extend(Some(figure.more).filter(|m| !m.is_empty()));
    out
}

/// The engine's answer to an install that worked, with what it has figures for: name, how, share.
fn worked(first: bool, change: f64, total: f64, rows: &[(&str, &str, Option<f64>)]) -> Value {
    let rows: Vec<Value> = rows
        .iter()
        .map(|(name, how, avg)| json!({"name": name, "how": how, "avg": avg}))
        .collect();
    json!({"ok": true, "title": "", "why": "", "notes": [], "gain": {"first": first, "change": change,
        "total": total, "changeLow": null, "totalLow": null, "rows": rows}})
}

/// An install that changed nothing about the FPS.
fn as_before() -> Value {
    worked(false, 0.0, 0.4866, &[])
}

/// Somebody who uses the pack picks something: the full list says `list` before the install, the finished
/// screen says `lines`, and afterwards there is nothing left to change.
fn installs(pick: impl Fn(&mut Page), list: &[&str], reply: Value, lines: &[&str]) {
    let mut p = Page::open(Who::Yours);
    pick(&mut p);
    p.tab(Panel::Full);
    assert_eq!(changes(&p), list);
    let heads: &[&str] = if list.is_empty() {
        &[NOTHING]
    } else {
        &[CHANGES, STAYS]
    };
    assert_eq!(headings(&p), heads);
    let after = p.installed(setup(Who::Yours));
    p.install(after, reply);
    assert_eq!(finished(&p), lines);
    p.press("Change something").tab(Panel::Full);
    assert_eq!(headings(&p), [NOTHING]);
    assert_eq!(changes(&p), Vec::<String>::new());
}

/// three.js 3: nothing picked. What this player's pack did not have yet is new.
#[test]
fn installs_only_what_is_new() {
    let lines = ["Hideout fix new", "No air move indicator new"];
    installs(|_| {}, &[NEW], as_before(), &lines);
}

/// three.js 3: a setting, a switch, a mod and an own mod, each where it belongs.
#[test]
#[ignore = "waits for M2: own mods that went to the backup are named"]
fn installs_a_bit_of_everything() {
    installs(
        |p| {
            p.type_fov("2.4")
                .flip("bind")
                .switch("Kill sounds")
                .skin("Abrams skin");
        },
        &[
            "Settings: Field of view from 1.8 to 2.4",
            NEW,
            "Off: IAD (instant air dash) keybind, Kill sounds",
            "To the backup: Abrams skin",
        ],
        worked(false, 0.0, 0.4866, &[("Kill sounds", "off", None)]),
        &[
            "Kill sounds off",
            "Field of view from 1.8 to 2.4",
            "IAD (instant air dash) keybind off",
            "Hideout fix new",
            "No air move indicator new",
            "Abrams skin in the backup",
        ],
    );
}

/// After parity, 13: an own mod that was switched off is named on the finished screen, though the engine no longer
/// lists it when the setup is read again.
#[test]
#[ignore = "waits for M2: own mods that went to the backup are named"]
fn after_parity_an_own_mod_in_the_backup_is_named() {
    let mut p = Page::open(Who::Yours);
    p.skin("Abrams skin");
    let mut after = p.installed(setup(Who::Yours));
    let left = after["skins"].as_array().expect("own mods").iter();
    after["skins"] = left.filter(|k| k["name"] != "Abrams skin").cloned().collect();
    p.install(after, as_before());
    let lines = [
        "Hideout fix new",
        "No air move indicator new",
        "Abrams skin in the backup",
    ];
    assert_eq!(finished(&p), lines);
    p.press("Change something").tab(Panel::Full);
    assert_eq!(p.says("To the backup"), None, "said once");
}

/// three.js 3: a preset is one line, not one for each setting it stands for.
#[test]
fn installs_a_preset_as_one_line() {
    installs(
        |p| {
            p.pick("preset", "qual");
        },
        &["Settings: Preset from Competitive to Quality", NEW],
        as_before(),
        &[
            "Preset from Competitive to Quality",
            "Hideout fix new",
            "No air move indicator new",
        ],
    );
}

/// three.js 3: the lighting. Sol's version and colours belong to it and are not named. The finished screen
/// has the figure of the mod behind it.
#[test]
fn installs_the_lighting() {
    installs(
        |p| {
            p.pick("light", "brighter");
        },
        &["Settings: Lighting from Project Sol to Brighter", NEW],
        worked(false, 0.021, 0.5178, &[("Brighter lighting", "on", Some(0.021))]),
        &[
            "Brighter lighting on +2.1%",
            "Hideout fix new",
            "No air move indicator new",
        ],
    );
}

/// three.js 3: a size is said by its numbers. The same size typed as it is now is no change.
#[test]
fn installs_a_size() {
    installs(
        |p| {
            p.type_size("1728", "1080");
        },
        &["Settings: Resolution from 2560×1440 to 1728×1080", NEW],
        as_before(),
        &[
            "Resolution from 2560×1440 to 1728×1080",
            "Hideout fix new",
            "No air move indicator new",
        ],
    );
    installs(
        |p| {
            p.type_size("2560", "1440");
        },
        &[NEW],
        as_before(),
        &["Hideout fix new", "No air move indicator new"],
    );
}

/// three.js 3: something new that was switched off is nothing the install changes.
#[test]
fn installs_nothing_new_that_is_off() {
    let pick = |p: &mut Page| {
        p.switch("No air move indicator").flip("hide");
    };
    installs(pick, &[], as_before(), &[]);
}

/// Somebody who uses the pack picks everything recommended, then other settings, and switches every mod off.
fn very_many() -> Page {
    let mut p = Page::open(Who::Yours);
    p.pick("snow", "ground")
        .type_fov("2.4")
        .pick("res", "1920x1080")
        .pick("preset", "qual")
        .pick("thick", "2")
        .pick("farz", "default")
        .pick("cpu", "-1");
    let on: Vec<String> = p
        .pack()
        .mods
        .iter()
        .filter(|m| p.pack().as_choice(&m.name).is_none() && p.s().has(&m.name))
        .map(|m| m.name.clone())
        .collect();
    for name in on {
        p.switch(&name);
    }
    for name in ["Abrams skin", "Ivy skin", "Lash skin"] {
        p.skin(name);
    }
    p
}

/// three.js 3: very many changes at once. The full list names every one, and none of them again under what
/// stays.
#[test]
fn the_full_list_names_very_many() {
    let mut p = very_many();
    p.tab(Panel::Full);
    let settings = p.says("Settings").expect("the settings that change");
    assert_eq!(
        settings.split(" | ").collect::<Vec<_>>(),
        [
            "Outline width from 1x to 2x",
            "Snow from None to On the ground",
            "Resolution from 2560×1440 to 1920×1080",
            "Field of view from 1.8 to 2.4",
            "Preset from Competitive to Quality",
            "Processor type from Auto to Older Intel",
            "Draw distance from 6000 to Game's own",
        ]
    );
    let lines = p.lines();
    let at = lines.iter().position(|l| l == STAYS).expect("what stays");
    let rest = lines[at..].join("\n");
    for change in settings.split(" | ") {
        let name = change.split(" from ").next().unwrap();
        assert!(!rest.contains(&format!("{name} ")), "{name} in {rest}");
    }
}

/// three.js 3: the finished screen stays short then: five lines and how many more there are. The three own
/// mods that went count, too.
#[test]
#[ignore = "waits for M2: own mods that went to the backup are named"]
fn the_finished_screen_stays_short() {
    let mut p = very_many();
    let mut rows = vec![
        ("Sound update cap", "off", Some(-0.0884)),
        ("HUD++", "off", Some(-0.0732)),
        ("Particle Pruning", "off", Some(-0.0715)),
        ("Draw distance", "settings", Some(-0.0261)),
    ];
    rows.extend(
        [
            "Flat HP bars",
            "Bigger damage numbers",
            "Smooth soul orb glow",
            "Vindicta scope",
            "Clean teleporter wall",
            "Sinner's Sacrifice lights fix",
            "Alive counter (R6 style)",
            "No camera shake",
            "No UI blur",
            "No music, quieter guns",
            "Kill sounds",
            "4:3 menu fixes",
        ]
        .map(|name| (name, "off", None)),
    );
    let after = p.installed(setup(Who::Yours));
    p.install(after, worked(false, -0.236, 0.1357, &rows));
    assert_eq!(
        finished(&p),
        [
            "Sound update cap off −8.8%",
            "HUD++ off −7.3%",
            "Particle Pruning off −7.1%",
            "Outline width from 1x to 2x",
            "Snow from None to On the ground",
            "and 21 more",
        ]
    );
}

/// three.js 3: the mods of an update that waits are named with their version. One that is switched off is
/// only named there, before and after the install.
#[test]
fn an_update_that_waits_is_named() {
    for (pack, count, updated) in [
        (
            "6.5.0-beta.10",
            3,
            "HUD++ v4, Particle Pruning v3, Smooth soul orb glow v2",
        ),
        ("6.5.0-beta.8", 1, "HUD++ v4"),
    ] {
        let waiting = newer(setup(Who::Yours), pack, 0..count);
        let mut p = Page::with(waiting.clone());
        p.tab(Panel::Full);
        assert_eq!(p.says("Updated").as_deref(), Some(updated));
        p.switch("HUD++");
        let left = p.says("Updated").unwrap_or_default();
        assert!(!left.contains("HUD++"), "{left}");
        assert_eq!(p.says("Off").as_deref(), Some("HUD++"));

        let after = p.installed(waiting);
        let mut rows = vec![("HUD++", "off", Some(-0.0732))];
        if count == 3 {
            rows.push(("Particle Pruning", "updated", None));
            rows.push(("Smooth soul orb glow", "updated", None));
        }
        p.install(after, worked(false, -0.0732, 0.3777, &rows));
        let lines = finished(&p);
        let named = lines.iter().filter(|l| l.contains("HUD++"));
        assert_eq!(named.collect::<Vec<_>>(), ["HUD++ off −7.3%"], "{pack}");
    }
}

/// After parity, 4: when the only updated mod is switched off, nothing is updated. The page named the pack, which is
/// in the game already.
#[test]
fn after_parity_an_updated_mod_that_is_off_updates_nothing() {
    let mut p = Page::with(newer(setup(Who::Yours), "6.5.0-beta.8", 0..1));
    p.tab(Panel::Full);
    assert_eq!(p.says("Updated").as_deref(), Some("HUD++ v4"));
    p.switch("HUD++");
    assert_eq!(p.says("Updated"), None);
}

/// three.js 3: a newer pack without a changed mod is named itself.
#[test]
fn a_pack_without_changed_mods_is_named() {
    let mut p = Page::with(newer(setup(Who::Yours), "6.5.0-beta.9", 0..0));
    p.tab(Panel::Full);
    assert_eq!(p.says("Updated").as_deref(), Some("Pack 6.5.0-beta.9"));
}

/// three.js 3: a first install has no such list, and nothing is "new" or "from" on its finished screen.
#[test]
fn a_first_install_has_no_such_list() {
    let mut p = Page::open(Who::First);
    p.tab(Panel::Full);
    assert_eq!(headings(&p), Vec::<String>::new());
    assert_eq!(changes(&p), Vec::<String>::new());
    let rows = [
        ("Settings", "settings", Some(0.15)),
        ("Sound update cap", "on", Some(0.097)),
        ("HUD++", "on", Some(0.079)),
        ("Particle Pruning", "on", Some(0.077)),
        ("Brighter lighting", "on", Some(0.021)),
        ("Low detail map", "on", Some(0.014)),
        ("Flat HP bars", "on", None),
        ("No air move indicator", "on", None),
    ];
    let after = p.installed(setup(Who::First));
    p.install(after, worked(true, 0.5178, 0.5178, &rows));
    assert_eq!(
        finished(&p),
        [
            "Settings about +15%",
            "Sound update cap +9.7%",
            "HUD++ +7.9%",
            "Particle Pruning +7.7%",
            "Brighter lighting +2.1%",
            "Low detail map +1.4%",
        ]
    );
}

/// three.js 3: the changes from recommended are a list of their own. "Use everything recommended" and "Put
/// mine back" there are followed by the full list.
#[test]
fn the_full_list_follows_everything_recommended() {
    let mut p = Page::open(Who::Yours);
    p.tab(Panel::Full);
    assert_eq!(changes(&p), [NEW]);
    p.press("2 changes from recommended");
    assert_eq!(headings(&p), Vec::<String>::new());
    assert_eq!(p.says("Backup"), None);
    assert_eq!(
        p.lines().iter().filter(|l| l.contains(": ")).count(),
        1,
        "one entry"
    );
    p.press("Use everything recommended").tab(Panel::Full);
    assert_eq!(
        changes(&p),
        [
            "Settings: Snow from None to On the ground | Field of view from 1.8 to 2.4",
            NEW
        ],
        "not the keybind, the voices or the lighting: nothing is recommended there"
    );
    p.press("0 changes from recommended")
        .press("Put mine back")
        .tab(Panel::Full);
    assert_eq!(changes(&p), [NEW]);
}

/// three.js 3: it follows the picks while it is open. (The page's check changed the setup behind it, a pasted
/// setup or a new pack does the same.)
#[test]
fn the_full_list_follows_the_picks() {
    let mut p = Page::open(Who::Yours);
    p.tab(Panel::Full).switch("No UI blur");
    assert_eq!(p.open_panel(), Some(Panel::Full));
    assert_eq!(changes(&p), [NEW, "Off: No UI blur"]);
}

/// three.js 3: everything recommended leaves alone what has no recommendation: the rule behind the list
/// above.
#[test]
fn everything_recommended_leaves_the_rest_alone() {
    let p = Page::open(Who::Yours);
    let mut s = p.s().clone();
    p.pack().reset(&mut s);
    assert_eq!(s.fov(), 2.4);
    assert_eq!(s.word("snow"), "ground");
    assert_eq!(s.word("light"), "sol");
    assert_eq!(s.word("bind"), "on");
    assert_eq!(s.get("voice"), Some(&Val::Num(50.0)));
}
