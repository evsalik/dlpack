//! From switches.js (app 1.2.1): the switches for what the pack hides, behind "Fine-tune", and one row for
//! the draw distance.
//! Left to the window's own tests: the heights of 1 and 5, the low screen of 6 (T2), Space and Enter of 8
//! (T3).

use crate::page::{Ask, Hear, Page, hint, on, switch, words};
use crate::pc::{Who, picks, setup, with};
use dlpack_model::view::{Control, RowKey};
use dlpack_model::{Action, Panel};
use serde_json::{Value, json};

const IDS: [&str; 4] = ["see-far", "see-heroes", "see-effects", "see-glow"];
const NAMES: [&str; 4] = [
    "Small things far away",
    "Full hero models",
    "Complete effects",
    "Trooper and boss glow",
];
const ALL_THERE: &str = "Your game already has all of this";

/// What each says of itself, and what it adds while it is off and while it is on.
const TEXTS: [[&str; 3]; 4] = [
    [
        "Crates, golden statues, troopers and their health bars stay visible about twice as far away.",
        "Off: What looks small on the screen is not drawn. More FPS.",
        "On: Drawn as far away as in the game itself.",
    ],
    [
        "Heroes keep their real shape, without holes, and show in the shop and on the end screen.",
        "Off: The simplest hero models. Victor, Paige and Paradox can have holes.",
        "On: The game's own hero models. Costs FPS, not measured.",
    ],
    [
        "Effects run at the game's own speed and stay complete in big fights.",
        "Off: Effects end a little early, and simpler ones take their place when much is going on.",
        "On: The game's own speed and versions. Their detail stays low.",
    ],
    [
        "Troopers, Guardians, Walkers and the Patron have their glowing edge again.",
        "Off: No glow on troopers and bosses. Troopers keep their thin outline.",
        "On: The game's own glow.",
    ],
];

/// The Graphics tab with everything behind "Fine-tune".
fn fine(p: &mut Page) -> &mut Page {
    p.tab(Panel::Graphics).act(Action::Fine)
}

/// What can be seen of them on the Graphics tab: the small heading and the four rows.
fn seen(p: &Page) -> Vec<RowKey> {
    let rows = p.panel().rows.into_iter().filter(|r| r.shown).map(|r| r.key);
    rows.filter(|k| match k {
        RowKey::SeeHead => true,
        RowKey::Setting(id) => id.starts_with("see-"),
        _ => false,
    })
    .collect()
}

fn see(p: &Page) -> [String; 4] {
    IDS.map(|id| p.val(id))
}

/// The player with everything recommended, but this switch stands at `value` in the game.
fn in_game(id: &str, value: &str) -> Value {
    let mut setup = setup(Who::Same);
    setup["choices"]["see"][id] = json!(value);
    setup
}

// ---- 1. behind "Fine-tune"

/// switches.js 1: nothing of them is there until "Fine-tune" is pressed, they are no change and nothing new.
#[test]
fn hidden_until_fine_tune() {
    for who in [Who::First, Who::Same] {
        let mut p = Page::open(who);
        assert_eq!(p.changes(), 0);
        let tip = p.tab_view(Panel::Graphics).tip;
        assert!(!tip.iter().any(|l| l.contains("New")), "{tip:?}");
        p.tab(Panel::Graphics);
        assert_eq!(seen(&p), []);
        assert_eq!(
            hint(&p.row_at(RowKey::Fine)),
            "More settings, and switches for what the pack hides."
        );
        p.act(Action::Fine);
        assert_eq!(seen(&p).len(), 5, "four rows and their heading");
        assert!(!p.row_at(RowKey::Fine).shown);
        assert_eq!(see(&p), ["off"; 4]);
        assert!(IDS.iter().all(|id| !on(&p.row(id))));
    }
}

/// switches.js 1: and the line under the heading says that all is as recommended.
#[test]
fn they_are_as_recommended_at_the_start() {
    assert_eq!(Page::open(Who::First).sub(), "17 mods, recommended settings");
    assert_eq!(Page::open(Who::Same).sub(), "20 mods, recommended settings");
}

/// switches.js 1: the last rows of the tab, behind the draw distance, under a heading and in the pack's
/// order.
#[test]
fn last_on_the_tab_in_the_packs_order() {
    let mut p = Page::open(Who::Same);
    fine(&mut p);
    let shown = p.panel().rows.into_iter().filter(|r| r.shown);
    let keys: Vec<RowKey> = shown.map(|r| r.key).collect();
    let mut want = vec![RowKey::Setting("farz".into()), RowKey::SeeHead];
    want.extend(IDS.map(|id| RowKey::Setting(id.into())));
    assert_eq!(keys[keys.len() - 6..], want);
    assert_eq!(IDS.map(|id| p.row(id).name), NAMES);
    assert_eq!(
        p.row_at(RowKey::SeeHead).control,
        Control::Part("Show more (costs FPS)".into())
    );
}

