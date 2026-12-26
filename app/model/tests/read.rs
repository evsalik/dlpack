//! What `Pack::read` makes of the engine's setup: the pack's rows over the window's own, as the page's host.js
//! read them, quirks included.
use dlpack_model::setup::{Skin, SolColor};
use dlpack_model::{Estimate, Group, Mod, Opt, Pack, Picks, Rec, Setting, Setup, Topic, Val, YOURS_MIP};
use serde_json::{Value, json};

fn setup(v: Value) -> Setup {
    serde_json::from_value(v).expect("a setup")
}

fn read(v: Value) -> (Pack, Option<Picks>) {
    Pack::read(&setup(v), "7.0.0")
}

#[track_caller]
fn row<'a>(pack: &'a Pack, id: &str) -> &'a Setting {
    pack.by(id).unwrap_or_else(|| panic!("no row {id}"))
}

fn ids(d: &Setting) -> Vec<String> {
    d.opts.iter().map(|o| o.id.to_string()).collect()
}

fn labels(d: &Setting) -> Vec<&str> {
    d.opts.iter().map(|o| o.label.as_str()).collect()
}

fn opt(id: impl Into<Val>, label: &str, tip: &str) -> Opt {
    Opt {
        id: id.into(),
        label: label.to_string(),
        tip: tip.to_string(),
        fps: None,
        cost: None,
        measured: false,
    }
}

fn is(word: &str) -> Rec {
    Rec::Is(Val::text(word))
}

/// A game with Sol, two switches and a row of the pack's own: something of everything.
fn full() -> Value {
    json!({
        "found": true, "sol": true, "pack": "6.6.1", "now": "1920×1080",
        "solVersions": ["1.3", "1.2"], "resolutions": ["2560x1440"],
        "solColors": [{"id": "deep", "name": "Deep", "tip": ""}], "solColorsAbout": "How much colour.",
        "old": ["Snowy map"],
        "mods": [{"name": "HUD++", "group": "fps", "tip": "Faster.", "fps": "+8%", "tab": "mods", "start": true}],
        "switches": [{"id": "fog", "name": "Fog", "tip": "", "off": "", "on": "", "fps": 2}],
        "choiceMods": [
            {"mod": "Quiet heroes", "id": "voice", "name": "Voices", "about": "", "tab": "sound", "group": "qol",
             "more": "The long text.", "rec": 50, "recommended": true, "options": [{"id": 50, "label": "50%"}]},
            {"mod": "Minimap", "id": "opt:Minimap", "name": "Minimap", "about": "", "more": "Long.", "rec": "round",
             "recommended": true, "options": [{"id": "round", "label": "Round"}]}
        ],
        "mapMods": {"low": {"name": "Snowy map", "fps": "+1.9%", "about": "Long.", "recommended": true}},
        "rows": {"fov": {"recommended": [1.8, 2.6]}, "filter": {"recommended": false}},
        "estimate": {"base": 10, "farz": 2, "ext": 1},
        "yours": {"filter": "8"},
        "choices": {"textures": "yours", "filter": "yours", "see": {"fog": "yours"}}
    })
}

#[test]
fn an_old_pack_leaves_the_windows_rows() {
    let (pack, picks) = read(json!({ "sol": true }));
    let mut own = Pack::built_in();
    // only "behind the game" is the engine's to say, for the map as for any mod
    own.by_mut("low").unwrap().old = false;
    assert_eq!(pack.settings, own.settings);
    assert_eq!(pack.row_mod, own.row_mod);
    // the list of mods is the pack's, and so are its figures
    assert_eq!(pack.mods, Vec::<Mod>::new());
    assert_eq!(pack.figures, Vec::new());
    assert_eq!(picks, None);

    let (pack, _) = read(json!({ "sol": true, "old": ["Low detail map"] }));
    assert_eq!(pack.settings, Pack::built_in().settings);
}

#[test]
fn what_is_known_of_the_pc_is_carried_over() {
    let (pack, _) = read(json!({
        "practice": true, "path": r"B:\Games\Deadlock", "backup": r"A:\People\Ann\Documents\DeadlockPack backup",
        "pack": "6.6.1", "packInGame": "6.6.0", "newer": true, "solStale": true, "fpsLimit": "240",
        "skins": [{"name": "Red Abrams", "file": "pak21_dir.vpk", "note": "3 shared files"}],
        "figures": [["HUD++", 7.9], ["Sound update cap", 9.7]],
        "solColors": [{"id": "deep", "name": "Deep", "tip": "Deeper."}]
    }));
    assert_eq!(pack.version, "7.0.0 · Practice");
    assert!(pack.practice && pack.newer && pack.sol_stale);
    assert_eq!(pack.path, r"B:\Games\Deadlock");
    assert_eq!(pack.backup, r"A:\People\Ann\Documents\DeadlockPack backup");
    assert_eq!(
        (pack.pack.as_str(), pack.pack_in_game.as_str()),
        ("6.6.1", "6.6.0")
    );
    assert_eq!(pack.fps_limit.as_deref(), Some("240"));
    let skin = Skin {
        name: "Red Abrams".to_string(),
        file: "pak21_dir.vpk".to_string(),
        note: "3 shared files".to_string(),
        ..Skin::default()
    };
    assert_eq!(pack.skins, [skin]);
    assert_eq!(
        pack.figures,
        [("HUD++".to_string(), 7.9), ("Sound update cap".to_string(), 9.7)]
    );
    let deep = SolColor {
        id: "deep".to_string(),
        name: "Deep".to_string(),
        tip: "Deeper.".to_string(),
    };
    assert_eq!(pack.sol_colors, [deep]);

    let (pack, _) = read(json!({}));
    assert_eq!(pack.version, "7.0.0");
    assert!(!pack.practice);
    assert_eq!(pack.fps_limit, None);
}

