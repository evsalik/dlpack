//! From gain.js (app 1.3.0): the FPS of all that is picked, shown while choosing: at the end of the line
//! under the heading and as the first line of "Full list". It is the number the finished screen shows
//! afterwards.
//! Left to the window's own tests: that it fits beside every line at every size (4), its small movement, that
//! nothing else moves, that it is read out (8).

use crate::e2e_gain::all_mods_off;
use crate::finished::{after_install, worked};
use crate::page::{Hear, Page};
use crate::pc::{Who, changed, newer, setup, with};
use dlpack_model::{Action, Group, Pack, Panel, Setting, State};
use serde_json::{Value, json};

/// The number at the right of the line under the heading, "" when there is none.
fn total(p: &Page) -> String {
    p.total().unwrap_or_default()
}

/// The first line of "Full list".
fn first_line(p: &mut Page) -> String {
    p.tab(Panel::Full);
    p.lines().first().cloned().unwrap_or_default()
}

/// The part of the settings in the game's files, percent: the pack's estimate, less without its draw
/// distance, and less what a switch costs that shows more again.
#[test]
fn what_the_settings_alone_give() {
    let mut pack = Pack::built_in();
    let far = Setting {
        id: "see-far".into(),
        see: Some("far".into()),
        cost: -6.0,
        ..pack.by("low").expect("a switch").clone()
    };
    pack.settings.push(far);
    let mut s = pack.empty();
    s.see.insert("far".into(), "off".into());
    assert_eq!(pack.config_fps(&s), 15.0);
    pack.put(&mut s, "farz", "default".into());
    assert_eq!(pack.config_fps(&s), 12.0);
    pack.put(&mut s, "see-far", "on".into());
    assert_eq!(pack.config_fps(&s), 6.0);
}

// ---- 1. it follows every switch

/// gain.js 1: it is there on a first install before anything is opened, and every mod with a figure moves it
/// at once.
#[test]
fn every_mod_with_a_figure_moves_it() {
    let mut p = Page::open(Who::First);
    assert_eq!(total(&p), "about +52% FPS");
    p.mods(Group::Fps);
    for (name, now) in [
        ("HUD++", "about +41% FPS"),
        ("Sound update cap", "about +28% FPS"),
        ("Particle Pruning", "about +19% FPS"),
        ("Particle Pruning", "about +28% FPS"),
        ("HUD++", "about +38% FPS"),
        ("Sound update cap", "about +52% FPS"),
    ] {
        p.switch(name);
        assert_eq!(total(&p), now, "after a click on {name}");
    }
}

/// gain.js 1: "All on" and "All off" count like single clicks.
#[test]
fn a_whole_group_moves_it() {
    let mut p = Page::open(Who::First);
    p.mods(Group::Fps).switch("Flat HP bars");
    for now in ["about +52% FPS", "about +19% FPS", "about +52% FPS"] {
        p.act(Action::GroupAll);
        assert_eq!(total(&p), now);
    }
}

/// gain.js 1: what the pack has no figure for counts nothing, as on the finished screen.
#[test]
fn without_a_figure_it_counts_nothing() {
    let mut p = Page::open(Who::First);
    p.mods(Group::Fps).switch("Flat HP bars");
    assert_eq!(total(&p), "about +52% FPS");
    p.tab(Panel::Map);
    for snow in ["off", "falling", "ground"] {
        p.pick("snow", snow);
        assert_eq!(total(&p), "about +52% FPS", "snow {snow}");
    }
    p.tab(Panel::Graphics).act(Action::Fine);
    for see in ["see-heroes", "see-effects", "see-glow"] {
        p.flip(see);
        assert_eq!(total(&p), "about +52% FPS", "{see}");
    }
}

/// gain.js 1: the map's rows. Project Sol has no figure, so it counts like the game's own light.
#[test]
fn the_map_rows_move_it() {
    let mut p = Page::open(Who::First);
    p.tab(Panel::Map);
    for (light, now) in [
        ("game", "about +49% FPS"),
        ("sol", "about +49% FPS"),
        ("brighter", "about +52% FPS"),
    ] {
        p.pick("light", light);
        assert_eq!(total(&p), now, "{light}");
    }
    p.flip("low");
    assert_eq!(total(&p), "about +50% FPS", "Low detail map off");
    p.flip("low");
    assert_eq!(total(&p), "about +52% FPS");
}

/// gain.js 1: the game's own draw distance and a switch that shows more take their part away; "Use everything
/// recommended" and "Put mine back" bring both numbers back.
#[test]
fn settings_and_the_way_back_move_it() {
    let mut p = Page::open(Who::First);
    p.tab(Panel::Graphics).act(Action::Fine).pick("farz", "default");
    assert_eq!(total(&p), "about +48% FPS");
    p.flip("see-far");
    assert_eq!(total(&p), "about +40% FPS");
    p.press("2 changes from recommended")
        .press("Use everything recommended");
    assert_eq!(total(&p), "about +52% FPS");
    p.press("Put mine back");
    assert_eq!(total(&p), "about +40% FPS");
}

