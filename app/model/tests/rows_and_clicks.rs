//! The rows of a tab and the clicks on them, on the engine's own answers for two made-up PCs.

use dlpack_model::view::{Control, Mark, NoteKind, RowKey, RowView, RowsPanel};
use dlpack_model::{Action, Effect, GraphicsPart, Group, Model, Pack, Panel, Picks, Setup, Side, Val};
use serde_json::{Value, json};

fn setup(installed: bool, change: impl Fn(&mut Value)) -> Setup {
    let text = if installed {
        include_str!("setups/installed-1080.json")
    } else {
        include_str!("setups/first-4k.json")
    };
    let mut setup: Value = serde_json::from_str(text).unwrap();
    change(&mut setup);
    serde_json::from_value(setup).unwrap()
}

fn model(installed: bool, change: impl Fn(&mut Value)) -> Model {
    let mut model = Model::new();
    model.apply(Action::Load {
        setup: Box::new(setup(installed, change)),
        picks: None,
    });
    model
}

fn pick(id: &str, value: impl Into<Val>) -> Action {
    Action::Pick {
        id: id.to_string(),
        value: value.into(),
    }
}

fn rows(model: &Model) -> RowsPanel {
    model.view().rows.expect("a tab with rows is open")
}

fn row(model: &Model, id: &str) -> RowView {
    let key = RowKey::Setting(id.to_string());
    rows(model)
        .rows
        .into_iter()
        .find(|r| r.key == key)
        .unwrap_or_else(|| panic!("no row {id}"))
}

fn a_mod(model: &Model, name: &str) -> RowView {
    let key = RowKey::Mod(name.to_string());
    rows(model)
        .rows
        .into_iter()
        .find(|r| r.key == key)
        .unwrap_or_else(|| panic!("no mod {name}"))
}

fn notes(row: &RowView) -> Vec<&str> {
    row.notes.iter().map(|n| n.text.as_str()).collect()
}

fn options(row: &RowView) -> Vec<(String, bool, bool, bool)> {
    match &row.control {
        Control::Choice(c) => c
            .options
            .iter()
            .map(|o| (o.label.clone(), o.picked, o.recommended, o.in_game))
            .collect(),
        other => panic!("no choices: {other:?}"),
    }
}

#[test]
fn numbers_are_written_as_the_page_wrote_them() {
    let p = Pack::built_in();
    let mut s = p.empty();
    for (fov, text) in [
        (2.4, "2.4"),
        (2.0, "2"),
        (2.125, "2.13"),
        (1.005, "1"),
        (2.675, "2.67"),
        (1.115, "1.11"),
        (2.999, "3"),
    ] {
        s.set("fov", fov);
        assert_eq!(p.label(&s, "fov"), text, "{fov}");
    }
    assert_eq!([1.6, 2.0, 2.4, 3.0].map(Pack::degrees), [100, 113, 122, 132]);
    assert_eq!(p.rec_label("fov"), "1.9 to 2.5");
    assert_eq!(p.rec_label("textures"), "4 lowest");
}

#[test]
fn a_whole_number_is_written_without_a_point() {
    let mut s = Pack::built_in().empty();
    s.set("textures", 4);
    s.set("fov", 2.35);
    s.set("voice", -0.0);
    let json = serde_json::to_value(&s).unwrap();
    assert_eq!(json["textures"].as_u64(), Some(4), "the engine reads it so");
    assert_eq!(json["textures"].to_string(), "4");
    assert_eq!(json["fov"].to_string(), "2.35");
    assert_eq!(json["voice"].to_string(), "0");
    assert_eq!(serde_json::from_value::<Picks>(json).unwrap(), s);
}

#[test]
fn the_choices_as_the_engine_takes_them() {
    let mut m = model(true, |s| {
        s["choices"]["textures"] = json!("yours");
        s["yours"]["textures"] = json!("6");
    });
    assert_eq!(
        m.s.get("textures"),
        Some(&Val::Num(-1.0)),
        "the window's number for it"
    );
    m.apply(Action::Mod("4:3 menu fixes".into()));
    let sent = m.s.for_engine();
    assert_eq!(sent["textures"], "yours");
    assert_eq!(sent["light"], "brighter");
    assert_eq!(sent["mods"]["HUD++"], true);
    for key in ["fresh", "now", "hz", "dropped", "touched"] {
        assert!(sent.get(key).is_none(), "{key}");
    }
}

