//! No row with an eye has its name cut: the rows of the real pack, measured with the kit's own fonts.

use std::collections::HashMap;

use dlpack_kit::{ARCHIVO_400, ARCHIVO_500, ARCHIVO_600, Switch, Type, gap_in, wrap_words};
use dlpack_model::view::{Control, RowKey, RowView};
use dlpack_model::{Action, GraphicsPart, Group, Model, Panel, Val};
use harfrust::{FontRef, ShaperData, UnicodeBuffer};
use serde_json::{Value, json};

use crate::choice::{beside_choices, choice, crowd};
use crate::fit::cut;
use crate::picture::{behind_width, drawn_eye, folder};
use crate::row::{name_room, shown_room};
use crate::switch::{NAME_FREE, beside_switch, laid};

/// How wide words are in the kit's own font files.
fn fonts() -> impl Fn(&str, Type) -> f32 {
    let read = |file: &str| {
        let path = format!("{}/../kit/fonts/{file}", env!("CARGO_MANIFEST_DIR"));
        std::fs::read(path).expect("the kit's font")
    };
    let files = HashMap::from([
        (ARCHIVO_400, read("archivo-400.ttf")),
        (ARCHIVO_500, read("archivo-500.ttf")),
        (ARCHIVO_600, read("archivo-600.ttf")),
    ]);
    move |words, ty| {
        let font = FontRef::new(&files[ty.family]).expect("a font");
        let data = ShaperData::new(&font);
        let mut buffer = UnicodeBuffer::new();
        buffer.push_str(words);
        buffer.guess_segment_properties();
        let shaped = data.shaper(&font).build().shape(buffer, &[]);
        let sum: i32 = shaped.glyph_positions().iter().map(|p| p.x_advance).sum();
        sum as f32 * ty.size / 1000.0
    }
}

/// The settings the pictures of `previews.json` are of, each with the choices it has one for.
fn published() -> std::collections::BTreeMap<String, Vec<String>> {
    let list: Value = serde_json::from_str(include_str!("../../../../previews.json")).expect("previews.json");
    let mut of = std::collections::BTreeMap::<String, Vec<String>>::new();
    for file in list["files"].as_array().expect("files") {
        let path = file["path"].as_str().expect("a path");
        let (row, choice) = path.split_once('/').expect("setting/choice.webp");
        let choice = choice.strip_suffix(".webp").expect("a WebP");
        // a second place of a row ("<row>--2") is shown under the row's own eye
        if row.contains("--") {
            continue;
        }
        of.entry(row.to_string()).or_default().push(choice.to_string());
    }
    of
}

/// The published pictures' rows, on a PC that has the pack or never had it, with each mod in the group
/// the pack itself puts it in.
fn model(installed: bool) -> Model {
    let setup = if installed {
        include_str!("../../../model/tests/setups/installed-1080.json")
    } else {
        include_str!("../../../model/tests/setups/first-4k.json")
    };
    let mut setup: Value = serde_json::from_str(setup).expect("a setup");
    // the app's own row, newer than the setups above: the engine says it by naming the choice
    setup["choices"]["heroicons"] = "game".into();
    let manifest: Value =
        serde_json::from_str(include_str!("../../../../pack/manifest.json")).expect("the pack's manifest");
    for m in setup["mods"].as_array_mut().expect("mods") {
        let of_pack = manifest["mods"].as_array().expect("mods");
        if let Some(there) = of_pack.iter().find(|p| p["name"] == m["name"])
            && let Some(group) = there["category"].as_str()
        {
            m["group"] = group.into();
        }
    }
    // the pack's rows of choices that have files of their own ("opt:<mod>") are newer than the setups above
    for p in manifest["mods"].as_array().expect("mods") {
        if !p["choiceVariants"].is_object() || !p["tab"].is_string() {
            continue;
        }
        let (name, choice) = (&p["name"], &p["choice"]);
        let row = json!({ "mod": name, "id": format!("opt:{}", name.as_str().expect("a name")),
            "name": choice["name"], "about": choice["about"], "tab": p["tab"], "group": p["category"], "more": "",
            "rec": choice["rec"], "recommended": false, "base": choice["base"], "off": choice["off"],
            "options": choice["options"] });
        match setup["choiceMods"].as_array_mut() {
            Some(there) => there.push(row),
            None => setup["choiceMods"] = json!([row]),
        }
        let mods = setup["mods"].as_array_mut().expect("mods");
        mods.push(
            json!({ "name": name, "group": p["category"], "tip": "", "fps": "", "tab": p["tab"],
            "about": "", "start": false, "recommended": false, "at": [] }),
        );
    }
    // and so are some of its plain mods
    let mods = setup["mods"].as_array_mut().expect("mods");
    for p in manifest["mods"].as_array().expect("mods") {
        if !p["category"].is_string() || p.get("choice").is_some() || p.get("tab").is_some() {
            continue;
        }
        if mods.iter().all(|m| m["name"] != p["name"]) {
            mods.push(
                json!({ "name": p["name"], "group": p["category"], "tip": "", "fps": "", "tab": "mods",
                "about": "", "start": false, "recommended": false, "at": [] }),
            );
        }
    }
    // a mod for some shapes of the screen has its row only there: here every mod has one
    for m in setup["mods"].as_array_mut().expect("mods") {
        m["at"] = json!([]);
    }
    let mut model = Model::new();
    model.apply(Action::Load {
        setup: serde_json::from_value(setup).expect("the engine's setup"),
        picks: None,
    });
    model.apply(Action::Pictures(
        serde_json::from_value(json!(published())).expect("rows and choices"),
    ));
    model
}