#[test]
fn the_switches_stand_behind_the_draw_distance() {
    let (pack, _) = read(json!({ "switches": [
        {"id": "fog", "name": "Fog", "tip": "Fog far away.", "off": "No fog.", "on": "The game's fog.", "fps": -1.5},
        {"id": "grass", "name": "Grass <b>", "tip": "Grass on the <map>.", "off": "", "on": "", "fps": 4},
        {"id": "rain", "name": "Rain", "tip": "", "off": "", "on": ""},
        {"id": "dust", "name": "Dust", "tip": "", "off": "", "on": "", "fps": 0},
        {"id": "sm<o>ke", "name": "Smoke", "tip": "", "off": "", "on": "", "fps": 1e21}
    ]}));
    let order: Vec<&str> = pack.settings.iter().map(|d| d.id.as_str()).collect();
    let farz = order.iter().position(|id| *id == "farz").unwrap();
    assert_eq!(
        order[farz..],
        [
            "farz",
            "see-fog",
            "see-grass",
            "see-rain",
            "see-dust",
            "see-smoke",
            "voice",
            "bind"
        ]
    );

    let fog = row(&pack, "see-fog");
    assert_eq!(fog.see.as_deref(), Some("fog"));
    assert_eq!((fog.topic, fog.group), (Topic::Graphics, None));
    assert_eq!((fog.name.as_str(), fog.about.as_str()), ("Fog", "Fog far away."));
    assert_eq!((&fog.start, &fog.rec), (&Val::text("off"), &is("off")));
    assert!(fog.toggle && !fog.generic);
    assert_eq!(
        fog.opts,
        [opt("off", "Off", "No fog."), opt("on", "On", "The game's fog.")]
    );
    assert_eq!((fog.cost, fog.fps.as_deref()), (-1.5, Some("-1.5%")));

    // the name loses what could be markup, the line under it does not
    let grass = row(&pack, "see-grass");
    assert_eq!(
        (grass.name.as_str(), grass.about.as_str()),
        ("Grass b", "Grass on the <map>.")
    );
    assert_eq!((grass.cost, grass.fps.as_deref()), (4.0, Some("+4%")));
    // nobody measured it, or it costs nothing
    for (id, fps) in [("see-rain", None), ("see-dust", Some("0"))] {
        assert_eq!(
            (row(&pack, id).cost, row(&pack, id).fps.as_deref()),
            (0.0, fps),
            "{id}"
        );
    }
    // the row's id is cleaned, the pack's own is kept for the picks. Numbers are written as the page wrote them
    let smoke = row(&pack, "see-smoke");
    assert_eq!(smoke.see.as_deref(), Some("sm<o>ke"));
    assert_eq!(smoke.fps.as_deref(), Some("+1e+21%"));
}

#[test]
fn a_mod_without_a_tab_keeps_the_windows_group_and_text() {
    let (pack, _) = read(json!({
        "old": ["HUD++"],
        "mods": [
            {"name": "HUD++", "group": "qol", "tip": "The pack's words.", "fps": "+7.9%", "about": "Long.",
             "start": true, "recommended": true},
            {"name": "HUD++", "group": "qol", "tip": "The pack's words.", "fps": "<~+8%>", "tab": "graphics",
             "start": false, "recommended": null, "at": ["4:3"]},
            {"name": "Minimap", "group": "fix", "tip": "A new one.", "recommended": false},
            {"name": "Radio", "group": "radio", "tab": ""}
        ]
    }));
    let named = Mod {
        name: "HUD++".to_string(),
        group: Group::Fps,
        tip: "A cleaner HUD with cooldowns and timers. Costs less FPS.".to_string(),
        fps: "+7.9%".to_string(),
        old: true,
        tab: Topic::Mods,
        about: "Long.".to_string(),
        start: true,
        rec: Some(true),
        at: Vec::new(),
    };
    let placed = Mod {
        group: Group::Qol,
        tip: "The pack's words.".to_string(),
        fps: "~+8%".to_string(),
        tab: Topic::Graphics,
        about: String::new(),
        start: false,
        rec: None,
        at: vec!["4:3".to_string()],
        ..named.clone()
    };
    assert_eq!(pack.mods[..2], [named, placed]);
    // a name the window does not know has only the pack's words
    let new = &pack.mods[2];
    assert_eq!(
        (new.group, new.tip.as_str(), new.tab),
        (Group::Fix, "A new one.", Topic::Mods)
    );
    assert_eq!((new.old, new.rec), (false, Some(false)));
    // an empty tab is the Mods tab, a kind nobody knows is quality of life
    assert_eq!((pack.mods[3].group, pack.mods[3].tab), (Group::Qol, Topic::Mods));
}

