//! From main.js: every choice of every row, what the row then says, its marks, the foot line, and one walk
//! through install, failure and folder. The page's helper `marks` is [`assert_marks`]: what is recommended
//! and what is in the game, worked out from the picks alone, against everything a row shows. Left to the
//! window's own tests: heights, edges, the place of the sliding plate and of the size boxes, one or two lines
//! of the foot, clicks on the marks of a slider, focus and arrow keys, the counting figure.

use crate::page::{Ask, Hear, Page, hint, note, on, switch, words};
use crate::pc::{Who, setup, with};
use dlpack_model::view::{Best, Control, Mark, NoteKind, RowKey, RowView};
use dlpack_model::{Action, Effect, GraphicsPart, Group, Panel, Rec, Side, State, Topic, Val};
use serde_json::{Value, json};

const SHAPE: &str = "4:3 menu fixes";
const NEW_MOD: &str = "No air move indicator";

/// Every setting of the made-up pack, in the order of the rows.
const SETTINGS: [&str; 22] = [
    "flash",
    "thick",
    "light",
    "solv",
    "solc",
    "low",
    "snow",
    "hide",
    "res",
    "fov",
    "preset",
    "textures",
    "filter",
    "shader",
    "cpu",
    "farz",
    "see-far",
    "see-heroes",
    "see-effects",
    "see-glow",
    "voice",
    "bind",
];

// ---- helpers of this set

/// Opens the tab of a setting so that its row can be seen: Sol is picked for its two rows, its part of
/// Graphics is opened.
fn go_to(p: &mut Page, id: &str) {
    let d = p
        .pack()
        .by(id)
        .unwrap_or_else(|| panic!("no setting {id}"))
        .clone();
    p.tab(Panel::of(d.topic));
    if let Some((row, word)) = &d.only {
        p.pick(row, word.as_str());
    }
    if let (Topic::Mods, Some(group)) = (d.topic, d.group) {
        p.act(Action::Group(group));
    }
    if d.topic == Topic::Graphics {
        for part in [GraphicsPart::Main, GraphicsPart::Detail, GraphicsPart::More] {
            if !p.row(id).shown {
                p.act(Action::Part(part));
            }
        }
    }
    assert!(p.row(id).shown, "{id} can be seen");
}

/// Whether the player's pack did not have the row yet.
fn is_new(p: &Page, id: &str) -> bool {
    let d = p.pack().by(id).expect("a setting");
    let Some(was) = &p.model.was else { return false };
    let had = match &d.mod_name {
        Some(name) => was.mods.contains_key(name),
        None => was.get(id).is_some(),
    };
    !had && d.only.is_none() && d.see.is_none() && id != "preset"
}

/// The choice of the row that is in the game, None where nothing is known of it.
fn in_game(p: &Page, id: &str) -> Option<String> {
    let was = p.model.was.as_ref()?;
    if is_new(p, id) || !p.pack().usable(was, id) {
        return None;
    }
    p.pack().value(was, id).map(|v| v.to_string())
}

/// Where a value stands on its slider, 0 to 1.
fn share(p: &Page, id: &str, value: &str) -> f64 {
    if id == "fov" {
        return (value.parse::<f64>().expect("a number") - 1.6) / 1.4;
    }
    let opts = &p.pack().by(id).expect("a setting").opts;
    let at = opts.iter().position(|o| o.id.to_string() == value);
    at.expect("a step") as f64 / (opts.len() - 1) as f64
}

fn assert_near(a: Option<f64>, b: Option<f64>, what: &str) {
    let same = match (a, b) {
        (Some(a), Some(b)) => (a - b).abs() < 1e-6,
        (a, b) => a == b,
    };
    assert!(same, "{what}: {a:?}, not {b:?}");
}

/// The marks of a row: the line or the dot is on what is recommended, the outline or the ring on what is in
/// the game once something else is picked, the plate or the knob on what is picked, and the small words say
/// "New", what is recommended in place of a switch, and what a row waits for.
fn assert_marks(p: &Page, id: &str, when: &str) {
    let d = p.pack().by(id).expect("a setting");
    let row = p.row(id);
    let (v, here, at) = (p.val(id), in_game(p, id), format!("{id}, {when}"));
    let outlined = here.clone().filter(|h| *h != v);
    match &row.control {
        Control::Choice(c) => {
            for o in &c.options {
                let (name, at) = (o.value.to_string(), format!("{at}: {}", o.label));
                let best = matches!(&d.rec, Rec::Is(r) if r.to_string() == name);
                let is_here = here.as_ref() == Some(&name);
                assert_eq!(o.picked, name == v, "{at}: the plate");
                assert_eq!(o.recommended, best, "{at}: the line");
                assert_eq!(o.in_game, is_here && name != v, "{at}: the outline");
                let stock = d.stock.as_ref().is_some_and(|s| s.to_string() == name);
                let spoken = [
                    (best, "recommended"),
                    (is_here, "in your game now"),
                    (stock, "Deadlock's own value"),
                ];
                let spoken: Vec<&str> = spoken.iter().filter(|s| s.0).map(|s| s.1).collect();
                assert_eq!(o.described, spoken.join(", "), "{at}: for a screen reader");
            }
        }
        Control::Slider(s) => {
            assert_eq!(s.steps, d.opts.len(), "{at}: steps");
            assert_eq!(d.opts[s.at].id.to_string(), v, "{at}: the knob");
            assert_eq!(s.text, p.pack().label(p.s(), id), "{at}: the value beside it");
            let best = match &d.rec {
                Rec::Is(r) => Some(Best {
                    from: share(p, id, &r.to_string()),
                    to: None,
                    off: r.to_string() == v,
                }),
                _ => None,
            };
            assert_eq!(s.marks.best, best, "{at}: the dot");
            assert_near(s.marks.ring, outlined.map(|h| share(p, id, &h)), &at);
        }
        Control::Fov(f) => {
            assert_near(Some(f.value), v.parse().ok(), &at);
            assert_near(Some(f.share), Some(share(p, id, &v)), &at);
            assert_eq!(f.text, v, "{at}: the box");
            let Rec::Range(from, to) = d.rec else {
                panic!("the field of view has a recommended range")
            };
            let best = f.marks.best.as_ref().expect("the line of the range");
            assert_near(Some(best.from), Some((from - 1.6) / 1.4), &at);
            assert_near(best.to, Some((to - 1.6) / 1.4), &at);
            assert!(!best.off, "{at}: a range is always drawn");
            assert_eq!(f.described.as_deref(), Some("recommended 1.9 to 2.5"), "{at}");
            assert_near(f.marks.ring, outlined.map(|h| share(p, id, &h)), &at);
        }
        Control::Switch(s) => assert_eq!(s.on, v == "on", "{at}: the switch"),
        other => panic!("{id} is {other:?}"),
    }
    let differs = d.toggle && p.pack().changed(p.s(), id);
    let mut want: Vec<String> = Vec::new();
    if is_new(p, id) {
        want.push("New".into());
    }
    if !p.pack().usable(p.s(), id) {
        want.push("needs Low detail map".into());
    }
    if differs {
        want.push(format!("recommended {}", if v == "on" { "off" } else { "on" }));
    } else if d.toggle && d.old && v == "on" {
        want.push("partly outdated".into());
    }
    let said: Vec<String> = row
        .notes
        .iter()
        // "stock" is not the old page's: tests/stock.rs holds it
        .filter(|n| !matches!(n.kind, NoteKind::Limits | NoteKind::Stock))
        .map(|n| n.text.clone())
        .collect();
    assert_eq!(said, want, "{at}: the small words");
}