/// Every row with an eye that is shown, on all tabs and in every group of mods.
fn rows(model: &mut Model) -> Vec<RowView> {
    let mut rows = Vec::new();
    for panel in [Panel::Map, Panel::Graphics, Panel::Mods] {
        model.apply(Action::Toggle(panel));
        // Mods shows one kind at a time and Graphics one part; the other tabs are the same whatever they are
        if panel == Panel::Mods {
            let kinds: Vec<Group> = model.pack.kinds().collect();
            for group in kinds {
                model.apply(Action::Group(group));
                rows.extend(model.view().rows.expect("a panel with rows").rows);
            }
            continue;
        }
        for part in [GraphicsPart::Main, GraphicsPart::Detail, GraphicsPart::More] {
            model.apply(Action::Part(part));
            let all = model.view().rows.expect("a panel with rows").rows;
            rows.extend(all.into_iter().filter(|row| row.shown));
            if panel != Panel::Graphics {
                break;
            }
        }
    }
    rows.retain(|row| row.shown && drawn_eye(row).is_some());
    rows
}

#[test]
fn every_published_picture_has_a_row_with_an_eye() {
    for installed in [true, false] {
        let rows = rows(&mut model(installed));
        let with_eye: Vec<String> = rows.iter().filter_map(|row| folder(&row.key)).collect();
        for of in published().keys() {
            assert!(
                with_eye.contains(of),
                "no row draws an eye for the pictures of {of}: {with_eye:?}"
            );
        }
    }
}

/// How much room the name of a row has beyond what it needs. None: this kind of row never cuts it.
fn spare(row: &RowView, width: &dyn Fn(&str, Type) -> f32) -> Option<f32> {
    let room = match &row.control {
        Control::Choice(view) => {
            let choices: Vec<_> = view.options.iter().map(choice).collect();
            beside_choices(&choices, view.tune.is_some(), width)
        }
        Control::Switch(view) => beside_switch(row, view, width),
        _ => return None,
    };
    let room = name_room(row, 4.0 + behind_width(row.waits, 0.0), room, width);
    Some(room - width(&row.name, Type::NAME))
}

fn check(model: &mut Model, state: &str) -> usize {
    let width = fonts();
    let rows = rows(model);
    for row in &rows {
        // as the list lays it out: a half row whose name would be cut takes the whole line
        if let Some(spare) = spare(&laid(row, None, &width), &width) {
            assert!(spare >= 0.0, "{state}: {} lacks {} px", row.name, -spare);
        }
    }
    rows.len()
}

#[test]
fn a_row_with_an_eye_has_its_whole_name_whatever_is_picked() {
    for installed in [true, false] {
        let mut m = model(installed);
        assert_eq!(
            check(&mut m, "at the start"),
            published().len(),
            "rows with an eye"
        );
        for row in ["light", "snow", "preset", "textures", "shader", "farz"] {
            let options = &m.pack.by(row).expect("a row of the pack").opts;
            let values: Vec<Val> = options.iter().map(|o| o.id.clone()).collect();
            for value in values {
                let state = format!("{row} at {value}");
                let id = row.to_string();
                m.apply(Action::Pick { id, value });
                check(&mut m, &state);
            }
        }
    }
}

