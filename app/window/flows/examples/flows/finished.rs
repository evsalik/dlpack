//! The finished screen, with what the page of 1.3.x showed after installs of several kinds.

use dlpack_model::flow::{
    BarView, Block, ButtonView, GainView, Link, MainView, Piece, State, TextPanel, Trend,
};
use dlpack_model::view::Panel;

pub const NAMES: [&str; 12] = [
    "finished-first",
    "finished-low",
    "finished-nothing",
    "finished-settings",
    "finished-settings-up",
    "finished-off",
    "finished-mix",
    "finished-many",
    "finished-update-figure",
    "finished-update-config",
    "finished-update-plain",
    "finished-unknown",
];

const SOURCE: &str = "From CompLock's tests and our estimate for the settings, not measured on this PC";
const PACK: &str = "pack 6.5.0-beta.8";

fn bar(name: &str, word: &str, percent: f64, most: f64, about: bool) -> BarView {
    let sign = if percent < 0.0 { '\u{2212}' } else { '+' };
    let about = if about { "about " } else { "" };
    BarView {
        name: name.into(),
        word: (!word.is_empty()).then(|| word.into()),
        share: Some(percent.abs() / most),
        figure: Some(format!("{about}{sign}{}%", percent.abs())),
        less: percent < 0.0,
    }
}

fn line(name: &str, word: &str) -> BarView {
    BarView {
        name: name.into(),
        word: (!word.is_empty()).then(|| word.into()),
        ..BarView::default()
    }
}

fn new_mods() -> [BarView; 2] {
    [line("Hideout fix", "new"), line("No air move indicator", "new")]
}

/// The figure of a change: "+2.6", what brought it, its 1 % low.
fn change(figure: &str, from: &str, low: &str, bars: Vec<BarView>) -> GainView {
    let less = figure.starts_with('\u{2212}');
    let mut words = vec![Piece::text(format!("FPS from this {from}"))];
    if !low.is_empty() {
        words.extend([Piece::Break, Piece::text(format!("1% low {low}"))]);
    }
    GainView {
        trend: if less { Trend::Less } else { Trend::More },
        sign: figure.chars().take(1).collect(),
        figure: figure.chars().skip(1).collect(),
        words,
        beside: Vec::new(),
        bars,
        more: None,
        source: SOURCE.into(),
    }
}

/// An install that changed nothing for the FPS.
fn same(bars: Vec<BarView>) -> GainView {
    GainView {
        trend: Trend::Same,
        beside: vec![Piece::strong("FPS is as before")],
        bars,
        source: SOURCE.into(),
        ..GainView::default()
    }
}

/// The finished screen. `all`: what the pack gives in all, "" where the figure says it.
fn done(has: &str, mods: u32, own: u32, all: &str, gain: GainView) -> MainView {
    let mut kept = vec![vec![Piece::text(format!("{mods} mods in place"))]];
    if own > 0 {
        kept.push(vec![Piece::text(format!("Your {own} own mods kept"))]);
    }
    if !all.is_empty() {
        kept.push(vec![Piece::text(format!("About {all} the plain game"))]);
    }
    let ways = [
        (Link::Backup, "Your old files are in the backup"),
        (Link::Back, "Undo this install"),
        (Link::Again, "Change something"),
    ];
    let facts = |parts, end| Block::Facts { parts, end };
    MainView {
        state: State::Done,
        heading: "Ready to play".into(),
        sub: vec![Piece::text(format!("Your game now has {has}"))],
        button: ButtonView {
            label: "Close".into(),
            ..ButtonView::default()
        },
        panel: Some(TextPanel {
            panel: Panel::Done,
            blocks: vec![
                Block::Gain(gain),
                facts(kept, false),
                facts(
                    ways.map(|(act, words)| vec![Piece::link(act, words)]).into(),
                    true,
                ),
            ],
        }),
        ..MainView::default()
    }
}

fn first() -> GainView {
    let bars = [
        ("Settings", 15.0),
        ("Sound update cap", 9.7),
        ("HUD++", 7.9),
        ("Particle Pruning", 7.7),
        ("Brighter lighting", 2.1),
        ("Low detail map", 1.4),
    ];
    let bars = bars
        .iter()
        .map(|(name, p)| bar(name, "", *p, 15.0, *name == "Settings"));
    GainView {
        trend: Trend::More,
        sign: "+".into(),
        figure: "52".into(),
        words: vec![Piece::text("About this much more FPS than without the pack")],
        bars: bars.collect(),
        source: SOURCE.into(),
        ..GainView::default()
    }
}

