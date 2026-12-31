//! The rows of the part "Show less": settings with several values, on a pack with made-up figures.
use super::*;

fn pos(id: &str, fps: &str, gi: Value) -> Value {
    let mut p = json!({ "id": id, "label": id, "tip": format!("{id}."), "video": {}, "gameinfo": gi });
    if !fps.is_empty() {
        p["fps"] = json!(fps);
        p["fpsKind"] = json!("measured");
        p["margin"] = json!(0.5);
    }
    p
}

/// A row of values in "Detail": most FPS first, the game's own last.
fn row(id: &str, default: &str, lines: &[&str], positions: Vec<Value>) -> Value {
    json!({ "id": id, "name": id, "part": "detail", "default": default, "needsCard": true,
            "tip": "A row.", "match": lines, "positions": positions })
}

fn far_lines(cull: &str, props: &str, see: &str) -> Value {
    json!({ "r_size_cull_threshold": cull, "r_propsmaxdist": props, "citadel_camera_see_distance_max": see })
}

/// Made-up figures, on the stretches of the design.
fn add_rows(m: &mut Value) {
    let far = row(
        "far",
        "off",
        &[
            "r_size_cull_threshold",
            "r_propsmaxdist",
            "citadel_camera_see_distance_max",
        ],
        vec![
            pos("half", "+6", far_lines("3.2", "600", "7000")),
            pos("off", "", far_lines("1.6", "600", "7000")),
            pos("on", "-6", far_lines("0.8", "1200", "20000")),
        ],
    );
    let step = |v: Value| json!({ "r_particle_min_timestep": v });
    let mut smooth = row(
        "smooth",
        "full",
        &["r_particle_min_timestep"],
        vec![
            pos("30", "+4", step(json!("0.03333"))),
            pos("60", "+3", step(json!("0.01667"))),
            pos("full", "", step(Value::Null)),
        ],
    );
    smooth["adds"] = json!(["r_particle_min_timestep"]);
    let away = |v: &str| json!({ "r_particle_max_draw_distance": v });
    let fxfar = row(
        "fxfar",
        "all",
        &["r_particle_max_draw_distance"],
        vec![pos("2500", "+2", away("2500")), pos("all", "", away("300000"))],
    );
    let controls = m["quality"]["controls"].as_array_mut().unwrap();
    let at = controls.iter().position(|c| c["id"] == "far").unwrap();
    controls[at] = far;
    controls.insert(at + 1, smooth);
    controls.insert(at + 2, fxfar);
    m["estimate"] = json!({ "base": 12, "farz": 3, "ext": 1 });
    m["rows"]["farz"] = json!({ "named": [
        { "id": "3500", "tip": "Sky shows.", "fps": "+5.8", "fpsKind": "measured", "margin": 0.8 },
    ] });
    m["overlap"] = json!(0.5);
    m["exact"] = json!([
        { "id": "farz", "line": "r_farz", "from": 3500, "to": 12000, "step": 100, "codeFrom": 6000,
          "at": { "3500": 3500, "6000": 6000 }, "last": "default" },
        { "id": "far", "line": "r_size_cull_threshold", "inverse": 1.6, "from": 0.5, "to": 2, "step": 0.1,
          "unit": "x", "at": { "half": 0.5, "off": 1, "on": 2 }, "gains": { "0.67": 5.1 } },
        { "id": "smooth", "line": "r_particle_min_timestep", "inverse": 1, "from": 30, "to": 120, "step": 10,
          "at": { "30": 30, "60": 60 }, "last": "full" },
        { "id": "fxfar", "line": "r_particle_max_draw_distance", "from": 2500, "to": 10000, "step": 100,
          "at": { "2500": 2500 }, "last": "all" },
    ]);
}

/// The test pack as released apps know it, with the far row of packs before "Show less".
fn plain_pack(tag: &str) -> Set {
    Set::new(tag, 1)
}

fn less_pack(tag: &str) -> Set {
    let set = Set::new(tag, 2);
    set.manifest(add_rows);
    set
}

fn gameinfo_bytes(pc: &Pc) -> Vec<u8> {
    std::fs::read(pc.citadel().join("gameinfo.gi")).unwrap()
}