/// The rows of settings that can be seen, by their names.
fn settings_seen(p: &Page) -> Vec<String> {
    let rows = p.panel().rows.into_iter();
    rows.filter(|r| r.shown && matches!(r.key, RowKey::Setting(_)))
        .map(|r| r.name)
        .collect()
}

/// The values of the choices a row offers right now, without "Custom".
fn values(p: &Page, id: &str) -> Vec<Val> {
    let options = p.choices(id).options.into_iter().map(|o| o.value);
    options.filter(|v| !v.is("custom")).collect()
}

/// The settings that are a row of choices.
fn rows_of_choices() -> impl Iterator<Item = &'static str> {
    let others = ["fov", "voice", "low", "hide", "bind"];
    SETTINGS
        .into_iter()
        .filter(move |id| !others.contains(id) && !id.starts_with("see-"))
}

/// The settings that are a switch.
fn switches() -> impl Iterator<Item = &'static str> {
    SETTINGS
        .into_iter()
        .filter(|id| ["low", "hide", "bind"].contains(id) || id.starts_with("see-"))
}

/// The mods that are a switch: name, kind, what they do.
fn mods() -> Vec<(String, Group, String)> {
    let setup = setup(Who::Yours);
    let all = setup["mods"].as_array().expect("mods").clone();
    let text = |m: &Value, key: &str| m[key].as_str().expect("a text").to_string();
    let list: Vec<_> = all
        .iter()
        .map(|m| {
            let group = Group::of(&text(m, "group"));
            (text(m, "name"), group, text(m, "about"))
        })
        .filter(|m| !["Headshot-only hit flash", "Thicker outlines"].contains(&m.0.as_str()))
        .collect();
    assert_eq!(list.len(), 16);
    list
}

fn worked(gain: Value) -> Value {
    json!({"ok": true, "title": "", "why": "", "notes": [], "gain": gain})
}

fn did_not_work(title: &str, why: &str) -> Value {
    json!({"ok": false, "title": title, "why": why, "notes": []})
}

/// The PC after an install of what `Yours` had picked: nothing is missing in their setup any more.
fn yours_installed() -> Value {
    let mut after = setup(Who::Yours);
    after["choices"]["hide"] = json!("on");
    after["choices"]["mods"][NEW_MOD] = json!(true);
    after
}

/// What an install of the same settings reports: no change, 48.66 % over the plain game.
fn as_before() -> Value {
    json!({"first": false, "change": 0.0, "total": 0.4866, "changeLow": null, "totalLow": null, "rows": []})
}

// ---- the rows

/// main.js 1: no enemies topic and no enemy outline: the colour of outlines is the game's own setting.
#[test]
fn no_topic_for_enemies() {
    let titles: Vec<&str> = Topic::ALL.iter().map(|t| t.title()).collect();
    assert_eq!(
        titles,
        [
            "Map",
            "Graphics",
            "Network",
            "Sound and keys",
            "Mods",
            "Your mods"
        ]
    );
    assert!(Page::open(Who::Yours).pack().by("outline").is_none());
}

/// main.js 1 ("all settings"): each setting has its row, on the tab where it belongs, in this order.
#[test]
fn every_setting_is_on_its_tab() {
    let mut p = Page::open(Who::Yours);
    let ids: Vec<&str> = p.pack().settings.iter().map(|d| d.id.as_str()).collect();
    assert_eq!(ids, SETTINGS);
    p.tab(Panel::Map).pick("light", "sol");
    let map = [
        "Lighting",
        "Sol version",
        "Sol colours",
        "Low detail map",
        "Snow",
        "Hideout fix",
    ];
    assert_eq!(settings_seen(&p), map);
    p.tab(Panel::Graphics);
    let graphics = [
        "Resolution",
        "Field of view",
        "Preset",
        "Texture resolution (mip bias)",
        "Filtering",
        "Shader detail",
        "Processor type",
        "Draw distance",
        "Small things far away",
        "Full hero models",
        "Complete effects",
        "Trooper and boss glow",
    ];
    let seen = p.every_shown();
    let seen: Vec<String> = seen.into_iter().map(|r| r.name).collect();
    assert_eq!(seen, graphics);
    p.tab(Panel::Sound);
    let sound = ["Hero voices", "IAD (instant air dash) keybind"];
    assert_eq!(settings_seen(&p), sound);
    p.mods(Group::Qol);
    assert_eq!(settings_seen(&p), ["Headshot-only hit flash", "Outline width"]);
}