// ---- 2. Full list

/// A player with five changes from what is recommended (sample-host.js calls it "mine").
fn five_changes(setup: Value) -> Page {
    let mut p = Page::with(setup);
    p.tab(Panel::Graphics)
        .type_fov("1.75")
        .act(Action::Fine)
        .pick("farz", "default");
    p.tab(Panel::Map).pick("solv", "1.1");
    p.mods(Group::Fps).switch("Sound update cap");
    p
}

/// gain.js 2: the total comes first, and is the same number as under the heading. What the config files give
/// is said to be a part of it, and nothing else speaks of the plain game.
#[test]
fn full_list_starts_with_the_total() {
    let new = newer(setup(Who::Mine), "6.5.0-beta.9", 0..1);
    for (mut p, all, part, head) in [
        (Page::open(Who::First), "+52%", "+15%", true),
        (five_changes(setup(Who::Mine)), "+32%", "+12%", true),
        (five_changes(new), "+32%", "+12%", false),
        (Page::open(Who::Same), "+52%", "+15%", true),
    ] {
        let line = first_line(&mut p);
        assert_eq!(line, format!("FPS: About {all} against the plain game"));
        let under = if head {
            format!("about {all} FPS")
        } else {
            String::new()
        };
        assert_eq!(total(&p), under);
        assert_eq!(
            p.says("Config files"),
            Some(format!("About {part} FPS by themselves, part of the total above"))
        );
        let about = p.lines().iter().filter(|l| l.contains("the plain game")).count();
        assert_eq!(about, 1, "{:?}", p.lines());
    }
}

// ---- 3. the finished screen says the same

/// gain.js 3: the finished screen shows exactly the number from before. It is not beside the heading while it
/// installs and on that screen, and back at the choices it is there again.
#[test]
fn the_finished_screen_says_the_same() {
    type Change = fn(&mut Page);
    let cases: [(Change, f64, &str); 4] = [
        (|_| {}, 0.5178, "+52%"),
        (
            |p| {
                p.switch("HUD++").pick("farz", "default");
            },
            0.3699,
            "+37%",
        ),
        (
            |p| {
                all_mods_off(p);
                p.flip("low").pick("light", "game").pick("farz", "default");
            },
            0.12,
            "+12%",
        ),
        (
            |p| {
                for see in ["see-far", "see-heroes", "see-effects", "see-glow"] {
                    p.flip(see);
                }
            },
            0.4386,
            "+44%",
        ),
    ];
    for (change, share, number) in cases {
        let mut p = Page::open(Who::First);
        change(&mut p);
        let shown = format!("about {number} FPS");
        assert_eq!(total(&p), shown);
        let after = after_install(&p, &setup(Who::First));
        p.go().hear(Hear::Game(false));
        assert_eq!(p.state(), State::Installing);
        assert_eq!(p.total(), None, "not while it installs");
        let gain = json!({"first": true, "change": share, "total": share, "changeLow": null, "totalLow": null,
            "rows": [{"name": "Settings", "how": "settings", "avg": 0.12}]});
        p.hear(Hear::Installed(worked(gain), Some(after))).wait(1000);
        assert_eq!(p.figure().map(|f| f.number).as_deref(), Some(number));
        assert_eq!(p.total(), None, "not on the finished screen");
        p.press("Change something");
        assert_eq!(total(&p), shown, "there again");
    }
}

// ---- 5. beside "What's new"

/// gain.js 5: beside "What's new" there is no room for it, so it is only in "Full list".
#[test]
fn not_beside_whats_new() {
    let all = changed();
    let mods = |news: Value| with(setup(Who::Yours), json!({"newer": true, "whatsNew": news}));
    for (name, setup) in [
        ("a new pack", newer(setup(Who::Yours), "6.5.0-beta.9", 0..1)),
        ("one mod", mods(json!([all[0]]))),
        ("a mod with a long name", mods(json!([all[2]]))),
        ("three mods", mods(all.clone())),
    ] {
        let mut p = Page::with(setup);
        assert!(
            p.sub_links().iter().any(|l| l == "What's new"),
            "{name}: {}",
            p.sub()
        );
        assert_eq!(p.total(), None, "{name}");
        assert_eq!(
            first_line(&mut p),
            "FPS: About +49% against the plain game",
            "{name}"
        );
    }
}

/// gain.js 5: the figures of a newer pack count as soon as it is here, before it is installed.
#[test]
fn a_newer_packs_figures_count_at_once() {
    let mut p = Page::open(Who::Yours);
    assert_eq!(total(&p), "about +49% FPS");
    let mut new = newer(setup(Who::Yours), "6.5.0-beta.9", 0..1);
    for figure in new["figures"].as_array_mut().expect("figures") {
        if figure[0] == "HUD++" {
            figure[1] = json!(20);
        }
    }
    p.arrives(new, "12:41");
    assert_eq!(first_line(&mut p), "FPS: About +65% against the plain game");
}

// ---- 6. only while choosing