#[test]
fn a_choice_mod_goes_over_the_row_of_its_id() {
    let (pack, _) = read(json!({ "choiceMods": [
        {"mod": "Headshot flash", "id": "flash", "name": "Hit <flash>", "about": "Only headshots flash.",
         "tab": "mods", "group": "fix", "more": "A longer text.", "rec": "full", "recommended": true,
         "options": [{"id": "off", "label": "Off", "tip": "The game's own."},
                     {"id": "full", "label": "Whole \"body\"", "tip": "All <yellow>.", "fps": "<~-1%>"}]},
        {"mod": "Thicker outlines", "id": "thick", "name": "Outline width", "about": "", "tab": "", "group": "",
         "more": "", "rec": "1.5", "recommended": false,
         "options": [{"id": "off", "label": "Off", "tip": ""}, {"id": "1.5", "label": "1.5x", "fps": ""}]}
    ]}));
    let flash = row(&pack, "flash");
    assert_eq!(flash.name, "Hit flash");
    assert_eq!(flash.about, "Only headshots flash.");
    assert_eq!(flash.more.as_deref(), Some("A longer text."));
    assert_eq!((&flash.start, &flash.rec), (&Val::text("full"), &is("full")));
    assert_eq!((flash.topic, flash.group), (Topic::Mods, Some(Group::Fix)));
    assert_eq!(flash.mod_name.as_deref(), Some("Headshot flash"));
    let full = Opt {
        fps: Some("~-1%".to_string()),
        ..opt("full", "Whole body", "All <yellow>.")
    };
    assert_eq!(flash.opts, [opt("off", "Off", "The game's own."), full]);
    assert!(!flash.generic);
    assert_eq!(pack.settings[0].id, "flash");

    // what the pack leaves empty stays the row's own, but its text and its recommendation are the pack's
    let thick = row(&pack, "thick");
    assert_eq!((thick.topic, thick.group), (Topic::Mods, Some(Group::Qol)));
    assert_eq!((thick.about.as_str(), thick.more.as_deref()), ("", None));
    assert_eq!((&thick.start, &thick.rec), (&Val::text("1.5"), &Rec::None));
    assert_eq!(thick.opts, [opt("off", "Off", ""), opt("1.5", "1.5x", "")]);
    // a row that is a mod has no entry of its own here
    assert_eq!(pack.row_mod, Pack::built_in().row_mod);
}

#[test]
fn the_voice_volume_is_a_number_everywhere() {
    let (pack, _) = read(json!({ "choiceMods": [
        {"mod": "Quiet heroes", "id": "voice", "name": "Hero voices", "about": "How loud.", "tab": "sound",
         "group": "qol", "more": "", "rec": "50", "recommended": true,
         "options": [{"id": 25, "label": "25%", "tip": ""}, {"id": "50", "label": "50%", "tip": ""},
                     {"id": 100, "label": "100%", "tip": "Valve's own."}]}
    ]}));
    let voice = row(&pack, "voice");
    assert_eq!(
        (&voice.start, &voice.rec),
        (&Val::Num(50.0), &Rec::Is(Val::Num(50.0)))
    );
    assert_eq!(
        voice.opts,
        [
            opt(25, "25%", ""),
            opt(50, "50%", ""),
            opt(100, "100%", "Valve's own.")
        ]
    );
    assert_eq!((voice.topic, voice.group), (Topic::Sound, Some(Group::Qol)));
    // the row is no mod's choice: its mod is kept beside the rows
    assert_eq!(voice.mod_name, None);
    assert_eq!(pack.row_mod["voice"], "Quiet heroes");
    assert_eq!(pack.as_choice("Quiet heroes"), None);
}

#[test]
fn a_number_is_read_as_the_page_read_one() {
    let ids = json!([
        "0x19",
        " 50 ",
        "",
        true,
        null,
        [75],
        "1e2",
        ".5",
        "abc",
        "inf",
        "1_0",
        {},
        [1, 2]
    ]);
    let mut options: Vec<Value> = ids
        .as_array()
        .unwrap()
        .iter()
        .map(|id| json!({ "id": id }))
        .collect();
    options.push(json!({ "label": "no id" }));
    let (pack, _) = read(json!({ "choiceMods": [{"id": "voice", "rec": "0x64", "options": options}] }));
    let voice = row(&pack, "voice");
    assert_eq!(voice.start, Val::Num(100.0));
    let read: Vec<f64> = voice.opts.iter().filter_map(|o| o.id.num()).collect();
    assert_eq!(read[..8], [25.0, 50.0, 0.0, 1.0, 0.0, 75.0, 100.0, 0.5]);
    assert!(read[8..].iter().all(|n| n.is_nan()), "{read:?}");
    assert_eq!(read.len(), 14);
}