/// switches.js 1: one row for the draw distance, not a second one for the map's extents.
#[test]
fn one_row_for_the_draw_distance() {
    let mut p = Page::open(Who::Same);
    fine(&mut p);
    assert_eq!(p.try_row(&RowKey::Setting("ext".into())), None);
    let options = p.choices("farz").options.into_iter();
    let options: Vec<(String, Option<String>)> = options.map(|o| (o.label, o.gain)).collect();
    assert_eq!(
        options,
        [
            ("6000".into(), Some("about +3% FPS".into())),
            ("Game's own".into(), None)
        ]
    );
}

/// switches.js 1: a figure only where one was measured.
#[test]
fn a_figure_only_where_it_was_measured() {
    let mut p = Page::open(Who::Same);
    fine(&mut p);
    let gains = IDS.map(|id| switch(&p.row(id)).gain);
    assert_eq!(gains, [Some("-6% FPS".into()), None, None, None]);
}

// ---- 2. switched on, and back

/// switches.js 2: each one that is switched on is a change and says so in its row.
#[test]
fn switched_on_is_a_change() {
    let mut p = Page::open(Who::Same);
    fine(&mut p);
    for (i, id) in IDS.iter().enumerate() {
        p.flip(id);
        assert_eq!(p.val(id), "on");
        assert!(on(&p.row(id)), "{id}");
        assert_eq!(words(&p.row(id)), "recommended off", "{id}");
        assert_eq!(p.changes(), i + 1);
    }
}

/// switches.js 2: the pack's estimate for its settings, when everything is as recommended.
#[test]
fn the_estimate_as_recommended() {
    let p = Page::open(Who::Same);
    assert_eq!(p.pack().config_fps(p.s(), &[]).round(), 15.0);
}

/// switches.js 2: the one with a figure is taken off that estimate.
#[test]
fn a_measured_one_is_taken_off_the_estimate() {
    let mut p = Page::open(Who::Same);
    fine(&mut p);
    for id in IDS {
        p.flip(id);
        // 1.1536 x 0.94
        assert_eq!(
            (p.pack().config_fps(p.s(), &[]) * 100.0).round(),
            844.0,
            "after {id}"
        );
    }
}

/// switches.js 2: the preset does not go by them and does not touch them.
#[test]
fn a_preset_leaves_them_alone() {
    let mut p = Page::open(Who::Same);
    fine(&mut p);
    for id in IDS {
        p.flip(id);
    }
    assert_eq!(p.val("preset"), "comp");
    for preset in ["qual", "comp"] {
        p.pick("preset", preset);
        assert_eq!(see(&p), ["on"; 4], "{preset}");
    }
}

/// All four are switched on.
fn all_on() -> Page {
    let mut p = Page::open(Who::Same);
    fine(&mut p);
    for id in IDS {
        p.flip(id);
    }
    p
}

/// switches.js 2: the line under the heading counts them, and the panel behind it names them.
#[test]
fn the_plan_names_them() {
    let mut p = Page::open(Who::Same);
    fine(&mut p);
    for (id, sub) in IDS.iter().zip([
        "1 change from recommended",
        "2 changes from recommended",
        "3 changes from recommended",
        "4 changes from recommended",
    ]) {
        p.flip(id);
        assert_eq!(p.sub(), sub);
    }
    p.press("4 changes from recommended");
    let want = NAMES.map(|name| format!("{name} On, recommended Off"));
    assert_eq!(p.says("Your picks"), Some(want.join(" | ")));
}

/// switches.js 2: the full list has them under what the install changes, not a second time under what stays.
#[test]
fn the_full_list_has_them_once() {
    let mut p = all_on();
    p.tab(Panel::Full);
    assert_eq!(p.says("On"), Some(NAMES.join(", ")));
    let all = p.lines().join("\n");
    for name in NAMES {
        assert_eq!(all.matches(name).count(), 1, "{name}");
    }
    assert_eq!(
        p.says("Config files").as_deref(),
        Some("About +8.4% FPS by themselves, part of the total above")
    );
}

/// switches.js 2: "Use everything recommended" switches them off, "Put mine back" on again. One that is off
/// is nowhere in the full list.
#[test]
fn everything_recommended_and_back() {
    let mut p = all_on();
    p.press("4 changes from recommended")
        .press("Use everything recommended");
    assert_eq!(see(&p), ["off"; 4]);
    assert_eq!(p.sub(), "0 changes from recommended");
    p.press("Put mine back");
    assert_eq!(see(&p), ["on"; 4]);
    p.press("Use everything recommended").tab(Panel::Full);
    let all = p.lines().join("\n");
    assert!(NAMES.iter().all(|name| !all.contains(name)), "{all}");
}