#[test]
fn a_first_install_starts_as_the_pack_recommends() {
    let m = model(false, |_| {});
    assert!(m.s.fresh && m.was.is_none());
    assert_eq!(m.pack.changes(&m.s), Vec::<String>::new());
    assert!(m.all_mine().is_empty(), "{:?}", m.all_mine());
    // the engine ticks the 4:3 fixes at any size; at 16:9 the window takes them out at once
    assert!(!m.s.has("4:3 menu fixes"));
    let view = m.view();
    let labels: Vec<&str> = view.tabs.iter().map(|t| t.label.as_str()).collect();
    assert_eq!(
        labels,
        [
            "Map",
            "Graphics",
            "Sound and keys",
            "Mods",
            "Your mods",
            "Full list"
        ]
    );
    assert!(view.tabs.iter().all(|t| !t.mine && !t.fresh && !t.open));
    assert!(view.tabs[4].hidden && view.rows.is_none());
}

#[test]
fn the_mod_for_four_to_three_goes_with_the_resolution_until_it_is_switched_by_hand() {
    let mut m = model(false, |_| {});
    m.apply(pick("res", "1440x1080"));
    assert!(m.s.has("4:3 menu fixes"));
    m.apply(pick("res", "1920x1080"));
    assert!(!m.s.has("4:3 menu fixes"));
    m.apply(Action::Mod("4:3 menu fixes".into()));
    m.apply(pick("res", "1440x1080"));
    m.apply(pick("res", "1920x1080"));
    assert!(m.s.has("4:3 menu fixes"), "switched by hand, it stays");
    // at 16:9 nothing is recommended for it, so it is no change either
    assert!(m.mine(dlpack_model::Topic::Mods).is_empty());
}

#[test]
fn the_map_tab_of_an_installed_pack() {
    let mut m = model(true, |_| {});
    m.apply(Action::Toggle(Panel::Map));
    let panel = rows(&m);
    let keys: Vec<String> = panel
        .rows
        .iter()
        .map(|r| format!("{:?}{}", r.key, if r.shown { "" } else { " hidden" }))
        .collect();
    assert_eq!(
        keys,
        [
            "Setting(\"light\")",
            "Setting(\"solc\") hidden",
            "Setting(\"low\")",
            "Setting(\"snow\")",
        ]
    );
    // no Sol maps on this PC: two choices, the one in the game picked, none outlined.
    // Pack 6.6.1 recommends neither lighting, so none carries the bar either.
    assert_eq!(
        options(&row(&m, "light")),
        [
            ("Game default".into(), false, false, false),
            ("Brighter".into(), true, false, false)
        ]
    );
    assert_eq!(panel.foot.legend.len(), 1);
    assert_eq!(
        (
            panel.foot.legend[0].marks.clone(),
            panel.foot.legend[0].text.as_str()
        ),
        (vec![Mark::Bar], "Recommended")
    );

    m.apply(pick("light", "game"));
    assert_eq!(
        options(&row(&m, "light")),
        [
            ("Game default".into(), true, false, false),
            ("Brighter".into(), false, false, true)
        ]
    );
    let legend = rows(&m).foot.legend;
    assert_eq!(
        (legend[1].marks.clone(), legend[1].text.as_str()),
        (vec![Mark::Box], "In your game now")
    );
    let tab = &m.view().tabs[0];
    // no mark at the row, yet the lighting switched off is a change
    assert!(tab.mine && tab.open);
    assert_eq!(tab.tip, ["Lighting: Game default"]);
}

