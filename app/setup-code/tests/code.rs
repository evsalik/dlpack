//! What a share code must do, case by case. Every text and number here came out of the page's setup-code.js.
//! The thousands of recorded calls are in replay.rs.
use dlpack_setup_code::{Mod, Pack, Problem, Row, Setup, apply, name_of, read, value_of, write};
use std::collections::BTreeMap;

const FOV: (f64, f64) = (1.6, 3.0);

/// The line under a name in codes.txt. In quotes, or behind "name: ", the check for secrets takes them for some.
fn code(name: &str) -> &'static str {
    let mut lines = include_str!("codes.txt").lines();
    lines
        .find(|&l| l == name)
        .and_then(|_| lines.next())
        .expect(name)
        .trim_start()
}

#[derive(Debug, Clone, PartialEq)]
struct Picks {
    rows: BTreeMap<String, String>,
    mods: BTreeMap<String, bool>,
    fov: f64,
}

impl Setup for Picks {
    fn value(&self, row: &str) -> String {
        self.rows[row].clone()
    }
    fn put(&mut self, row: &str, value: &str) {
        self.rows.insert(row.into(), value.into());
    }
    fn usable(&self, row: &str) -> bool {
        row != "solv" || self.rows["light"] == "sol"
    }
    fn is_on(&self, name: &str) -> bool {
        self.mods.get(name) == Some(&true)
    }
    fn switch(&mut self, name: &str, on: bool) {
        self.mods.insert(name.into(), on);
    }
    fn fov(&self) -> f64 {
        self.fov
    }
    fn set_fov(&mut self, fov: f64) {
        self.fov = fov;
    }
}

fn row(id: &str, name: &str, choices: &[&str]) -> Row {
    let choices = choices.iter().map(|c| c.to_string()).collect();
    Row {
        id: id.into(),
        name: name.into(),
        choices,
        only: id == "solv",
    }
}

fn pack() -> Pack {
    let rows = vec![
        row("light", "Lighting", &["game", "brighter", "sol"]),
        row("solv", "Sol version", &["1.2", "1.1"]),
        row("res", "Resolution", &["keep", "1920x1080"]),
        row("fov", "Field of view", &[]),
        row("preset", "Preset", &["comp"]),
        row("voice", "Hero voices", &["25", "50", "100"]),
    ];
    let names = ["HUD++", "No UI blur", "Thicker outlines", "4:3 menu fixes"];
    let mods = names.map(|name| Mod {
        name: name.into(),
        is_row: name == "Thicker outlines",
        by_shape: name == "4:3 menu fixes",
    });
    Pack {
        version: "6.6.1".into(),
        rows,
        mods: mods.into(),
    }
}

fn picks(light: &str, voice: &str, hud: bool, blur: bool, fov: f64) -> Picks {
    let rows = [
        ("light", light),
        ("solv", "1.1"),
        ("res", "keep"),
        ("preset", "comp"),
        ("voice", voice),
    ];
    let mods = [
        ("HUD++", hud),
        ("No UI blur", blur),
        ("Thicker outlines", true),
        ("4:3 menu fixes", true),
    ];
    Picks {
        rows: rows.map(|(k, v)| (k.into(), v.into())).into(),
        mods: mods.map(|(k, v)| (k.into(), v)).into(),
        fov,
    }
}

#[test]
fn names_and_values_have_the_hashes_of_the_page() {
    for (text, name, value) in [
        ("", 43838, 171),
        ("HUD++", 54248, 211),
        ("light", 47925, 187),
        ("4:3 menu fixes", 61988, 242),
        // counted in the 16-bit units JavaScript counts in, so the emoji is two
        ("Звук 🎮", 56315, 219),
    ] {
        assert_eq!((name_of(text), value_of(text)), (name, value), "{text}");
    }
}

#[test]
fn a_setup_gives_the_text_of_the_page() {
    assert_eq!(
        write(&pack(), &picks("sol", "50", true, false, 2.4), FOV),
        code("small")
    );
    // the Sol version counts for nothing without Sol, and a field of view outside the range is not in it
    let text = write(&pack(), &picks("game", "50", true, false, 9.0), FOV);
    assert_eq!(text, code("small without Sol or a field of view"));
}

#[test]
fn a_code_is_read_with_everything_in_it() {
    let c = read(code("small")).unwrap();
    assert_eq!((c.pack, c.fov), ([6, 6, 1], 2.4));
    assert_eq!(c.mods, [(54248, true), (17037, false)]);
    assert_eq!(c.rows, [(47925, 101), (43238, 11), (49473, 63)]);
}

/// Codes like it are in chats: it must be read for ever.
#[test]
fn the_code_of_the_first_version_is_read() {
    let c = read(code("first")).unwrap();
    assert_eq!(
        (c.pack, c.fov, c.mods.len(), c.rows.len()),
        ([6, 6, 0], 2.15, 15, 17)
    );
}

#[test]
fn a_code_is_found_the_way_friends_paste_it() {
    let t = code("first");
    let broken = |every: usize, with: &str| {
        t.as_bytes()
            .chunks(every)
            .map(|c| str::from_utf8(c).unwrap())
            .collect::<Vec<_>>()
            .join(with)
    };
    for text in [
        format!("here is mine: {t} have fun with it"),
        format!("\"{t}\""),
        format!("\n\n {t}\r\n"),
        broken(30, "\r\n"),
        format!("> {}\n> what do you think", broken(25, "\n> ")),
        broken(8, " "),
        broken(9, "\u{200b}"),
        format!("DLP1abcdefgh {t}"),
        format!("DLP2{} {t}", &t[4..]),
        format!("{} {t}", "x".repeat(9000)),
        format!("{t} {}", code("small")),
    ] {
        assert_eq!(read(&text), read(t), "{text}");
        assert!(read(&text).is_ok(), "{text}");
    }
}

