//! Every text of the pack's manifest that the window can show has a Russian line.

use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

fn list(v: &Value) -> impl Iterator<Item = &Value> {
    v.as_array().into_iter().flatten()
}

fn take<'a>(out: &mut BTreeSet<&'a str>, from: &'a Value, keys: &[&str]) {
    out.extend(keys.iter().filter_map(|k| from[*k].as_str()));
}

/// What the window shows of the manifest. Release notes (`changes`) have a test of their own.
fn shown(manifest: &Value) -> BTreeSet<&str> {
    let mut out = BTreeSet::new();
    for c in list(&manifest["categories"]) {
        take(&mut out, c, &["name"]);
    }
    for m in list(&manifest["mods"]) {
        take(&mut out, m, &["name", "short", "description", "fpsNote"]);
        take(&mut out, &m["choice"], &["name", "about"]);
        for o in list(&m["choice"]["options"]) {
            take(&mut out, o, &["label", "tip"]);
        }
    }
    let sol = &manifest["sol"];
    take(&mut out, sol, &["name", "tip", "colorsAbout"]);
    for c in list(&sol["colors"]) {
        take(&mut out, c, &["name", "tip"]);
    }
    for c in list(&manifest["quality"]["controls"]) {
        take(&mut out, c, &["name", "tip"]);
        for p in list(&c["positions"]) {
            take(&mut out, p, &["label", "tip"]);
        }
    }
    for p in list(&manifest["quality"]["presets"]) {
        take(&mut out, p, &["name", "tip"]);
    }
    take(&mut out, &manifest["hideoutFix"], &["text", "tip"]);
    take(&mut out, &manifest["bind"], &["label"]);
    for r in list(&manifest["risky"]) {
        take(&mut out, r, &["word", "tip"]);
    }
    for g in list(&manifest["configGains"]) {
        take(&mut out, g, &["name"]);
    }
    take(&mut out, &manifest["measured"], &["about"]);
    take(&mut out, &manifest["tested"]["measured"], &["about"]);
    for m in manifest["tested"]["mods"]
        .as_object()
        .into_iter()
        .flat_map(|m| m.values())
    {
        take(&mut out, m, &["fpsNote"]);
    }
    // "1.5x" and "25%" read the same in Russian
    out.retain(|s| {
        s.as_bytes()
            .windows(2)
            .any(|w| w.iter().all(u8::is_ascii_alphabetic))
    });
    out
}

#[test]
fn every_shown_text_of_the_pack_has_a_russian_line() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../pack/manifest.json");
    let text = std::fs::read_to_string(path).unwrap();
    let manifest: Value = serde_json::from_str(text.trim_start_matches('\u{feff}')).unwrap();
    let table: BTreeMap<String, String> = dlpack_words::lines().collect();
    let missing: Vec<&str> = shown(&manifest)
        .into_iter()
        .filter(|s| !table.contains_key(*s))
        .collect();
    assert!(missing.is_empty(), "no Russian line for:\n{}", missing.join("\n"));
}

/// The release note a player gets with a mod's update is the one of its current version. Older entries stay as
/// they were written.
#[test]
fn every_mod_s_newest_change_line_has_a_russian_line() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../pack/manifest.json");
    let text = std::fs::read_to_string(path).unwrap();
    let manifest: Value = serde_json::from_str(text.trim_start_matches('\u{feff}')).unwrap();
    let table: BTreeMap<String, String> = dlpack_words::lines().collect();
    let missing: Vec<String> = list(&manifest["mods"])
        .flat_map(|m| {
            list(&m["changes"])
                .filter(|c| c["version"] == m["version"])
                .flat_map(|c| list(&c["lines"]))
                .filter_map(Value::as_str)
                .filter(|line| !table.contains_key(*line))
                .map(|line| format!("{}: {line}", m["name"].as_str().unwrap_or("?")))
        })
        .collect();
    assert!(missing.is_empty(), "no Russian line for:\n{}", missing.join("\n"));
}
