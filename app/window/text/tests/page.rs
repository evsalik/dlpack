//! The places of every piece of text against those of the 1.3.x page, measured in Chrome (`page/*.json`: the
//! model's blocks, and for every stretch of words its left and right edge, the middle of its line, its colour,
//! its font and whether it could be selected).
//! Where a link is a button (a plate, or words with an arrow), its stretches were changed by hand to where the
//! window now puts them: the page drew underlined words.

use std::collections::HashMap;

use dlpack_kit::{ARCHIVO_400, ARCHIVO_500, ARCHIVO_600, Type};
use dlpack_model::flow::{Block, NewsView, Piece, Say, SayKind, TextPanel};
use dlpack_text::{Ink, Measure, lay_out};
use harfrust::{FontRef, ShaperData, UnicodeBuffer};

/// Measures with the kit's own font files.
struct Fonts(HashMap<&'static str, Vec<u8>>);

impl Fonts {
    fn new() -> Self {
        let read = |file: &str| {
            let path = format!("{}/../kit/fonts/{file}", env!("CARGO_MANIFEST_DIR"));
            std::fs::read(path).expect("the kit's font")
        };
        Fonts(HashMap::from([
            (ARCHIVO_400, read("archivo-400.ttf")),
            (ARCHIVO_500, read("archivo-500.ttf")),
            (ARCHIVO_600, read("archivo-600.ttf")),
        ]))
    }
}

impl Measure for Fonts {
    fn width(&self, words: &str, ty: Type) -> f32 {
        let font = FontRef::new(&self.0[ty.family]).expect("a font");
        let data = ShaperData::new(&font);
        let mut buffer = UnicodeBuffer::new();
        buffer.push_str(words);
        buffer.guess_segment_properties();
        let shaped = data.shaper(&font).build().shape(buffer, &[]);
        let sum: i32 = shaped.glyph_positions().iter().map(|p| p.x_advance).sum();
        sum as f32 * ty.size / 1000.0
    }
}

/// Words, left, right, middle, colour, font, can be selected.
type Words = (String, f32, f32, f32, String, String, bool);

#[derive(serde::Deserialize)]
struct Page {
    panel: TextPanel,
    height: f32,
    /// How far the list of versions was scrolled.
    #[serde(default)]
    scroll: f32,
    runs: Vec<Words>,
}

fn font(ty: Type) -> String {
    let weight = ty.family.rsplit(' ').next().expect("a weight");
    format!("{}px {weight}", ty.size)
}

fn check(name: &str, json: &str) {
    let page: Page = serde_json::from_str(json).expect(name);
    let fonts = Fonts::new();
    let mut laid = lay_out(&fonts, &page.panel.blocks);
    assert_eq!(laid.height, page.height, "{name}: the height");
    if let Some(log) = laid.log.take() {
        assert_eq!(log.opens_at, page.scroll, "{name}: where the versions open");
        laid.runs.extend(log.runs.into_iter().map(|mut r| {
            r.y += log.top - page.scroll;
            r
        }));
    }
    let mut letters = 0;
    for (words, left, right, middle, ink, face, selectable) in &page.runs {
        letters += words.chars().filter(|c| !c.is_whitespace()).count();
        let near = |a: f32, b: f32| (a - b).abs() < 0.8;
        let found = laid.runs.iter().any(|r| {
            let on_line = (r.y + r.style.ty.line / 2.0 - middle).abs() <= 1.0;
            let colour = match r.style.ink {
                Ink::Ink => "ink",
                Ink::Mid | Ink::Past => "mid",
                Ink::Accent => "accent",
                Ink::Warning => "warning",
            };
            // the page let links in a list be selected with the text around them, but not with the pointer
            let same = colour == ink
                && font(r.style.ty) == *face
                && (r.style.selectable == *selectable || r.style.link.is_some());
            on_line
                && same
                && r.words.match_indices(words.as_str()).any(|(at, _)| {
                    let from = r.x + fonts.width(&r.words[..at], r.style.ty);
                    near(from, *left) && near(from + fonts.width(words, r.style.ty), *right)
                })
        });
        if !found {
            let there: Vec<String> = laid
                .runs
                .iter()
                .map(|r| {
                    format!(
                        "{:?} {:.2} {:.2} {} {:?}",
                        r.words,
                        r.x,
                        r.x + r.width,
                        r.y,
                        r.style.ink
                    )
                })
                .collect();
            panic!(
                "{name}: not as on the page: {words:?} {left} {right} {middle} {ink} {face}\n{}",
                there.join("\n")
            );
        }
    }
    let mine = laid.runs.iter().flat_map(|r| r.words.chars());
    assert_eq!(
        mine.filter(|c| !c.is_whitespace()).count(),
        letters,
        "{name}: every letter once"
    );
}

/// Said after an undo, held together as one piece or not. The page has it on one line of 384 px: it is 383.97 px as
/// one text, but 384.42 px when its words are added up. GPUI on Linux measures 384.42 px for the whole line, since
/// it moves no letter closer to a space, so pictures made there have a second line.
#[test]
fn a_line_that_just_fits() {
    let words = "Deadlock was updated since, so the game's own gameinfo.gi stays.";
    for piece in [Piece::text(words), Piece::One(vec![Piece::text(words)])] {
        let block = Block::Say(Say::new("Stays", vec![piece]));
        let laid = lay_out(&Fonts::new(), &[block]);
        assert_eq!(laid.runs[1].words, words);
        assert_eq!(laid.height, 28.0);
    }
}

/// After a removal the line under Steam's link is grey. The ways back have their colour.
#[test]
fn what_steams_check_does_is_grey() {
    let line = || Piece::Line(vec![Piece::text("Steam puts changed game files back.")]);
    let ink = |body: Vec<Piece>| {
        let block = Block::Say(Say::new("Optional", body).kind(SayKind::Ways));
        let laid = lay_out(&Fonts::new(), &[block]);
        laid.runs.last().expect("the line").style.ink
    };
    assert_eq!(ink(vec![Piece::text("Steam is checking now."), line()]), Ink::Mid);
    assert_eq!(ink(vec![line()]), Ink::Ink);
}

/// The word that warns never looks like "New".
#[test]
fn the_word_that_warns_has_an_ink_of_its_own() {
    let words = |block: Block, ink: Ink| -> Vec<String> {
        let runs = lay_out(&Fonts::new(), &[block]).runs;
        runs.into_iter()
            .filter(|r| r.style.ink == ink)
            .map(|r| r.words)
            .collect()
    };
    let value = vec![
        Piece::strong("3500"),
        Piece::Warn("Barely playable".into()),
        Piece::text("behind it"),
    ];
    let line = Block::Say(Say::new("Draw distance", value));
    let news = Block::News(NewsView {
        name: "HUD++".into(),
        new: true,
        ..NewsView::default()
    });
    assert_eq!(words(line.clone(), Ink::Warning), ["Barely playable"]);
    assert!(words(line, Ink::Accent).is_empty());
    assert_eq!(words(news.clone(), Ink::Accent), ["New"]);
    assert!(words(news, Ink::Warning).is_empty());
}

macro_rules! pages {
    ($($test:ident $file:literal;)*) => {$(
        #[test]
        fn $test() {
            check($file, include_str!(concat!("page/", $file, ".json")));
        }
    )*};
}

pages! {
    full_list_with_changes "full-changes";
    full_list_first_install "full-first";
    full_list_nothing_to_change "full-same";
    full_list_new_pack "full-newpack";
    full_list_many_changes "full-many";
    full_list_after_a_pasted_setup "full-after-paste";
    plan "plan";
    plan_with_more_picks "plan-mine";
    plan_after_everything_recommended "plan-reset";
    paste "paste";
    paste_with_an_empty_clipboard "paste-none";
    paste_used "paste-used";
    paste_cut_off "paste-broken";
    paste_already_picked "paste-same";
    whats_new "changes";
    whats_new_in_one_version "changes-one";
    whats_new_with_a_new_mod "changes-new";
    news_after_an_update "news";
    versions_with_a_new_pack "about";
    versions_with_longer_notes "about-long";
    all_versions "about-older";
    versions_after_a_damaged_download "about-failed";
    versions_with_a_new_app "about-app";
    versions_nothing_newer "about-current";
    versions_with_the_ways_back "about-back";
    versions_out_of_the_start_menu "about-out";
}

/// Lines of one list stand 6 px further apart under or over a plate, 8 between two plates, and two plates side by
/// side are 8 apart.
#[test]
fn plates_keep_their_distance() {
    use dlpack_model::flow::Link;
    let fonts = Fonts::new();
    let say = |body| {
        lay_out(
            &fonts,
            &[Block::Say(Say::new("Go back", body).kind(SayKind::Ways))],
        )
    };
    let tops = |body| {
        let mut tops: Vec<f32> = say(body).runs.iter().map(|r| r.y).collect();
        tops.sort_by(f32::total_cmp);
        tops.dedup();
        tops.windows(2).map(|w| w[1] - w[0]).collect::<Vec<_>>()
    };
    let words = || Piece::Line(vec![Piece::text("some words")]);
    let plate = || Piece::Line(vec![Piece::link(Link::Out, "Remove everything")]);
    // the first of them is the label's line
    assert_eq!(tops(vec![words(), words()]), [20.0]);
    assert_eq!(tops(vec![words(), plate()]), [26.0]);
    assert_eq!(tops(vec![plate(), words()]), [26.0]);
    assert_eq!(tops(vec![plate(), plate()]), [28.0]);
    let laid = say(vec![
        Piece::link(Link::Backup, "Open folder"),
        Piece::link(Link::Tidy, "Clean up"),
    ]);
    let links: Vec<_> = laid.runs.iter().filter(|r| r.style.link.is_some()).collect();
    assert_eq!(links[1].x - (links[0].x + links[0].width), 8.0);
}