#[test]
fn a_row_that_needs_another_waits_and_takes_no_click() {
    let mut m = model(true, |_| {});
    m.apply(Action::Toggle(Panel::Map));
    m.apply(Action::Flip("low".into()));
    let low = row(&m, "low");
    assert!(matches!(&low.control, Control::Switch(s) if !s.on));
    // pack 6.6.1 recommends nothing for it: only that off is the game's own
    assert_eq!(notes(&low), ["stock"]);
    let snow = row(&m, "snow");
    assert!(snow.waits && snow.shown);
    assert_eq!(notes(&snow), ["needs Low detail map"]);
    assert_eq!(
        snow.hint.line(),
        "How much snow there is on the map. It is part of Low detail map, which is off."
    );
    m.apply(pick("snow", "off"));
    assert!(m.s.is("snow", "ground"));
    m.apply(Action::Flip("low".into()));
    m.apply(pick("snow", "off"));
    assert!(m.s.is("snow", "off"));
}

#[test]
fn with_project_sol_there_is_no_choice_without_snow() {
    let mut m = model(true, |s| s["solSnowStays"] = json!(true));
    m.apply(Action::Toggle(Panel::Map));
    m.apply(pick("snow", "off"));
    let offered = |m: &Model| match row(m, "snow").control {
        Control::Choice(c) => c
            .options
            .iter()
            .map(|o| (o.value.to_string(), o.picked))
            .collect::<Vec<_>>(),
        _ => panic!("snow is a choice"),
    };
    m.apply(pick("light", "sol"));
    assert_eq!(
        offered(&m),
        [("ground".to_string(), true), ("falling".to_string(), false)]
    );
    assert_eq!(
        row(&m, "snow").hint.text,
        "With Project Sol the snow stays on the ground."
    );
    // the pick for the other lightings is still there
    m.apply(pick("light", "brighter"));
    assert_eq!(offered(&m)[0], ("off".to_string(), true));
}

#[test]
fn a_row_of_the_preset_picked_on_its_own_makes_it_a_mix_of_ones_own() {
    let mut m = model(true, |_| {});
    m.apply(Action::Toggle(Panel::Graphics));
    m.apply(Action::Part(GraphicsPart::Detail));
    m.apply(pick("textures", 2));
    assert_eq!(m.s.get("textures"), Some(&Val::Num(2.0)));
    assert_eq!(m.pack.label(&m.s, "preset"), "Your own mix");
    assert_eq!(
        m.mine(dlpack_model::Topic::Graphics),
        ["Texture resolution (mip bias): 2"]
    );
}

#[test]
fn the_field_of_view_and_its_box() {
    let mut m = model(true, |_| {});
    m.apply(Action::Toggle(Panel::Graphics));
    let drawn = |m: &Model| {
        let Control::Choice(c) = row(m, "fov").control else {
            panic!()
        };
        let plates: Vec<String> = c.options.iter().map(|o| o.label.clone()).collect();
        (plates, c.tune.expect("a drawer"))
    };
    let (plates, fov) = drawn(&m);
    assert_eq!(plates, ["1.78", "2.4", "3"]);
    assert_eq!(
        (fov.value, fov.text.as_str(), fov.said.as_str()),
        (Some(2.4), "2.4", "Field of view, 2.4, recommended 1.9 to 2.5")
    );
    let best = fov.marks.best.unwrap();
    assert!((best.from - 0.3 / 1.4).abs() < 1e-9 && (best.to.unwrap() - 0.9 / 1.4).abs() < 1e-9);
    assert_eq!(fov.marks.ring, None, "what is picked is in the game");
    assert_eq!(
        row(&m, "fov").hint.line(),
        "2.4 is about 122° wide. Higher shows more."
    );

    m.apply(Action::Fov(2.849999));
    assert_eq!(m.s.fov(), 2.85);
    // a number of one's own takes the place of the nearest wish that isn't recommended
    let (plates, fov) = drawn(&m);
    assert_eq!(plates, ["1.78", "2.4", "2.85"]);
    assert!((fov.marks.ring.unwrap() - 0.8 / 1.4).abs() < 1e-9);
    assert_eq!(
        row(&m, "fov").hint.line(),
        "2.85 is about 130° wide. Higher shows more. Recommended 1.9 to 2.5."
    );

    // a typed number: a comma is a point, outside 1.6 to 3 it is refused until something is typed again
    m.apply(Action::FovTyped("2,2".into()));
    assert_eq!((m.s.fov(), m.ui.refused.clone()), (2.2, None));
    m.apply(Action::FovTyped("4".into()));
    assert_eq!(m.s.fov(), 2.2);
    assert_eq!(drawn(&m).1.refused.as_deref(), Some("1.6 to 3 only"));
    m.apply(Action::FovTyping);
    assert_eq!(drawn(&m).1.refused, None);
    // the knob goes in steps of a hundredth
    m.apply(Action::Exact {
        id: "fov".into(),
        place: 18,
    });
    assert_eq!(m.s.fov(), 1.78);
    m.apply(Action::FovTyped("2,2".into()));
    m.apply(Action::FovTyped("wide".into()));
    assert_eq!(m.ui.refused.as_deref(), Some("fov"));
    // an emptied box just gets its number back
    m.apply(Action::FovTyped("  ".into()));
    assert_eq!((m.s.fov(), m.ui.refused.clone()), (2.2, None));
    // what is typed goes to a step of the track, like the knob: the game gets the number the box shows
    m.apply(Action::FovTyped("2.357".into()));
    assert_eq!(m.s.fov(), 2.36);
}

