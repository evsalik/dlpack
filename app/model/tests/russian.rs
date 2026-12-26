//! The window's own rows and mods reach `t()` through a variable, which the test of the tables cannot see.
//! One program, so that the language it sets is nobody else's.

use dlpack_model::{Group, Model, Pack, Topic};
use dlpack_words::{Lang, set};
use std::collections::BTreeSet;

/// Said the same in both languages.
const AS_THEY_ARE: [&str; 10] = [
    "1x",
    "1.5x",
    "2x",
    "4x",
    "16x",
    "AMD",
    "HUD++",
    "Project Sol",
    "Sol",
    "FPS",
];

#[test]
fn every_text_of_the_windows_own_rows_has_a_russian_line() {
    let lines: BTreeSet<String> = dlpack_words::lines().map(|(en, _)| en).collect();
    let pack = Pack::built_in();
    let mut texts = vec![pack.source.clone()];
    for row in &pack.settings {
        texts.extend([row.name.clone(), row.about.clone()]);
        for o in &row.opts {
            texts.extend([o.label.clone(), o.tip.clone()]);
        }
    }
    for m in &pack.mods {
        texts.extend([m.name.clone(), m.tip.clone()]);
    }
    texts.extend(pack.row_mod.values().cloned());
    texts.extend(Topic::ALL.map(|t| t.title().to_string()));
    texts.extend(Group::ALL.map(|g| g.title().to_string()));
    let missing: Vec<&String> = texts
        .iter()
        .filter(|t| t.chars().any(|c| c.is_ascii_alphabetic()))
        .filter(|t| !AS_THEY_ARE.contains(&t.as_str()) && !lines.contains(*t))
        .collect();
    assert!(missing.is_empty(), "no Russian line for: {missing:#?}");

    set(Lang::Ru);
    let tabs: Vec<String> = Model::new().view().tabs.into_iter().map(|t| t.label).collect();
    assert!(tabs.iter().any(|t| t == "Карта"), "{tabs:?}");
    set(Lang::En);
}
