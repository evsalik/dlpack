//! Orange is kept for the word behind a value that is highly not recommended. In a second place it would be one
//! more decoration, and stop to warn.

use std::path::Path;

/// The window's own code, file by file, without its comments. `vendor` is GPUI's.
fn code() -> Vec<(String, String)> {
    fn read(dir: &Path, window: &Path, all: &mut Vec<(String, String)>) {
        for entry in std::fs::read_dir(dir).expect("a folder of the window") {
            let path = entry.expect("an entry").path();
            if path.is_dir() {
                read(&path, window, all);
            } else if path.extension().is_some_and(|e| e == "rs") {
                let text = std::fs::read_to_string(&path).expect("code");
                let bare = text.lines().map(|l| l.split("//").next().unwrap_or(l));
                let name = path.strip_prefix(window).expect("inside").to_string_lossy();
                all.push((name.replace('\\', "/"), bare.collect::<Vec<_>>().join("\n")));
            }
        }
    }
    let window = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("the window");
    let mut all = Vec::new();
    for part in std::fs::read_dir(window).expect("the window") {
        for place in ["src", "examples"] {
            let dir = part.as_ref().expect("a part").path().join(place);
            if dir.is_dir() {
                read(&dir, window, &mut all);
            }
        }
    }
    all.sort();
    all
}

/// The files that name `what`, and not only as a part of a longer name.
fn naming(what: &str) -> Vec<String> {
    let of_a_name = |c: Option<char>| c.is_some_and(|c| c.is_alphanumeric() || c == '_');
    let names = |code: &str| {
        code.match_indices(what).any(|(at, _)| {
            !of_a_name(code[..at].chars().next_back()) && !of_a_name(code[at + what.len()..].chars().next())
        })
    };
    let files = code().into_iter().filter(|(_, code)| names(code));
    files.map(|(file, _)| file).collect()
}

#[test]
fn only_the_warning_word_is_drawn_in_it() {
    let drawn = ["flows/src/risk.rs", "kit/src/theme.rs", "text/src/view.rs"];
    assert_eq!(naming("WARNING"), drawn);
    // in a text it goes by this name: given to one kind of piece, and turned into the colour
    assert_eq!(naming("Ink::Warning"), ["text/src/layout.rs", "text/src/view.rs"]);
}

#[test]
fn no_other_colour_of_the_window_is_warm() {
    let mut warm = Vec::new();
    for (file, code) in code() {
        for (at, _) in code.match_indices("0x") {
            let digits: String = code[at + 2..]
                .chars()
                .take_while(char::is_ascii_hexdigit)
                .collect();
            let hex = u32::from_str_radix(&digits, 16).unwrap_or_default();
            let (r, g, b) = (hex >> 16 & 255, hex >> 8 & 255, hex & 255);
            if digits.len() == 6 && r >= g && r > b + 40 {
                warm.push(format!("{digits} in {file}"));
            }
        }
    }
    assert_eq!(warm, ["cf9b24 in kit/src/theme.rs"]);
}
