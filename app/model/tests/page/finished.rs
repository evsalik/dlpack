//! From finished.js (app 1.3.x): the finished screen, its number, its words and its bars. The figures come
//! from the engine with its answer to the install, so every case here is one answer and what the screen makes
//! of it.
//! Left to the window's own tests: that nothing moves while the number counts up, colours, bars and lines
//! that fit, the colour of the share on the big button.

use crate::page::{Bar, Figure, Hear, Page};
use crate::pc::{Who, changed, setup, with};
use dlpack_model::flow::Block;
use dlpack_model::flow::text::plain;
use dlpack_model::{Group, Panel, State};
use serde_json::{Value, json};

const SOURCE: &str = "From CompLock's tests and our estimate for the settings, not measured on this PC";

/// A player whose game has everything this pack has, so that only the figures under test are listed.
fn has_everything() -> Value {
    let mut setup = setup(Who::Yours);
    setup["choices"]["hide"] = json!("on");
    setup["choices"]["mods"]["No air move indicator"] = json!(true);
    setup
}

/// The same PC with a new version of HUD++ that waits for Install.
fn with_news() -> Value {
    let news = changed()[0].clone();
    with(has_everything(), json!({"newer": true, "whatsNew": [news]}))
}

/// What the engine reads after these picks were installed.
pub fn after_install(p: &Page, before: &Value) -> Value {
    let mut picks = serde_json::to_value(p.s()).expect("picks");
    picks["fresh"] = json!(false);
    let pack = before["pack"].clone();
    with(
        before.clone(),
        json!({"packInGame": pack, "newer": false, "whatsNew": [], "choices": picks}),
    )
}

/// The engine's answer to an install that worked, with these figures (`Gain` in gain.rs).
pub fn worked(gain: Value) -> Value {
    json!({"ok": true, "title": "", "why": "", "notes": [], "gain": gain})
}

/// The figures of an install over an older one: 2 % more now, 49 % in all, unless `fields` says otherwise.
fn over(fields: Value) -> Value {
    let mut gain = json!({"first": false, "change": 0.02, "total": 0.49, "changeLow": null, "totalLow": null,
        "rows": []});
    for (key, value) in fields.as_object().expect("fields") {
        gain[key] = value.clone();
    }
    gain
}

fn row(name: &str, how: &str, avg: impl Into<Option<f64>>) -> Value {
    json!({"name": name, "how": how, "avg": avg.into()})
}

/// Presses Install on this PC, and the engine answers with these figures.
fn finish(setup: Value, gain: Value) -> Page {
    let mut p = Page::with(setup.clone());
    let after = after_install(&p, &setup);
    p.install(after, worked(gain));
    assert_eq!(p.state(), State::Done);
    p
}

fn figure(p: &Page) -> Figure {
    let f = p.figure().expect("a figure");
    // nothing is ever shown as a hole or as a gain of zero
    for b in &f.bars {
        assert!(
            !["+0%", "−0%", "+0.0%", "−0.0%"].contains(&b.gain.as_str()),
            "{b:?}"
        );
        assert!(!b.name.is_empty(), "{b:?}");
    }
    f
}

/// The words beside the number, in one line.
fn words(f: &Figure) -> String {
    f.words.join(" ")
}

fn bar(name: &str, word: &str, gain: &str) -> Bar {
    Bar {
        name: name.into(),
        word: word.into(),
        gain: gain.into(),
    }
}

/// finished.js "first": a first install shows the whole gain, the settings as one estimated bar, no words at
/// the bars, and nothing that has no figure.
#[test]
fn first_install_lists_what_has_a_figure() {
    let gain = over(json!({"first": true, "change": 0.5216, "total": 0.5216, "rows": [
        row("Settings", "settings", 0.15), row("Sound update cap", "on", 0.097), row("HUD++", "on", 0.079),
        row("Particle Pruning", "on", 0.077), row("Brighter lighting", "on", 0.021),
        row("Low detail map", "on", 0.014), row("No UI blur", "on", None)]}));
    let p = finish(has_everything(), gain);
    let f = figure(&p);
    assert_eq!(f.number, "+52%");
    assert_eq!(words(&f), "About this much more FPS than without the pack");
    assert_eq!(p.in_all(), "", "it is the same number");
    let bars = [
        bar("Settings", "", "about +15%"),
        bar("Sound update cap", "", "+9.7%"),
        bar("HUD++", "", "+7.9%"),
        bar("Particle Pruning", "", "+7.7%"),
        bar("Brighter lighting", "", "+2.1%"),
        bar("Low detail map", "", "+1.4%"),
    ];
    assert_eq!(f.bars, bars);
    assert_eq!(f.more, "");
    assert!(p.figure_adds(), "all of it is new");
}

