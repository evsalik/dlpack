//! Every line that the source asks for has a Russian one, with the same values in it.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

fn sources(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
        if path.is_dir() {
            if !["target", "vendor", "tests", "words", "examples"].contains(&name) {
                sources(&path, out);
            }
        } else if name.ends_with(".rs") && name != "tests.rs" {
            out.push(path);
        }
    }
}

/// The string literal that starts at the start of `code`, unescaped as far as the window's words need it.
fn literal(code: &str) -> Option<(String, &str)> {
    let mut chars = code.trim_start().strip_prefix('"')?.char_indices().peekable();
    let body = code.trim_start().strip_prefix('"')?;
    let mut out = String::new();
    while let Some((at, c)) = chars.next() {
        match c {
            '"' => return Some((out, &body[at + 1..])),
            '\\' => match chars.next()?.1 {
                'n' => out.push('\n'),
                'u' => {
                    let hex: String = chars
                        .by_ref()
                        .map(|(_, c)| c)
                        .skip(1)
                        .take_while(|c| *c != '}')
                        .collect();
                    out.push(char::from_u32(u32::from_str_radix(&hex, 16).ok()?)?);
                }
                '\n' => {
                    while chars.peek().is_some_and(|(_, c)| c.is_whitespace()) {
                        chars.next();
                    }
                }
                c => out.push(c),
            },
            c => out.push(c),
        }
    }
    None
}

/// The keys that a source file asks for.
fn asked(code: &str) -> Vec<String> {
    // unit tests at the end of a file ask for what they like; a `mod tests;` elsewhere ends nothing
    let code = code
        .match_indices("#[cfg(test)]\nmod ")
        .find(|(at, mark)| {
            let line = code[at + mark.len()..].lines().next().unwrap_or("");
            line.ends_with('{')
        })
        .map_or(code, |(at, _)| &code[..at]);
    let mut out = Vec::new();
    for (mark, placed) in [("t(", false), ("tf!(", false), ("tc(", true)] {
        for (at, _) in code.match_indices(mark) {
            let before = code[..at].chars().next_back();
            if before.is_some_and(|c| c.is_alphanumeric() || c == '_') {
                continue;
            }
            let after = &code[at + mark.len()..];
            if placed {
                let Some((place, rest)) = literal(after) else {
                    continue;
                };
                let Some(rest) = rest.trim_start().strip_prefix(',') else {
                    continue;
                };
                if let Some((key, _)) = literal(rest) {
                    out.push(format!("{place}::{key}"));
                }
            } else if let Some((key, _)) = literal(after) {
                out.push(key);
            }
        }
    }
    out
}

/// The names between braces, without the forms of words.
fn values(line: &str) -> BTreeSet<&str> {
    line.split('{')
        .skip(1)
        .filter_map(|part| part.split_once('}').map(|(inside, _)| inside))
        .filter(|inside| !inside.contains('|'))
        .collect()
}

#[test]
fn every_asked_line_has_a_russian_one() {
    let app = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let mut files = Vec::new();
    sources(app, &mut files);
    let table: BTreeMap<String, String> = dlpack_words::lines().collect();
    let mut missing = Vec::new();
    for file in files {
        let code = std::fs::read_to_string(&file).unwrap().replace("\r\n", "\n");
        for key in asked(&code) {
            let plain = key.split_once("::").map_or(key.as_str(), |(_, k)| k);
            if !table.contains_key(&key) && !table.contains_key(plain) {
                missing.push(format!("{}: {key:?}", file.strip_prefix(app).unwrap().display()));
            }
        }
    }
    assert!(missing.is_empty(), "no Russian line for:\n{}", missing.join("\n"));
}

#[test]
fn a_line_is_in_the_tables_once_and_keeps_its_values() {
    let mut seen = BTreeMap::new();
    let mut wrong = Vec::new();
    for (en, ru) in dlpack_words::lines() {
        if values(&en) != values(&ru) {
            wrong.push(format!("other values: {en:?} -> {ru:?}"));
        }
        if let Some(before) = seen.insert(en.clone(), ru.clone())
            && before != ru
        {
            wrong.push(format!("two Russian lines for {en:?}: {before:?} and {ru:?}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