#[test]
fn a_row_that_waits_for_another_switch_has_its_whole_name() {
    for installed in [true, false] {
        let mut m = model(installed);
        m.apply(Action::Flip("low".into()));
        let rows = rows(&mut m);
        let snow = rows.iter().find(|row| row.key == RowKey::Setting("snow".into()));
        assert!(snow.is_some_and(|row| row.waits && !row.notes.is_empty()));
        check(&mut m, "without the Low detail map");
    }
}

/// In Russian "needs Low detail map" was longer than Snow's row has room for, and the name read "…". The language is
/// one for the whole program, so this test starts its own program once more and sets it there.
#[test]
fn a_row_has_its_whole_name_in_russian_too() {
    const AGAIN: &str = "DLPACK_TEST_IN_RUSSIAN";
    if std::env::var_os(AGAIN).is_none() {
        let run = std::process::Command::new(std::env::current_exe().expect("this program"))
            .args(["--exact", "whole_names::a_row_has_its_whole_name_in_russian_too"])
            .env(AGAIN, "1")
            .output()
            .expect("a second run");
        let said = String::from_utf8_lossy(&run.stdout);
        assert!(run.status.success() && said.contains("1 passed"), "{said}");
        return;
    }
    dlpack_words::set(dlpack_words::Lang::Ru);
    for installed in [true, false] {
        let mut m = model(installed);
        check(&mut m, "with the Low detail map");
        m.apply(Action::Flip("low".into()));
        check(&mut m, "without the Low detail map");
    }
}

/// The main tabs are 26 apart where there is room, and "Full list" ends where the rows end.
#[test]
fn the_line_of_tabs_has_room_for_network_beside_the_players_own_mods() {
    let mut setup: Value =
        serde_json::from_str(include_str!("../../../model/tests/setups/installed-1080.json"))
            .expect("a setup");
    setup["steps"] = json!([{ "id": "x", "name": "X", "tab": "network", "start": "a",
        "positions": [{ "id": "a", "label": "A", "tip": "." }] }]);
    setup["skins"] = json!([{ "name": "Ivy skin", "file": "pak80_dir.vpk", "note": "" }]);
    setup["choices"]["skins"] = json!({ "Ivy skin": true });
    let mut model = Model::new();
    model.apply(Action::Load {
        setup: serde_json::from_value(setup).expect("the engine's setup"),
        picks: None,
    });
    let width = fonts();
    let tabs: Vec<_> = model.view().tabs.into_iter().filter(|tab| !tab.hidden).collect();
    assert_eq!(tabs.len(), 7);
    let widths: Vec<f32> = tabs.iter().map(|tab| width(&tab.label, Type::NAME)).collect();
    let gap = gap_in(crate::ROW, &widths, 26.0);
    assert!(gap > 25.0, "{gap} px apart");
}

/// Whatever is picked in the pack's own rows on the Network tab, no name is cut and the panel stays as high as it is:
/// one line on the row, two on the choice.
#[test]
fn the_packs_network_rows_fit() {
    let manifest: Value =
        serde_json::from_str(include_str!("../../../../pack/manifest.json")).expect("the pack's manifest");
    let controls = manifest["quality"]["controls"].as_array().expect("controls");
    let mut rows: Vec<Value> = controls
        .iter()
        .filter(|c| c["tab"] == "network")
        .cloned()
        .collect();
    // a checkout whose pack has no Network rows yet has nothing to measure
    if rows.is_empty() {
        return;
    }
    assert_eq!(rows.len(), 2);
    for row in &mut rows {
        row["start"] = row["default"].clone();
    }
    let mut setup: Value =
        serde_json::from_str(include_str!("../../../model/tests/setups/installed-1080.json"))
            .expect("a setup");
    setup["steps"] = json!(rows);
    let width = fonts();
    let lines = |text: &str| wrap_words(text, crate::ROW, |s| width(s, Type::NOTE)).len();
    // the engine names none of them, so each says "New" beside its name
    let mut model = Model::new();
    model.apply(Action::Load {
        setup: serde_json::from_value(setup).expect("the engine's setup"),
        picks: None,
    });
    model.apply(Action::Toggle(Panel::Network));
    for row in &rows {
        for at in row["positions"].as_array().expect("positions") {
            let id = format!("see-{}", row["id"].as_str().expect("an id"));
            let value = Val::text(at["id"].as_str().expect("an id"));
            model.apply(Action::Pick { id, value });
            for row in model.view().rows.expect("the tab").rows {
                let Control::Choice(view) = &row.control else {
                    panic!("no choices")
                };
                let choices: Vec<_> = view.options.iter().map(choice).collect();
                let room = name_room(&row, 0.0, beside_choices(&choices, false, &width), &width);
                assert!(room >= width(&row.name, Type::NAME), "{} is cut", row.name);
                let what = row.what.expect("an explanation").text;
                assert_eq!(lines(&what), 3, "{what}");
            }
        }
    }
}