#[test]
fn a_new_row_of_the_pack_comes_last() {
    let (pack, _) = read(json!({
        "mods": [{"name": "Minimap", "group": "qol", "tip": "", "fps": "", "tab": "mods", "start": true}],
        "choiceMods": [
            {"mod": "Minimap", "id": "opt:Minimap", "name": "Minimap", "about": "Its look.", "tab": "", "group": "",
             "more": "Long.", "rec": "round", "recommended": true, "off": true,
             "options": [{"id": "off", "label": "Off", "tip": ""},
                         {"id": "round", "label": "Round", "tip": "A round one.", "fps": ""},
                         {"id": "square", "label": "Square", "tip": "A square one."}]},
            {"mod": "Crosshair", "id": "opt:Cross<hair>", "name": "Crosshair", "about": "", "tab": "graphics",
             "group": "fix", "more": "", "rec": "base", "recommended": false, "options": []}
        ]
    }));
    let last: Vec<&str> = pack
        .settings
        .iter()
        .rev()
        .take(3)
        .map(|d| d.id.as_str())
        .collect();
    assert_eq!(last, ["opt:Crosshair", "opt:Minimap", "bind"]);

    let map = row(&pack, "opt:Minimap");
    assert!(map.generic && !map.toggle);
    assert_eq!((map.topic, map.group), (Topic::Mods, Some(Group::Qol)));
    assert_eq!(map.mod_name.as_deref(), Some("Minimap"));
    assert_eq!((map.name.as_str(), map.about.as_str()), ("Minimap", "Its look."));
    assert_eq!(map.more.as_deref(), Some("Long."));
    assert_eq!((&map.start, &map.rec), (&Val::text("round"), &is("round")));
    assert_eq!(
        map.opts,
        [
            opt("off", "Off", ""),
            opt("round", "Round", "A round one."),
            opt("square", "Square", "A square one.")
        ]
    );
    assert_eq!(
        (map.cost, map.fps.as_deref(), map.see.as_deref()),
        (0.0, None, None)
    );
    assert!(!pack.row_mod.contains_key("opt:Minimap"));

    let cross = row(&pack, "opt:Crosshair");
    assert_eq!((cross.topic, cross.group), (Topic::Graphics, Some(Group::Fix)));
    assert_eq!((&cross.start, &cross.rec), (&Val::text("base"), &Rec::None));

    // its pick is kept under the mod's name
    let mut s = pack.empty();
    assert_eq!(s.options["Minimap"], "round");
    assert!(s.has("Minimap") && s.has("Crosshair"));
    pack.put(&mut s, "opt:Minimap", Val::text("square"));
    assert_eq!(s.options["Minimap"], "square");
    assert_eq!(pack.value(&s, "opt:Minimap"), Some(Val::text("square")));
    pack.put(&mut s, "opt:Minimap", Val::text("off"));
    assert!(!s.has("Minimap"));
    assert_eq!(
        pack.as_choice("Minimap").map(|d| d.id.as_str()),
        Some("opt:Minimap")
    );
}

#[test]
fn an_option_of_any_shape_is_read() {
    let (pack, _) = read(json!({ "choiceMods": [
        {"mod": "Thicker outlines", "id": "thick", "rec": 1.5, "recommended": true,
         "options": [null, {"id": 1.5, "label": 2, "tip": 0, "fps": 3}, "text", {"id": null, "tip": 7}]}
    ]}));
    let thick = row(&pack, "thick");
    // a number stays one as the start, though the choices are words: the page never found such a start among them
    assert_eq!(
        (&thick.start, &thick.rec),
        (&Val::Num(1.5), &Rec::Is(Val::Num(1.5)))
    );
    let three = Opt {
        fps: Some("3".to_string()),
        ..opt("1.5", "2", "")
    };
    assert_eq!(
        thick.opts,
        [
            three,
            opt("undefined", "undefined", ""),
            opt("null", "undefined", "7")
        ]
    );
    assert_eq!(thick.name, "");
}

