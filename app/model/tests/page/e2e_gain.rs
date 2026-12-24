//! From e2e-gain.js (app 1.3.0), which ran the page against the real engine and real installs: what the
//! window says of the figures for many setups, for a pack with other figures and for one without. That the
//! engine comes to the same total after the install is the engine's own test (gain.rs); its answers stand
//! here as JSON.

use crate::finished::{after_install, worked};
use crate::page::{Page, against};
use crate::pc::{Who, newer, setup, with};
use dlpack_model::{Action, Panel};
use serde_json::{Value, json};

/// Every mod off: those that are a switch, and the two that are a row of choices.
pub fn all_mods_off(p: &mut Page) {
    let on = |p: &Page, name: &str| p.s().has(name) && p.pack().as_choice(name).is_none();
    let names: Vec<String> = p.pack().mods.iter().map(|m| m.name.clone()).collect();
    for name in names.iter().filter(|name| on(p, name)).collect::<Vec<_>>() {
        p.switch(name);
    }
    p.pick("flash", "off").pick("thick", "off");
}

fn voices(p: &mut Page, step: usize) {
    p.act(Action::Slide {
        id: "voice".into(),
        step,
    });
}

/// The engine's answer to an install after which the game has this share more than the plain game.
fn answer(first: bool, change: f64, total: f64) -> Value {
    let low: Option<f64> = None;
    worked(
        json!({"first": first, "change": change, "total": total, "changeLow": low, "totalLow": low,
            "rows": []}),
    )
}

fn first_line(p: &mut Page) -> String {
    p.tab(Panel::Full);
    p.lines().first().cloned().unwrap_or_default()
}

/// e2e-gain.js 1: the setups a player goes through by the switches, and the number of each.
#[test]
fn the_number_of_many_setups() {
    type Change = fn(&mut Page);
    let cases: [(&str, Change, &str); 11] = [
        ("as recommended", |_| {}, "+52%"),
        (
            "HUD++ off",
            |p| {
                p.switch("HUD++");
            },
            "+41%",
        ),
        (
            "all three off",
            |p| {
                p.switch("HUD++")
                    .switch("Sound update cap")
                    .switch("Particle Pruning");
            },
            "+19%",
        ),
        (
            "the game's draw distance",
            |p| {
                p.pick("farz", "default");
            },
            "+48%",
        ),
        (
            "two switches that cost FPS, one with a figure",
            |p| {
                p.flip("see-far").flip("see-glow");
            },
            "+43%",
        ),
        (
            "Low detail map off",
            |p| {
                p.flip("low");
            },
            "+50%",
        ),
        (
            "the game's own light",
            |p| {
                p.pick("light", "game");
            },
            "+49%",
        ),
        (
            "everything off",
            |p| {
                all_mods_off(p);
                p.flip("low").pick("light", "game");
            },
            "+15%",
        ),
        (
            "only the Low detail map, with falling snow",
            |p| {
                all_mods_off(p);
                p.pick("light", "game").pick("snow", "falling");
            },
            "+17%",
        ),
        (
            "no snow, quiet voices, wide outlines, sharp graphics",
            |p| {
                all_mods_off(p);
                voices(p, 0);
                p.pick("light", "game")
                    .pick("snow", "off")
                    .flip("hide")
                    .switch("Particle Pruning")
                    .pick("thick", "2")
                    .pick("flash", "full")
                    .pick("preset", "qual");
            },
            "+26%",
        ),
        (
            "a 4:3 picture",
            |p| {
                p.pick("res", "1440x1080");
            },
            "+52%",
        ),
    ];
    for (name, change, number) in cases {
        let mut p = Page::open(Who::First);
        change(&mut p);
        assert_eq!(p.total(), Some(format!("about {number} FPS")), "{name}");
    }
}

/// e2e-gain.js 1: opened again without a change, the number is the same.
#[test]
fn opened_again_it_is_the_same() {
    let mut p = Page::open(Who::First);
    p.switch("HUD++").pick("farz", "default");
    let before = p.total();
    assert_eq!(before.as_deref(), Some("about +37% FPS"));
    let again = Page::with(after_install(&p, &setup(Who::First)));
    assert_eq!(again.total(), before);
}

