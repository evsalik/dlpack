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
}

pub fn read(name: &str) -> Option<(&'static str, Sample)> {
    let (name, json) = SAMPLES.iter().find(|(n, _)| *n == name)?;
    Some((name, serde_json::from_str(json).expect(name)))
}

/// What is shown after a press on a link.
pub fn after(_shown: &str, _link: Link) -> Option<&'static str> {
    None
}