fn value(pc: &Pc, name: &str) -> Option<String> {
    let text = String::from_utf8(gameinfo_bytes(pc)).unwrap();
    gameinfo::values(Some(&text), &[name.to_string()])
        .get(name)
        .cloned()
}

fn pick(s: &Setup, id: &str) -> String {
    match id {
        "farz" => choices(s).farz,
        _ => choices(s).see.get(id).cloned().unwrap_or_default(),
    }
}

fn set(c: &mut Choices, id: &str, to: &str) {
    match id {
        "farz" => c.farz = to.into(),
        _ => {
            c.see.insert(id.into(), to.into());
        }
    }
}

const ROWS: [(&str, &str, &[&str]); 4] = [
    ("far", "off", &["on", "half"]),
    ("smooth", "full", &["30", "60"]),
    ("fxfar", "all", &["2500"]),
    ("farz", "6000", &["default", "3500"]),
];

#[test]
fn everything_recommended_writes_the_same_file_as_a_pack_without_the_rows() {
    need_pack!();
    let _t = turn();
    let files: Vec<Vec<u8>> = [plain_pack("less-same-a"), less_pack("less-same-b")]
        .iter()
        .map(|pack| {
            let pc = Pc::new("less-same");
            let mut session = pc.session_with(pack.pack());
            let c = choices(&session.setup("test"));
            installed(&mut session, &c);
            gameinfo_bytes(&pc)
        })
        .collect();
    assert!(files[0] == files[1]);
}

#[test]
fn every_value_installs_reads_back_and_goes_back() {
    need_pack!();
    let _t = turn();
    let pc = Pc::new("less-every");
    let pack = less_pack("less-every");
    let mut session = pc.session_with(pack.pack());
    let first = session.setup("test");
    for (id, rec, _) in ROWS {
        assert_eq!(pick(&first, id), rec, "{id}");
    }
    let c = choices(&first);
    let now = installed(&mut session, &c);
    let pristine = gameinfo_bytes(&pc);
    let c = choices(&now);
    for (id, rec, values) in ROWS {
        for to in values {
            let mut picked = c.clone();
            set(&mut picked, id, to);
            let after = installed(&mut session, &picked);
            assert_eq!(pick(&after, id), *to, "{id}");
            // read from a fresh start of the app too, and installing again changes nothing
            let again = pc.session_with(pack.pack()).setup("test");
            assert_eq!(pick(&again, id), *to, "{id} after a restart");
            let written = gameinfo_bytes(&pc);
            installed(&mut session, &choices(&after));
            assert!(written == gameinfo_bytes(&pc), "{id} {to} twice");
            let back = installed(&mut session, &c);
            assert_eq!(pick(&back, id), rec, "{id}");
            assert!(pristine == gameinfo_bytes(&pc), "{id} {to} and back");
        }
    }
}

#[test]
fn the_lines_each_value_writes() {
    need_pack!();
    let _t = turn();
    let pc = Pc::new("less-lines");
    let pack = less_pack("less-lines");
    let mut session = pc.session_with(pack.pack());
    let c = choices(&session.setup("test"));
    installed(&mut session, &c);
    assert_eq!(value(&pc, "r_particle_min_timestep"), None);
    let mut picked = c.clone();
    set(&mut picked, "smooth", "60");
    set(&mut picked, "farz", "3500");
    installed(&mut session, &picked);
    assert_eq!(value(&pc, "r_particle_min_timestep").as_deref(), Some("0.01667"));
    assert_eq!(value(&pc, "r_farz").as_deref(), Some("3500"));
    // every other choice leaves the map's extents alone
    assert_eq!(value(&pc, "r_mapextents").as_deref(), Some("3500"));
    set(&mut picked, "farz", "default");
    installed(&mut session, &picked);
    assert_eq!((value(&pc, "r_farz"), value(&pc, "r_mapextents")), (None, None));
}

