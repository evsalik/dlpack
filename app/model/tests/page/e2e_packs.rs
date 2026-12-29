//! From e2e-packs.js (app 1.2.1 and 1.3.0): what the window makes of the real packs 6.5.0 and 6.6.0, first
//! installs and the update from one to the other, and the rules by which a pack's description goes over the
//! window's own rows (host.js `rows()`, `load()`, `offered()`, `offer()`), also for packs older or newer than
//! this app.
//!
//! packs.json is what the engine of app 1.3.0 says about three packs on a PC that never had one, at
//! 3840×2160, with neutral folders and a short changelog. It was taken from the engine itself, run on a
//! practice folder.
//!
//! Left to the engine's tests: which files, maps and lines of gameinfo.gi an install writes, that an update
//! needs no download, and that picks are read back from the game.

use crate::page::{Ask, Hear, Page, hint, on, switch, words};
use crate::pc::with;
use dlpack_model::view::RowKey;
use dlpack_model::{Group, Panel, Rec, Topic, Val, YOURS_MIP};
use serde_json::{Value, json};

const MENUS: &str = "4:3 menu fixes";

// ---- the PCs. The other e2e sets use them, too

/// The engine's JSON for this pack on a PC that never had one: "6.5.0-beta.9", "6.5.0", "6.6.0".
pub fn first(pack: &str) -> Value {
    let all: Value = serde_json::from_str(include_str!("packs.json")).expect("packs.json is JSON");
    assert!(all[pack].is_object(), "no pack {pack}");
    all[pack].clone()
}

/// `setup` with some of the picks replaced. Mods, switches and options are replaced one by one.
pub fn picked(mut setup: Value, picks: Value) -> Value {
    for (key, value) in picks.as_object().expect("picks are an object") {
        match value.as_object() {
            Some(some) => {
                for (name, value) in some {
                    setup["choices"][key][name] = value.clone();
                }
            }
            None => setup["choices"][key] = value.clone(),
        }
    }
    setup
}

/// The same pack in the game, as its first install at 16:9 left it.
pub fn in_game(pack: &str) -> Value {
    let setup = with(first(pack), json!({"packInGame": pack}));
    let shape = pack != "6.6.0";
    picked(setup, json!({"fresh": false, "mods": {MENUS: shape}}))
}

/// Pack 6.5.0 with all its defaults is in the game, and 6.6.0 is on the PC.
pub fn update() -> Value {
    let news =
        json!([{"name": MENUS, "version": "3", "lines": ["Updated for the new Deadlock build (6953)."]}]);
    let setup = with(
        first("6.6.0"),
        json!({"packInGame": "6.5.0", "newer": true, "whatsNew": news}),
    );
    let all_on: serde_json::Map<String, Value> = first("6.5.0")["choices"]["mods"]
        .as_object()
        .unwrap()
        .keys()
        .map(|name| (name.clone(), json!(true)))
        .collect();
    picked(
        setup,
        json!({"fresh": false, "flash": "full", "thick": "1.5", "mods": all_on}),
    )
}

/// The mods of the pack that are switched off, in the pack's order.
fn off(p: &Page) -> Vec<&str> {
    let mods = p.pack().mods.iter();
    mods.filter(|m| !p.s().has(&m.name))
        .map(|m| m.name.as_str())
        .collect()
}

/// The choices of a row as they can be read: "Classic", with " *" when it is recommended and " <" when it is
/// picked.
fn read(p: &Page, id: &str) -> Vec<String> {
    let mark = |o: dlpack_model::view::OptionView| {
        let (best, now) = (
            if o.recommended { " *" } else { "" },
            if o.picked { " <" } else { "" },
        );
        format!("{}{best}{now}", o.label)
    };
    p.choices(id).options.into_iter().map(mark).collect()
}

/// The settings and mods of the open tab that can be seen, by id or name, from the top down.
/// The same of every part of Graphics.
fn every_listed(p: &mut Page) -> Vec<String> {
    let rows = p.every_shown().into_iter();
    rows.filter_map(|r| match r.key {
        RowKey::Setting(id) => Some(id),
        _ => None,
    })
    .collect()
}

/// The names of the parts of Graphics.
fn part_names(p: &Page) -> Vec<String> {
    let parts = p.panel().parts.expect("the line of parts");
    parts.tabs.into_iter().map(|t| t.label).collect()
}

/// The ids of the rows of the open part that can be seen.
fn seen_keys(p: &Page) -> Vec<String> {
    let rows = p.panel().rows.into_iter().filter(|r| r.shown);
    rows.filter_map(|r| match r.key {
        RowKey::Setting(id) => Some(id),
        _ => None,
    })
    .collect()
}

fn listed(p: &mut Page) -> Vec<String> {
    let rows = p.panel().rows.into_iter().filter(|r| r.shown);
    rows.filter_map(|r| match r.key {
        RowKey::Setting(id) => Some(id),
        RowKey::Mod(name) => Some(name),
        _ => None,
    })
    .collect()
}

/// The Graphics tab. A click reaches its row whichever part is open.
fn graphics(p: &mut Page) -> &mut Page {
    p.tab(Panel::Graphics)
}

fn tip(p: &Page, id: &str, value: &str) -> String {
    p.option(id, value).hint.line()
}

/// The entry of `list` whose `key` is `is`, to change it.
fn entry<'a>(list: &'a mut Value, key: &str, is: &str) -> &'a mut Value {
    let list = list.as_array_mut().expect("a list");
    list.iter_mut().find(|x| x[key] == is).expect(is)
}

// ---- 1. a first install of 6.6.0 at 16:9

/// e2e-packs.js 1: nothing differs from what is recommended, and every row starts as decided.
#[test]
fn first_install_of_660_starts_as_decided() {
    let p = Page::with(first("6.6.0"));
    assert_eq!(p.pack().pack, "6.6.0");
    assert!(p.s().fresh);
    assert_eq!(p.changes(), 0);
    for (id, start) in [
        ("flash", "classic"),
        ("thick", "1"),
        ("fov", "2.4"),
        ("light", "brighter"),
        ("low", "on"),
        ("voice", "100"),
        ("bind", "off"),
        ("res", "keep"),
    ] {
        assert_eq!(p.val(id), start, "{id}");
    }
}

/// e2e-packs.js 1: 15 of the 18 mods are on. The engine has the 4:3 mod ticked at any size; the window takes
/// it out at 16:9, before anything is clicked.
#[test]
fn first_install_of_660_leaves_three_mods_off() {
    assert_eq!(first("6.6.0")["choices"]["mods"][MENUS], true);
    let p = Page::with(first("6.6.0"));
    assert_eq!(p.pack().mods.len(), 18);
    assert_eq!(off(&p), [MENUS, "No music, quieter guns", "Kill sounds"]);
}

/// e2e-packs.js 1, 2 and 3: the line under the heading. It counts the two mods of the map with the others.
#[test]
fn first_installs_say_recommended_settings() {
    let narrow = picked(
        with(first("6.6.0"), json!({"now": "1440×1080"})),
        json!({"now": "1440×1080"}),
    );
    for (setup, line) in [
        (first("6.6.0"), "17 mods, recommended settings"),
        (narrow, "18 mods, recommended settings"),
        (first("6.5.0"), "20 mods, recommended settings"),
    ] {
        let p = Page::with(setup);
        assert_eq!(p.heading(), "Ready to install");
        assert_eq!(p.sub(), line);
    }
}

