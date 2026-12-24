//! One run of the page out of `tests/traces/<area>.jsonl.gz`: a line a run, `{"name": .., "world": .., "steps": ..}`.
//! See README.md there.

use flate2::read::GzDecoder;
use serde_json::Value;
use std::io::{BufRead, BufReader};

/// The run with this name. Its area is the name's first word ("start-plain" is in start.jsonl.gz).
pub fn trace(name: &str) -> Value {
    let area = name.split('-').next().unwrap_or(name);
    let file = format!("{}/tests/traces/{area}.jsonl.gz", env!("CARGO_MANIFEST_DIR"));
    let packed = std::fs::File::open(&file).unwrap_or_else(|e| panic!("{file}: {e}"));
    let start = format!("{{\"name\":\"{name}\",");
    for line in BufReader::new(GzDecoder::new(packed)).lines() {
        let line = line.unwrap_or_else(|e| panic!("{file}: {e}"));
        if line.starts_with(&start) {
            return serde_json::from_str(&line).unwrap_or_else(|e| panic!("{name} in {file}: {e}"));
        }
    }
    panic!("no run {name} in {file}")
}