/// main.js 1 ("row explains itself"): pointed at, a row says what it is about.
#[test]
fn every_row_explains_itself() {
    for (id, line) in [
        ("light", "How the streets are lit."),
        ("solv", "Which release of Project Sol goes in."),
        ("solc", ""),
        (
            "snow",
            "How much snow there is on the map. Recommended On the ground.",
        ),
        (
            "hide",
            "Fixes the lights in the first Hideout after launch. New in the pack.",
        ),
        ("res", "The picture size the game runs at."),
        (
            "fov",
            "1.8 is about 107° wide. Higher shows more. Recommended 1.9 to 2.5.",
        ),
        (
            "preset",
            "Texture resolution, filtering and shader detail in one.",
        ),
        ("textures", "Lower is sharper. 4 uses the least video memory."),
        ("filter", "How sharp floors and walls stay at a distance."),
        ("shader", "How detailed light and reflections are."),
        ("cpu", "Not a thread count. Effect unproven: keep Auto."),
        ("farz", "How far away the game still draws."),
        (
            "see-glow",
            "Troopers, Guardians, Walkers and the Patron have their glowing edge again. \
             Off: No glow on troopers and bosses. Troopers keep their thin outline.",
        ),
        ("bind", "Mouse wheel down does an instant air dash and bhop."),
    ] {
        let mut p = Page::open(Who::Yours);
        go_to(&mut p, id);
        assert_eq!(hint(&p.row(id)), line, "{id}");
    }
}

/// main.js 1 ("row explains itself"): where the pack has a longer text for a row, that is the one shown.
#[test]
fn the_longer_text_of_the_pack_explains_a_row() {
    let setup = setup(Who::Yours);
    let long = |id: &str| {
        let choices = setup["choiceMods"].as_array().expect("mods with choices");
        let found = choices.iter().find(|c| c["id"] == id).map(|c| &c["more"]);
        let text = found.unwrap_or(&setup["mapMods"]["low"]["about"]);
        text.as_str().expect("a text").to_string()
    };
    for (id, begins) in [
        (
            "low",
            "Swaps 414 map textures and 676 materials for simpler ones (CompLock)",
        ),
        ("voice", "Turns down hero voice lines, pain and effort sounds"),
        ("flash", "Body hits no longer light up the enemy"),
        ("thick", "Makes the outlines the game already draws thicker"),
    ] {
        let mut p = Page::open(Who::Yours);
        go_to(&mut p, id);
        let line = hint(&p.row(id));
        assert_eq!(line, long(id), "{id}");
        assert!(line.starts_with(begins), "{id}: {line}");
    }
}

/// main.js 1: every choice of every row can be picked, and the marks are right after each click.
#[test]
fn every_choice_can_be_picked() {
    for id in rows_of_choices() {
        let mut p = Page::open(Who::Yours);
        go_to(&mut p, id);
        assert_marks(&p, id, "at the start");
        for v in values(&p, id) {
            p.pick(id, v.clone());
            assert_eq!(p.val(id), v.to_string(), "{id}");
            assert_marks(&p, id, &format!("{v} picked"));
        }
    }
}

/// main.js 1 ("tip"): pointed at, a choice says what it does, then that it is recommended, or else that it is
/// in the game. What is picked makes no difference.
#[test]
fn every_choice_explains_itself() {
    for id in rows_of_choices() {
        let mut p = Page::open(Who::Yours);
        go_to(&mut p, id);
        let d = p.pack().by(id).expect("a setting").clone();
        for v in values(&p, id) {
            let o = d.opts.iter().find(|o| o.id.same(&v)).expect("a choice");
            let line = if v.is("keep") {
                "As you play now, at 165 Hz.".to_string()
            } else if matches!(&d.rec, Rec::Is(r) if *r == v) {
                format!("{} Recommended.", o.tip)
            } else if in_game(&p, id) == Some(v.to_string()) {
                format!("{} In your game now.", o.tip)
            } else {
                o.tip.clone()
            };
            assert_eq!(p.option(id, v.clone()).hint.line(), line, "{id} {v}");
            p.pick(id, v.clone());
            assert_eq!(p.option(id, v.clone()).hint.line(), line, "{id} {v} picked");
        }
    }
}

/// main.js 1 ("tip"): the same in full for a few.
#[test]
fn choices_in_their_own_words() {
    let mut p = Page::open(Who::Yours);
    p.tab(Panel::Map);
    for (id, v, line) in [
        (
            "light",
            "sol",
            "Daytime maps by Mesh82023. 1 GB, once. FPS not measured. In your game now.",
        ),
        ("light", "game", "Valve's own lighting."),
        ("snow", "off", "No snow at all. In your game now."),
        (
            "snow",
            "ground",
            "Plain snow, without sparkle or footprints. Recommended.",
        ),
    ] {
        assert_eq!(p.option(id, v).hint.line(), line);
    }
    p.tab(Panel::Graphics);
    for (id, v, line) in [
        ("preset", "comp", "Most FPS, least video memory. Recommended."),
        (
            "textures",
            "4",
            "Softest skins, props and signs. Least video memory. Recommended.",
        ),
        ("res", "1920x1080", "16:9."),
    ] {
        assert_eq!(p.option(id, v).hint.line(), line);
    }
}

// ---- the field of view and the voices

/// main.js 1 ("fov"): a typed number is taken; the row says how wide it is and what is recommended.
#[test]
fn a_typed_field_of_view() {
    let mut p = Page::open(Who::Yours);
    go_to(&mut p, "fov");
    assert_marks(&p, "fov", "at the start");
    for (typed, inside, line) in [
        (
            "1.85",
            false,
            "1.85 is about 108° wide. Higher shows more. Recommended 1.9 to 2.5.",
        ),
        ("1.9", true, "1.9 is about 110° wide. Higher shows more."),
        ("2.5", true, "2.5 is about 124° wide. Higher shows more."),
        (
            "2.55",
            false,
            "2.55 is about 125° wide. Higher shows more. Recommended 1.9 to 2.5.",
        ),
        ("1.95", true, "1.95 is about 111° wide. Higher shows more."),
    ] {
        p.type_fov(typed);
        assert_eq!(p.val("fov"), typed);
        assert_marks(&p, "fov", typed);
        assert_eq!(hint(&p.row("fov")), line);
        let changed = p.pack().changes(p.s()).contains(&"fov".to_string());
        assert_eq!(changed, !inside, "{typed}: one of the changes");
    }
}

/// main.js 1 ("fov slider"): the slider sets it, too; back at what is in the game the ring is gone.
#[test]
fn the_slider_of_the_field_of_view() {
    let mut p = Page::open(Who::Yours);
    go_to(&mut p, "fov");
    for (to, line) in [
        (2.0, "2 is about 113° wide. Higher shows more."),
        (
            1.8,
            "1.8 is about 107° wide. Higher shows more. Recommended 1.9 to 2.5.",
        ),
    ] {
        p.act(Action::Fov(to));
        assert_eq!(p.s().fov(), to);
        assert_marks(&p, "fov", &format!("moved to {to}"));
        assert_eq!(hint(&p.row("fov")), line);
        assert_eq!(p.fov().marks.ring.is_some(), to != 1.8);
    }
}