#[test]
fn what_is_no_whole_code_has_its_own_problem() {
    let t = code("first");
    for text in [
        "",
        "hello",
        "DLP",
        "DLP1",
        "DLPACK 1.3",
        "DLP 1 abcdefgh",
        "DLP0abcdefgh",
    ] {
        assert_eq!(read(text), Err(Problem::Missing), "{text}");
    }
    assert_eq!(
        read(&("x".repeat(30000) + t)),
        Err(Problem::Missing),
        "too far down"
    );
    for text in [&t[..60], &t.replacen("Bz", "zB", 1), "DLP1abcdefgh"] {
        assert_eq!(read(text), Err(Problem::Broken), "{text}");
    }
    for text in [
        "DLP2abcdefghij",
        "DLP1abcdefgh DLP3abcdefgh",
        "DLP3abcdefgh DLP1abcdefgh",
    ] {
        assert_eq!(read(text), Err(Problem::Newer), "{text}");
    }
}

#[test]
fn a_code_changes_only_what_it_carries() {
    let mine = picks("game", "25", false, true, 1.9);
    let used = apply(&pack(), &mine, &read(code("small")).unwrap(), FOV);
    assert_eq!(used.next, picks("sol", "50", true, false, 2.4));
    assert_eq!(
        (used.unknown, used.newer, used.no_sol, used.version.as_str()),
        (0, false, false, "6.6.1")
    );
    assert!(used.kept.is_empty(), "{:?}", used.kept);
}

#[test]
fn what_this_pack_lacks_is_counted_and_what_the_code_lacks_is_named() {
    let mut other = pack();
    other.version = "6.5.9".into();
    other.mods[0].name = "Bigger pings".into();
    other.rows[5].choices.retain(|c| c != "50");
    let mine = picks("game", "25", false, true, 1.9);
    let used = apply(&other, &mine, &read(code("small")).unwrap(), FOV);
    assert_eq!((used.unknown, used.newer), (2, true));
    assert_eq!(used.kept, ["Hero voices", "Bigger pings"]);
    assert_eq!(used.next, picks("sol", "25", false, false, 2.4));
}

#[test]
fn a_code_with_project_sol_where_there_is_none() {
    let mut none = pack();
    none.rows[0].choices.pop();
    let mut mine = picks("game", "25", false, true, 1.9);
    mine.put("solv", "1.2");
    let used = apply(&none, &mine, &read(code("small")).unwrap(), FOV);
    assert!(used.no_sol);
    assert_eq!(
        (used.unknown, used.next.value("light"), used.next.value("solv")),
        (0, "game".into(), "1.2".into())
    );
    assert_eq!(used.kept, ["Lighting"]);
}

/// They would be taken for each other, so neither is shared.
#[test]
fn two_names_with_one_hash_are_both_left_alone() {
    let (a, b) = ("Mod 270", "Mod 316");
    assert_eq!(name_of(a), name_of(b));
    let mut two = pack();
    two.mods.extend([a, b].map(|name| Mod {
        name: name.into(),
        is_row: false,
        by_shape: false,
    }));
    let mut mine = picks("sol", "50", true, false, 2.4);
    mine.switch(a, true);
    assert_eq!(write(&two, &mine, FOV), code("small"));
    let used = apply(&two, &mine, &read(code("small")).unwrap(), FOV);
    assert_eq!((used.next, used.kept), (mine, vec![a.to_string(), b.to_string()]));
}

/// Where the page stops looking. A text just inside must be read here too, and one just outside must not.
#[test]
fn the_limits_are_those_of_the_page() {
    let t = code("first");
    let pieces = |n: usize| {
        let (long, single) = t.split_at(t.len() + 1 - n);
        single
            .chars()
            .fold(long.to_string(), |all, c| format!("{all} {c}"))
    };
    let padded = |n: usize, code: &str| format!("DLP1{}{}", "1".repeat(n + 4 - code.len()), &code[4..]);
    let empty = write(
        &Pack {
            version: "6.6.1".into(),
            rows: vec![],
            mods: vec![],
        },
        &picks("", "", true, true, 2.0),
        FOV,
    );
    for (inside, outside, what) in [
        (pieces(60), pieces(61), "pieces"),
        (padded(700, t), padded(701, t), "letters"),
        (padded(21, &empty), padded(20, &empty), "letters at least"),
        (
            "DLP1abcd ".repeat(59) + t,
            "DLP1abcd ".repeat(60) + t,
            "beginnings",
        ),
        (
            " ".repeat(20000 - t.len()) + t,
            " ".repeat(20001 - t.len()) + t,
            "how far down",
        ),
    ] {
        assert!(read(&inside).is_ok(), "{what}, just inside");
        assert_eq!(read(&outside), Err(Problem::Broken), "{what}, just outside");
    }
    let mut many = pack();
    many.mods = (0..130)
        .map(|i| Mod {
            name: format!("Mod {i}"),
            is_row: false,
            by_shape: false,
        })
        .collect();
    assert_eq!(
        read(&write(&many, &picks("sol", "50", true, true, 2.4), FOV))
            .unwrap()
            .mods
            .len(),
        127
    );
}