pub fn view(name: &str) -> Option<MainView> {
    let with_new = |first: BarView| [vec![first], new_mods().into()].concat();
    Some(match name {
        "finished-first" => done(PACK, 17, 0, "", first()),
        // as a measured pack says it
        "finished-low" => {
            let mut gain = first();
            gain.figure = "76".into();
            gain.words
                .extend([Piece::Break, Piece::text("Slowest moments +54%")]);
            gain.source = "Measured on one PC, the mods by CompLock. Yours can differ.".into();
            done(PACK, 17, 0, "", gain)
        }
        "finished-nothing" => done(PACK, 20, 3, "+49% FPS against", same(new_mods().into())),
        "finished-settings" => {
            let bars = with_new(bar("Draw distance", "", -2.6, 15.0, true));
            done(
                PACK,
                20,
                3,
                "+45% FPS against",
                change("\u{2212}2.6", "install", "", bars),
            )
        }
        "finished-settings-up" => {
            let bars = vec![bar("Draw distance", "", 2.7, 15.0, true)];
            done(
                PACK,
                20,
                3,
                "+49% FPS against",
                change("+2.7", "install", "", bars),
            )
        }
        "finished-off" => {
            let bars = with_new(bar("HUD++", "off", -7.3, 15.0, false));
            done(
                PACK,
                19,
                3,
                "+38% FPS against",
                change("\u{2212}7.3", "install", "about \u{2212}7.5%", bars),
            )
        }
        "finished-mix" => {
            let mut bars = vec![
                bar("Sound update cap", "off", -8.8, 15.0, false),
                bar("Brighter lighting", "on", 2.1, 15.0, false),
                line("HUD++", "updated"),
            ];
            bars.extend(new_mods());
            let mut gain = change("\u{2212}6.9", "update", "about \u{2212}8.9%", bars);
            gain.more = Some("and 2 more".into());
            done("the latest mods", 20, 3, "+38% FPS against", gain)
        }
        "finished-many" => {
            let mut bars = vec![
                bar("Sound update cap", "off", -8.8, 15.0, false),
                bar("Particle Pruning", "off", -7.1, 15.0, false),
                line("HUD++", "updated"),
            ];
            bars.extend(new_mods());
            let mut gain = change("\u{2212}15", "update", "about \u{2212}14%", bars);
            gain.more = Some("and 6 more".into());
            done("the latest mods", 12, 3, "the same FPS as", gain)
        }
        "finished-update-figure" => {
            let bars = with_new(bar("HUD++", "updated", 2.6, 15.0, false));
            done(
                "HUD++ v4",
                20,
                3,
                "+49% FPS against",
                change("+2.6", "update", "about +3.1%", bars),
            )
        }
        // what the pack's config gained, with the total and its 1 % low in one line
        "finished-update-config" => {
            let bars = vec![bar("No particle limit", "", 18.0, 18.0, true)];
            let mut gain = change("+18", "update", "", bars);
            gain.source = "Measured on one PC, the mods by CompLock. Yours can differ.".into();
            let mut main = done("pack 6.7.1", 17, 3, "+76% FPS against", gain);
            if let Some(Block::Facts { parts, .. }) = main.panel.as_mut().map(|p| &mut p.blocks[1]) {
                parts[2] = vec![Piece::text(
                    "About +76% FPS compared with no pack, slowest moments +54%",
                )];
            }
            main
        }
        "finished-update-plain" => {
            let bars = with_new(line("HUD++", "updated"));
            done("HUD++ v4", 20, 3, "+49% FPS against", same(bars))
        }
        // nothing is known of the FPS, and the engine left a word: both are rare
        "finished-unknown" => {
            let bars = vec![line(
                "Resolution",
                "from 1920\u{d7}1080 to 2560\u{d7}1440 at 165 Hz",
            )];
            let mut main = done(PACK, 20, 3, "", same(bars));
            if let Some(Block::Facts { parts, .. }) = main.panel.as_mut().and_then(|p| p.blocks.last_mut()) {
                parts[0].insert(0, Piece::text("One old backup could not be deleted. "));
                parts[1].clear();
            }
            main
        }
        _ => return None,
    })
}