#[test]
fn the_map_rows_take_what_their_mods_say() {
    let (pack, _) = read(json!({
        "sol": true, "old": ["Snowy map"],
        "mapMods": {
            "low": {"name": "Snowy map", "fps": "<+1.9%>", "about": "The long text of the map.", "recommended": true},
            "light": {"name": "Clear light", "fps": "+2.5%", "about": "Brighter streets.", "recommended": true}
        }
    }));
    assert_eq!(pack.row_mod["low"], "Snowy map");
    assert_eq!(pack.row_mod["light"], "Clear light");
    assert_eq!(pack.row_mod["voice"], "Voice lines");
    let own = Pack::built_in();
    let light = row(&pack, "light");
    let brighter = Opt {
        fps: Some("+2.5%".to_string()),
        ..opt("brighter", "Brighter", "Brighter streets.")
    };
    assert_eq!(light.opts[1], brighter);
    assert_eq!(
        (&light.opts[0], &light.opts[2]),
        (&row(&own, "light").opts[0], &row(&own, "light").opts[2])
    );
    assert_eq!(light.rec, is("brighter"));
    let low = row(&pack, "low");
    assert_eq!(low.fps.as_deref(), Some("+1.9%"));
    assert_eq!(low.more.as_deref(), Some("The long text of the map."));
    assert!(low.old);
    assert_eq!(low.rec, is("on"));

    // a pack that says nothing of them, or recommends neither
    let quiet = json!({"name": "", "fps": null, "about": "", "recommended": false});
    let (pack, _) =
        read(json!({ "sol": true, "old": ["Snowy map"], "mapMods": {"low": quiet, "light": quiet} }));
    assert_eq!(pack.row_mod, own.row_mod);
    assert_eq!(row(&pack, "light"), row(&own, "light"));
    let low = row(&pack, "low");
    assert_eq!((low.fps.as_deref(), low.more.as_deref()), (Some("+1.4%"), None));
    assert!(!low.old);
    assert_eq!((&low.rec, &row(&pack, "light").rec), (&Rec::None, &Rec::None));
}

#[test]
fn rows_say_what_is_not_recommended_and_the_range_of_the_field_of_view() {
    let (pack, _) = read(json!({
        "switches": [{"id": "fog", "name": "Fog"}],
        "rows": {
            "filter": {"recommended": false},
            "fov": {"recommended": [1.8, 2.6]},
            "cpu": {"recommended": true},
            "textures": {"recommended": 2},
            "voice": {"recommended": [25, 75]},
            "farz": null,
            "see-fog": {"recommended": false},
            "nope": {"recommended": false}
        }
    }));
    assert_eq!(row(&pack, "filter").rec, Rec::None);
    assert_eq!(row(&pack, "fov").rec, Rec::Range(1.8, 2.6));
    // anything else is for a later app
    assert_eq!(row(&pack, "cpu").rec, is("auto"));
    assert_eq!(row(&pack, "textures").rec, Rec::Is(Val::Num(4.0)));
    assert_eq!(row(&pack, "voice").rec, Rec::None);
    assert_eq!(row(&pack, "farz").rec, is("6000"));
    // only the window's own rows are described there
    assert_eq!(row(&pack, "see-fog").rec, is("off"));
    // what a first install starts with is not the rows' to say
    assert_eq!(row(&pack, "filter").start, Val::text("bi"));
}

#[test]
fn a_bad_range_is_ignored() {
    let bad = [
        json!([2.6, 1.8]),
        json!([2, 2]),
        json!([2]),
        json!([1.8, 2.6, 3]),
        json!(["1.8", "2.6"]),
        json!([1.8, null]),
        json!("1.8 to 2.6"),
        json!(true),
        json!(null),
    ];
    for range in bad {
        let (pack, _) = read(json!({ "rows": {"fov": {"recommended": range}} }));
        assert_eq!(row(&pack, "fov").rec, Rec::Range(1.9, 2.5), "{range}");
    }
    // a range in the place of the row's description is none
    let (pack, _) = read(json!({ "rows": {"fov": [1.8, 2.6]} }));
    assert_eq!(row(&pack, "fov").rec, Rec::Range(1.9, 2.5));
    // but `false` there counts like "recommended": false, as on the page
    let (pack, _) = read(json!({ "rows": {"fov": false, "shader": false} }));
    assert_eq!(
        (&row(&pack, "fov").rec, &row(&pack, "shader").rec),
        (&Rec::None, &Rec::None)
    );
    // rows that are no list of rows
    for rows in [
        json!(null),
        json!([{"recommended": false}]),
        json!("fov"),
        json!(7),
    ] {
        let (pack, _) = read(json!({ "sol": true, "old": ["Low detail map"], "rows": rows }));
        assert_eq!(pack.settings, Pack::built_in().settings);
    }
}

#[test]
fn an_estimate_counts_nothing_where_it_has_no_number() {
    let figures = |estimate: Value| {
        let e = read(json!({ "estimate": estimate })).0.estimate;
        (e.base, e.farz, e.ext)
    };
    assert_eq!(
        figures(json!({"base": 10.5, "farz": 2, "ext": 1})),
        (10.5, 2.0, 1.0)
    );
    assert_eq!(
        figures(json!({"base": 10.5, "farz": "2", "ext": null})),
        (10.5, 0.0, 0.0)
    );
    assert_eq!(figures(json!({"ext": -1, "more": 4})), (0.0, 0.0, -1.0));
    for none in [json!(null), json!({}), json!("12"), json!([12, 2, 1]), json!(12)] {
        assert_eq!(figures(none.clone()), (0.0, 0.0, 0.0), "{none}");
    }
    // the window's own estimate is only for a window without any pack
    let own = Estimate {
        base: 12.0,
        farz: 2.0,
        ext: 1.0,
    };
    assert_eq!(Pack::built_in().estimate, own);
}