/// finished.js "figure": an update says "update", and the 1% low where the engine knows one.
#[test]
fn an_update_with_a_figure() {
    let gain = over(json!({"change": 0.0257, "changeLow": 0.031, "rows": [row("HUD++", "updated", 0.0257)]}));
    let p = finish(with_news(), gain);
    let f = figure(&p);
    assert_eq!(p.sub(), "Your game now has HUD++ v4");
    assert_eq!(f.number, "+2.6%");
    assert_eq!(words(&f), "FPS from this update Slowest moments +3.1%");
    assert_eq!(p.in_all(), "About +49% FPS compared with no pack");
    assert_eq!(f.bars, [bar("HUD++", "updated", "+2.6%")]);
    assert!(p.figure_adds());
}

/// finished.js "plain", "tiny", "float", "setnone": when nothing has changed for the FPS, words stand in
/// place of the number, the total is the small line, and a change too small to be written has no number of its own.
#[test]
fn fps_as_before_has_no_number() {
    let updated = || [bar("HUD++", "updated", "")].to_vec();
    for (setup, change, rows, bars) in [
        (
            with_news(),
            0.0,
            json!([row("HUD++", "updated", None)]),
            updated(),
        ),
        (
            with_news(),
            0.0003,
            json!([row("HUD++", "updated", 0.0003)]),
            updated(),
        ),
        (has_everything(), -2.2e-16, json!([]), vec![]),
        (
            has_everything(),
            0.0,
            json!([row("Field of view", "settings", None)]),
            vec![bar("Field of view", "changed", "")],
        ),
    ] {
        let p = finish(setup, over(json!({"change": change, "rows": rows})));
        let f = figure(&p);
        assert_eq!(f.number, "FPS is as before", "{change}");
        assert_eq!(words(&f), "", "{change}");
        assert_eq!(p.in_all(), "About +49% FPS compared with no pack", "{change}");
        assert_eq!(f.bars, bars, "{change}");
        assert!(!p.figure_adds(), "{change}");
    }
}

/// finished.js "off", "huge": a loss has a minus sign, is not shown as something added, and the total is the
/// small line, also when that is nothing.
#[test]
fn a_loss_is_said_as_it_is() {
    let gain = over(json!({"change": -0.0732, "total": 0.384, "changeLow": -0.075,
        "rows": [row("HUD++", "off", -0.0732)]}));
    let p = finish(has_everything(), gain);
    let f = figure(&p);
    assert_eq!(f.number, "−7.3%");
    assert_eq!(words(&f), "FPS from this install Slowest moments −7.5%");
    assert_eq!(p.in_all(), "About +38% FPS compared with no pack");
    assert_eq!(f.bars, [bar("HUD++", "off", "−7.3%")]);
    assert!(!p.figure_adds());

    let gain = over(json!({"change": -0.342, "total": 0, "rows": [row("A", "off", -0.342)]}));
    let p = finish(has_everything(), gain);
    let f = figure(&p);
    assert_eq!(f.number, "−34%");
    assert_eq!(words(&f), "FPS from this install");
    assert_eq!(p.in_all(), "About the same FPS compared with no pack");
    assert_eq!(f.bars, [bar("A", "off", "−34%")]);
}

/// finished.js "set" and the check of all cases: "about" stands at a setting with an estimate and nowhere
/// else.
#[test]
fn about_only_at_estimates() {
    let gain = over(json!({"change": 0.0177, "rows": [row("Draw distance", "settings", 0.0177)]}));
    let f = figure(&finish(has_everything(), gain));
    assert_eq!(f.number, "+1.8%", "the number itself has none");
    assert_eq!(f.bars, [bar("Draw distance", "", "about +1.8%")]);
}

/// finished.js "edge", "under", "whole", "small", "long": one digit behind the point below 10 %, none from
/// there on, and no ".0".
#[test]
fn how_a_figure_is_rounded() {
    for (change, number) in [
        (0.0996, "+10%"),
        (0.0994, "+9.9%"),
        (0.02, "+2%"),
        (0.0006, "+0.1%"),
        (0.2, "+20%"),
    ] {
        let gain = over(json!({"change": change, "rows": [row("A", "on", change)]}));
        let f = figure(&finish(has_everything(), gain));
        assert_eq!(f.number, number);
        assert_eq!(f.bars, [bar("A", "on", number)]);
    }
}