/// e2e-packs.js 1: the foot line has the pack's long text for a mod, for a row of choices and for the two
/// rows of the map that belong to a mod.
#[test]
fn the_long_texts_of_660_are_at_the_foot() {
    let mut p = Page::with(first("6.6.0"));
    p.mods(Group::Fps);
    let line = hint(&p.mod_row("Particle Pruning"));
    assert!(line.starts_with("CompLock's lighter effects"), "{line}");
    p.mods(Group::Qol);
    let line = hint(&p.row("flash"));
    assert!(
        line.starts_with("Body hits no longer light up the enemy"),
        "{line}"
    );
    p.tab(Panel::Map);
    let line = tip(&p, "light", "brighter");
    assert!(line.starts_with("CompLock's brighter, flatter light"), "{line}");
    let line = hint(&p.row("low"));
    assert!(line.starts_with("Swaps 414"), "{line}");
}

/// e2e-packs.js 1: three Sol colours in the pack's words, explained in the row.
#[test]
fn sol_colours_of_660() {
    let mut p = Page::with(with(first("6.6.0"), json!({"sol": true})));
    p.tab(Panel::Map).pick("light", "sol");
    assert_eq!(read(&p, "solc"), ["Sol's own * <", "Richer", "Vibrant"]);
    let what = p.row("solc").what.expect("explained");
    assert!(what.always);
    assert_eq!(
        what.text,
        "How strong the map's colours are. The textures stay the same."
    );
    assert_eq!(
        tip(&p, "solc", "today"),
        "The colours as Sol's author made them. Only the dark screen edges are gone. Recommended."
    );
    assert_eq!(
        tip(&p, "solc", "richer"),
        "Halfway between Sol's own and Vibrant."
    );
}

/// e2e-packs.js 1: opened again after that install: the same picks, still nothing that differs.
#[test]
fn opened_again_after_a_first_install() {
    let p = Page::with(in_game("6.6.0"));
    assert!(!p.s().fresh);
    assert_eq!(p.changes(), 0);
    assert_eq!(off(&p).len(), 3);
    assert_eq!((p.val("flash"), p.val("thick")), ("classic".into(), "1".into()));
    assert_eq!(p.fresh_tabs(), Vec::<String>::new());
}

/// e2e-packs.js 1 and 4: "Full list" says that there is nothing left to install.
#[test]
fn nothing_to_install_after_an_install() {
    let mut p = Page::with(in_game("6.6.0"));
    assert_eq!(p.sub(), "17 mods, recommended settings");
    p.tab(Panel::Full);
    let lines = p.lines();
    assert!(
        lines.iter().any(|l| l == "Your game already has all of this"),
        "{lines:?}"
    );
}

// ---- 2. a PC that plays at 4:3

/// e2e-packs.js 2: 16 of 18 mods are on there, and the 4:3 mod goes when 16:9 is picked.
#[test]
fn first_install_at_4_3() {
    let narrow = picked(
        with(first("6.6.0"), json!({"now": "1440×1080"})),
        json!({"now": "1440×1080", "cw": "1440", "ch": "1080"}),
    );
    let mut p = Page::with(narrow);
    assert_eq!(off(&p), ["No music, quieter guns", "Kill sounds"]);
    assert_eq!(p.changes(), 0);
    p.tab(Panel::Graphics).pick("res", "1920x1080");
    assert_eq!(off(&p), [MENUS, "No music, quieter guns", "Kill sounds"]);
}

// ---- 3. 6.5.0, and the update to 6.6.0

/// e2e-packs.js 3: a pack from before this app. Its own defaults are what it recommends, though the window's
/// rows start from others, and all 18 mods are on.
#[test]
fn first_install_of_650_starts_as_that_pack_says() {
    let mut p = Page::with(first("6.5.0"));
    assert_eq!(p.changes(), 0);
    assert_eq!(off(&p), Vec::<&str>::new());
    p.mods(Group::Qol);
    assert_eq!(read(&p, "flash"), ["Off", "Whole body * <", "Classic"]);
    assert_eq!(read(&p, "thick"), ["Off", "1x", "1.5x * <", "2x"]);
}

/// e2e-packs.js 3: 6.5.0 has no long texts, so the foot line has the short ones and those of the window.
#[test]
fn the_short_texts_of_650_are_at_the_foot() {
    let mut p = Page::with(first("6.5.0"));
    p.mods(Group::Fps);
    assert_eq!(
        hint(&p.mod_row("Particle Pruning")),
        "Warnings stay; glow, smoke and sparks go."
    );
    p.mods(Group::Qol);
    assert_eq!(hint(&p.row("flash")), "Body hits never flash, headshots do.");
    p.tab(Panel::Map);
    assert_eq!(
        tip(&p, "light", "brighter"),
        "CompLock's brighter, clearer map lighting."
    );
    assert_eq!(
        hint(&p.row("low")),
        "Simpler textures on the map, with the same shapes."
    );
}

/// e2e-packs.js 3 and 4: two Sol colours. That pack calls them "Today" and "Vibrant" and does not explain the
/// row: then the window's own names and texts are better.
#[test]
fn sol_colours_of_650_have_the_windows_names() {
    let setup = with(first("6.5.0"), json!({"sol": true}));
    assert_eq!(setup["solColors"][0]["name"], "Today");
    let mut p = Page::with(setup);
    p.tab(Panel::Map).pick("light", "sol");
    assert_eq!(read(&p, "solc"), ["Sol's own * <", "Vibrant"]);
    assert_eq!(
        tip(&p, "solc", "today"),
        "The colours as Sol's author made them. Recommended."
    );
    let what = p.row("solc").what.expect("explained");
    assert_eq!(
        what.text,
        "How strong the map's colours are. The textures stay the same."
    );
}

/// e2e-packs.js 3: the voices. 6.5.0 recommends full volume, 6.6.0 nothing: there the slider has no dot.
#[test]
fn the_voices_are_recommended_by_650_only() {
    let best = |pack| {
        let mut p = Page::with(first(pack));
        p.tab(Panel::Sound);
        assert_eq!(p.slider("voice").text, "100%");
        p.slider("voice").marks.best
    };
    let dot = best("6.5.0").expect("a dot");
    assert_eq!((dot.from, dot.to, dot.off), (1.0, None, true));
    assert_eq!(best("6.6.0"), None);
}