#[test]
fn the_sol_versions_are_the_packs() {
    let own = Pack::built_in();
    let (pack, _) = read(json!({ "solVersions": ["1.3", "1.2", "<1.4>"] }));
    let solv = row(&pack, "solv");
    assert_eq!(
        solv.opts,
        [
            opt("1.3", "1.3", "Project Sol 1.3."),
            row(&own, "solv").opts[0].clone(),
            opt("<1.4>", "<1.4>", "Project Sol <1.4>.")
        ]
    );
    // what is recommended stays the window's
    assert_eq!((&solv.start, &solv.rec), (&Val::text("1.2"), &is("1.2")));

    let (pack, _) = read(json!({ "solVersions": [] }));
    assert_eq!(row(&pack, "solv"), row(&own, "solv"));
}

#[test]
fn the_sol_colours_have_the_windows_words_until_the_pack_explains_the_row() {
    let own = Pack::built_in();
    let colours = json!([
        {"id": "vibrant", "name": "Vivid", "tip": "The pack's words."},
        {"id": "deep", "name": "Deep <blue>", "tip": ""},
        {"id": "night", "name": "Night", "tip": "Dark."},
        {"id": "night", "name": "Night again", "tip": "Darker."}
    ]);
    let (pack, _) = read(json!({ "solColors": colours }));
    let solc = row(&pack, "solc");
    assert_eq!(
        solc.opts,
        [
            row(&own, "solc").opts[2].clone(),
            opt("deep", "Deep <blue>", "Deep <blue>."),
            opt("night", "Night", "Dark."),
            opt("night", "Night", "Dark.")
        ]
    );
    assert_eq!(solc.about, row(&own, "solc").about);
    assert_eq!(pack.sol_colors.len(), 4);

    let (pack, _) = read(json!({ "solColors": colours, "solColorsAbout": "How much colour." }));
    let solc = row(&pack, "solc");
    assert_eq!(
        solc.opts,
        [
            opt("vibrant", "Vivid", "The pack's words."),
            opt("deep", "Deep <blue>", "Deep <blue>."),
            opt("night", "Night", "Dark."),
            opt("night", "Night again", "Darker.")
        ]
    );
    assert_eq!(solc.about, "How much colour.");
    assert!(solc.explained);
    assert_eq!((&solc.start, &solc.rec), (&Val::text("today"), &is("today")));

    // no colours: the window's stand, unless the pack explains a row it has no choice for
    let (pack, _) = read(json!({}));
    assert_eq!(row(&pack, "solc"), row(&own, "solc"));
    let (pack, _) = read(json!({ "solColorsAbout": "How much colour." }));
    assert_eq!(row(&pack, "solc").opts, []);
}

#[test]
fn the_resolutions_are_the_packs_between_keep_and_custom() {
    let own = Pack::built_in();
    let (pack, _) = read(json!({ "resolutions": ["2560x1440", "1440x1080", "axbxc"] }));
    let res = row(&pack, "res");
    assert_eq!(ids(res), ["keep", "2560x1440", "1440x1080", "axbxc", "custom"]);
    assert_eq!(
        labels(res),
        ["Keep yours", "2560×1440", "1440×1080", "a×bxc", "Custom"]
    );
    assert_eq!(res.opts[1].tip, "");
    assert_eq!(res.opts[2], row(&own, "res").opts[2]);
    assert_eq!(res.rec, Rec::None);

    let (pack, _) = read(json!({ "resolutions": [] }));
    assert_eq!(row(&pack, "res"), row(&own, "res"));
}

#[test]
fn without_sol_the_lighting_has_two_choices() {
    let (pack, _) = read(json!({ "sol": false, "solVersions": ["1.2"] }));
    assert_eq!(ids(row(&pack, "light")), ["game", "brighter"]);
    // the two rows of Sol stay: they are only shown while Sol is picked
    assert!(pack.by("solv").is_some() && pack.by("solc").is_some());
    let (pack, _) = read(json!({ "sol": true }));
    assert_eq!(ids(row(&pack, "light")), ["game", "brighter", "sol"]);
}

#[test]
fn without_a_game_there_are_rows_and_no_setup() {
    let mut lost = full();
    lost["found"] = json!(false);
    let (pack, picks) = read(lost);
    assert_eq!(picks, None);
    // the pack is described all the same
    assert_eq!(row(&pack, "fov").rec, Rec::Range(1.8, 2.6));
    assert_eq!(ids(row(&pack, "res")), ["keep", "2560x1440", "custom"]);
    assert_eq!(pack.mods.len(), 1);
    // and nothing of the game is in the rows
    assert_eq!(ids(row(&pack, "filter")), ["bi", "a4", "a16"]);
    let fog = row(&pack, "see-fog");
    assert!(fog.toggle);
    assert_eq!(ids(fog), ["off", "on"]);

    // the page failed on a game without a setup; here it is no game
    let (_, picks) = read(json!({ "found": true }));
    assert_eq!(picks, None);
    let (_, picks) = read(json!({ "found": true, "choices": {} }));
    assert_eq!(picks, Some(Picks::default()));
}