/// An own mod's name can be as long as anything: cut to one line, it stops 16 px short of the switch. The
/// sizes of the window scale the letters and the row alike, so this holds at each of them.
#[test]
fn a_very_long_name_of_an_own_mod_is_cut_before_its_switch() {
    let mut setup: Value =
        serde_json::from_str(include_str!("../../../model/tests/setups/installed-1080.json"))
            .expect("a setup");
    let title = "W".repeat(80);
    setup["skins"] = json!([{ "name": "sounds", "file": "pak80_dir.vpk", "note": "", "title": title,
        "about": "Sounds, pak80", "source": "inside" }]);
    setup["choices"]["skins"] = json!({ "sounds": true });
    let mut model = Model::new();
    model.apply(Action::Load {
        setup: serde_json::from_value(setup).expect("the engine's setup"),
        picks: None,
    });
    model.apply(Action::Toggle(Panel::Yours));
    let width = fonts();
    let rows = model.view().rows.expect("the tab").rows;
    let row = rows
        .iter()
        .find(|row| row.key == RowKey::Skin("sounds".into()))
        .expect("the mod's row");
    let Control::Switch(view) = &row.control else {
        panic!("no switch")
    };
    let room = beside_switch(row, view, &width) - NAME_FREE;
    let short = cut(&row.name, room, |words| width(words, Type::NAME)).expect("it is cut");
    assert!(
        short.ends_with('…') && width(&short, Type::NAME) <= room,
        "{short}"
    );
    assert!(room + NAME_FREE + Switch::WIDTH <= crate::ROW);
}

/// Every mod the pack has in the Mods tab, on or off, arrived or on its way. A half row has room for less than
/// some names are long: such a row takes a whole line. Lengths are the design's own, so this holds at every
/// scaling of the display.
#[test]
fn no_name_of_a_pack_mod_is_cut() {
    let manifest: Value =
        serde_json::from_str(include_str!("../../../../pack/manifest.json")).expect("the pack's manifest");
    let of_pack = manifest["mods"].as_array().expect("mods");
    let mut setup: Value =
        serde_json::from_str(include_str!("../../../model/tests/setups/installed-1080.json"))
            .expect("a setup");
    let mods = setup["mods"].as_array_mut().expect("mods");
    mods.retain(|m| of_pack.iter().any(|p| p["name"] == m["name"]));
    for p in of_pack {
        // where it is listed, as the engine says it
        let Some(group) = p["section"].as_str().or(p["category"].as_str()) else {
            continue; // a setting of another tab, shown under the setting's own words
        };
        match mods.iter_mut().find(|m| m["name"] == p["name"]) {
            Some(there) => {
                there["group"] = group.into();
                if let Some(tab) = p["tab"].as_str() {
                    there["tab"] = tab.into();
                }
            }
            None => mods.push(json!({ "name": p["name"], "group": group, "tip": "", "fps": "",
                "tab": "mods", "about": "", "start": true, "recommended": true, "at": [] })),
        }
    }
    let mut model = Model::new();
    model.apply(Action::Load {
        setup: serde_json::from_value(setup).expect("the engine's setup"),
        picks: None,
    });
    model.apply(Action::Toggle(Panel::Mods));

    let width = fonts();
    let mut seen = Vec::new();
    let kinds: Vec<Group> = model.pack.kinds().collect();
    for group in kinds {
        model.apply(Action::Group(group));
        for row in model.view().rows.expect("a panel with rows").rows {
            if !row.shown {
                continue;
            }
            // without the ring and with it, as wide as the kit draws it in a half row and in a whole one
            for (half_ring, whole_ring) in [(None, None), (Some(15.0), Some(17.0))] {
                let laid = laid(&row, half_ring, &width);
                let ring = if laid.half { half_ring } else { whole_ring };
                let room = match &laid.control {
                    Control::Choice(view) => {
                        let choices: Vec<_> = view.options.iter().map(choice).collect();
                        beside_choices(&choices, view.tune.is_some(), &width)
                    }
                    Control::Switch(view) => beside_switch(&laid, view, &width),
                    other => panic!("{} is {other:?}", row.name),
                };
                let behind = match drawn_eye(&laid) {
                    Some(_) => 4.0 + behind_width(laid.waits, ring.unwrap_or(0.0)),
                    None => ring.map_or(0.0, |wide| 4.0 + wide),
                };
                let spare = name_room(&laid, behind, room, &width) - width(&laid.name, Type::NAME);
                assert!(spare >= 0.0, "{} lacks {} px (ring {ring:?})", row.name, -spare);
            }
            seen.push(row.name.clone());
        }
    }
    // the two with choices of their own are named by their setting
    for p in of_pack
        .iter()
        .filter(|p| p["category"].is_string() && p.get("choice").is_none() && p.get("tab").is_none())
    {
        let name = p["name"].as_str().expect("a name");
        assert!(seen.iter().any(|row| row == name), "{name} has no row: {seen:?}");
    }
}