#[test]
fn the_resolution_the_game_runs_at_is_shown_as_picked() {
    // the game runs at a size of the list, which the setup gives as that size and not as "keep"
    let mut m = model(true, |v| v["choices"]["res"] = json!("1920x1080"));
    m.apply(Action::Toggle(Panel::Graphics));
    let picked = |m: &Model| -> Vec<String> {
        options(&row(m, "res"))
            .into_iter()
            .filter(|o| o.1)
            .map(|o| o.0)
            .collect()
    };
    assert_eq!(picked(&m), ["1920×1080"]);
    m.apply(pick("res", "1440x1080"));
    assert_eq!(picked(&m), ["1440×1080"]);
    let ringed: Vec<String> = options(&row(&m, "res"))
        .into_iter()
        .filter(|o| o.3)
        .map(|o| o.0)
        .collect();
    assert_eq!(ringed, ["1920×1080"], "and keeps the mark of what is in the game");
}

#[test]
fn the_custom_size() {
    let mut m = model(true, |_| {});
    m.apply(Action::Toggle(Panel::Graphics));
    let size = |m: &Model| match row(m, "res").control {
        Control::Choice(c) => c.size.unwrap(),
        _ => panic!(),
    };
    assert!(!size(&m).shown);
    // besides what the states part asks for (the picks are kept), the first box gets the focus
    assert!(m.apply(pick("res", "custom")).contains(&Effect::FocusSize));
    assert!(size(&m).shown);
    m.apply(Action::Size {
        side: Side::Width,
        text: "1280".into(),
    });
    m.apply(Action::SizeDone(Side::Width));
    m.apply(Action::Size {
        side: Side::Height,
        text: "10x24px99".into(),
    });
    assert_eq!(m.s.get("ch"), Some(&"102499".into()), "digits only, none cut off");
    m.apply(Action::Size {
        side: Side::Height,
        text: "1024".into(),
    });
    m.apply(Action::SizeDone(Side::Height));
    assert_eq!(m.pack.label(&m.s, "res"), "1280×1024");
    assert!(
        m.s.has("4:3 menu fixes") || !m.s.fresh,
        "5:4 is one of its shapes on a first install only"
    );
    // too small: refused, and the game's own size comes back
    m.apply(Action::Size {
        side: Side::Width,
        text: "320".into(),
    });
    m.apply(Action::SizeDone(Side::Width));
    assert_eq!(
        (m.s.get("cw"), size(&m).refused),
        (Some(&"1920".into()), Some("480 to 16384 only".to_string()))
    );
    // letters are refused with the note, an emptied box just gets its number back
    m.apply(Action::Size {
        side: Side::Height,
        text: "abc".into(),
    });
    m.apply(Action::SizeDone(Side::Height));
    assert_eq!(
        (m.s.get("ch"), m.ui.refused.as_deref()),
        (Some(&"1080".into()), Some("res"))
    );
    m.apply(Action::Size {
        side: Side::Height,
        text: "".into(),
    });
    assert_eq!(m.ui.refused, None);
    m.apply(Action::SizeDone(Side::Height));
    assert_eq!(
        (m.s.get("ch"), m.ui.refused.clone()),
        (Some(&"1080".into()), None)
    );
}