/// main.js 1 ("fov refuses 9"): the box shows the number from before again.
#[test]
fn a_field_of_view_of_9_is_refused() {
    let mut p = Page::open(Who::Yours);
    p.tab(Panel::Graphics).type_fov("9");
    assert_eq!(p.fov().text, "1.8");
    assert_eq!(p.val("fov"), "1.8");
}

/// main.js 1 ("voice"): each of the four steps, with the ring at the 50 % that are in the game.
#[test]
fn the_voices_go_in_four_steps() {
    let mut p = Page::open(Who::Yours);
    go_to(&mut p, "voice");
    for (step, value, text) in [
        (3, "100", "100%"),
        (2, "75", "75%"),
        (1, "50", "50%"),
        (0, "25", "25%"),
    ] {
        p.act(Action::Slide {
            id: "voice".into(),
            step,
        });
        assert_eq!(p.val("voice"), value);
        assert_eq!(p.slider("voice").text, text);
        assert_eq!(p.slider("voice").marks.ring.is_some(), value != "50", "{text}");
        assert_marks(&p, "voice", text);
        assert!(hint(&p.row("voice")).contains("Pings"));
    }
}

// ---- switches

/// main.js 1 ("flips", "says which"): each switch goes over and back. What is recommended instead stands
/// behind its name, so the foot line does not say it again.
#[test]
fn every_switch_flips() {
    for id in switches() {
        let mut p = Page::open(Who::Yours);
        go_to(&mut p, id);
        for _ in 0..2 {
            let before = p.val(id);
            p.flip(id);
            assert_ne!(p.val(id), before, "{id}");
            assert_marks(&p, id, &p.val(id));
            let line = hint(&p.row(id));
            assert!(!line.contains("ecommended"), "{id}: {line}");
            assert_eq!(line.ends_with(" New in the pack."), id == "hide", "{id}: {line}");
        }
    }
}

// ---- the picture's size

/// main.js 1 ("custom"): "Custom" starts with the size the game has, which is no change, and leads to the
/// width box.
#[test]
fn custom_starts_with_the_games_size() {
    let mut p = Page::open(Who::Yours);
    p.tab(Panel::Graphics);
    assert!(!p.choices("res").size.expect("the size boxes").shown);
    p.pick("res", "custom");
    assert_eq!(p.effects.iter().filter(|e| **e == Effect::FocusSize).count(), 1);
    let size = p.choices("res").size.expect("the size boxes");
    assert!(size.shown);
    assert_eq!((size.width.as_str(), size.height.as_str()), ("2560", "1440"));
    assert_eq!(p.tab_view(Panel::Graphics).tip, ["Field of view: 1.8"]);
    assert_marks(&p, "res", "Custom");
    let row = hint(&p.row("res"));
    assert_eq!(row, "The picture size the game runs at.");
    assert_eq!(p.option("res", "custom").hint.line(), "Type any size.");
}

/// main.js 1 and 3 ("a typed size"): any size is taken, nothing is recommended for it and it is no change.
#[test]
fn nothing_is_recommended_for_a_typed_size() {
    let mut p = Page::open(Who::Yours);
    p.tab(Panel::Graphics).pick("res", "custom");
    let quiet = |p: &Page, when: &str| {
        for line in [hint(&p.row("res")), p.option("res", "custom").hint.line()] {
            assert!(!line.contains("ecommended"), "{when}: {line}");
        }
        assert!(!p.pack().changes(p.s()).contains(&"res".to_string()), "{when}");
        assert_marks(p, "res", when);
    };
    quiet(&p, "the same size");
    p.typing(Side::Width, "19");
    quiet(&p, "half typed");
    p.typing(Side::Width, "1920").act(Action::SizeDone(Side::Width));
    assert_eq!(p.s().word("cw"), "1920");
    quiet(&p, "typed");
    p.typing(Side::Width, "2560").act(Action::SizeDone(Side::Width));
    quiet(&p, "typed back");
    p.type_size("1280", "960");
    assert_eq!(p.pack().label(p.s(), "res"), "1280×960");
    quiet(&p, "both typed");
}

/// main.js 1 ("size refuses 12"): that box gets the game's height back.
#[test]
fn a_height_of_12_is_refused() {
    let mut p = Page::open(Who::Yours);
    p.tab(Panel::Graphics).type_size("1280", "960");
    p.typing(Side::Height, "12").act(Action::SizeDone(Side::Height));
    assert_eq!(p.s().word("ch"), "1440");
    assert_eq!(p.s().word("cw"), "1280", "the other box stays");
}

/// main.js 3 ("no size twice"): the size the game has is not offered a second time.
#[test]
fn no_size_is_offered_twice() {
    let labels = |who: Who| {
        let mut p = Page::open(who);
        p.tab(Panel::Graphics);
        let options = p.choices("res").options.into_iter();
        options.map(|o| o.label).collect::<Vec<_>>()
    };
    assert_eq!(labels(Who::First), ["1920×1080", "1440×1080", "Custom"]);
    assert_eq!(
        labels(Who::Yours),
        ["2560×1440", "1920×1080", "1440×1080", "Custom"]
    );
}

// ---- the mods

/// main.js 1 ("off", "says recommended on once"): a mod that is switched off says so behind its name, once,
/// unless the pack recommends nothing for it, at 16:9 the 4:3 fixes among them.
#[test]
fn a_mod_that_is_off_says_what_is_recommended() {
    let mut p = Page::open(Who::Yours);
    for (name, group, _) in mods() {
        p.mods(group);
        p.switch(&name);
        assert_eq!(p.s().mods.get(&name), Some(&false), "{name}");
        let off = match name.as_str() {
            "No music, quieter guns" | "Kill sounds" | SHAPE => "",
            NEW_MOD => "New, recommended on",
            _ => "recommended on",
        };
        assert!(!on(&p.mod_row(&name)), "{name}");
        assert_eq!(words(&p.mod_row(&name)), off, "{name} is off");
        p.switch(&name);
        let back = match name.as_str() {
            "HUD++" | "Particle Pruning" => "partly outdated",
            NEW_MOD => "New",
            _ => "",
        };
        assert!(on(&p.mod_row(&name)), "{name}");
        assert_eq!(words(&p.mod_row(&name)), back, "{name} is on");
    }
}