#[test]
fn what_the_pack_has_no_step_for_is_a_choice_called_yours() {
    let (pack, picks) = read(json!({
        "found": true,
        "yours": {"textures": "-0.5", "filter": "8", "farz": "9000"},
        "choices": {"textures": "yours", "filter": "yours", "shader": "yours", "farz": "yours", "light": "game",
                    "fov": 2.4, "mods": {"HUD++": true}}
    }));
    let picks = picks.unwrap();
    // the mip bias is a number in the window
    assert_eq!(picks.get("textures"), Some(&Val::Num(YOURS_MIP)));
    assert_eq!(picks.word("filter"), "yours");
    assert_eq!(
        (picks.word("light"), picks.fov(), picks.has("HUD++")),
        ("game", 2.4, true)
    );

    let textures = row(&pack, "textures");
    assert_eq!(textures.opts.len(), 6);
    assert_eq!(
        textures.opts[5],
        opt(YOURS_MIP, "Yours: -0.5", "As you have it now.")
    );
    assert_eq!(
        row(&pack, "filter").opts[3],
        opt("yours", "Yours: 8x", "As you have it now.")
    );
    assert_eq!(
        row(&pack, "shader").opts[3],
        opt("yours", "Yours", "As you have it now.")
    );
    assert_eq!(
        row(&pack, "farz").opts[2],
        opt("yours", "Yours: 9000", "As you have it now.")
    );
    assert_eq!(pack.label(&picks, "filter"), "Yours: 8x");

    // how the value in the game is worded
    let label = |id: &str, raw: &str| {
        let (pack, _) = read(json!({ "found": true, "yours": {id: raw}, "choices": {id: "yours"} }));
        row(&pack, id).opts.last().unwrap().label.clone()
    };
    assert_eq!(label("textures", "own"), "Yours");
    assert_eq!(label("filter", "own"), "Yours");
    assert_eq!(label("filter", "Trilinear"), "Yours: Trilinear");
    assert_eq!(label("filter", "8x"), "Yours: 8x");
    assert_eq!(label("shader", "8"), "Yours: 8");
    assert_eq!(label("farz", "<b>"), "Yours: <b>");
    assert_eq!(label("farz", "Yours"), "Yours");
    assert_eq!(label("farz", ""), "Yours: ");
}

#[test]
fn a_value_that_is_a_choice_gets_no_other() {
    let own = Pack::built_in();
    let (pack, picks) = read(json!({
        "found": true, "sol": true, "old": ["Low detail map"],
        "yours": {"textures": "2", "filter": "4", "shader": "own", "farz": "6000"},
        "choices": {"textures": 2, "filter": "a4", "shader": "", "see": {"fog": "yours"}}
    }));
    // nothing is offered for a step of the pack, an empty value, a key that is not there, a switch the pack lacks
    assert_eq!(pack.settings, own.settings);
    assert_eq!(picks.unwrap().get("textures"), Some(&Val::Num(2.0)));

    // any other value is kept as it is, a word or a number
    let (pack, picks) =
        read(json!({ "found": true, "choices": {"textures": 7, "farz": "9000", "filter": "4"} }));
    assert_eq!(
        row(&pack, "textures").opts[5],
        opt(7, "Yours", "As you have it now.")
    );
    assert_eq!(
        row(&pack, "farz").opts[2],
        opt("9000", "Yours", "As you have it now.")
    );
    assert_eq!(
        row(&pack, "filter").opts[3],
        opt("4", "Yours", "As you have it now.")
    );
    assert_eq!(picks.unwrap().get("textures"), Some(&Val::Num(7.0)));
    // 4 and "4" read the same
    let (pack, _) = read(json!({ "found": true, "choices": {"textures": "4"} }));
    assert_eq!(row(&pack, "textures").opts.len(), 5);
}

#[test]
fn a_switch_with_lines_of_the_players_own_is_a_row_of_choices() {
    let (pack, picks) = read(json!({
        "found": true,
        "switches": [{"id": "fog", "name": "Fog", "off": "No fog.", "on": "Fog.", "fps": 2},
                     {"id": "rain", "name": "Rain", "off": "No rain.", "on": "Rain."}],
        "choices": {"see": {"fog": "yours", "rain": "on"}}
    }));
    let fog = row(&pack, "see-fog");
    assert!(!fog.toggle);
    assert_eq!(
        fog.opts,
        [
            opt("off", "Off", "No fog."),
            opt("on", "On", "Fog."),
            opt("yours", "Yours", "as you have it now.")
        ]
    );
    assert_eq!(
        (&fog.start, &fog.rec, fog.cost),
        (&Val::text("off"), &is("off"), 2.0)
    );
    let rain = row(&pack, "see-rain");
    assert!(rain.toggle);
    assert_eq!(rain.opts.len(), 2);

    let picks = picks.unwrap();
    assert_eq!(pack.value(&picks, "see-fog"), Some(Val::text("yours")));
    assert_eq!(pack.label(&picks, "see-fog"), "Yours");
    assert!(pack.changed(&picks, "see-fog") && pack.changed(&picks, "see-rain"));
}

