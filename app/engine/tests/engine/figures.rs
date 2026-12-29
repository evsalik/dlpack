//! The FPS figures from the pack's manifest to the finished screen: what is said beside Install is what the engine works
//! out from the game afterwards.
use crate::common::{self, need_pack, unpack_zip, zip_bytes};
use crate::desk::{Window, on_a_clock};
use crate::pc::{Pc, put, soon, temp, turn};
use dlpack_engine::Engine;
use dlpack_model::flow::{Act, Block, GainView, Link, Piece};
use dlpack_model::{Action, State, Val};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// The limit on particles: packs up to 6.6.1 had one, 6.6.2 took it out.
const LIMIT: &str = "cl_particle_max_count";

/// The pack in a folder of its own, with another manifest.
fn pack(tag: &str, edit: impl FnOnce(&mut Value)) -> PathBuf {
    let dir = unpack_zip(zip_bytes().unwrap(), &temp(tag)).unwrap();
    let file = dir.join("manifest.json");
    let mut manifest: Value = serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
    // the newer figures this app lays over the others would stand in front of the ones written here
    manifest.as_object_mut().unwrap().remove("tested");
    edit(&mut manifest);
    put(&file, manifest.to_string());
    dir
}

fn window(pc: &Pc, pack: &Path) -> Window {
    let mut start = pc.start();
    start.pack = Some(pack.to_path_buf());
    Window::started(Engine::new(start).with_game(|| false))
}

/// What stands beside Install, "about +76% FPS", and what it says when it is pointed at.
fn beside(window: &Window) -> (String, String) {
    let main = window.desk.view().main;
    (words(&main.total), main.total_tip)
}

/// The small line on the finished screen: what the pack gives in all.
fn in_all(window: &Window) -> Option<String> {
    let panel = window.desk.view().main.panel.expect("a panel");
    let facts = panel.blocks.iter().find_map(|b| match b {
        Block::Facts { parts, end: false } => Some(parts),
        _ => None,
    });
    let mut facts = facts.expect("facts").iter().map(|part| words(part));
    facts.find(|fact| fact.contains("no pack"))
}

fn words(pieces: &[Piece]) -> String {
    let word = |p: &Piece| match p {
        Piece::Text(t) | Piece::Strong(t) | Piece::Tick(t) => t.clone(),
        Piece::Break => " / ".to_string(),
        other => panic!("{other:?}"),
    };
    pieces.iter().map(word).collect()
}

/// Presses Install and gives the finished screen's figure and bars.
fn install(window: &mut Window) -> GainView {
    window.desk.act(Action::Flow(Act::Go));
    window.until("the finished screen", |d| d.view().main.state == State::Done);
    let panel = window.desk.view().main.panel.expect("a panel");
    let gain = panel.blocks.into_iter().find_map(|b| match b {
        Block::Gain(gain) => Some(gain),
        _ => None,
    });
    gain.expect("what the install changed")
}

fn bars(gain: &GainView) -> Vec<(&str, &str)> {
    let figure = |b: &'_ dlpack_model::flow::BarView| b.figure.clone();
    let bars = gain.bars.iter().filter(|b| figure(b).is_some());
    bars.map(|b| (b.name.as_str(), b.figure.as_deref().unwrap_or("")))
        .collect()
}

/// The game's limit on particles as another pack had it.
fn limit(pc: &Pc, value: &str) {
    let file = pc.root.join("game/game/citadel/gameinfo.gi");
    let text = std::fs::read_to_string(&file).unwrap();
    let now = format!("{LIMIT} \"0\"");
    assert_eq!(text.matches(&now).count(), 1, "the pack's own line");
    put(&file, text.replace(&now, &format!("{LIMIT} \"{value}\"")));
}