/// The row and the foot line go by one width. A name that only just does not fit on its row is one the foot
/// line has to say whole.
#[test]
fn an_own_mods_name_that_is_cut_on_its_row_is_cut_for_the_foot_line_too() {
    let mut setup: Value =
        serde_json::from_str(include_str!("../../../model/tests/setups/installed-1080.json"))
            .expect("a setup");
    setup["skins"] = json!([{ "name": "sounds", "file": "pak80_dir.vpk", "note": "", "title": "a",
        "about": "Sounds, pak80", "source": "typed" }]);
    setup["choices"]["skins"] = json!({ "sounds": true });
    let mut model = Model::new();
    model.apply(Action::Load {
        setup: serde_json::from_value(setup).expect("the engine's setup"),
        picks: None,
    });
    model.apply(Action::Toggle(Panel::Yours));
    let width = fonts();
    let rows = model.view().rows.expect("the tab").rows;
    let row = rows
        .iter()
        .find(|row| row.key == RowKey::Skin("sounds".into()))
        .expect("the mod's row");
    let Control::Switch(view) = &row.control else {
        panic!("no switch")
    };
    let free = beside_switch(row, view, &width);
    // one letter more at a time, then thin ones, up to the first that is too long for the row
    let mut name = String::new();
    for letter in ["m", "i"] {
        while width(&format!("{name}{letter}"), Type::NAME) <= free - NAME_FREE {
            name.push_str(letter);
        }
    }
    name.push('i');
    let room = shown_room(row, 0.0, free, &width);
    assert!(
        cut(&name, room, |words| width(words, Type::NAME)).is_some(),
        "{name} is cut on the row at {} px and whole for the foot at {room} px",
        free - NAME_FREE
    );
}

/// A row with a number of one's own whose name and choices do not fit: the picked choice loses its figure and the
/// foot line says it. With the names of the pack's own rows nothing is taken away.
#[test]
fn a_figure_leaves_a_row_too_narrow_for_it() {
    let mut setup: Value =
        serde_json::from_str(include_str!("../../../model/tests/setups/measured-1080.json"))
            .expect("a setup");
    setup["exact"] = json!([{"id": "farz", "line": "r_farz", "from": 6000, "to": 12000, "step": 100,
        "unit": "", "at": {"6000": 6000}, "last": "default"}]);
    let mut model = Model::new();
    model.apply(Action::Load {
        setup: serde_json::from_value(setup).expect("the engine's setup"),
        picks: None,
    });
    model.apply(Action::Toggle(Panel::Graphics));
    model.apply(Action::Part(GraphicsPart::Detail));
    model.apply(Action::Pick {
        id: "farz".into(),
        value: Val::text("=7500"),
    });
    let width = fonts();
    let rows = model.view().rows.expect("the tab").rows;
    let mut row = rows
        .into_iter()
        .find(|row| row.key == RowKey::Setting("farz".into()))
        .expect("the row");
    let behind = 4.0 + behind_width(false, 0.0);
    let taken = |row: &RowView| {
        let Control::Choice(view) = &row.control else {
            panic!("no choices")
        };
        let mut choices: Vec<_> = view.options.iter().map(choice).collect();
        let line = crowd(row, view, &mut choices, behind, &width);
        (line, choices.iter().filter(|c| c.small.is_some()).count())
    };
    assert_eq!(taken(&row), (None, 1));
    for name in [
        "Draw distance of everything far away",
        "Sichtweite für weit Entferntes",
    ] {
        row.name = name.into();
        let (line, figures) = taken(&row);
        assert_eq!(figures, 0, "{name}");
        assert!(line.is_some_and(|line| line.contains("FPS")), "{name}");
    }
}