/// e2e-packs.js 3: with the defaults of 6.5.0 in the game, 6.6.0 recommends two things differently and
/// nothing else in its rows. The mods it no longer recommends stay on. The two that are optional now count as
/// changes (the page did not count them); the 4:3 menu fixes, recommended at 4:3, do not.
#[test]
fn the_update_brings_two_changes() {
    let mut p = Page::with(update());
    assert_eq!(p.pack().changes(p.s()), ["flash", "thick"]);
    assert_eq!(p.changes(), 4);
    assert_eq!(off(&p), Vec::<&str>::new());
    assert_eq!(p.mine_tabs(), ["Mods"]);
    assert_eq!(
        p.tab_view(Panel::Mods).tip,
        [
            "Headshot-only hit flash: Whole body",
            "Outline width: 1.5x",
            "No music, quieter guns on",
            "Kill sounds on"
        ]
    );
    p.mods(Group::Qol);
    assert_eq!(read(&p, "flash"), ["Off", "Whole body <", "Classic *"]);
    assert_eq!(read(&p, "thick"), ["Off", "1x *", "1.5x <", "2x"]);
    let line = hint(&p.row("flash"));
    assert!(line.ends_with(" Recommended Classic."), "{line}");
    let line = hint(&p.row("thick"));
    assert!(line.ends_with(" Recommended 1x."), "{line}");
    for name in [MENUS, "No music, quieter guns", "Kill sounds"] {
        assert!(on(&p.mod_row(name)), "{name}");
        assert_eq!(words(&p.mod_row(name)), "", "{name}");
    }
}

/// e2e-packs.js 3: "everything recommended" changes only those two, and takes the optional mods out.
#[test]
fn everything_recommended_after_the_update() {
    let p = Page::with(update());
    let mut s = p.s().clone();
    p.pack().reset(&mut s);
    let mut wanted = p.s().clone();
    wanted.set("flash", "classic");
    wanted.set("thick", "1");
    for name in ["No music, quieter guns", "Kill sounds"] {
        wanted.mods.insert(name.to_string(), false);
    }
    assert_eq!(s, wanted);
}

const PLAN: &str = "Headshot-only hit flash Whole body, recommended Classic | \
    Outline width 1.5x, recommended 1x | On No music, quieter guns, Kill sounds";

/// e2e-packs.js 3: 6.6.0 comes in while the window is open. The picks stay, and the list has those two lines
/// and the two optional mods, nothing else.
#[test]
fn the_update_arrives_in_the_open_window() {
    let mut p = Page::with(in_game("6.5.0"));
    assert_eq!(p.sub(), "20 mods, recommended settings");
    p.arrives(update(), "12:41");
    assert_eq!(p.heading(), "Pack 6.6.0 is ready");
    assert_eq!(p.sub_links(), ["What's new", "4 changes"]);
    assert_eq!((p.val("flash"), p.val("thick")), ("full".into(), "1.5".into()));
    p.press("4 changes");
    assert_eq!(p.lines(), [format!("Your picks: {PLAN}")]);
    assert_eq!(p.panel_links(), ["Use everything recommended"]);
}

/// e2e-packs.js 3: an install of the update keeps the picks. "Use everything recommended" then changes the
/// two rows and takes the two optional mods out, and after another install nothing differs any more.
#[test]
fn the_update_is_installed_and_then_everything_recommended() {
    let worked = || json!({"ok": true, "title": "", "why": "", "notes": []});
    let kept = with(
        update(),
        json!({"packInGame": "6.6.0", "newer": false, "whatsNew": []}),
    );
    let mut p = Page::with(update());
    p.install(kept.clone(), worked()).press("Change something");
    assert_eq!((p.val("flash"), p.val("thick")), ("full".into(), "1.5".into()));
    p.press("4 changes from recommended")
        .press("Use everything recommended");
    assert_eq!(p.says("Your old picks").as_deref(), Some(PLAN));
    assert_eq!((p.val("flash"), p.val("thick")), ("classic".into(), "1".into()));
    let optional = ["No music, quieter guns", "Kill sounds"];
    assert_eq!(off(&p), optional);
    let done = json!({"flash": "classic", "thick": "1", "mods": {optional[0]: false, optional[1]: false}});
    p.install(picked(kept, done), worked());
    p.press("Change something");
    assert_eq!(p.sub(), "18 mods, recommended settings");
}

// ---- 4. Project Sol with one of its colours through the update

/// The update on a PC that has Project Sol in one of its colours in the game.
fn sol_update(colour: &str) -> Value {
    picked(
        with(update(), json!({"sol": true})),
        json!({"light": "sol", "solc": colour}),
    )
}

/// e2e-packs.js 4: the update still shows the colour that is in the game, among the three of 6.6.0.
#[test]
fn the_update_keeps_the_sol_colour() {
    for (id, row) in [
        ("vibrant", ["Sol's own *", "Richer", "Vibrant <"]),
        ("today", ["Sol's own * <", "Richer", "Vibrant"]),
    ] {
        let mut p = Page::with(sol_update(id));
        assert_eq!((p.val("light"), p.val("solc")), ("sol".into(), id.into()));
        p.tab(Panel::Map);
        assert_eq!(read(&p, "solc"), row);
    }
}

/// e2e-packs.js 4: "Full list" speaks of no download for it.
#[test]
fn the_update_needs_no_new_download_of_sol() {
    for id in ["vibrant", "today"] {
        let mut p = Page::with(sol_update(id));
        p.tab(Panel::Full);
        let lines = p.lines();
        assert!(
            !lines.iter().any(|l| l.to_lowercase().contains("download")),
            "{lines:?}"
        );
    }
}

// ---- 5. what the pack hides, shown again

const SWITCHES: [&str; 4] = ["see-far", "see-heroes", "see-effects", "see-glow"];

/// e2e-packs.js 5: 6.5.0 has no such switches, and the window makes no heading for them.
#[test]
fn no_switches_in_650() {
    let mut p = Page::with(first("6.5.0"));
    p.tab(Panel::Graphics);
    assert_eq!(part_names(&p), ["Main", "Detail"]);
    assert_eq!(
        every_listed(&mut p),
        [
            "res", "fov", "preset", "textures", "filter", "shader", "cpu", "farz"
        ]
    );
}

/// e2e-packs.js 5: after the update there are four, all off, in a part of their own behind the draw
/// distance. None is marked as new. There is no row for the map extents: the draw distance stands for both
/// lines.
#[test]
fn four_switches_after_the_update() {
    let mut p = Page::with(update());
    p.tab(Panel::Graphics);
    assert_eq!(part_names(&p), ["Main", "Detail", "Show more (costs FPS)"]);
    assert_eq!(seen_keys(&p), ["res", "fov", "preset"]);
    let mut all = vec![
        "res", "fov", "preset", "textures", "filter", "shader", "cpu", "farz",
    ];
    all.extend(SWITCHES);
    assert_eq!(every_listed(&mut p), all);
    for id in SWITCHES {
        assert!(!on(&p.row(id)), "{id}");
        assert_eq!(words(&p.row(id)), "", "{id}");
    }
    assert_eq!(
        p.changes(),
        4,
        "none of them is a change: flash, thick and the two optional mods are"
    );
}

/// e2e-packs.js 5: a switch the player's pack did not have yet is off, and no news: no dot, no "New".
#[test]
fn a_switch_the_game_says_nothing_about_is_off() {
    let mut setup = update();
    setup["choices"]["see"] = json!({"far": "off"});
    let mut p = Page::with(setup);
    for id in SWITCHES {
        assert_eq!(p.val(id), "off", "{id}");
    }
    graphics(&mut p);
    assert_eq!(words(&p.row("see-glow")), "");
    assert_eq!(p.fresh_tabs(), Vec::<String>::new());
}