/// main.js 1 ("tip", "as recommended"): pointed at, a mod shows the pack's text about it, on or off.
#[test]
fn every_mod_explains_itself() {
    let mut p = Page::open(Who::Yours);
    for (name, group, about) in mods() {
        p.mods(group);
        let own = if name == NEW_MOD { " New in the pack." } else { "" };
        for _ in 0..2 {
            p.switch(&name);
            assert_eq!(hint(&p.mod_row(&name)), format!("{about}{own}"), "{name}");
        }
    }
}

/// main.js 1 ("gain"): the mods with a figure show it, an estimate as "about".
#[test]
fn mods_show_their_gain() {
    let mut p = Page::open(Who::Yours);
    for (name, group, _) in mods() {
        p.mods(group);
        let gain = match name.as_str() {
            "Sound update cap" => Some("+9.7% FPS"),
            "HUD++" => Some("+7.9% FPS"),
            "Particle Pruning" => Some("+7.7% FPS"),
            "Flat HP bars" => Some("about +1% FPS"),
            _ => None,
        };
        assert_eq!(switch(&p.mod_row(&name)).gain.as_deref(), gain, "{name}");
    }
}

/// main.js 1 ("group off"): the link switches every mod of the open kind, also the two that are rows of
/// choices.
#[test]
fn a_whole_kind_of_mod_off_and_on() {
    let mut p = Page::open(Who::Yours);
    for group in Group::ALL {
        p.mods(group);
        assert_eq!(p.groups().all.label, "All off", "{group:?}");
        let others = |p: &Page| -> Vec<(String, bool)> {
            let other = p.pack().mods.iter().filter(|m| m.group != group);
            other.map(|m| (m.name.clone(), p.s().has(&m.name))).collect()
        };
        let before = others(&p);
        for (now, label) in [(false, "All on"), (true, "All off")] {
            p.act(Action::GroupAll);
            let all: Vec<_> = p.pack().mods.iter().filter(|m| m.group == group).collect();
            assert!(all.iter().all(|m| p.s().has(&m.name) == now), "{group:?} {now}");
            assert_eq!(others(&p), before, "{group:?}: the other kinds stay");
            assert_eq!(p.groups().all.label, label, "{group:?}");
            if group == Group::Qol {
                assert_eq!(p.val("flash"), if now { "classic" } else { "off" });
                assert_eq!(p.val("thick"), if now { "1" } else { "off" });
            }
        }
    }
}

/// main.js 1: each own mod can be switched off.
#[test]
fn own_mods_can_be_switched_off() {
    let mut p = Page::open(Who::Yours);
    p.tab(Panel::Yours);
    for name in ["Abrams skin", "Ivy skin", "Lash skin"] {
        let row = |p: &Page| -> RowView { p.row_at(RowKey::Skin(name.into())) };
        assert!(on(&row(&p)));
        // how many files a pack mod shares with it is said nowhere
        assert_eq!(words(&row(&p)), "");
        assert_eq!(hint(&row(&p)), "Stays as it is.");
        p.skin(name);
        assert_eq!(p.s().skins.get(name), Some(&false));
        assert!(!on(&row(&p)));
        assert_eq!(hint(&row(&p)), "Moves to the backup.");
    }
}

// ---- what is recommended

/// main.js 1 ("reset"): "Use everything recommended" by the rules: the picture's size stays, everything else
/// the pack has an opinion on is as recommended.
#[test]
fn everything_recommended_by_the_rules() {
    let p = Page::open(Who::Yours);
    let mut s = p.s().clone();
    assert_eq!(p.pack().changes(&s), ["snow", "fov"]);
    p.pack().reset(&mut s);
    assert!(s.is("res", "keep"));
    assert_eq!(s.fov(), 2.4);
    assert!(s.is("snow", "ground"));
    assert!(s.mods.values().all(|on| *on));
    assert!(p.pack().changes(&s).is_empty());
}

/// What everybody has who took all the recommendations, with Project Sol on top.
fn as_recommended() -> Page {
    let mut s = setup(Who::First);
    s["choices"]["fresh"] = json!(false);
    s["choices"]["light"] = json!("sol");
    s["choices"]["hz"] = json!(165);
    s["choices"]["own"] = json!({});
    Page::with(s)
}

/// main.js 3: when everything is as recommended and in the game, no row says so and no tab has a dot.
#[test]
fn as_recommended_no_row_says_it() {
    for id in SETTINGS {
        let mut p = as_recommended();
        go_to(&mut p, id);
        assert_marks(&p, id, "as recommended");
        let line = hint(&p.row(id)).to_lowercase();
        assert!(!line.contains("recommended"), "{id}: {line}");
        assert_eq!(line.is_empty(), id == "solc", "{id}: explained under its name");
        assert_eq!(p.mine_tabs(), Vec::<String>::new());
        assert_eq!(p.fresh_tabs(), Vec::<String>::new());
    }
}

/// main.js 3 ("legend"): while nothing is pointed at, the foot explains the marks that are on the screen, no
/// others.
#[test]
fn the_legend_explains_the_marks_on_the_screen() {
    let mut p = as_recommended();
    p.tab(Panel::Map);
    assert_eq!(p.legend(), "Recommended");
    p.tab(Panel::Graphics);
    assert_eq!(p.legend(), "Recommended");
    p.act(Action::Part(GraphicsPart::Detail));
    assert_eq!(p.legend(), "Recommended");
    p.tab(Panel::Sound);
    assert_eq!(p.legend(), "", "no mark for the voices");
    p.mods(Group::Qol);
    assert_eq!(p.legend(), "Recommended");
    p.pick("thick", "2");
    assert_eq!(p.legend(), "Recommended, In your game now");
    assert_eq!(p.legend_marks(), [[Mark::Bar], [Mark::Box]]);
    p.act(Action::Group(Group::Fps));
    assert_eq!(p.legend(), "", "only switches there");
}

/// main.js 3 ("the mark explains itself"): "partly outdated" has a line of its own.
#[test]
fn partly_outdated_explains_itself() {
    let mut p = as_recommended();
    p.mods(Group::Fps);
    let mark = note(&p.mod_row("Particle Pruning"), NoteKind::Outdated).expect("partly outdated");
    assert_eq!(mark.text, "partly outdated");
    assert_eq!(
        mark.hint.as_deref(),
        Some("Deadlock has updated a few of these files since. It still works.")
    );
}