#[test]
fn the_custom_size_is_never_half() {
    // a game that runs at a size of the list comes with no numbers for the two boxes
    let mut m = model(true, |v| {
        v["choices"]["res"] = json!("1920x1080");
        v["choices"]["cw"] = json!("");
        v["choices"]["ch"] = json!("");
    });
    m.apply(Action::Toggle(Panel::Graphics));
    m.apply(pick("res", "custom"));
    assert_eq!(m.pack.label(&m.s, "res"), "1920×1080", "both boxes begin filled");
    m.apply(Action::Size {
        side: Side::Width,
        text: "99".into(),
    });
    m.apply(Action::SizeDone(Side::Width));
    assert_eq!(m.pack.label(&m.s, "res"), "1920×1080", "refused: still whole");
}

#[test]
fn the_mods_tab() {
    let mut m = model(true, |_| {});
    m.apply(Action::Toggle(Panel::Mods));
    let panel = rows(&m);
    let bar = panel.groups.clone().unwrap();
    assert_eq!(
        bar.tabs
            .iter()
            .map(|t| (t.label.as_str(), t.open))
            .collect::<Vec<_>>(),
        [
            ("More FPS", true),
            ("Must-have fixes", false),
            ("Quality of life", false)
        ]
    );
    assert!(!bar.telling);
    let hud = a_mod(&m, "HUD++");
    assert!(
        hud.shown
            && !hud.half
            && matches!(&hud.control, Control::Switch(s) if s.on && s.gain.as_deref() == Some("+7.9% FPS"))
    );
    assert!(!a_mod(&m, "No camera shake").shown);

    m.apply(Action::Mod("HUD++".into()));
    assert_eq!(notes(&a_mod(&m, "HUD++")), ["recommended on"]);
    m.apply(Action::Mod("HUD++".into()));
    assert!(m.s.has("HUD++"));

    // the foot does not repeat what "What they do" puts under the name
    let before = a_mod(&m, "Flat HP bars").hint.line();
    m.apply(Action::What);
    let told = a_mod(&m, "Flat HP bars");
    assert!(rows(&m).groups.unwrap().telling && told.what.is_some());
    assert!(!before.is_empty());

    m.apply(Action::Group(Group::Qol));
    assert!(a_mod(&m, "No camera shake").shown && a_mod(&m, "No camera shake").half);
    assert!(row(&m, "flash").shown && !a_mod(&m, "HUD++").shown);
    // a mod that is a row of choices: its first choice takes the mod out
    m.apply(pick("thick", "off"));
    assert!(!m.s.has("Thicker outlines") && m.s.is("thick", "1"));
    m.apply(pick("thick", "2"));
    assert!(m.s.has("Thicker outlines") && m.s.is("thick", "2"));
    assert_eq!(m.mine(dlpack_model::Topic::Mods), ["Outline width: 2x"]);
}

#[test]
fn what_a_newer_pack_brings_is_marked_new_until_it_was_seen() {
    let mut m = model(true, |s| {
        s["choices"]["mods"]
            .as_object_mut()
            .unwrap()
            .remove("Flat HP bars");
        s["choices"].as_object_mut().unwrap().remove("hide");
    });
    assert!(m.is_new("Flat HP bars") && m.is_new("hide") && !m.is_new("HUD++"));
    assert_eq!(m.in_game("hide"), None);
    let tabs = m.view().tabs;
    assert!(tabs[3].fresh && !tabs[0].fresh && !tabs[1].fresh);
    assert_eq!(tabs[3].tip, ["New: Hideout fix", "New: Flat HP bars"]);
    m.apply(Action::Toggle(Panel::Mods));
    assert_eq!(notes(&a_mod(&m, "Flat HP bars")), ["New"]);
    assert_eq!(a_mod(&m, "Flat HP bars").notes[0].kind, NoteKind::New);
    assert!(
        a_mod(&m, "Flat HP bars")
            .hint
            .line()
            .ends_with(" New in the pack.")
    );
    // the dot goes when the tab is left; the word stays
    m.apply(Action::Toggle(Panel::Map));
    assert!(m.view().tabs[3].fresh, "the Hideout fix was not on the screen");
    m.apply(Action::Toggle(Panel::Mods));
    m.apply(Action::Group(Group::Fix));
    m.apply(Action::Toggle(Panel::Map));
    assert!(!m.view().tabs[3].fresh);
    m.apply(Action::Toggle(Panel::Mods));
    m.apply(Action::Group(Group::Fps));
    assert_eq!(notes(&a_mod(&m, "Flat HP bars")), ["New"]);
}