/// Every place of every slider: in the file, and read from it again.
#[test]
fn every_place_of_every_slider_reads_back() {
    need_pack!();
    let _t = turn();
    let pack = less_pack("less-places");
    let manifest = manifest_of(&pack.pack());
    for (id, count) in [("farz", 86), ("far", 16), ("smooth", 10), ("fxfar", 76)] {
        let s = dlpack_core::exact::of(&manifest, id).unwrap();
        let places = ((s.to - s.from) / s.step).round() as usize + 1;
        assert_eq!(places, count, "{id}");
        for i in 0..places {
            let n = s.from + i as f64 * s.step;
            let line = [(s.line.clone(), s.in_file(n))];
            let got = s.in_game(&line.into_iter().collect()).unwrap_or(f64::NAN);
            assert!((got - n).abs() < 1e-6, "{id} {n}: {got}");
        }
    }
    let smooth = dlpack_core::exact::of(&manifest, "smooth").unwrap();
    assert_eq!(smooth.of_file(0.02), Some(50.0));
    assert_eq!(smooth.of_file(0.021), None);
    let far = dlpack_core::exact::of(&manifest, "far").unwrap();
    assert_eq!(far.of_file(2.4), None);
}

#[test]
fn a_number_of_ones_own_installs_reads_back_and_goes_back() {
    need_pack!();
    let _t = turn();
    let pc = Pc::new("less-range");
    let pack = less_pack("less-range");
    let mut session = pc.session_with(pack.pack());
    let c = choices(&session.setup("test"));
    let now = installed(&mut session, &c);
    let pristine = gameinfo_bytes(&pc);
    let c = choices(&now);
    for (id, to, lines) in [
        // the lines that go with it are never the game's own, however near
        (
            "far",
            "=1.8",
            [("r_size_cull_threshold", "0.88889"), ("r_propsmaxdist", "600")],
        ),
        (
            "far",
            "=0.7",
            [("r_size_cull_threshold", "2.28571"), ("r_propsmaxdist", "600")],
        ),
        (
            "smooth",
            "=90",
            [("r_particle_min_timestep", "0.01111"), ("r_farz", "6000")],
        ),
        (
            "fxfar",
            "=4200",
            [("r_particle_max_draw_distance", "4200"), ("r_farz", "6000")],
        ),
        ("farz", "=4500", [("r_farz", "4500"), ("r_mapextents", "3500")]),
        ("farz", "=7500", [("r_farz", "7500"), ("r_mapextents", "3500")]),
    ] {
        let mut picked = c.clone();
        set(&mut picked, id, to);
        let after = installed(&mut session, &picked);
        for (line, written) in lines {
            assert_eq!(value(&pc, line).as_deref(), Some(written), "{id} {to} {line}");
        }
        assert_eq!(pick(&after, id), to, "{id}");
        let again = pc.session_with(pack.pack()).setup("test");
        assert_eq!(pick(&again, id), to, "{id} {to} after a restart");
        let bytes = gameinfo_bytes(&pc);
        installed(&mut session, &choices(&after));
        assert!(bytes == gameinfo_bytes(&pc), "{id} {to} twice");
        installed(&mut session, &c);
        assert!(pristine == gameinfo_bytes(&pc), "{id} {to} and back");
    }
}

#[test]
fn an_update_keeps_what_far_on_meant() {
    need_pack!();
    let _t = turn();
    for far in ["on", "off"] {
        let pc = Pc::new("less-update");
        let old = plain_pack("less-update-a");
        let mut session = pc.session_with(old.pack());
        let mut c = choices(&session.setup("test"));
        set(&mut c, "far", far);
        installed(&mut session, &c);
        let before = gameinfo_bytes(&pc);

        let new = less_pack("less-update-b");
        let mut session = pc.session_with(new.pack());
        let now = session.setup("test");
        assert_eq!(pick(&now, "far"), far);
        installed(&mut session, &choices(&now));
        assert!(
            before == gameinfo_bytes(&pc),
            "far {far}: a line of the file changed"
        );
    }
}