/// finished.js "many", "six": six lines at most. Six fit, of nine there are five and "and 4 more".
#[test]
fn six_lines_at_most() {
    let rows: Vec<Value> = ["a", "b", "c", "d", "e", "f", "g", "h", "i"]
        .iter()
        .enumerate()
        .map(|(i, c)| {
            let how = if i % 2 == 1 { "updated" } else { "off" };
            row(
                &format!("Smooth soul orb glow {c}"),
                how,
                (i < 2).then_some(-0.08),
            )
        })
        .collect();
    let f = figure(&finish(with_news(), over(json!({"change": -0.15, "rows": rows}))));
    assert_eq!(f.number, "−15%");
    let bars = [
        bar("Smooth soul orb glow a", "off", "−8%"),
        bar("Smooth soul orb glow b", "updated", "−8%"),
        bar("Smooth soul orb glow c", "off", ""),
        bar("Smooth soul orb glow d", "updated", ""),
        bar("Smooth soul orb glow e", "off", ""),
    ];
    assert_eq!(f.bars, bars);
    assert_eq!(f.more, "and 4 more");

    let rows: Vec<Value> = ["a", "b", "c", "d", "e", "f"]
        .iter()
        .map(|c| row(c, "updated", None))
        .collect();
    let f = figure(&finish(with_news(), over(json!({"rows": rows}))));
    assert_eq!(f.bars.len(), 6);
    assert_eq!(f.more, "");
}

/// finished.js "tags": a name is shown as it is written.
#[test]
fn names_stay_plain_text() {
    let gain = over(json!({"rows": [row("<b>x</b>\"", "on", 0.02)]}));
    let f = figure(&finish(has_everything(), gain));
    assert_eq!(f.bars, [bar("<b>x</b>\"", "on", "+2%")]);
}

/// finished.js, bars of all cases: the longest is the largest figure, but a bar only fills its room from 15 %
/// on, so a small gain never looks like a large one. Without a figure there is none.
#[test]
fn how_long_the_bars_are() {
    let lengths = |avgs: &[Option<f64>]| {
        let rows: Vec<Value> = avgs.iter().map(|a| row("A", "on", *a)).collect();
        finish(has_everything(), over(json!({"rows": rows}))).bar_lengths()
    };
    for (avgs, long) in [
        (vec![Some(0.2)], vec![Some(1.0)]),
        (vec![Some(-0.342), Some(0.171)], vec![Some(1.0), Some(0.5)]),
        (vec![Some(0.075), Some(0.0003), None], vec![Some(0.5), None, None]),
        (vec![Some(0.0006)], vec![Some(0.004)]),
    ] {
        let is = lengths(&avgs);
        assert_eq!(is.len(), long.len());
        for (a, b) in is.iter().zip(&long) {
            let near = matches!((a, b), (Some(a), Some(b)) if (a - b).abs() < 1e-6) || a == b;
            assert!(near, "{avgs:?}: {is:?}");
        }
    }
}

/// finished.js, all cases: where the figures come from stands below them.
#[test]
fn the_source_of_the_figures_is_named() {
    let p = finish(has_everything(), over(json!({"rows": [row("A", "on", 0.02)]})));
    assert!(p.lines().iter().any(|l| l == SOURCE), "{:?}", p.lines());
}

/// finished.js, "no figures from the app at all": the screen stands without a number, and "Change something"
/// leads back to the choices.
#[test]
fn without_figures_the_screen_still_stands() {
    let p = finish(has_everything(), Value::Null);
    assert_eq!(p.figure(), None);
    let has = |line: &str| p.lines().iter().any(|l| l.contains(line));
    assert!(has("20 mods in place"), "{:?}", p.lines());
    assert!(has("Your 3 own mods kept"), "{:?}", p.lines());
    assert!(!has(SOURCE), "{:?}", p.lines());
    let mut p = p;
    p.press("Change something");
    assert_eq!(p.state(), State::Ready);
    assert_eq!(p.heading(), "The pack is in your game");
}

/// After parity, 3: a first install of a pack without any figure says that FPS is as before, without a number. The
/// page said "+0%" and "About this much more FPS than without the pack".
#[test]
fn after_parity_a_first_install_without_figures_has_no_number() {
    let gain = json!({"first": true, "change": 0, "total": 0, "changeLow": null, "totalLow": null,
        "rows": [row("Settings", "settings", None), row("HUD++", "on", None)]});
    let p = finish(setup(Who::First), gain);
    let lines = p.lines().join(" | ");
    assert!(lines.contains("FPS is as before"), "{lines}");
    assert!(!lines.contains("0%"), "{lines}");
    assert!(
        !lines.contains("no pack") && !lines.contains("without the pack"),
        "{lines}"
    );
}