#[test]
fn a_pack_that_is_switched_off_has_nothing_in_the_game() {
    // the engine writes "" while the game loads the pack
    let m = model(true, |s| s["choices"]["dropped"] = json!(""));
    assert!(m.was.is_some());
    let m = model(true, |s| s["choices"]["dropped"] = json!("gameinfo"));
    assert!(m.was.is_none() && m.in_game("light").is_none());
}

#[test]
fn a_draw_distance_of_the_players_own_is_called_that() {
    let mut m = model(true, |s| {
        s["choices"]["farz"] = json!("keep");
        s["yours"]["farz"] = json!("4500");
    });
    m.apply(Action::Toggle(Panel::Graphics));
    let farz = options(&row(&m, "farz"));
    assert_eq!(
        farz.last().unwrap(),
        &("Yours: 4500".to_string(), true, false, false)
    );
    assert_eq!(m.pack.label(&m.s, "farz"), "Yours: 4500");
}

#[test]
fn own_mods_and_the_own_frame_limit() {
    let mut m = model(true, |s| {
        s["skins"] = json!([{"name": "Wraith skin", "file": "pak21_dir.vpk", "note": "3 shared files with HUD++"},
            {"name": "HUD, 3 files", "file": "pak22_dir.vpk", "note": ""}]);
        s["choices"]["skins"] = json!({"HUD, 3 files": false, "Wraith skin": true});
        s["choices"]["own"] = json!({"fps": true});
        s["fpsLimit"] = json!("165");
    });
    let tab = &m.view().tabs[4];
    assert!(!tab.hidden && tab.mine);
    assert_eq!(tab.tip, ["HUD (3 files) off"]);
    m.apply(Action::Toggle(Panel::Yours));
    let panel = rows(&m);
    assert_eq!(panel.rows.len(), 2);
    // what a pack mod shares with it is said nowhere
    assert!(notes(&panel.rows[0]).is_empty());
    assert_eq!(panel.rows[0].hint.line(), "Stays as it is.");
    assert_eq!(panel.rows[1].hint.line(), "Moves to the backup.");
    m.apply(Action::Skin("HUD, 3 files".into()));
    assert_eq!(rows(&m).rows[1].hint.line(), "Stays as it is.");
    m.apply(Action::Toggle(Panel::Graphics));
    let own = rows(&m)
        .rows
        .into_iter()
        .find(|r| r.key == RowKey::Own("fps".into()))
        .unwrap();
    assert_eq!(own.name, "Keep your FPS limit of 165");
    m.apply(Action::Own("fps".into()));
    assert!(!m.s.own["fps"]);
}

#[test]
fn use_everything_recommended() {
    let mut m = model(true, |_| {});
    for action in [
        pick("light", "game"),
        pick("preset", "qual"),
        Action::Fov(2.9),
        Action::Mod("HUD++".into()),
        Action::Mod("Kill sounds".into()),
        pick("res", "1440x1080"),
    ] {
        m.apply(action);
    }
    assert_eq!(
        m.all_mine(),
        [
            "Lighting: Game default",
            "Field of view: 2.9",
            "Preset: Quality",
            "HUD++ off",
            "Kill sounds on"
        ]
    );
    let mut s: Picks = m.s.clone();
    m.pack.reset(&mut s);
    assert_eq!(m.pack.changes(&s), Vec::<String>::new());
    // a field of view outside the recommended range goes to the pack's own 2.4, not to the range's nearer end
    assert_eq!((m.pack.off(&s), s.fov()), (vec![], 2.4));
    // the Brighter lighting goes back in, though its row carries no mark
    assert!(s.is("light", "brighter"));
    // an optional mod goes out: it is no part of the recommended setup
    assert!(!s.has("Kill sounds"));
    // what the pack recommends nothing for stays: the resolution
    assert!(s.is("res", "1440x1080"));
}