// ---- 3. installed

/// switches.js 3: the finished screen names them, one with its loss and one without a figure as "on". Then
/// they stay, and switching one off is what the next install changes.
#[test]
fn installed_and_off_again() {
    let mut p = Page::open(Who::Same);
    fine(&mut p).flip("see-far").flip("see-glow");
    let reply = json!({"ok": true, "title": "", "why": "", "notes": [], "gain": {
    "first": false, "change": -0.0522, "total": 0.4386, "changeLow": null, "totalLow": null, "rows": [
        {"name": NAMES[0], "how": "settings", "avg": -0.0522},
        {"name": NAMES[3], "how": "settings", "avg": null}
    ]}});
    let after = p.installed(setup(Who::Same));
    p.install(after, reply);
    let bars = p.figure().expect("the figure").bars.into_iter();
    let bars: Vec<[String; 3]> = bars.map(|b| [b.name, b.word, b.gain]).collect();
    assert_eq!(bars, [[NAMES[0], "", "about −5.2%"], [NAMES[3], "on", ""]]);

    p.press("Change something").tab(Panel::Full);
    assert!(p.lines().iter().any(|l| l == ALL_THERE));
    let graphics = p.says("Graphics").expect("what stays on the Graphics tab");
    assert!(
        graphics.ends_with("Small things far away On | Trooper and boss glow On"),
        "{graphics}"
    );
    p.tab(Panel::Graphics).flip("see-far").tab(Panel::Full);
    assert_eq!(p.says("Off").as_deref(), Some(NAMES[0]));
}

/// switches.js 3: with one of them on, "Fine-tune" is open as soon as the tab is.
#[test]
fn open_at_once_when_one_is_on() {
    let mut p = Page::with(in_game("far", "on"));
    p.tab(Panel::Graphics);
    assert_eq!(seen(&p).len(), 5);
}

// ---- 4. lines of the player's own

/// switches.js 4: lines of the player's own are neither off nor on. The row has three choices then, stands at
/// "Yours" and is a change, so it is on the screen at once.
#[test]
fn own_lines_make_it_a_row_of_choices() {
    let mut p = Page::with(in_game("far", "yours"));
    assert_eq!(p.changes(), 1);
    p.tab(Panel::Graphics);
    assert_eq!(seen(&p).len(), 5, "open, because it differs");
    let options = p.choices("see-far").options;
    let labels: Vec<&str> = options.iter().map(|o| o.label.as_str()).collect();
    assert_eq!(labels, ["Off", "On", "Yours"]);
    let picked: Vec<&str> = options
        .iter()
        .filter(|o| o.picked)
        .map(|o| o.label.as_str())
        .collect();
    assert_eq!(picked, ["Yours"]);
    assert_eq!(
        p.option("see-far", "yours").hint.line(),
        "As you have it now. In your game now."
    );
    p.pick("see-far", "off");
    assert_eq!(p.val("see-far"), "off");
    assert_eq!(p.changes(), 0);
}

/// switches.js 4: they are kept until something is picked, and the full list says from what to what.
#[test]
fn own_lines_are_kept_until_one_is_picked() {
    let mut p = Page::with(in_game("far", "yours"));
    assert_eq!(p.sub(), "1 change from recommended");
    p.tab(Panel::Full);
    assert!(p.lines().iter().any(|l| l == ALL_THERE));
    p.tab(Panel::Graphics).pick("see-far", "off").tab(Panel::Full);
    assert_eq!(
        p.says("Settings").as_deref(),
        Some("Small things far away from Yours to off")
    );
}

// ---- 5. the foot

/// switches.js 5: the foot says what each is for and what it means as it stands. It has room for both from
/// the start, so the window keeps its height. (That the lines fit is for the window.)
#[test]
fn the_foot_says_what_it_means_now() {
    let mut p = Page::open(Who::Same);
    fine(&mut p);
    for (id, [about, off, on]) in IDS.iter().zip(TEXTS) {
        let (off, on) = (format!("{about} {off}"), format!("{about} {on}"));
        for line in [&off, &on] {
            assert!(p.has_room_for(line), "{line}");
        }
        assert_eq!(hint(&p.row(id)), off);
        p.flip(id);
        assert_eq!(hint(&p.row(id)), on);
    }
}

// ---- 7. a pack without them, picks from before them

