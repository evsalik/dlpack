//! The kinds of mod on the Mods tab: "Extras", the rows that stand elsewhere than they did, and what a player of an
//! app or pack from before keeps of all that.

use dlpack_model::flow::{Act, Link};
use dlpack_model::view::{Control, RowKey, RowView};
use dlpack_model::{Action, Group, Model, Panel, Picks, Setup, Topic, Val};
use dlpack_setup_code as code;
use serde_json::{Value, json};

const EXTRAS: [&str; 3] = [
    "Souls missing for Quickbuy",
    "Parry seconds",
    "Bhop timing and strafe guide",
];
const SOUNDS: [&str; 2] = ["No music, quieter guns", "Kill sounds"];
const NARROW: &str = "4:3 menu fixes";

/// A PC with the pack, as the engine tells it. `says`: the pack names the kind "Extras" and puts the two sound
/// mods on the Sound tab. An older pack does neither.
fn pc(says: bool) -> Value {
    let mut s: Value = serde_json::from_str(include_str!("setups/installed-1080.json")).unwrap();
    for name in EXTRAS {
        s["mods"].as_array_mut().unwrap().push(json!({
            "name": name, "group": "qol", "tip": "", "fps": "", "tab": "mods", "about": "", "start": false,
            "recommended": false, "at": []
        }));
        s["choices"]["mods"][name] = json!(false);
    }
    for m in s["mods"].as_array_mut().unwrap() {
        if SOUNDS.iter().any(|n| m["name"] == *n) {
            m["recommended"] = json!(false);
        }
    }
    if says {
        for m in s["mods"].as_array_mut().unwrap() {
            if EXTRAS.iter().any(|n| m["name"] == *n) {
                m["group"] = json!("extras");
            }
            if SOUNDS.iter().any(|n| m["name"] == *n) {
                m["tab"] = json!("sound");
            }
        }
    }
    s
}

/// The same after a player switched on what starts off, and the Hideout fix off.
fn with_extras_on(says: bool) -> Value {
    let mut s = pc(says);
    for name in EXTRAS.into_iter().chain(SOUNDS) {
        s["choices"]["mods"][name] = json!(true);
    }
    s["choices"]["bind"] = json!("on");
    s["choices"]["hide"] = json!("off");
    s
}

fn load(model: &mut Model, setup: Value, picks: Option<Picks>) {
    let setup: Setup = serde_json::from_value(setup).unwrap();
    model.apply(Action::Load {
        setup: Box::new(setup),
        picks: picks.map(Box::new),
    });
}

fn model(setup: Value) -> Model {
    let mut model = Model::new();
    load(&mut model, setup, None);
    model
}

fn kinds(m: &mut Model) -> Vec<String> {
    m.apply(Action::Toggle(Panel::Mods));
    let bar = m.view().rows.unwrap().groups.unwrap();
    m.apply(Action::Toggle(Panel::Mods));
    bar.tabs.into_iter().map(|t| t.label).collect()
}

/// The rows that can be seen on a tab, or in a kind of mod.
fn seen(m: &mut Model, panel: Panel, group: Option<Group>) -> Vec<RowView> {
    m.apply(Action::Toggle(panel));
    if let Some(group) = group {
        m.apply(Action::Group(group));
    }
    let rows = m.view().rows.unwrap().rows;
    m.apply(Action::Toggle(panel));
    rows.into_iter().filter(|r| r.shown).collect()
}

fn names(m: &mut Model, panel: Panel, group: Option<Group>) -> Vec<String> {
    seen(m, panel, group).into_iter().map(|r| r.name).collect()
}

/// "Full list": each category and its words.
fn list(m: &mut Model) -> Vec<(String, String)> {
    m.apply(Action::Toggle(Panel::Full));
    // where the list keeps what stays behind a link, look at all of it
    let shut = m.view().main.panel.and_then(|p| {
        p.blocks.into_iter().find_map(|b| match b {
            dlpack_model::flow::Block::Lead { link, .. } => link.filter(|l| l.label == "Show it"),
            _ => None,
        })
    });
    if let Some(link) = shut {
        m.apply(Action::Flow(Act::Link(link.act)));
    }
    let main = serde_json::to_value(m.view().main).unwrap();
    m.apply(Action::Toggle(Panel::Full));
    let words = |v: &Value| -> String {
        let mut out = String::new();
        let mut open = vec![v];
        while let Some(v) = open.pop() {
            match v {
                Value::Object(o) => open.extend(o.values().rev()),
                Value::Array(a) => open.extend(a.iter().rev()),
                Value::String(s) => out.push_str(s),
                _ => {}
            }
        }
        out
    };
    let blocks = main["panel"]["blocks"].as_array().unwrap().iter();
    blocks
        .filter_map(|b| Some((b["say"]["name"].as_str()?.to_string(), words(&b["say"]["body"]))))
        .collect()
}

