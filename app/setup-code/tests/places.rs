//! A number of the player's own in a code: the nearest named choice in the row, and its place in two more rows.
use dlpack_setup_code::{Mod, Pack, Row, Setup, apply, digit_rows, name_of, read, value_of, write};

const FOV: (f64, f64) = (1.6, 3.0);

/// The draw distance alone: a named choice, and a place where the app knows a track of 61.
#[derive(Debug, Clone, PartialEq)]
struct Far {
    choice: String,
    place: Option<usize>,
    track: bool,
}

impl Setup for Far {
    fn value(&self, _: &str) -> String {
        self.choice.clone()
    }
    fn put(&mut self, _: &str, value: &str) {
        self.choice = value.into();
        self.place = None;
    }
    fn usable(&self, _: &str) -> bool {
        true
    }
    fn is_on(&self, _: &str) -> bool {
        false
    }
    fn switch(&mut self, _: &str, _: bool) {}
    fn fov(&self) -> f64 {
        2.4
    }
    fn set_fov(&mut self, _: f64) {}
    fn place(&self, _: &str) -> Option<usize> {
        self.place
    }
    fn put_place(&mut self, _: &str, place: usize) -> bool {
        let fits = self.track && place < 61;
        if fits {
            self.place = Some(place);
        }
        fits
    }
}

fn far(choice: &str, place: Option<usize>, track: bool) -> Far {
    Far {
        choice: choice.into(),
        place,
        track,
    }
}

fn pack() -> Pack {
    let row = |id: &str, name: &str| Row {
        id: id.into(),
        name: name.into(),
        choices: vec!["6000".into(), "default".into()],
        only: false,
    };
    Pack {
        version: "6.11.0".into(),
        rows: vec![row("farz", "Draw distance")],
        // a code of one row alone is shorter than any that is read
        mods: ["HUD++", "Kill sounds", "No UI blur", "Flat HP bars"]
            .map(|name| Mod {
                name: name.into(),
                is_row: false,
                by_shape: false,
            })
            .into(),
    }
}

#[test]
fn a_place_goes_over_and_comes_back() {
    for place in 0..61 {
        let code = read(&write(&pack(), &far("6000", Some(place), true), FOV)).unwrap();
        assert_eq!(code.rows.len(), 3);
        let used = apply(&pack(), &far("default", None, true), &code, FOV);
        assert_eq!(used.next, far("6000", Some(place), true));
        assert_eq!((used.unknown, used.kept.len()), (0, 0));
    }
}

#[test]
fn a_code_without_a_number_of_ones_own_is_as_it_was() {
    let plain = write(&pack(), &far("6000", None, true), FOV);
    assert_eq!(plain, write(&pack(), &far("6000", None, false), FOV));
    let used = apply(
        &pack(),
        &far("default", Some(3), true),
        &read(&plain).unwrap(),
        FOV,
    );
    assert_eq!(used.next, far("6000", None, true));
    assert_eq!(used.unknown, 0);
}

/// An app from before, or a pack without the track: the named choice, and two things it does not have.
#[test]
fn without_a_track_the_named_choice_is_taken() {
    let code = read(&write(&pack(), &far("6000", Some(15), true), FOV)).unwrap();
    let used = apply(&pack(), &far("default", None, false), &code, FOV);
    assert_eq!(used.next, far("6000", None, false));
    assert_eq!(used.unknown, 2);
    assert!(used.kept.is_empty(), "{:?}", used.kept);
}

#[test]
fn only_a_pair_that_is_whole_and_inside_the_track_counts() {
    let code = read(&write(&pack(), &far("6000", Some(15), true), FOV)).unwrap();
    let here = far("default", None, true);
    for gone in digit_rows("farz") {
        let mut half = code.clone();
        half.rows.retain(|r| r.0 != name_of(&gone));
        assert_eq!(apply(&pack(), &here, &half, FOV).next, far("6000", None, true));
    }
    let outside = read(&write(&pack(), &far("6000", Some(61), true), FOV)).unwrap();
    let used = apply(&pack(), &here, &outside, FOV);
    assert_eq!((used.next, used.unknown), (far("6000", None, true), 2));
}

/// No hash of a digit row is another row's, today's or those the paper has for later, and every digit reads as
/// itself and not as "off", which an older app would not count.
#[test]
fn the_hashes_of_the_digit_rows_do_not_clash() {
    let rows = [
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
        "voice",
        "bind",
        "see-far",
        "see-heroes",
        "see-effects",
        "see-glow",
        "see-enemies",
        "see-inputs",
    ];
    let mut names: Vec<String> = rows.map(String::from).into();
    names.extend(rows.iter().flat_map(|r| digit_rows(r)));
    let mut hashes: Vec<u16> = names.iter().map(|n| name_of(n)).collect();
    hashes.sort_unstable();
    hashes.dedup();
    assert_eq!(hashes.len(), names.len());
    let mut digits: Vec<u8> = (0..10).map(|d| value_of(&d.to_string())).collect();
    assert!(!digits.contains(&value_of("off")));
    digits.sort_unstable();
    digits.dedup();
    assert_eq!(digits.len(), 10);
}