/// switches.js 7: a pack without any has no rows and no heading for them, and "Fine-tune" says so.
#[test]
fn a_pack_without_any() {
    let mut old = with(setup(Who::Same), json!({"switches": []}));
    old["choices"]["see"] = json!({});
    let mut p = Page::with(old);
    p.tab(Panel::Graphics);
    assert_eq!(
        hint(&p.row_at(RowKey::Fine)),
        "Five more settings, for when the preset is not enough."
    );
    p.act(Action::Fine);
    assert_eq!(seen(&p), []);
    assert!(p.row("farz").shown);
}

/// switches.js 7: picks an older app wrote before it restarted know no switches. One that is on in the game
/// stays on.
#[test]
fn picks_from_before_the_switches() {
    let mut old = picks(Who::Same);
    old.see.clear();
    old.set("fov", 1.95);
    let mut p = Page::empty();
    p.load_after_restart(in_game("far", "on"), old);
    assert_eq!(see(&p), ["on", "off", "off", "off"]);
    assert_eq!(p.s().fov(), 1.95);
    let was = p.model.was.as_ref().expect("the pack is in the game");
    assert_eq!(was.see["far"], "on");
}

// ---- 9. picks that wait for the next start, a game that dropped the pack

/// The last picks the engine was told to keep. None: it was told nothing.
fn kept(p: &mut Page) -> Option<Option<Value>> {
    let asked = p.wait(500).asked().into_iter().rev();
    asked
        .filter_map(|a| match a {
            Ask::Keep(picks) => Some(picks),
            _ => None,
        })
        .next()
}

/// switches.js 9: only the switch is kept for the next start, and nothing once it is switched back.
#[test]
fn a_switch_is_kept_for_the_next_start() {
    let mut p = Page::open(Who::Same);
    fine(&mut p).flip("see-heroes");
    assert_eq!(kept(&mut p), Some(Some(json!({"see": {"heroes": "on"}}))));
    p.flip("see-heroes");
    assert_eq!(kept(&mut p), Some(None));
}

/// switches.js 9: at the next start they are back, as far as they can still be picked, and are on the screen
/// at once. "Drop them" goes back to what is in the game.
#[test]
fn the_last_picks_come_back() {
    let last = json!({"ext": "default",
        "see": {"far": "on", "glow": "yours", "gone": "on", "heroes": "maybe"}});
    let mut p = Page::with(with(setup(Who::Same), json!({"lastPicks": last})));
    assert_eq!(p.heading(), "Your last picks are back");
    assert_eq!(p.sub_links(), ["Drop them", "1 change"]);
    assert_eq!(see(&p), ["on", "off", "off", "off"]);
    assert_eq!(p.s().see.len(), 4, "no switch that is gone");
    assert_eq!(p.s().get("ext"), None, "and no row that is gone");
    let was = p.model.was.as_ref().expect("the pack is in the game");
    assert_eq!(was.see["far"], "off", "not in the game yet");
    p.tab(Panel::Graphics);
    assert_eq!(seen(&p).len(), 5);
    p.press("Drop them");
    assert_eq!(see(&p), ["off"; 4]);
    assert_eq!(p.heading(), "Your setup is ready");
}

/// switches.js 9: when all of them are things that are gone, no picks are back.
#[test]
fn last_picks_that_are_all_gone() {
    let last = json!({"ext": "default", "see": {"gone": "on"}});
    let p = Page::with(with(setup(Who::Same), json!({"lastPicks": last})));
    assert_eq!(p.heading(), "Your setup is ready");
}

/// switches.js 9: the game was updated and dropped the pack, then the app restarted into a new version. The
/// old app's picks know neither: the window still says that the pack is switched off, the switch stands as it
/// was, and nothing counts as picked. Installed, it is still on.
#[test]
fn an_update_of_the_app_after_one_of_the_game() {
    let mut dropped = in_game("far", "on");
    dropped["choices"]["dropped"] = json!("gameinfo");
    let mut old = picks(Who::Same);
    old.see.clear();
    old.set("ext", "3500");
    let mut p = Page::empty();
    p.load_after_restart(dropped.clone(), old);
    assert_eq!(p.heading(), "The pack is switched off");
    assert_eq!(p.sub(), "Install puts it back. 1 change from recommended");
    assert_eq!(see(&p), ["on", "off", "off", "off"]);
    assert_eq!(kept(&mut p).flatten(), None);
    let after = p.installed(dropped);
    p.go().hear(Hear::Game(false)).hear(Hear::Installed(
        json!({"ok": true, "title": "", "why": "", "notes": []}),
        Some(after),
    ));
    p.wait(1000).press("Change something");
    assert_eq!(see(&p), ["on", "off", "off", "off"]);
    assert_eq!(p.heading(), "Your setup is ready");
}