fn line(m: &mut Model, category: &str) -> Option<String> {
    list(m).into_iter().find(|x| x.0 == category).map(|x| x.1)
}

#[test]
fn a_pack_with_extras_gives_them_a_kind_of_their_own() {
    let mut m = model(pc(true));
    assert_eq!(
        kinds(&mut m),
        ["More FPS", "Must-have fixes", "Quality of life", "Extras"]
    );
    let extras = seen(&mut m, Panel::Mods, Some(Group::Extras));
    let listed: Vec<&str> = extras.iter().map(|r| r.name.as_str()).collect();
    assert_eq!(
        listed,
        [
            "Souls missing for Quickbuy",
            "Parry seconds",
            "Bhop timing and strafe guide",
            "IAD (instant air dash) keybind"
        ]
    );
    for row in &extras {
        assert!(!row.half, "{}", row.name);
        assert!(
            matches!(&row.control, Control::Switch(s) if !s.on),
            "{}",
            row.name
        );
    }
    assert_eq!(
        extras[3].what.as_ref().unwrap().text,
        "Mouse wheel down does an instant air dash and bhop."
    );
    assert_eq!(
        names(&mut m, Panel::Sound, None),
        ["Hero voices", "No music, quieter guns", "Kill sounds"]
    );
    let qol = names(&mut m, Panel::Mods, Some(Group::Qol));
    for name in EXTRAS.into_iter().chain(SOUNDS) {
        assert!(!qol.iter().any(|n| n == name), "{name}");
    }
}

#[test]
fn an_older_pack_has_no_extras_and_the_keybind_stays_with_the_sound() {
    let mut m = model(pc(false));
    assert_eq!(kinds(&mut m), ["More FPS", "Must-have fixes", "Quality of life"]);
    assert_eq!(
        names(&mut m, Panel::Sound, None),
        ["Hero voices", "IAD (instant air dash) keybind"]
    );
    let qol = names(&mut m, Panel::Mods, Some(Group::Qol));
    for name in EXTRAS.into_iter().chain(SOUNDS) {
        assert!(qol.iter().any(|n| n == name), "{name}");
    }
    let mut m = model(with_extras_on(false));
    assert!(line(&mut m, "Sound and keys").unwrap().contains("IAD"));
}

#[test]
fn the_hideout_fix_is_a_must_have_with_any_pack() {
    for says in [true, false] {
        let mut m = model(pc(says));
        let fixes = seen(&mut m, Panel::Mods, Some(Group::Fix));
        let hide = fixes.last().unwrap();
        assert_eq!(hide.key, RowKey::Setting("hide".into()), "{says}");
        assert!(hide.half, "it stands beside the others");
        assert!(!names(&mut m, Panel::Map, None).iter().any(|n| n == "Hideout fix"));
        assert!(
            line(&mut m, "Must-have fixes")
                .unwrap()
                .ends_with(", Hideout fix")
        );
        assert!(!line(&mut m, "Map").unwrap().contains("Hideout"));
        // switched off it is a change from recommended of that kind, and the way there leads to it
        m.apply(Action::Flip("hide".into()));
        assert!(!line(&mut m, "Must-have fixes").unwrap().contains("Hideout"));
        assert_eq!(m.mine(Topic::Mods), ["Hideout fix: Off"]);
        assert!(m.mine(Topic::Map).is_empty());
        m.apply(Action::Flow(Act::Link(Link::Plan)));
        m.apply(Action::Flow(Act::Link(Link::Go(1))));
        assert_eq!((m.ui.open, m.ui.group), (Some(Panel::Mods), Group::Fix));
    }
}

#[test]
fn the_list_has_the_extras_and_the_way_to_them() {
    let mut m = model(pc(true));
    assert_eq!(line(&mut m, "Extras"), None, "nothing of it is on");
    assert!(line(&mut m, "Sound").is_some(), "no keys there any more");
    assert_eq!(line(&mut m, "Sound and keys"), None);
    let mut m = model(with_extras_on(true));
    assert_eq!(
        line(&mut m, "Extras").unwrap(),
        "Souls missing for Quickbuy, Parry seconds, Bhop timing and strafe guide, IAD (instant air dash) keybind"
    );
    assert!(line(&mut m, "Sound").unwrap().contains("Kill sounds"));
    m.apply(Action::Flow(Act::Link(Link::Plan)));
    // "Take me there" under the fourth category, which is "Extras"
    m.apply(Action::Flow(Act::Link(Link::Go(3))));
    assert_eq!((m.ui.open, m.ui.group), (Some(Panel::Mods), Group::Extras));
}