/// e2e-packs.js 5: switched on, it is a change, says what it does now, and costs what the pack says.
#[test]
fn a_switch_is_switched_on() {
    let mut p = Page::with(first("6.6.0"));
    graphics(&mut p);
    let far = p.row("see-far");
    assert_eq!(switch(&far).gain.as_deref(), Some("−6% FPS"));
    assert_eq!(
        hint(&far),
        "Crates, golden statues, troopers and their health bars stay visible about twice as far away. Off: \
         what looks small on the screen is not drawn. More FPS."
    );
    p.flip("see-far").flip("see-glow");
    let (far, glow) = (p.row("see-far"), p.row("see-glow"));
    assert!(on(&far) && on(&glow));
    assert_eq!(words(&far), "recommended off");
    assert_eq!(
        hint(&far),
        "Crates, golden statues, troopers and their health bars stay visible about twice as far away. On: \
         drawn as far away as in the game itself."
    );
    assert_eq!(switch(&glow).gain, None, "nobody has measured it");
    assert_eq!(p.pack().changes(p.s()), ["see-far", "see-glow"]);
    assert_eq!(
        p.tab_view(Panel::Graphics).tip,
        ["Small things far away: On", "Trooper and boss glow: On"]
    );
}

/// e2e-packs.js 5: read back from the game after they were installed. The part they are in has a dot from
/// the start, so that what differs does not go unnoticed.
#[test]
fn switches_in_the_game_are_read_back() {
    let mut p = Page::with(picked(
        in_game("6.6.0"),
        json!({"see": {"far": "on", "glow": "on"}}),
    ));
    p.tab(Panel::Graphics);
    let state = SWITCHES.map(|id| on(&p.row(id)));
    assert_eq!(state, [true, false, false, true]);
    let parts = p.panel().parts.expect("the line of parts");
    assert!(parts.tabs[2].mine);
}

/// e2e-packs.js 5: the heading after the update, and what the finished screen says about two switches.
#[test]
fn the_finished_screen_names_the_switches() {
    let p = Page::with(update());
    assert_eq!(p.heading(), "Pack 6.6.0 is ready");
    let mut p = Page::with(in_game("6.6.0"));
    graphics(&mut p);
    p.flip("see-far").flip("see-glow");
    let mut reply = json!({"ok": true, "title": "", "why": "", "notes": []});
    reply["gain"] = json!({"first": false, "change": -0.0522, "total": 0.44, "changeLow": null,
        "totalLow": null, "rows": [{"name": "Small things far away", "how": "settings", "avg": -0.0522},
            {"name": "Trooper and boss glow", "how": "settings", "avg": null}]});
    let after = picked(in_game("6.6.0"), json!({"see": {"far": "on", "glow": "on"}}));
    p.install(after, reply);
    let bars = p.figure().expect("a figure").bars;
    let lines: Vec<(&str, &str, &str)> = bars
        .iter()
        .map(|b| (b.name.as_str(), b.word.as_str(), b.gain.as_str()))
        .collect();
    assert_eq!(
        lines,
        [
            ("Small things far away", "", "about −5.2%"),
            ("Trooper and boss glow", "on", "")
        ]
    );
}

/// e2e-packs.js 5: a switch that was not installed is back at the next start, and "Drop them" takes only that
/// one away again.
#[test]
fn a_switch_among_the_last_picks() {
    let setup = picked(in_game("6.6.0"), json!({"see": {"far": "on", "glow": "on"}}));
    let mut p = Page::with(with(setup, json!({"lastPicks": {"see": {"heroes": "on"}}})));
    let state = |p: &Page| SWITCHES.map(|id| p.val(id));
    assert_eq!(p.heading(), "Your last picks are back");
    assert_eq!(state(&p), ["on", "on", "off", "on"]);
    p.press("Drop them");
    assert_eq!(p.heading(), "The pack is in your game");
    assert_eq!(state(&p), ["on", "off", "off", "on"]);
}

/// e2e-packs.js 5: a game update took the lines out of the game: the picks for them stay.
#[test]
fn switches_stay_when_the_game_drops_the_pack() {
    let setup = picked(
        with(in_game("6.6.0"), json!({"packInGame": ""})),
        json!({"dropped": "gameinfo", "see": {"far": "on", "glow": "on"}}),
    );
    let p = Page::with(setup);
    assert_eq!(p.heading(), "The pack is switched off");
    assert_eq!(SWITCHES.map(|id| p.val(id)), ["on", "off", "off", "on"]);
}

/// e2e-packs.js 5: "Game's own" for the draw distance, picked and read back.
#[test]
fn draw_distance_of_the_game() {
    let mut p = Page::with(in_game("6.6.0"));
    graphics(&mut p).pick("farz", "default");
    assert_eq!(read(&p, "farz"), ["6000 *", "Game's own <"]);
    assert!(p.option("farz", "6000").in_game);
    assert_eq!(p.pack().changes(p.s()), ["farz"]);
    let mut p = Page::with(picked(in_game("6.6.0"), json!({"farz": "default"})));
    p.tab(Panel::Graphics);
    assert_eq!(read(&p, "farz"), ["6000 *", "Game's own <"]);
}

// ---- the pack's description over the window's own rows, for any pack

/// host.js `load()`: the engine always says "dropped", and "" means that the game has the pack: what is in
/// the game is known then, and marked.
#[test]
fn an_empty_word_for_dropped_means_the_pack_is_in_the_game() {
    let setup = in_game("6.6.0");
    assert_eq!(setup["choices"]["dropped"], "");
    let mut p = Page::with(setup);
    p.tab(Panel::Map).pick("light", "game");
    assert!(p.option("light", "brighter").in_game);
    let line = tip(&p, "light", "brighter");
    assert!(line.ends_with(" In your game now."), "{line}");
}

/// host.js `rows()`: a pack that describes no rows of choices (6.5.0-beta.9). The window's own rows for the
/// flash and the outlines stand, with what the window recommends. Groups, figures and texts of the mods are
/// the pack's.
#[test]
fn a_pack_without_rows_of_choices() {
    let setup = first("6.5.0-beta.9");
    assert_eq!(setup["choiceMods"], json!([]));
    let mut p = Page::with(setup);
    p.mods(Group::Fps);
    assert_eq!(listed(&mut p), ["Particle Pruning", "Sound update cap"]);
    assert_eq!(
        hint(&p.mod_row("Particle Pruning")),
        "Keeps shapes and warnings, removes glow, smoke and sparks."
    );
    p.mods(Group::Qol);
    assert_eq!(
        listed(&mut p),
        [
            "flash",
            "thick",
            MENUS,
            "No air move indicator",
            "HUD++",
            "No camera shake",
            "No UI blur",
            "Flat HP bars",
            "Alive counter (R6 style)",
            "No music, quieter guns",
            "Kill sounds"
        ]
    );
    assert_eq!(read(&p, "flash"), ["Off", "Whole body <", "Classic *"]);
    assert_eq!(read(&p, "thick"), ["Off", "1x *", "1.5x <", "2x"]);
}