// ---- a first install, and a preset

/// main.js 1 ("first install is quiet") and 3: nothing is new, nothing is in the game, no tab for own mods.
#[test]
fn a_first_install_is_quiet() {
    let mut p = Page::open(Who::First);
    assert!(p.tab_view(Panel::Yours).hidden);
    assert_eq!(p.fresh_tabs(), Vec::<String>::new());
    p.tab(Panel::Map);
    assert_eq!(hint(&p.row("snow")), "How much snow there is on the map.");
    p.tab(Panel::Graphics);
    assert_marks(&p, "fov", "first install");
    p.pick("preset", "bal");
    for id in ["preset", "textures", "filter"] {
        assert_marks(&p, id, "first install, Balanced");
        assert!(p.choices(id).options.iter().all(|o| !o.in_game), "{id}");
    }
    assert_eq!(p.tab_view(Panel::Graphics).tip, ["Preset: Balanced"]);
}

/// main.js 1 ("fps limit"): a player with a limit of their own can keep it or let it go.
#[test]
fn the_own_fps_limit_is_a_switch() {
    let mut p = Page::with(with(setup(Who::First), json!({"fpsLimit": "240"})));
    p.tab(Panel::Graphics);
    let row = |p: &Page| p.row_at(RowKey::Own("fps".into()));
    assert_eq!(row(&p).name, "Keep your FPS limit of 240");
    assert_eq!(hint(&row(&p)), "The pack itself sets no limit.");
    assert!(on(&row(&p)));
    p.own("fps");
    assert!(!on(&row(&p)));
    assert_eq!(p.s().own.get("fps"), Some(&false));
    let mut p = Page::open(Who::Yours);
    p.tab(Panel::Graphics);
    assert!(p.try_row(&RowKey::Own("fps".into())).is_none());
}

/// main.js 1 ("preset outline"): the outline is on the preset that is in the game, and gone when it is picked
/// again.
#[test]
fn the_preset_in_the_game_is_outlined() {
    let outlined = |p: &Page| -> Vec<String> {
        let options = p.choices("preset").options.into_iter();
        options.filter(|o| o.in_game).map(|o| o.label).collect()
    };
    let mut p = Page::open(Who::Yours);
    p.tab(Panel::Graphics).pick("preset", "bal");
    assert_marks(&p, "preset", "Balanced");
    assert_eq!(outlined(&p), ["Competitive"]);
    p.pick("preset", "comp");
    assert_eq!(outlined(&p), Vec::<String>::new());
}

// ---- what the player's pack did not have yet

/// main.js 3: a mustard dot on the tabs with something new, which is named first in the tooltip.
#[test]
fn tabs_with_something_new() {
    let mut p = Page::open(Who::Yours);
    assert_eq!(p.fresh_tabs(), ["Map", "Mods"]);
    assert_eq!(p.tab_view(Panel::Map).tip, ["New: Hideout fix", "Snow: None"]);
    assert_eq!(p.tab_view(Panel::Mods).tip, ["New: No air move indicator"]);
    p.tab(Panel::Map);
    let marked: Vec<String> = p
        .panel()
        .rows
        .iter()
        .filter(|r| r.shown && note(r, NoteKind::New).is_some())
        .map(|r| r.name.clone())
        .collect();
    assert_eq!(marked, ["Hideout fix"], "one label");
    assert_eq!(words(&p.row("hide")), "New");
    assert!(on(&p.row("hide")), "it starts as recommended");
}

/// main.js 3 ("opens at the new mod", "only the first time"): Mods opens at the kind with something new.
/// Later it opens where it was left.
#[test]
fn mods_opens_at_the_new_one_once() {
    let mut p = Page::open(Who::Yours);
    p.tab(Panel::Mods);
    assert!(p.group_tab(Group::Qol).open);
    assert!(p.mod_row(NEW_MOD).shown);
    assert!(p.s().has(NEW_MOD), "it is on");
    p.act(Action::Group(Group::Fps)).tab(Panel::Map).tab(Panel::Mods);
    assert!(p.group_tab(Group::Fps).open);
    assert!(p.mod_row("HUD++").shown);
    assert!(!p.mod_row(NEW_MOD).shown);
}

/// main.js 3 ("... new"): a key that is missing in the setup from the game makes its row new, and then
/// nothing is known of the game there: no outline and no ring.
#[test]
fn missing_settings_are_new() {
    let mut s = setup(Who::First);
    s["packInGame"] = json!("6.5.0-beta.8");
    let c = s["choices"].as_object_mut().expect("picks");
    c.insert("fresh".into(), json!(false));
    for key in ["thick", "voice", "fov", "snow", "preset"] {
        c.shift_remove(key);
    }
    let mods = c["mods"].as_object_mut().expect("mods");
    mods.shift_remove("Thicker outlines");
    let mut p = Page::with(s);
    assert_eq!(p.fresh_tabs(), ["Map", "Graphics", "Sound and keys", "Mods"]);
    for (id, tip) in [
        ("snow", "New: Snow"),
        ("fov", "New: Field of view"),
        ("voice", "New: Hero voices"),
        ("thick", "New: Outline width"),
    ] {
        let panel = Panel::of(p.pack().by(id).expect("a setting").topic);
        assert_eq!(p.tab_view(panel).tip, [tip]);
        go_to(&mut p, id);
        assert_eq!(words(&p.row(id)), "New", "{id}");
        assert_marks(&p, id, "new");
    }
}

// ---- choices only this PC or this pack has

/// main.js 3 ("an extra option"): a value the pack has no step for is a choice of its own, the last one, and
/// picked.
#[test]
fn a_value_of_the_players_own_is_a_choice() {
    let own = json!({"textures": "5", "filter": "8", "shader": "ultra", "farz": "9000"});
    let mut s = with(setup(Who::Yours), json!({"yours": own}));
    for (id, value) in [
        ("textures", "yours"),
        ("filter", "yours"),
        ("shader", "yours"),
        ("farz", "keep"),
    ] {
        s["choices"][id] = json!(value);
    }
    let mut p = Page::with(s);
    p.tab(Panel::Graphics);
    for (id, label) in [
        ("textures", "Yours: 5"),
        ("filter", "Yours: 8x"),
        ("shader", "Yours: ultra"),
        ("farz", "Yours: 9000"),
    ] {
        assert!(
            p.panel().parts.expect("parts").tabs[1].mine,
            "{id}: a dot on Detail"
        );
        let last = p.choices(id).options.last().cloned().expect("choices");
        assert_eq!(last.label, label);
        assert!(last.picked, "{id}");
        assert!(last.hint.line().starts_with("As you have it now."), "{id}");
        assert_marks(&p, id, "as it is in the game");
    }
}