/// finished.js, "the real way through": a first install, HUD++ off, on again, and once more without a change.
/// Each time the screen is about that install.
#[test]
fn one_install_after_another() {
    let mut p = Page::open(Who::First);
    let again = |p: &mut Page, gain: Value, number: &str, bars: usize| {
        let after = after_install(p, &setup(Who::First));
        p.install(after, worked(gain));
        let f = figure(p);
        assert_eq!((f.number.as_str(), f.bars.len()), (number, bars));
        assert_eq!(p.sub(), "Your game now has pack 6.5.0-beta.8");
        p.press("Change something");
    };
    let all = json!({"first": true, "change": 0.5178, "total": 0.5178, "rows": [
        row("Settings", "settings", 0.15), row("Sound update cap", "on", 0.097), row("HUD++", "on", 0.079),
        row("Particle Pruning", "on", 0.077), row("Brighter lighting", "on", 0.021),
        row("Low detail map", "on", 0.014), row("Flat HP bars", "on", None), row("No UI blur", "on", None)]});
    again(&mut p, over(all), "+52%", 6);
    p.mods(Group::Fps).switch("HUD++");
    let off = json!({"change": -0.0732, "total": 0.4066, "rows": [row("HUD++", "off", -0.0732)]});
    again(&mut p, over(off), "−7.3%", 1);
    p.mods(Group::Fps).switch("HUD++");
    let on = json!({"change": 0.079, "total": 0.5178, "rows": [row("HUD++", "on", 0.079)]});
    again(&mut p, over(on), "+7.9%", 1);
    // an install that changes nothing for the FPS: without any change there would be nothing to press
    p.tab(Panel::Map).flip("hide");
    again(
        &mut p,
        over(json!({"change": 0, "total": 0.5178})),
        "FPS is as before",
        1,
    );
}

/// finished.js, the first start: it says how much there is to get.
#[test]
fn the_first_start_says_how_much_there_is_to_get() {
    let mut p = Page::empty();
    let getting = json!({"state": "getting", "share": 0, "size": 19_900_000, "pending": [], "view": false});
    p.hear(Hear::Fetch(getting, None));
    assert_eq!(p.state(), State::Getting);
    assert_eq!(p.sub(), "Only the first time, about 20 MB.");
}

/// The line that says how to see that it worked, and the one that says why the gain may not show.
const WORKS: &str = "Start Deadlock as usual. An HP number over every enemy hero shows that it works.";

/// The lines of the finished screen as the window has them: the page's form leaves the two out.
fn said(p: &Page) -> Vec<String> {
    let blocks = p.view().main.panel.expect("the finished screen").blocks;
    let lines = blocks.into_iter().filter_map(|b| match b {
        Block::Facts { parts, .. } => Some(parts),
        _ => None,
    });
    lines.flatten().map(|pieces| plain(&pieces)).collect()
}

fn first_gain(change: f64) -> Value {
    over(json!({"first": true, "change": change, "total": change, "rows": [row("HUD++", "on", 0.079)]}))
}

#[test]
fn the_hp_number_is_named_only_with_the_flat_bars_on() {
    let p = finish(setup(Who::First), first_gain(0.52));
    assert!(said(&p).iter().any(|l| l == WORKS), "{:?}", said(&p));
    let mut without = setup(Who::First);
    without["choices"]["mods"]["Flat HP bars"] = json!(false);
    let p = finish(without, first_gain(0.52));
    assert!(!said(&p).iter().any(|l| l == WORKS), "{:?}", said(&p));
}

#[test]
fn vsync_and_an_fps_limit_are_named_when_the_gain_may_not_show() {
    let held = |vsync: bool, limit: bool, keep: bool, change: f64| -> Vec<String> {
        let mut pc = setup(Who::First);
        pc["vsync"] = json!(vsync);
        if limit {
            pc["fpsLimit"] = json!("60");
            pc["choices"]["own"] = json!({"fps": keep});
        }
        let p = finish(pc, first_gain(change));
        let held = |l: &String| l.contains("may not show");
        said(&p).into_iter().filter(held).collect()
    };
    assert_eq!(held(false, false, false, 0.5), Vec::<String>::new());
    assert_eq!(
        held(true, false, false, 0.5),
        ["VSync is on, so the gain may not show. For more FPS, switch it off in the game's Video settings."]
    );
    assert_eq!(
        held(false, true, true, 0.5),
        ["Your FPS limit of 60 is kept, so the gain may not show above it."]
    );
    assert_eq!(
        held(true, true, true, 0.5),
        ["VSync and your FPS limit of 60 are on, so the gain may not show."]
    );
    // the limit goes: nothing holds the gain back
    assert_eq!(held(false, true, false, 0.5), Vec::<String>::new());
    // no gain is promised
    assert_eq!(held(true, true, true, 0.0), Vec::<String>::new());
}