#[test]
fn values_of_the_players_own_stay_theirs() {
    need_pack!();
    let _t = turn();
    let pc = Pc::new("less-own");
    let pack = less_pack("less-own");
    let mut session = pc.session_with(pack.pack());
    let c = choices(&session.setup("test"));
    installed(&mut session, &c);
    let path = pc.citadel().join("gameinfo.gi");
    let text = std::fs::read_to_string(&path).unwrap();
    let text = text
        .replace("r_size_cull_threshold \"1.6\"", "r_size_cull_threshold \"2.4\"")
        .replace("r_farz \"6000\"", "r_farz \"4550\"")
        .replace(
            "r_particle_max_draw_distance \"300000\"",
            "r_particle_max_draw_distance \"2550\"",
        );
    put(&path, text);
    let s = pc.session_with(pack.pack()).setup("test");
    assert_eq!(
        (pick(&s, "far"), pick(&s, "fxfar")),
        ("yours".into(), "yours".into())
    );
    assert_eq!(s.yours.get("far").map(String::as_str), Some("2.4"));
    assert_eq!(pick(&s, "farz"), "keep");
    let mut session = pc.session_with(pack.pack());
    let s = session.setup("test");
    installed(&mut session, &choices(&s));
    for (name, v) in [
        ("r_size_cull_threshold", "2.4"),
        ("r_farz", "4550"),
        ("r_particle_max_draw_distance", "2550"),
    ] {
        assert_eq!(value(&pc, name).as_deref(), Some(v), "{name}");
    }
}

#[test]
fn a_game_update_brings_the_picks_back() {
    need_pack!();
    let _t = turn();
    let pc = Pc::new("less-game");
    let pack = less_pack("less-game");
    let mut session = pc.session_with(pack.pack());
    let mut c = choices(&session.setup("test"));
    for (id, _, values) in ROWS {
        set(&mut c, id, values[values.len() - 1]);
    }
    installed(&mut session, &c);
    let picked = gameinfo_bytes(&pc);
    put(&pc.citadel().join("gameinfo.gi"), STOCK_GI);
    let mut session = pc.session_with(pack.pack());
    let s = session.setup("test");
    for (id, _, values) in ROWS {
        assert_eq!(pick(&s, id), values[values.len() - 1], "{id}");
    }
    installed(&mut session, &choices(&s));
    assert!(picked == gameinfo_bytes(&pc));
}

/// What the finished screen and the heading count, against the game with everything recommended, percent.
#[test]
fn the_figures_of_the_rows_and_their_overlap() {
    need_pack!();
    let _t = turn();
    let pc = Pc::new("less-figure");
    let pack = less_pack("less-figure");
    let mut session = pc.session_with(pack.pack());
    let c = choices(&session.setup("test"));
    let base = installed(&mut session, &c).fps_now.unwrap();
    let c = choices(&session.setup("test"));
    let gain = |session: &mut Session, picks: &[(&str, &str)]| {
        let mut picked = c.clone();
        for (id, to) in picks {
            set(&mut picked, id, to);
        }
        let now = installed(session, &picked).fps_now.unwrap();
        ((1.0 + now) / (1.0 + base) - 1.0) * 100.0
    };
    // 6000 is 4% over the game's own distance, so the game's own stands 3.846% under 6000
    let own = 100.0 * (100.0 / 104.0 - 1.0);
    let line = |a: f64, b: f64, t: f64| a + (b - a) * t;
    let cases: [(&[(&str, &str)], f64); 9] = [
        (&[("far", "half")], 6.0),
        (&[("far", "on")], -6.0),
        // between the measured 0.67 and 1.0
        (&[("far", "=0.8")], line(5.1, 0.0, (0.8 - 0.67) / 0.33)),
        (&[("smooth", "=90")], line(3.0, 0.0, 0.5)),
        (&[("farz", "3500")], 5.8),
        (&[("farz", "default")], own),
        (&[("farz", "=9000")], line(0.0, own, 0.5)),
        // the largest gain in full, each further one by half
        (
            &[("far", "half"), ("smooth", "30")],
            100.0 * (1.06 * 1.04f64.sqrt() - 1.0),
        ),
        (&[("far", "on"), ("smooth", "30")], 100.0 * (0.94 * 1.04 - 1.0)),
    ];
    for (picks, percent) in cases {
        let got = gain(&mut session, picks);
        assert!((got - percent).abs() < 0.01, "{picks:?}: {got}, not {percent}");
    }
}