/// main.js 3 ("1.5x alone"): a pack with one width offers just that one beside "Off".
#[test]
fn a_pack_with_one_outline_width() {
    let mut s = setup(Who::Yours);
    let choices = s["choiceMods"].as_array_mut().expect("mods with choices");
    let thick = choices.iter_mut().find(|c| c["id"] == "thick").expect("thick");
    let widths = thick["options"].as_array_mut().expect("options");
    widths.retain(|o| o["id"] == "off" || o["id"] == "1.5");
    let mut p = Page::with(s);
    p.mods(Group::Qol);
    let options = p.choices("thick").options.into_iter();
    let labels: Vec<String> = options.map(|o| o.label).collect();
    assert_eq!(labels, ["Off", "1.5x"]);
}

// ---- the plan and the full list

/// main.js 1 ("plan: only his picks"): the panel behind the changes lists only what differs, own mods among
/// it.
#[test]
fn the_plan_lists_only_the_players_picks() {
    let mut p = Page::open(Who::Yours);
    p.tab(Panel::Yours).skin("Abrams skin").skin("Ivy skin");
    p.press("4 changes from recommended");
    assert_eq!(
        p.says("Your picks").as_deref(),
        Some(
            "Snow None, recommended On the ground | Field of view 1.8, recommended 1.9 to 2.5 | \
             Off Abrams skin, Ivy skin"
        )
    );
    assert_eq!(p.says("To the backup"), None);
    assert_eq!(p.says("Backup"), None);
    assert_eq!(p.panel_links(), ["Use everything recommended"]);
}

/// main.js 1 ("full list"): it says which own mods go to the backup, and nothing about "your picks".
#[test]
fn the_full_list_says_what_goes_to_the_backup() {
    let mut p = Page::open(Who::Yours);
    p.skin("Abrams skin").skin("Ivy skin").click_tab(Panel::Full);
    assert_eq!(p.says("To the backup").as_deref(), Some("Abrams skin, Ivy skin"));
    assert_eq!(p.says("Your mods").as_deref(), Some("Lash skin"));
    assert_eq!(p.says("Your picks"), None);
}

/// main.js 1 ("reset words"): after "Use everything recommended" the line stays a link, because the old picks
/// can come back, and no tab has a white dot.
#[test]
fn everything_recommended_leaves_a_way_back() {
    let mut p = Page::open(Who::Yours);
    p.skin("Abrams skin");
    p.press("3 changes from recommended")
        .press("Use everything recommended");
    assert_eq!(p.changes(), 0);
    assert!(p.s().is("res", "keep"));
    assert!(p.s().skins.values().all(|kept| *kept), "own mods, too");
    assert_eq!(p.sub(), "0 changes from recommended");
    assert_eq!(p.sub_links(), ["0 changes from recommended"]);
    assert_eq!(p.mine_tabs(), Vec::<String>::new());
}

/// main.js 1 ("as recommended by his own picks"): plain words, nothing to press.
#[test]
fn as_recommended_by_own_picks() {
    let mut p = Page::open(Who::Yours);
    p.pick("snow", "ground").type_fov("2.4");
    assert_eq!(p.sub(), "20 mods, and 3 of your own stay");
    assert_eq!(p.sub_links(), Vec::<String>::new());
}

// ---- the folder

/// main.js 1 ("about", "folder"): the title shows the game's folder; another one can be chosen there.
#[test]
fn the_title_shows_the_folder() {
    let mut p = Page::open(Who::Yours);
    p.press_title();
    let folder = p.says("Game folder").expect("the folder");
    assert!(folder.contains("steamapps"), "{folder}");
    p.press("Change");
    assert!(p.asked().contains(&Ask::ChooseFolder));
    p.hear(Hear::Folder(Ok(Some(setup(Who::Yours)))));
    assert_eq!(p.state(), State::Ready);
}

/// The window on a PC where Deadlock was not found.
fn lost() -> Page {
    Page::with(with(setup(Who::Yours), json!({"found": false, "choices": null})))
}

/// main.js 1 ("folder found"): the big button asks for the folder, and with the right one the settings are
/// there.
#[test]
fn a_folder_that_is_found() {
    let mut p = lost();
    assert_eq!(p.state(), State::Lost);
    assert_eq!(p.button(), "Choose folder");
    p.go();
    assert!(p.asked().contains(&Ask::ChooseFolder));
    p.hear(Hear::Folder(Ok(Some(setup(Who::Yours)))));
    assert_eq!(p.state(), State::Ready);
}

/// main.js 3 ("not found stays not found"): the panel about versions opens and closes there without a change.
#[test]
fn not_found_stays_not_found() {
    let mut p = lost();
    p.press_title();
    assert_eq!(p.open_panel(), Some(Panel::About));
    assert_eq!(p.heading(), "Deadlock not found");
    assert!(p.panel_links().contains(&"Change".to_string()));
    p.escape();
    assert_eq!(p.open_panel(), None);
    assert_eq!(p.state(), State::Lost);
}

/// main.js 1 ("escape"): Escape shuts the open tab.
#[test]
fn escape_shuts_the_tab() {
    let mut p = Page::open(Who::Yours);
    p.tab(Panel::Yours).escape();
    assert_eq!(p.open_panel(), None);
    assert_eq!(p.state(), State::Ready);
}

// ---- installing

/// main.js 1 ("the title does not interrupt an install"): it opens nothing while files are written.
#[test]
fn the_title_does_not_interrupt_an_install() {
    let mut p = Page::open(Who::Yours);
    p.tab(Panel::Map).go().hear(Hear::Game(false));
    p.press_title().escape();
    assert_eq!(p.state(), State::Installing);
    assert_eq!(p.open_panel(), None);
}