/// host.js `rows()`: a pack from before mods had a tab. The window's own group and text count for the mods it
/// knows, the pack's for the others.
#[test]
fn a_pack_that_names_no_tabs() {
    let mut setup = first("6.5.0");
    for m in setup["mods"].as_array_mut().unwrap() {
        let m = m.as_object_mut().unwrap();
        m.remove("tab");
        m.insert("group".into(), json!("qol"));
        m.insert("tip".into(), json!("Theirs."));
    }
    let new = json!({"name": "Brand new", "group": "qol", "tip": "Its own text.", "fps": "", "about": "",
        "start": true, "recommended": true, "at": []});
    setup["mods"].as_array_mut().unwrap().push(new);
    let mut p = Page::with(picked(setup, json!({"mods": {"Brand new": true}})));
    p.mods(Group::Fps);
    assert_eq!(
        listed(&mut p),
        ["HUD++", "Flat HP bars", "Particle Pruning", "Sound update cap"]
    );
    assert_eq!(
        hint(&p.mod_row("HUD++")),
        "A cleaner HUD with cooldowns and timers. Costs less FPS."
    );
    p.mods(Group::Qol);
    assert_eq!(hint(&p.mod_row("Brand new")), "Its own text.");
}

/// host.js `rows()`: another pack is read into the same window. Nothing the pack before it described stays.
#[test]
fn nothing_of_the_pack_before_stays() {
    let mut p = Page::with(crosshair(|_| {}));
    p.load(first("6.5.0"));
    assert!(p.pack().by("opt:Crosshair").is_none());
    assert!(p.pack().by("see-far").is_none());
    assert_eq!(p.pack().by("flash").unwrap().rec, Rec::Is("full".into()));
    assert_eq!(p.pack().by("voice").unwrap().rec, Rec::Is(Val::Num(100.0)));
    assert_eq!(p.pack(), Page::with(first("6.5.0")).pack());
    p.load(first("6.6.0"));
    assert_eq!(p.pack(), Page::with(first("6.6.0")).pack());
}

/// host.js `load()`: in a practice folder the version says so, once, however often the setup is read.
#[test]
fn a_practice_copy_says_so_behind_its_version() {
    let setup = with(first("6.6.0"), json!({"practice": true}));
    let mut p = Page::with(setup.clone());
    assert_eq!(p.pack().version, "1.3.0 · Practice");
    p.load(setup);
    assert_eq!(p.pack().version, "1.3.0 · Practice");
    p.load(first("6.6.0"));
    assert_eq!(p.pack().version, "1.3.0");
}

/// host.js `rows()`: what this app does not know in a later pack's description changes nothing.
#[test]
fn unknown_fields_change_nothing() {
    let mut setup = first("6.6.0");
    setup["weather"] = json!({"rain": [1, 2]});
    setup["mods"][0]["colour"] = json!("red");
    setup["choiceMods"][0]["shape"] = json!(["round"]);
    setup["choiceMods"][0]["options"][1]["sound"] = json!(3);
    setup["mapMods"]["fog"] = json!({"name": "Fog"});
    setup["switches"][0]["later"] = json!(null);
    setup["rows"]["moon"] = json!({"recommended": false});
    setup["rows"]["see-far"] = json!({"recommended": false});
    setup["rows"]["snow"] = json!({"recommended": "off"});
    setup["rows"]["farz"] = json!({"recommended": "default", "why": "x"});
    setup["rows"]["hide"] = json!(null);
    setup["rows"]["filter"] = json!({"colour": "red"});
    setup["estimate"]["later"] = json!(7);
    let p = Page::with(setup);
    let plain = Page::with(first("6.6.0"));
    assert_eq!(p.pack(), plain.pack());
    assert_eq!(p.s(), plain.s());
    assert_eq!(p.pack().by("see-far").unwrap().rec, Rec::Is("off".into()));
}

/// host.js `rows()`: a pack takes back a recommendation of the window: no mark, no change, no words.
#[test]
fn a_pack_recommends_nothing_in_a_row() {
    let mut setup = first("6.6.0");
    setup["rows"] = json!({"fov": {"recommended": false}, "snow": {"recommended": false}});
    let mut p = Page::with(setup);
    p.tab(Panel::Map).pick("snow", "falling");
    assert!(p.choices("snow").options.iter().all(|o| !o.recommended));
    p.tab(Panel::Graphics).type_fov("2.9");
    assert_eq!(p.fov().marks.best, None);
    assert_eq!(p.fov().described, None);
    assert_eq!(hint(&p.row("fov")), "2.9 is about 131° wide. Higher shows more.");
    assert_eq!(p.changes(), 0);
}

/// host.js `rows()`: a pack's own range for the field of view.
#[test]
fn a_pack_has_its_own_range_for_the_field_of_view() {
    let mut setup = first("6.6.0");
    setup["rows"]["fov"]["recommended"] = json!([2, 2.2]);
    let mut p = Page::with(setup);
    p.tab(Panel::Graphics).type_fov("2.9");
    assert_eq!(
        hint(&p.row("fov")),
        "2.9 is about 131° wide. Higher shows more. Recommended 2 to 2.2."
    );
    assert_eq!(p.fov().described.as_deref(), Some("recommended 2 to 2.2"));
    let mut s = p.s().clone();
    p.pack().reset(&mut s);
    assert_eq!(s.fov(), 2.2, "the start of 2.4 is outside, so the nearest end");
}

/// host.js `rows()`: anything but two numbers, the smaller one first, is for a later app: the window's range
/// stays.
#[test]
fn an_odd_range_for_the_field_of_view_is_left_out() {
    for odd in [
        json!([3, 2]),
        json!([2.2, 2.2]),
        json!([2, 2.2, 3]),
        json!([2]),
        json!(["2", "2.4"]),
        json!(2),
        json!("2 to 2.2"),
        json!(true),
        json!(null),
    ] {
        let mut setup = first("6.6.0");
        setup["rows"]["fov"]["recommended"] = odd.clone();
        // so that this can't be true before the pack's rows are read at all
        setup["rows"]["snow"] = json!({"recommended": false});
        let p = Page::with(setup);
        assert_eq!(p.pack().by("snow").unwrap().rec, Rec::None);
        assert_eq!(p.pack().rec_label("fov"), "1.9 to 2.5", "{odd}");
    }
}

/// host.js `rows()`: the pack's own estimate for its settings. A figure it does not give counts nothing, and
/// so does one that is no number.
#[test]
fn a_figure_the_pack_does_not_give_counts_nothing() {
    for (estimate, all, without_distance) in [
        (json!({"base": 12, "farz": 2, "ext": 1}), 15.36, 12.0),
        (json!({"base": 10, "farz": "3"}), 10.0, 10.0),
        (json!(null), 0.0, 0.0),
    ] {
        let mut p = Page::with(with(first("6.6.0"), json!({"estimate": estimate})));
        assert!((p.pack().config_fps(p.s(), &[]) - all).abs() < 1e-9, "{estimate}");
        graphics(&mut p).pick("farz", "default");
        assert!(
            (p.pack().config_fps(p.s(), &[]) - without_distance).abs() < 1e-9,
            "{estimate}"
        );
    }
}

