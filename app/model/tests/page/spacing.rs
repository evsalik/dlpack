//! From spacing.js (app 1.0.0 to 1.3.0): that set measures the space between neighbouring texts on every kind
//! of row. Here is what those texts are where it brings the most of them together: a pack in which everything
//! is new, and own mods with any name. Left to the window's own tests: every distance.

use crate::page::{Page, switch, words};
use crate::pc::{Who, setup, with};
use dlpack_model::view::{Control, RowKey};
use dlpack_model::{Action, Group, Panel};
use serde_json::json;

/// A player whose installed pack had none of today's settings and mods, with an FPS limit and one own mod.
fn bare() -> Page {
    let choices = json!({"fresh": false, "now": "1920×1080", "hz": 0, "mods": {}, "own": {"fps": true},
        "skins": {"Abrams skin": true}});
    Page::with(with(setup(Who::Yours), json!({"choices": choices})))
}

fn open_at(p: &mut Page, panel: Panel, group: Option<Group>) {
    p.tab(panel);
    if let Some(group) = group {
        p.act(Action::Group(group));
    }
    if panel == Panel::Graphics {
        p.act(Action::Fine);
    }
}

/// The names that are there with the small words behind them, without the links and small headings between
/// them.
fn rows(p: &Page) -> Vec<(String, String)> {
    let is_link = |key: &RowKey| {
        matches!(
            key,
            RowKey::Fine | RowKey::Less | RowKey::SeeHead | RowKey::SolNote
        )
    };
    let rows = p.panel().rows.into_iter();
    rows.filter(|r| r.shown && !is_link(&r.key))
        .map(|r| (r.name.clone(), words(&r)))
        .collect()
}

/// Every switch of the tab once.
fn flip_all(p: &mut Page) {
    for row in p.panel().rows.into_iter().filter(|r| r.shown) {
        match (row.key, row.control) {
            (RowKey::Setting(id), Control::Switch(_)) => p.flip(&id),
            (RowKey::Mod(name), Control::Switch(_)) => p.switch(&name),
            (RowKey::Own(id), Control::Switch(_)) => p.own(&id),
            _ => continue,
        };
    }
}

/// The tab, then each row: name, its words, its words after every switch of the tab was pressed.
type Tab = (
    Panel,
    Option<Group>,
    &'static [(&'static str, &'static str, &'static str)],
);

const BARE: [Tab; 6] = [
    (
        Panel::Map,
        None,
        &[
            ("Lighting", "New", "New"),
            ("Low detail map", "New, partly outdated", "New"),
            ("Snow", "New", "New, needs Low detail map"),
            ("Hideout fix", "New", "New, recommended on"),
        ],
    ),
    (
        Panel::Graphics,
        None,
        &[
            ("Resolution", "New", "New"),
            ("Field of view", "New", "New"),
            ("Keep your FPS limit of 240", "", ""),
            ("Preset", "", ""),
            ("Texture resolution (mip bias)", "New", "New"),
            ("Filtering", "New", "New"),
            ("Shader detail", "New", "New"),
            ("Processor type", "New", "New"),
            ("Draw distance", "New", "New"),
            ("Small things far away", "", "recommended off"),
            ("Full hero models", "", "recommended off"),
            ("Complete effects", "", "recommended off"),
            ("Trooper and boss glow", "", "recommended off"),
        ],
    ),
    (
        Panel::Sound,
        None,
        &[
            ("Hero voices", "New", "New"),
            ("IAD (instant air dash) keybind", "New", "New"),
        ],
    ),
    (
        Panel::Mods,
        Some(Group::Fps),
        &[
            ("Sound update cap", "New", "New, recommended on"),
            ("HUD++", "New, partly outdated", "New, recommended on"),
            ("Particle Pruning", "New, partly outdated", "New, recommended on"),
            ("Flat HP bars", "New", "New, recommended on"),
        ],
    ),
    (
        Panel::Mods,
        Some(Group::Fix),
        &[
            ("Bigger damage numbers", "New", "New, recommended on"),
            ("Smooth soul orb glow", "New", "New, recommended on"),
            ("Vindicta scope", "New", "New, recommended on"),
            ("Clean teleporter wall", "New", "New, recommended on"),
            ("Sinner's Sacrifice lights fix", "New", "New, recommended on"),
        ],
    ),
    (
        Panel::Mods,
        Some(Group::Qol),
        &[
            ("Headshot-only hit flash", "New", "New"),
            ("Outline width", "New", "New"),
            ("Alive counter (R6 style)", "New", "New, recommended on"),
            ("No camera shake", "New", "New, recommended on"),
            ("No UI blur", "New", "New, recommended on"),
            ("No air move indicator", "New", "New, recommended on"),
            ("No music, quieter guns", "New", "New"),
            ("Kill sounds", "New", "New"),
            ("4:3 menu fixes", "New", "New"),
        ],
    ),
];

/// spacing.js, the player "bare": everything the installed pack did not have is marked "New", on every kind
/// of row. The preset is made of other rows, and what the pack hides is named by its switch: those two never
/// are.
#[test]
fn everything_is_new_for_an_old_pack() {
    for (panel, group, list) in BARE {
        let mut p = bare();
        open_at(&mut p, panel, group);
        let wanted: Vec<_> = list.iter().map(|r| (r.0.to_string(), r.1.to_string())).collect();
        assert_eq!(rows(&p), wanted, "{panel:?} {group:?}");
    }
}

/// spacing.js, the same after every switch was pressed: "New" stays and a second word stands behind it.
/// "partly outdated" is only said of something that is on.
#[test]
fn a_second_word_stands_behind_new() {
    for (panel, group, list) in BARE {
        let mut p = bare();
        open_at(&mut p, panel, group);
        flip_all(&mut p);
        let wanted: Vec<_> = list.iter().map(|r| (r.0.to_string(), r.2.to_string())).collect();
        assert_eq!(rows(&p), wanted, "{panel:?} {group:?}");
    }
}

/// spacing.js, "long/yours": an own mod may have any name. It is shown whole, with how many files the pack
/// shares with it.
#[test]
fn own_mods_with_long_names_are_shown_whole() {
    let list = [
        (
            "A longer name for a mod of your own that takes up nearly all of the row",
            "Particle Pruning shows on 12 shared files.",
            "12 shared files",
        ),
        (
            "pak55_dir_a_file_name_without_a_single_space_in_it_that_is_long.vpk",
            "Particle Pruning and Thicker outlines show on 40 shared files.",
            "40 shared files",
        ),
        (
            "Short",
            "Particle Pruning shows on 1 shared file.",
            "1 shared file",
        ),
    ];
    let skins: Vec<_> = list
        .iter()
        .map(|(name, note, _)| json!({"name": name, "file": "pak55", "note": note}))
        .collect();
    let mut setup = with(setup(Who::Yours), json!({"skins": skins}));
    setup["choices"]["skins"] = list
        .iter()
        .map(|(name, ..)| (name.to_string(), json!(true)))
        .collect();
    let mut p = Page::with(setup);
    p.tab(Panel::Yours);
    let panel = p.panel();
    assert_eq!(panel.rows.len(), 3);
    for (row, (name, _, shared)) in panel.rows.iter().zip(list) {
        assert_eq!(row.name, name);
        assert_eq!(words(row), shared, "{name}");
        assert!(switch(row).on, "{name} stays");
    }
}