/// The first install, an update of the pack's config and a change: the big figure is the one that stood beside Install
/// before, always counted from the game as it was, and the total is the small line.
#[test]
fn the_finished_screen_says_what_the_window_said_before() {
    need_pack!();
    let _turn = turn();
    let pc = Pc::new("figures");
    let dir = pack("figures pack", |m| {
        m["measured"] = json!({"about": "Measured on one PC."});
        m["estimate"] = json!({"base": 20, "farz": 2, "ext": 1, "low": 15});
        m["configGains"] = json!([
            {"name": "No particle limit", "fps": "18.7", "was": {LIMIT: "800"}}
        ]);
    });
    let mut first = window(&pc, &dir);
    let said = beside(&first);
    let gain = install(&mut first);
    let all = format!("{}{}%", gain.sign, gain.figure);
    let plain = "Compared with no pack";
    assert_eq!(said, (format!("about {all} FPS"), plain.to_string()));
    assert_eq!(in_all(&first), None, "it is the same number");
    let under = words(&gain.words);
    let start = "About this much more FPS than without the pack / Slowest moments +";
    assert!(under.starts_with(start), "{under}");
    assert_eq!(gain.source, "Measured on one PC.");
    // 1.2 x 1.03: a first install has its settings in one row, the config's own gain among them
    assert!(bars(&gain).contains(&("Settings", "about +24%")), "{gain:?}");
    // what was installed is what the next one counts from
    first.desk.act(Action::Flow(Act::Link(Link::Again)));
    let tip = format!("Against your game as it is now. In all about {all} compared with no pack");
    // with nothing to do "Install again" stands alone
    assert_eq!(beside(&first), (String::new(), String::new()));
    first.rest();

    // the same picks, but the game has the line of an older pack
    limit(&pc, "800");
    let mut update = window(&pc, &dir);
    assert_eq!(beside(&update), ("about +19% FPS".to_string(), tip));
    let gain = install(&mut update);
    assert_eq!(gain.sign.clone() + &gain.figure, "+19");
    assert_eq!(words(&gain.words), "FPS from this install");
    let total = in_all(&update).expect("the total");
    let said = format!("About {all} FPS compared with no pack, slowest moments +");
    assert!(total.starts_with(&said), "{total}");
    assert_eq!(bars(&gain), [("No particle limit", "about +19%")]);
    update.rest();

    // a value nobody measured claims nothing, and what is changed in the same install has its own row
    limit(&pc, "900");
    let mut other = window(&pc, &dir);
    let far = Action::Pick {
        id: "farz".into(),
        value: Val::text("default"),
    };
    other.desk.act(far);
    assert_eq!(beside(&other).0, "about \u{2212}2.9% FPS");
    let gain = install(&mut other);
    assert_eq!(gain.sign.clone() + &gain.figure, "\u{2212}2.9");
    assert_eq!(bars(&gain), [("Draw distance", "about \u{2212}2.9%")]);
    other.rest();
    std::fs::remove_dir_all(dir.ancestors().nth(2).unwrap()).unwrap();
}

/// Every install ends with a full bar, for a moment and no longer. The clock stands still: only the test moves it.
#[test]
fn the_bar_stands_full_before_the_finished_screen() {
    need_pack!();
    let _turn = turn();
    let pc = Pc::new("full bar");
    let (mut desk, clock) = on_a_clock(&pc);
    desk.act(Action::Flow(Act::Go));
    soon("the full bar", || {
        desk.poll();
        desk.asks();
        assert_ne!(desk.view().main.state, State::Done, "it was never full");
        desk.next() == Some(Duration::from_millis(180))
    });
    let start = clock.get();
    for (ms, state) in [
        (0, State::Installing),
        (179, State::Installing),
        (180, State::Done),
    ] {
        clock.set(start + ms);
        desk.poll();
        let main = desk.view().main;
        assert_eq!(main.state, state, "after {ms} ms");
        if state == State::Installing {
            assert_eq!(
                (main.button.label.as_str(), main.button.share),
                ("100%", Some(1.0))
            );
        }
    }
}

/// A number of one's own counts on the straight line between the measured ones, in the window's model and in the
/// engine alike: what stands beside Install is what the finished screen works out from the game, also after a restart.
#[test]
fn model_and_engine_give_the_same_total_with_a_number_of_ones_own() {
    need_pack!();
    let _turn = turn();
    let exact = |m: &mut Value| {
        m["estimate"] = json!({"base": 70.3, "farz": 2.4, "ext": 1.7, "low": 15});
        m["exact"] = json!([{"id": "farz", "line": "r_farz", "from": 6000, "to": 12000, "step": 100,
            "unit": "", "at": {"6000": 6000}, "last": "default"}]);
    };
    let dir = pack("own figures pack", exact);
    let far = |window: &mut Window, value: &str| {
        let value = Val::text(value);
        window.desk.act(Action::Pick {
            id: "farz".into(),
            value,
        });
    };
    // what stands beside Install for each of the three on a first install
    let pc = Pc::new("own figures");
    let mut first = window(&pc, &dir);
    let mut said = |value: &str| {
        far(&mut first, value);
        beside(&first).0
    };
    let [near, own, last] = ["6000", "=7500", "default"].map(&mut said);
    let percent = |said: &str| {
        let figure = said.trim_end_matches("% FPS").trim_start_matches("about +");
        figure.parse::<f64>().unwrap_or_else(|_| panic!("{said}"))
    };
    assert!(percent(&last) < percent(&own), "{last} {own}");
    assert!(percent(&own) < percent(&near), "{own} {near}");
    far(&mut first, "=7500");
    let gain = install(&mut first);
    let all = format!("{}{}%", gain.sign, gain.figure);
    assert_eq!(own, format!("about {all} FPS"));
    first.rest();

    // read back: the model's sum of the picks and the engine's sum of the game are one number
    let mut again = window(&pc, &dir);
    // with nothing to do "Install again" stands alone
    assert_eq!(beside(&again), (String::new(), String::new()));
    far(&mut again, "6000");
    let more = beside(&again).0;
    let gain = install(&mut again);
    assert_eq!(more, format!("about {}{}% FPS", gain.sign, gain.figure));
    let total = in_all(&again).expect("the total");
    let near = near.trim_end_matches(" FPS").trim_start_matches("about ");
    assert!(
        total.starts_with(&format!("About {near} FPS compared with no pack")),
        "{total}"
    );
    again.rest();
    std::fs::remove_dir_all(dir.ancestors().nth(2).unwrap()).unwrap();
}