/// host.js `rows()`: what a switch costs is part of the settings' share, a gain as well. One nobody has
/// measured counts nothing.
#[test]
fn a_switch_counts_with_the_settings() {
    let mut setup = first("6.6.0");
    setup["switches"] = json!([
        {"id": "fog", "name": "Fog", "tip": "The fog.", "off": "none.", "on": "all of it.", "fps": 2.5},
        {"id": "grass", "name": "Grass", "tip": "The grass.", "off": "none.", "on": "all.", "fps": null}]);
    setup["choices"]["see"] = json!({"fog": "off", "grass": "on"});
    let mut p = Page::with(setup);
    graphics(&mut p);
    assert_eq!(every_listed(&mut p)[8..], ["see-fog", "see-grass"]);
    assert_eq!(p.pack().config_fps(p.s(), &[]).round(), 15.0);
    assert_eq!(switch(&p.row("see-fog")).gain.as_deref(), Some("+2.5% FPS"));
    assert_eq!(hint(&p.row("see-grass")), "The grass. On: all.");
    p.flip("see-fog");
    // 1.1536 x 1.025
    assert_eq!((p.pack().config_fps(p.s(), &[]) * 100.0).round(), 1824.0);
}

/// host.js `rows()`: with no figure anywhere there is no total either.
#[test]
fn no_total_without_any_figure() {
    for (setup, total) in [
        (first("6.6.0"), Some("about +52% FPS")),
        (first("6.5.0"), Some("about +52% FPS")),
        (first("6.5.0-beta.9"), None),
        (
            with(first("6.6.0"), json!({"estimate": null, "figures": []})),
            None,
        ),
        (
            with(first("6.6.0"), json!({"estimate": {"base": 10}, "figures": []})),
            Some("about +10% FPS"),
        ),
    ] {
        assert_eq!(Page::with(setup).total().as_deref(), total);
    }
}

/// host.js `rows()`: the two rows of the map belong to mods the pack names. Its figures, its text and its
/// advice for them count, and "partly outdated" goes by the pack's name.
#[test]
fn the_map_rows_are_the_packs_mods() {
    let mut setup = first("6.6.0");
    setup["mapMods"] = json!({
        "low": {"name": "Plain map", "fps": "+1.6%", "about": "Fewer details.", "recommended": true},
        "light": {"name": "Bright map", "fps": "~+3%", "about": "Own words.", "recommended": true}});
    setup["old"] = json!(["Plain map", "HUD++"]);
    let mut p = Page::with(setup);
    let of = |p: &Page, id: &str| p.pack().row_mod.get(id).cloned();
    assert_eq!(of(&p, "low").as_deref(), Some("Plain map"));
    assert_eq!(of(&p, "light").as_deref(), Some("Bright map"));
    assert_eq!(of(&p, "voice").as_deref(), Some("Voice lines"));
    p.tab(Panel::Map);
    let low = p.row("low");
    assert_eq!(words(&low), "partly outdated");
    assert_eq!(switch(&low).gain.as_deref(), Some("+1.6% FPS"));
    assert_eq!(hint(&low), "Fewer details.");
    assert_eq!(read(&p, "light"), ["Game default", "Brighter * <"]);
    let brighter = p.option("light", "brighter");
    assert_eq!(brighter.gain.as_deref(), Some("about +3% FPS"));
    assert_eq!(brighter.hint.line(), "Own words. Recommended.");
    p.flip("low");
    assert_eq!(words(&p.row("low")), "recommended on");
    assert_eq!(p.pack().changes(p.s()), ["low"]);
    p.mods(Group::Fps);
    assert_eq!(words(&p.mod_row("HUD++")), "partly outdated");
    assert_eq!(words(&p.mod_row("Particle Pruning")), "");
}

/// host.js `rows()`: where the pack has no such mod or says nothing about it, the window's own words stay.
#[test]
fn the_map_rows_without_the_packs_words() {
    let none = json!({"name": "", "fps": null, "about": "", "recommended": null});
    let mut p = Page::with(with(
        first("6.6.0"),
        json!({"mapMods": {"low": none, "light": none}}),
    ));
    assert_eq!(p.pack().row_mod["low"], "Low detail map");
    assert_eq!(p.pack().row_mod["light"], "Brighter lighting");
    p.tab(Panel::Map);
    assert_eq!(switch(&p.row("low")).gain.as_deref(), Some("+1.4% FPS"));
    assert_eq!(
        hint(&p.row("low")),
        "Simpler textures on the map, with the same shapes."
    );
    let brighter = p.option("light", "brighter");
    assert_eq!(brighter.gain.as_deref(), Some("+2.1% FPS"));
    assert_eq!(brighter.hint.line(), "CompLock's brighter, clearer map lighting.");
}

/// host.js `rows()`: a pack can put a mod that is a switch into another tab. Its row and its changes are
/// there then.
#[test]
fn mods_on_other_tabs() {
    let mut setup = first("6.6.0");
    for (name, tab) in [
        ("Kill sounds", "sound"),
        ("No UI blur", "graphics"),
        ("Clean teleporter wall", "map"),
    ] {
        entry(&mut setup["mods"], "name", name)["tab"] = json!(tab);
    }
    let mut p = Page::with(picked(setup, json!({"mods": {"No UI blur": false}})));
    p.tab(Panel::Map);
    assert_eq!(listed(&mut p).last().unwrap(), "Clean teleporter wall");
    p.tab(Panel::Sound);
    assert_eq!(listed(&mut p), ["voice", "bind", "Kill sounds"]);
    p.tab(Panel::Graphics);
    assert_eq!(listed(&mut p).last().unwrap(), "No UI blur");
    assert_eq!(words(&p.mod_row("No UI blur")), "recommended on");
    assert_eq!(p.mine_tabs(), ["Graphics"]);
    assert_eq!(p.tab_view(Panel::Graphics).tip, ["No UI blur off"]);
    p.tab(Panel::Mods);
    for name in ["Kill sounds", "No UI blur", "Clean teleporter wall"] {
        assert!(p.try_row(&RowKey::Mod(name.into())).is_none(), "{name}");
    }
}

/// 6.6.0 with a row of choices this app has never heard of, on the Graphics tab. `change` may change it.
fn crosshair(change: impl Fn(&mut Value)) -> Value {
    let mut row = json!({"mod": "Crosshair", "id": "opt:Crosshair", "name": "Crosshair shape",
        "about": "A crosshair of its own.", "tab": "graphics", "group": "fix", "more": "", "rec": "dot",
        "recommended": true, "base": "dot", "off": true, "options": [
            {"id": "off", "label": "Off", "tip": "The game's own."},
            {"id": "dot", "label": "Dot", "tip": "One dot.", "fps": "~+1%"},
            {"id": "cross", "label": "Cross", "tip": "A cross."}]});
    change(&mut row);
    let mut setup = first("6.6.0");
    let entry = json!({"name": "Crosshair", "group": row["group"], "tip": "Short text.", "fps": "",
        "tab": row["tab"], "about": "", "start": true, "recommended": true, "at": []});
    setup["mods"].as_array_mut().unwrap().push(entry);
    setup["choiceMods"].as_array_mut().unwrap().push(row);
    picked(
        setup,
        json!({"mods": {"Crosshair": true}, "options": {"Crosshair": "dot"}}),
    )
}

const SHAPE: &str = "opt:Crosshair";