/// An app of 2.2 wrote these picks, with every extra on and the Hideout fix off.
#[test]
fn what_was_switched_on_before_stays_on() {
    let before = model(with_extras_on(false));
    let after = model(with_extras_on(true));
    for m in [&before, &after] {
        for name in EXTRAS.into_iter().chain(SOUNDS) {
            assert!(m.s.has(name), "{name}");
        }
        assert!(m.s.is("bind", "on") && m.s.is("hide", "off"));
        for name in EXTRAS.into_iter().chain(SOUNDS).chain(["bind", "hide"]) {
            assert!(!m.is_new(name), "{name}");
        }
    }
    // what an install would be given is the same, and nothing counts as picked since the last one
    assert_eq!(before.s.for_engine(), after.s.for_engine());
    assert_eq!(before.was, after.was);
    assert_eq!(before.view().main.button, after.view().main.button);

    // picked, and the app restarted into the new version before an install (picks.json)
    let mut old = model(pc(false));
    for name in EXTRAS.into_iter().chain(SOUNDS) {
        old.apply(Action::Mod(name.into()));
    }
    old.apply(Action::Flip("bind".into()));
    old.apply(Action::Flip("hide".into()));
    let mut new = Model::new();
    load(&mut new, pc(true), Some(old.s.clone()));
    assert_eq!(new.s.for_engine(), old.s.for_engine());
}

/// "Copy setup" of 2.2.0 on that PC.
const CODE_2_2: &str = concat!(
    "DLP12WtJqjaBBLWAHG3y",
    "32u8766Sc5X4w6yJLZXE",
    "2jtYzqUKi6UxU2azFW1z",
    "bJiP47WxwSLEE572GNXS",
    "VMdGt55xLjBqKWC94ab1",
    "uMnrxPTdDBaQyDC7yyfz",
    "XoNGbxke",
);

#[test]
fn a_share_code_from_before_still_reads() {
    for says in [true, false] {
        let to = model(pc(says));
        let used = to.with_code(&code::read(CODE_2_2).unwrap());
        assert_eq!(used.unknown, 0, "{says}");
        let s = used.next.s;
        for name in EXTRAS.into_iter().chain(SOUNDS) {
            assert!(s.has(name), "{says} {name}");
        }
        // the keybind is the player's own: no code ever carried it
        assert!(s.is("bind", "off") && s.is("hide", "off"), "{says}");
        // and the other way round: what is written now is what was written then
        assert_eq!(model(with_extras_on(says)).share_code(), CODE_2_2, "{says}");
    }
}

#[test]
fn the_narrow_screen_fixes_are_listed_where_they_do_something() {
    let listed = |m: &mut Model| {
        names(m, Panel::Mods, Some(Group::Qol))
            .iter()
            .any(|n| n == NARROW)
    };
    let mut setup = pc(true);
    setup["choices"]["mods"][NARROW] = json!(false);
    for (now, shown) in [
        ("1920×1080", false),
        ("2560×1600", false),
        ("1440×1080", true),
        ("1280×1024", true),
    ] {
        setup["now"] = json!(now);
        setup["choices"]["now"] = json!(now);
        assert_eq!(listed(&mut model(setup.clone())), shown, "{now}");
    }
    // a size picked for the next install counts at once
    setup["now"] = json!("1920×1080");
    setup["choices"]["now"] = json!("1920×1080");
    let mut m = model(setup.clone());
    let narrow = Action::Pick {
        id: "res".into(),
        value: Val::text("1440x1080"),
    };
    m.apply(narrow);
    assert!(listed(&mut m));

    // on, it can be switched off on any screen, and leaves with that
    setup["choices"]["mods"][NARROW] = json!(true);
    let mut m = model(setup);
    assert!(listed(&mut m));
    m.apply(Action::Mod(NARROW.into()));
    assert!(!listed(&mut m));
}

#[test]
fn a_new_mod_that_has_no_row_gives_no_dot() {
    let mut setup = pc(true);
    setup["choices"]["mods"].as_object_mut().unwrap().remove(NARROW);
    let m = model(setup);
    assert!(m.is_new(NARROW));
    assert!(m.news(Topic::Mods, None).is_empty());
}

#[test]
fn the_open_kind_is_kept_as_long_as_the_pack_has_it() {
    let mut m = model(pc(true));
    m.apply(Action::Toggle(Panel::Mods));
    m.apply(Action::Group(Group::Extras));
    m.apply(Action::Toggle(Panel::Map));
    m.apply(Action::Toggle(Panel::Mods));
    assert_eq!(m.ui.group, Group::Extras);
    load(&mut m, pc(false), None);
    assert_eq!(m.ui.group, Group::Fps);
    let rows = m.view().rows.unwrap().rows;
    assert!(rows.iter().any(|r| r.shown));
}