#[test]
fn of_two_rows_with_one_id_the_later_one_is_meant() {
    // both switches get the row id "see-a"; the page kept the later one under it
    let (pack, _) = read(json!({
        "found": true,
        "switches": [{"id": "a", "name": "First"}, {"id": "a<", "name": "Second"}],
        "choiceMods": [{"mod": "Minimap", "id": "see-a", "name": "Named by a mod", "rec": "off", "options": []}],
        "choices": {"see": {"a": "yours"}}
    }));
    let both: Vec<&Setting> = pack.settings.iter().filter(|d| d.id == "see-a").collect();
    assert_eq!(both.len(), 2);
    assert_eq!(
        (both[0].name.as_str(), both[1].name.as_str()),
        ("First", "Named by a mod")
    );
    // the first is the one with lines of the player's own, but the choice for them went to the row under the id
    assert!(!both[0].toggle && both[1].toggle);
    assert_eq!(ids(both[0]), ["off", "on"]);
    assert_eq!(ids(both[1]), ["yours"]);
    assert_eq!(pack.row_mod["see-a"], "Minimap");

    // an id that only cleaned is a row's own makes a new row, and that one is described from then on
    let (pack, _) = read(json!({
        "choiceMods": [{"mod": "Zoom", "id": "f<ov", "name": "Zoom", "rec": "near", "recommended": true}],
        "rows": {"fov": {"recommended": [1.8, 2.6]}}
    }));
    assert_eq!(pack.settings.iter().filter(|d| d.id == "fov").count(), 2);
    assert_eq!(pack.settings.last().unwrap().rec, Rec::Range(1.8, 2.6));
    // the window's own row is as it was, and the later one is the row under that id, as in the page
    assert_eq!(
        pack.settings.iter().find(|d| d.id == "fov"),
        Pack::built_in().by("fov")
    );
    assert_eq!(pack.by("fov"), pack.settings.last());
}

#[test]
fn a_row_that_is_no_mod_keeps_its_mod_beside_the_rows() {
    // a mod without a name: the window's rows have none then, a row of the pack's own has the empty one
    let (pack, _) = read(json!({ "choiceMods": [
        {"mod": "", "id": "flash", "rec": "off"},
        {"mod": "Flash again", "id": "flash", "rec": "off"},
        {"mod": "", "id": "opt:x", "rec": "off"},
        {"mod": "Lights", "id": "light", "name": "Light", "rec": [1, 2], "recommended": true}
    ]}));
    assert_eq!(row(&pack, "flash").mod_name, None);
    assert_eq!(pack.row_mod["flash"], "Flash again");
    assert_eq!(row(&pack, "opt:x").mod_name.as_deref(), Some(""));
    assert_eq!(pack.row_mod["opt:x"], "");
    // any row can be described this way, and a list of two numbers was a range to the page
    let light = row(&pack, "light");
    assert_eq!(
        (light.name.as_str(), &light.start, &light.rec),
        ("Light", &Val::text("1,2"), &Rec::Range(1.0, 2.0))
    );
    assert_eq!(pack.row_mod["light"], "Lights");
}

#[test]
fn nothing_of_one_read_is_in_the_next() {
    let first = Pack::read(&setup(full()), "7.0.0");
    assert_eq!(Pack::read(&setup(full()), "7.0.0"), first);

    // another pack in between, and an older one after it: no long text, no kind, no choice stays
    let own = Pack::built_in();
    let (pack, picks) = read(json!({ "sol": true, "old": ["Low detail map"] }));
    assert_eq!((pack.settings, picks), (own.settings.clone(), None));
    assert_eq!(Pack::built_in(), own);
    assert_eq!(Pack::read(&setup(full()), "7.0.0"), first);

    // the setup that was handed over is as it was
    let given = setup(full());
    let (_, picks) = Pack::read(&given, "7.0.0");
    assert_eq!(given, setup(full()));
    assert_eq!(given.choices.unwrap().word("textures"), "yours");
    assert_eq!(picks.unwrap().get("textures"), Some(&Val::Num(YOURS_MIP)));

    // what the full one holds, to be sure it was all read
    let (pack, _) = first;
    assert_eq!(row(&pack, "voice").more.as_deref(), Some("The long text."));
    assert_eq!(row(&pack, "voice").group, Some(Group::Qol));
    assert_eq!(pack.settings.last().unwrap().id, "opt:Minimap");
    assert_eq!(row(&pack, "filter").opts[3].label, "Yours: 8x");
    assert!(!row(&pack, "see-fog").toggle);
    assert!(row(&pack, "low").old);
    assert_eq!((pack.estimate.base, pack.mods.len()), (10.0, 1));
}