/// host.js `rows()`: a mod with choices this app does not know becomes a row of its own, at the end of the
/// tab the pack names, and is not listed as a switch as well.
#[test]
fn a_row_of_choices_the_app_does_not_know() {
    let mut p = Page::with(crosshair(|_| {}));
    p.tab(Panel::Graphics);
    assert_eq!(listed(&mut p), ["res", "fov", "preset", SHAPE]);
    let row = p.row(SHAPE);
    assert_eq!(row.name, "Crosshair shape");
    assert_eq!(hint(&row), "A crosshair of its own.");
    assert_eq!(read(&p, SHAPE), ["Off", "Dot * <", "Cross"]);
    assert_eq!(p.option(SHAPE, "dot").gain.as_deref(), Some("about +1% FPS"));
    assert_eq!(tip(&p, SHAPE, "cross"), "A cross.");
    assert_eq!(p.changes(), 0);
    p.tab(Panel::Mods);
    assert!(p.try_row(&RowKey::Mod("Crosshair".into())).is_none());
    assert!(p.try_row(&RowKey::Setting(SHAPE.into())).is_none());
}

/// host.js `rows()`: a pick in such a row is kept under its mod's name. "Off" takes the mod out and remembers
/// the pick.
#[test]
fn picks_in_a_row_the_app_does_not_know() {
    let mut p = Page::with(crosshair(|_| {}));
    p.tab(Panel::Graphics).pick(SHAPE, "cross");
    assert_eq!(p.s().options["Crosshair"], "cross");
    assert!(p.s().has("Crosshair"));
    assert_eq!(p.s().get(SHAPE), None, "not among the rows of the window");
    assert_eq!(p.pack().changes(p.s()), [SHAPE]);
    assert_eq!(p.tab_view(Panel::Graphics).tip, ["Crosshair shape: Cross"]);
    assert_eq!(hint(&p.row(SHAPE)), "A crosshair of its own. Recommended Dot.");
    p.pick(SHAPE, "off");
    assert!(!p.s().has("Crosshair"));
    assert_eq!(p.s().options["Crosshair"], "cross");
    assert_eq!(p.val(SHAPE), "off");
    assert_eq!(p.changes(), 1);
}

/// host.js `rows()`: on the Mods tab it stands with its kind of mod, and has the mod's short text under it
/// and the long one at the foot. A pack may let it start with something and recommend nothing.
#[test]
fn a_row_the_app_does_not_know_on_the_mods_tab() {
    let mut p = Page::with(crosshair(|row| {
        row["tab"] = json!("mods");
        row["more"] = json!("The long text.");
        row["recommended"] = json!(false);
    }));
    p.mods(Group::Fix);
    assert_eq!(listed(&mut p)[0], SHAPE);
    let row = p.row(SHAPE);
    assert_eq!(row.group, Some(Group::Fix));
    assert_eq!(row.what.as_ref().expect("a line").text, "Short text.");
    assert_eq!(hint(&row), "The long text.");
    assert_eq!(read(&p, SHAPE), ["Off", "Dot <", "Cross"]);
    p.pick(SHAPE, "cross");
    assert_eq!(p.changes(), 0);
    p.mods(Group::Qol);
    assert!(!listed(&mut p).contains(&SHAPE.to_string()));
}

/// host.js `rows()`: a player whose pack did not have that mod yet: it starts as on a first install and is
/// new.
#[test]
fn a_row_the_app_does_not_know_is_new() {
    let mut setup = picked(crosshair(|_| {}), json!({"fresh": false}));
    setup["choices"]["mods"]
        .as_object_mut()
        .unwrap()
        .remove("Crosshair");
    setup["choices"]["options"] = json!({});
    let mut p = Page::with(setup);
    assert_eq!(p.val(SHAPE), "dot");
    assert!(p.s().has("Crosshair"));
    assert_eq!(p.fresh_tabs(), ["Graphics"]);
    assert_eq!(p.tab_view(Panel::Graphics).tip, ["New: Crosshair shape"]);
    p.tab(Panel::Graphics);
    assert_eq!(words(&p.row(SHAPE)), "New");
    assert_eq!(hint(&p.row(SHAPE)), "A crosshair of its own. New in the pack.");
}

/// host.js `rows()`: a pack whose own start for such a row is "off" starts without the mod.
#[test]
fn a_row_that_starts_off() {
    let p = Page::with(crosshair(|row| row["rec"] = json!("off")));
    let s = p.pack().empty();
    assert_eq!(s.mods.get("Crosshair"), Some(&false));
    assert_eq!(s.options.get("Crosshair"), None);
    assert_eq!(p.pack().rec_label(SHAPE), "Off");
}

/// host.js `rows()`: which tab and kind the rows of the pack's choices are listed with when the pack leaves
/// them out.
#[test]
fn a_row_without_a_tab_stays_where_the_window_has_it() {
    let mut setup = first("6.6.0");
    for row in setup["choiceMods"].as_array_mut().unwrap() {
        row["tab"] = json!("");
        row["group"] = json!("");
        // so that this can't be true before the pack's rows are read at all
        row["name"] = json!("Named by the pack");
    }
    let p = Page::with(setup);
    for (id, topic, group) in [
        ("flash", Topic::Mods, Some(Group::Qol)),
        ("thick", Topic::Mods, Some(Group::Qol)),
        ("voice", Topic::Sound, None),
    ] {
        let d = p.pack().by(id).unwrap();
        assert_eq!(d.name, "Named by the pack");
        assert_eq!(d.topic, topic, "{id}");
        assert_eq!(d.group, group, "{id}");
    }
}

/// host.js `offered()`: the window's own words for the releases and sizes it knows, plain ones for the
/// others. The size the game runs at now is not listed a second time.
#[test]
fn releases_and_sizes_the_app_does_not_know() {
    let mut p = Page::with(with(
        first("6.6.0"),
        json!({"sol": true, "solVersions": ["1.3", "1.2"],
            "resolutions": ["1280x960", "3840x2160", "2560x1080"]}),
    ));
    p.tab(Panel::Map).pick("light", "sol");
    assert_eq!(read(&p, "solv"), ["1.3", "1.2 * <"]);
    assert_eq!(tip(&p, "solv", "1.3"), "Project Sol 1.3.");
    assert_eq!(
        tip(&p, "solv", "1.2"),
        "The current release: a flat, overcast sky. Recommended."
    );
    p.tab(Panel::Graphics);
    assert_eq!(
        read(&p, "res"),
        ["3840×2160 <", "1280×960", "2560×1080", "Custom"]
    );
    assert_eq!(tip(&p, "res", "1280x960"), "");
}

/// host.js `load()`: colours the app does not know. Where the pack explains the row all words are the pack's,
/// else only for the colours the window has no words for. A colour without a text says its name, and a name
/// stays plain text.
#[test]
fn sol_colours_the_app_does_not_know() {
    let colours = json!([{"id": "today", "name": "As it was", "tip": ""}, {"id": "night", "name": "Night <i>",
        "tip": ""}, {"id": "vibrant", "name": "More", "tip": "Much more."}]);
    let page = |about: &str| {
        let mut p = Page::with(with(
            first("6.6.0"),
            json!({"sol": true, "solColors": colours, "solColorsAbout": about}),
        ));
        p.tab(Panel::Map).pick("light", "sol");
        p
    };
    let p = page("About them.");
    assert_eq!(p.row("solc").what.expect("explained").text, "About them.");
    assert_eq!(read(&p, "solc"), ["As it was * <", "Night <i>", "More"]);
    assert_eq!(tip(&p, "solc", "today"), "As it was. Recommended.");
    assert_eq!(tip(&p, "solc", "night"), "Night <i>.");
    assert_eq!(tip(&p, "solc", "vibrant"), "Much more.");
    let p = page("");
    assert_eq!(read(&p, "solc"), ["Sol's own * <", "Night <i>", "Vibrant"]);
    assert_eq!(tip(&p, "solc", "night"), "Night <i>.");
    assert_eq!(
        tip(&p, "solc", "vibrant"),
        "The most colour, with slightly darker greys."
    );
}

