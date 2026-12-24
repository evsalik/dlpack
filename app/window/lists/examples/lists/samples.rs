//! Sample panels: the same files the text crate's tests hold against the 1.3.x page.

use dlpack_model::flow::{Link, TextPanel};

#[derive(serde::Deserialize)]
pub struct Sample {
    pub panel: TextPanel,
    #[serde(default)]
    pub heading: String,
    #[serde(default)]
    pub hint: String,
}

macro_rules! samples {
    ($($name:literal)*) => {
        const SAMPLES: &[(&str, &str)] =
            &[$(($name, include_str!(concat!("../../../text/tests/page/", $name, ".json")))),*];
    };
}

samples! {
    "full-changes" "full-first" "full-same" "full-newpack" "full-many"
    "plan" "plan-mine" "plan-reset"
    "paste" "paste-used" "paste-none" "paste-broken" "paste-same" "full-after-paste"
    "changes" "changes-one" "changes-new"
    "news"
    "about" "about-long" "about-older" "about-failed" "about-app" "about-current"
    "about-back" "about-out"
}

pub fn read(name: &str) -> Option<(&'static str, Sample)> {
    let (name, json) = SAMPLES.iter().find(|(n, _)| *n == name)?;
    Some((name, serde_json::from_str(json).expect(name)))
}

/// What a pasted text leads to. The real program reads it; here anything will do.
pub fn pasted(text: &str) -> &'static str {
    if text.trim().is_empty() {
        "paste-none"
    } else {
        "paste"
    }
}

/// What is shown after a press on a link, and whether the link took another's place then (`Cue::Swapped`).
pub fn after(shown: &str, link: Link) -> Option<(&'static str, bool)> {
    Some(match (shown, link) {
        ("plan-mine", Link::Reset) => ("plan-reset", true),
        ("plan-reset", Link::Undo) => ("plan-mine", true),
        ("paste", Link::Use) => ("paste-used", true),
        ("paste-used" | "full-after-paste", Link::Mine) => ("paste", true),
        ("paste" | "paste-used", Link::Leave) => ("full-changes", false),
        ("about-long", Link::Older) => ("about-older", false),
        ("about-back", Link::Menu) => ("about-out", false),
        ("about-out", Link::Menu) => ("about-back", false),
        ("news", Link::Shut) => ("full-same", false),
        _ => return None,
    })
}