fn getting(share: f64, pending: &[&str]) -> Hear {
    let state =
        json!({"state": "getting", "share": share, "size": 19_900_000, "pending": pending, "view": true});
    Hear::Fetch(state, None)
}

/// gain.js 6: no number while the mods are first downloaded, without a connection, after a failed install and
/// without a game.
#[test]
fn no_number_when_there_is_nothing_to_choose() {
    let mut p = Page::empty();
    p.hear(getting(0.05, &["HUD++"]));
    assert_eq!((p.state(), p.total()), (State::Getting, None));

    let mut p = Page::empty();
    p.hear(Hear::Fetch(json!({"state": "offline"}), None));
    assert_eq!((p.state(), p.total()), (State::Nonet, None));

    let mut p = Page::open(Who::Yours);
    let failed =
        json!({"ok": false, "title": "Nothing was changed", "why": "The disk is full.", "notes": []});
    p.go().hear(Hear::Game(false)).hear(Hear::Installed(failed, None));
    assert_eq!((p.state(), p.total()), (State::Failed, None));

    let p = Page::with(with(setup(Who::Yours), json!({"found": false})));
    assert_eq!((p.state(), p.total()), (State::Lost, None));
}

/// gain.js 6: it is there while the last mods are still coming, and gone beside a message about the
/// connection.
#[test]
fn while_the_last_mods_are_coming() {
    let mut p = Page::empty();
    p.hear(getting(0.1, &["HUD++", "Particle Pruning"]));
    p.hear(Hear::Fetch(json!({"state": "view"}), Some(setup(Who::First))));
    p.hear(getting(0.5, &["HUD++", "Particle Pruning"]));
    assert_eq!(p.state(), State::Ready);
    assert_eq!(total(&p), "about +52% FPS");
    p.hear(Hear::Fetch(json!({"state": "offline"}), None));
    assert_eq!(p.sub(), "2 mods are still missing.");
    assert_eq!(p.button(), "Try again");
    assert_eq!(p.total(), None);
}

// ---- 7. no figure, no number

/// A first install with these figures of the pack.
fn figures(figures: Value, base: f64, farz: f64) -> Page {
    let estimate = json!({"base": base, "farz": farz, "ext": 0});
    let fields = json!({"figures": figures, "estimate": estimate});
    Page::with(with(setup(Who::First), fields))
}

/// gain.js 7: a pack without any data: no number, no line and no word about the plain game anywhere.
#[test]
fn a_pack_without_figures_shows_none() {
    let mut p = figures(json!([]), 0.0, 0.0);
    assert_eq!(p.total(), None);
    let line = first_line(&mut p);
    assert!(line.starts_with("More FPS: "), "{line}");
    assert_eq!(p.says("FPS"), None);
    assert_eq!(p.says("Config files"), None);
    assert!(
        !p.lines().iter().any(|l| l.contains("plain game")),
        "{:?}",
        p.lines()
    );
}

/// gain.js 7: one figure is enough, and "Config files" is only there when they have a part in it.
#[test]
fn one_figure_is_enough() {
    let mut p = figures(json!([]), 0.0, 2.0);
    assert_eq!(total(&p), "about +2% FPS");
    p.tab(Panel::Full);
    let part = p.says("Config files");
    assert_eq!(
        part.as_deref(),
        Some("About +2% FPS by themselves, part of the total above")
    );

    let mut p = figures(json!([["HUD++", 7.9]]), 0.0, 0.0);
    assert_eq!(total(&p), "about +7.9% FPS");
    p.tab(Panel::Full);
    assert_eq!(p.says("Config files"), None);
    p.mods(Group::Fps).switch("HUD++");
    assert_eq!(p.total(), None, "nothing that is picked has a figure");
}

/// gain.js 7: a loss and a zero are said as they are.
#[test]
fn a_loss_and_a_zero_are_said() {
    for (hud, base, under, list) in [
        (
            -7.9,
            0.0,
            "about −7.9% FPS",
            "FPS: About −7.9% against the plain game",
        ),
        (
            0.01,
            0.0,
            "about the same FPS",
            "FPS: About the same as the plain game",
        ),
        (
            -20.0,
            25.0,
            "about the same FPS",
            "FPS: About the same as the plain game",
        ),
    ] {
        let mut p = figures(json!([["HUD++", hud]]), base, 0.0);
        assert_eq!(total(&p), under, "{hud} and {base}");
        assert_eq!(first_line(&mut p), list, "{hud} and {base}");
    }
}

/// gain.js 7: the figure of the voice mod counts when that mod goes in, not at full volume.
#[test]
fn the_voice_mod_counts_when_it_goes_in() {
    let mut p = figures(json!([["Voice lines", 3], ["Low detail map", 1]]), 0.0, 0.0);
    p.tab(Panel::Map).flip("low");
    assert_eq!(p.total(), None);
    p.tab(Panel::Sound).act(Action::Slide {
        id: "voice".into(),
        step: 1,
    });
    assert_eq!(p.val("voice"), "50");
    assert_eq!(total(&p), "about +3% FPS");
}