/// host.js `offered()`: a pack without releases or sizes leaves the window's own.
#[test]
fn no_releases_and_no_sizes_from_the_pack() {
    let mut p = Page::with(with(
        first("6.6.0"),
        json!({"sol": true, "solVersions": [], "resolutions": []}),
    ));
    p.tab(Panel::Map).pick("light", "sol");
    assert_eq!(read(&p, "solv"), ["1.2 * <", "1.1"]);
    p.tab(Panel::Graphics);
    assert_eq!(
        read(&p, "res"),
        ["3840×2160 <", "1920×1080", "1440×1080", "Custom"]
    );
}

/// host.js `load()`: Project Sol is only a choice where the engine can put it in.
#[test]
fn no_sol_where_it_can_not_be_picked() {
    let row = |sol: bool| {
        let mut p = Page::with(with(first("6.6.0"), json!({"sol": sol})));
        p.tab(Panel::Map);
        read(&p, "light")
    };
    assert_eq!(row(false), ["Game default", "Brighter <"]);
    assert_eq!(row(true), ["Game default", "Brighter <", "Project Sol"]);
}

// ---- values the pack has no step for

/// A player who has set the mip bias, the filtering, the shader detail, the draw distance and the lines of a
/// switch to something the pack has no step for. `yours`: what the engine calls them.
fn own_values(yours: Value) -> Value {
    picked(
        with(in_game("6.6.0"), json!({"yours": yours})),
        json!({"textures": "yours", "filter": "yours", "shader": "yours", "farz": "keep",
            "see": {"far": "yours"}}),
    )
}

/// host.js `offer()`: each gets a choice of its own at the end of its row, with the value, and it is picked.
#[test]
fn a_value_of_ones_own_is_a_choice() {
    let mut p = Page::with(own_values(
        json!({"textures": "6", "filter": "8", "shader": "2", "farz": "4500"}),
    ));
    assert_eq!(p.s().get("textures"), Some(&Val::Num(YOURS_MIP)));
    p.tab(Panel::Graphics);
    for (id, count, own) in [
        ("textures", 6, "Yours: 6 <"),
        ("filter", 4, "Yours: 8x <"),
        ("shader", 4, "Yours: 2 <"),
    ] {
        let row = read(&p, id);
        assert_eq!(row.len(), count, "{id}: {row:?}");
        assert_eq!(row.last().unwrap(), own, "{id}");
        assert!(
            p.panel().parts.expect("parts").tabs[1].mine,
            "{id}: a dot on Detail"
        );
    }
    assert_eq!(
        tip(&p, "filter", "yours"),
        "As you have it now. In your game now."
    );
    assert!(p.choices("preset").options.iter().all(|o| !o.picked), "a mix");
    assert_eq!(
        p.pack().changes(p.s()),
        ["textures", "filter", "shader", "farz", "see-far"]
    );
}

/// host.js `offer()`: words as they are, "x" only behind a number, and "own" is no value: then it is just
/// "Yours".
#[test]
fn how_a_value_of_ones_own_is_named() {
    let mut p = Page::with(own_values(json!({"filter": "trilinear <b>", "shader": "own"})));
    p.tab(Panel::Graphics);
    for (id, name) in [
        ("textures", "Yours"),
        ("filter", "Yours: trilinear <b>"),
        ("shader", "Yours"),
    ] {
        assert_eq!(p.pack().label(p.s(), id), name);
        assert_eq!(p.choices(id).options.last().unwrap().label, name);
    }
}

/// host.js `offer()`: the draw distance of one's own is named like the others. (The page showed the
/// resolution on that choice by mistake, because both are called "keep"; its other lists had these words.)
#[test]
fn a_draw_distance_of_ones_own() {
    let mut p = Page::with(own_values(json!({"farz": "4500"})));
    assert_eq!(p.pack().label(p.s(), "farz"), "Yours: 4500");
    p.tab(Panel::Graphics);
    assert_eq!(read(&p, "farz"), ["6000 *", "Game's own", "Yours: 4500 <"]);
    assert_eq!(tip(&p, "farz", "keep"), "As you have it now. In your game now.");
}

/// host.js `offer()`: another choice is picked: one's own stays there to go back to, marked as what is in the
/// game.
#[test]
fn back_to_a_value_of_ones_own() {
    let mut p = Page::with(own_values(json!({"textures": "6", "filter": "8", "shader": "2"})));
    p.tab(Panel::Graphics).pick("preset", "comp");
    assert_eq!(p.val("textures"), "4");
    for id in ["textures", "filter", "shader"] {
        let own = p.choices(id).options.pop().unwrap();
        assert!(own.label.starts_with("Yours"), "{id}");
        assert!(own.in_game && !own.picked, "{id}");
        p.pick(id, own.value);
    }
    assert_eq!(p.s().get("textures"), Some(&Val::Num(YOURS_MIP)));
    assert_eq!(p.val("filter"), "yours");
}

/// host.js `load()`: lines of one's own are neither off nor on, so that switch is a row of three choices,
/// also after one was picked. The other switches stay switches.
#[test]
fn a_switch_with_lines_of_ones_own() {
    let mut p = Page::with(own_values(json!({})));
    p.tab(Panel::Graphics);
    assert_eq!(read(&p, "see-far"), ["Off *", "On", "Yours <"]);
    assert_eq!(
        hint(&p.row("see-far")),
        "Crates, golden statues, troopers and their health bars stay visible about twice as far away. Yours: \
         as you have it now."
    );
    assert_eq!(
        tip(&p, "see-far", "yours"),
        "As you have it now. In your game now."
    );
    assert!(!on(&p.row("see-glow")));
    p.pick("see-far", "on");
    assert_eq!(p.s().see["far"], "on");
    assert_eq!(read(&p, "see-far"), ["Off *", "On <", "Yours"]);
    assert!(p.option("see-far", "yours").in_game);
}

/// host.js `choices()`: an install gets those values back under the engine's name for them, so they stay as
/// they are.
#[test]
fn an_install_leaves_values_of_ones_own() {
    let mut p = Page::with(own_values(json!({"textures": "6"})));
    p.asked();
    p.go().hear(Hear::Game(false));
    let sent = p.asked().into_iter().find_map(|a| match a {
        Ask::Install(picks) => Some(*picks),
        _ => None,
    });
    let sent = sent.expect("an install");
    for id in ["textures", "filter", "shader"] {
        assert_eq!(sent.get(id), Some(&Val::text("yours")), "{id}");
    }
    assert_eq!(sent.word("farz"), "keep");
    assert_eq!(sent.see["far"], "yours");
}