/// main.js 1 ("steps"): the heading names each step, the share on the button only grows, up to 100 %.
#[test]
fn the_heading_names_each_step() {
    let mut p = Page::open(Who::Yours);
    p.go().hear(Hear::Game(false));
    let mut last = 0;
    for (name, share) in [
        ("Backing up your files", 0.125),
        ("Adding mods", 0.393),
        ("Writing settings", 0.571),
        ("Placing the Project Sol maps", 0.839),
        ("Checking every file", 1.0),
    ] {
        p.hear(Hear::Step(json!({"name": name, "share": share})))
            .wait(1500);
        assert_eq!(p.heading(), name);
        let button = p.button();
        let percent = button.strip_suffix('%').and_then(|n| n.parse::<u32>().ok());
        let percent = percent.unwrap_or_else(|| panic!("a share on the button, not {button}"));
        assert!(percent >= last, "{name}: {percent} after {last}");
        last = percent;
    }
    assert_eq!(last, 100);
}

/// main.js 1 ("finished screen"): the gain, what was new, no tabs, and a button that closes the app.
#[test]
fn the_finished_screen() {
    let mut p = Page::open(Who::Yours);
    p.install(yours_installed(), worked(as_before()));
    assert_eq!(p.state(), State::Done);
    let figure = p.figure().expect("the gain");
    assert_eq!(figure.number, "FPS is as before");
    assert_eq!(p.in_all(), "About +49% FPS against the plain game");
    let bars: Vec<(&str, &str)> = figure
        .bars
        .iter()
        .map(|b| (b.name.as_str(), b.word.as_str()))
        .collect();
    assert_eq!(bars, [("Hideout fix", "new"), (NEW_MOD, "new")]);
    assert!(!p.tabs_shown());
    assert_eq!(p.button(), "Close");
    p.asked();
    p.press("Open backup");
    assert_eq!(p.asked(), [Ask::Open("backup")]);
    // "Close" lets the clicks on "Install" run out first (see `CLOSE_QUIET`)
    p.wait(1000);
    p.go();
    assert_eq!(p.asked(), [Ask::Close]);
}

/// main.js 1 ("change something"): afterwards the new setup is what is in the game, and nothing is new any
/// more.
#[test]
fn after_an_install_nothing_is_new() {
    let mut p = Page::open(Who::Yours);
    p.install(yours_installed(), worked(as_before()));
    p.press("Change something");
    assert_eq!(p.state(), State::Ready);
    assert_eq!(p.fresh_tabs(), Vec::<String>::new());
    p.tab(Panel::Map);
    assert_marks(&p, "light", "after the install");
    for row in p.panel().rows.iter().filter(|r| r.shown) {
        assert!(note(row, NoteKind::New).is_none(), "{}", row.name);
        if let Control::Choice(c) = &row.control {
            assert!(c.options.iter().all(|o| !o.in_game), "{}", row.name);
        }
    }
    p.pick("light", "game");
    assert_marks(&p, "light", "another one than installed");
    assert!(p.option("light", "sol").in_game);
}

/// main.js 1 ("first install finished"): a first install lists the figures of all it put in. This player has no own
/// mods, so there is no line on them.
#[test]
fn the_finished_screen_of_a_first_install() {
    let row = |name: &str, how: &str, avg: f64| json!({"name": name, "how": how, "avg": avg});
    let gain = json!({"first": true, "change": 0.5178, "total": 0.5178, "changeLow": null, "totalLow": null,
    "rows": [
        row("Settings", "settings", 0.15), row("Sound update cap", "on", 0.097), row("HUD++", "on", 0.079),
        row("Particle Pruning", "on", 0.077), row("Brighter lighting", "on", 0.021),
        row("Low detail map", "on", 0.014), {"name": "No UI blur", "how": "on", "avg": null},
    ]});
    let before = with(setup(Who::First), json!({"skins": []}));
    let mut after = before.clone();
    after["packInGame"] = json!("6.5.0-beta.8");
    after["choices"]["fresh"] = json!(false);
    let mut p = Page::with(before);
    p.install(after, worked(gain));
    let figure = p.figure().expect("the gain");
    assert_eq!(figure.number, "+52%");
    let bars: Vec<(&str, &str)> = figure
        .bars
        .iter()
        .map(|b| (b.name.as_str(), b.gain.as_str()))
        .collect();
    assert_eq!(
        bars,
        [
            ("Settings", "about +15%"),
            ("Sound update cap", "+9.7%"),
            ("HUD++", "+7.9%"),
            ("Particle Pruning", "+7.7%"),
            ("Brighter lighting", "+2.1%"),
            ("Low detail map", "+1.4%"),
        ]
    );
    let lines = p.lines();
    assert!(!lines.iter().any(|l| l.contains("own mod")), "{lines:?}");
}

/// main.js 1 ("failed says why", "try again"): the reason stands under the heading with a link to the log,
/// and the big button installs again.
#[test]
fn a_failed_install_says_why() {
    let mut p = Page::open(Who::Yours);
    p.go().hear(Hear::Game(false)).hear(Hear::Installed(
        did_not_work("", "pak13_dir.vpk could not be written."),
        None,
    ));
    assert_eq!(p.state(), State::Failed);
    assert_eq!(p.sub(), "pak13_dir.vpk could not be written. Open log");
    assert_eq!(p.button(), "Try again");
    p.asked();
    p.press("Open log");
    assert_eq!(p.asked(), [Ask::Open("log")]);
    p.go().hear(Hear::Game(false));
    assert_eq!(p.state(), State::Installing);
}

/// main.js 3 ("a failed install says ..."): the engine's own headline, or "Nothing was changed" without one,
/// and the next failure does not keep the one from before. The reason stays plain text.
#[test]
fn each_failure_has_its_own_headline() {
    for (title, heading) in [
        ("", "Nothing was changed"),
        ("Not all files were put back", "Not all files were put back"),
    ] {
        let mut p = Page::open(Who::Yours);
        let failed = did_not_work(title, "Close <it>.");
        p.go().hear(Hear::Game(false)).hear(Hear::Installed(failed, None));
        assert_eq!(p.heading(), heading);
        assert!(p.sub().starts_with("Close <it>."), "{}", p.sub());
        let failed = did_not_work("", "");
        p.go().hear(Hear::Game(false)).hear(Hear::Installed(failed, None));
        assert_eq!(p.heading(), "Nothing was changed", "after {title:?}");
    }
}