/// e2e-gain.js 2: the player's own mods count nothing, kept or put away.
#[test]
fn own_mods_count_nothing() {
    let mut p = Page::open(Who::Same);
    assert_eq!(p.total().as_deref(), Some("about +52% FPS"));
    p.skin("Abrams skin").skin("Ivy skin").skin("Lash skin");
    assert_eq!(p.total().as_deref(), Some("about +52% FPS"));
}

/// e2e-gain.js 3: a pack where HUD++ costs FPS, the voice mod has a figure and the draw distance has none.
#[test]
fn a_pack_with_a_loss_in_it() {
    let figures = json!([
        ["Sound update cap", 9.7],
        ["HUD++", -30.3],
        ["Particle Pruning", 7.7],
        ["Low detail map", 1.4],
        ["Brighter lighting", 2.1],
        ["Voice lines", 2.6]
    ]);
    let estimate = json!({"base": 12, "farz": null, "ext": null});
    let pack = with(
        setup(Who::First),
        json!({"figures": figures, "estimate": estimate}),
    );
    let mut p = Page::with(pack);
    assert_eq!(p.total().as_deref(), Some("about −4.5% FPS"));
    p.pick("farz", "default");
    assert_eq!(p.total().as_deref(), Some("about −4.5% FPS"), "no figure for it");
    voices(&mut p, 1);
    p.switch("Sound update cap").switch("Particle Pruning");
    assert_eq!(p.total().as_deref(), Some("about −17% FPS"));
}

/// e2e-gain.js 3: a pack without any figure: no number before and after an install, and the finished screen
/// stands.
#[test]
fn a_pack_without_figures() {
    let estimate = json!({"base": null, "farz": null, "ext": null});
    let pack = with(setup(Who::First), json!({"figures": [], "estimate": estimate}));
    let mut p = Page::with(pack.clone());
    assert_eq!(p.total(), None);
    assert!(!first_line(&mut p).starts_with("FPS"));
    let after = after_install(&p, &pack);
    p.install(after, answer(true, 0.0, 0.0));
    assert_eq!(p.heading(), "Ready to play");
    p.press("Change something");
    assert_eq!(p.total(), None);
    p.tab(Panel::Full);
    let none = |l: &String| !l.contains("plain game") && !l.contains("Config files");
    assert!(p.lines().iter().all(none), "{:?}", p.lines());
}

/// e2e-gain.js 4: while a newer pack waits for Install, "Full list" has the total with that pack's figures.
/// The finished screen has the same, and after it the number is back under the heading.
#[test]
fn a_newer_pack_brings_its_own_figures() {
    let figures = json!([
        ["Sound update cap", 9.7],
        ["HUD++", 12.4],
        ["No camera shake", 1.3],
        ["Particle Pruning", 7.1],
        ["Low detail map", 1.4],
        ["Brighter lighting", 2.1]
    ]);
    let estimate = json!({"base": 11, "farz": 2.5, "ext": 1});
    let new = newer(setup(Who::Same), "6.5.0-beta.9", 0..1);
    let new = with(new, json!({"figures": figures, "estimate": estimate}));
    let mut p = Page::with(new.clone());
    assert_eq!(p.total(), None, "What's new stands there");
    assert_eq!(first_line(&mut p), "FPS: ".to_string() + &against("+59%"));
    let after = after_install(&p, &new);
    p.install(after, answer(false, 0.0448, 0.5858));
    let words = p.figure().expect("a figure").words.join(" ");
    assert!(words.contains("About +59% against the plain game"), "{words}");
    p.press("Change something");
    assert_eq!(p.total().as_deref(), Some("about +59% FPS"));
}

/// e2e-gain.js 5: Project Sol takes the place of Brighter lighting and has no figure, in any colours.
#[test]
fn project_sol_has_no_figure() {
    let mut p = Page::open(Who::First);
    p.tab(Panel::Map);
    assert_eq!(p.total().as_deref(), Some("about +52% FPS"));
    p.pick("light", "sol");
    assert_eq!(p.total().as_deref(), Some("about +49% FPS"));
    p.pick("solc", "vibrant");
    assert_eq!(p.total().as_deref(), Some("about +49% FPS"));
    p.flip("low");
    assert_eq!(p.total().as_deref(), Some("about +47% FPS"));
    p.flip("low").pick("light", "brighter");
    assert_eq!(p.total().as_deref(), Some("about +52% FPS"));
}
