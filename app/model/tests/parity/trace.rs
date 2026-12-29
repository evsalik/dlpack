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
            let mut run = serde_json::from_str(&line).unwrap_or_else(|e| panic!("{name} in {file}: {e}"));
            without_same(&mut run);
            return run;
        }
    }
    panic!("no run {name} in {file}")
}

/// The page said "same FPS as now" beside Install. The window says nothing there, and has nothing to point at.
fn without_same(v: &mut Value) {
    match v {
        Value::Array(l) => l.iter_mut().for_each(without_same),
        Value::Object(o) => {
            if o.get("total").is_some_and(|t| t[0]["text"] == "same FPS as now") {
                o.insert("total".to_string(), Value::Array(Vec::new()));
                if let Some(tip) = o.get_mut("total_tip") {
                    *tip = Value::String(String::new());
                }
            }
            o.values_mut().for_each(without_same);
        }
        _ => {}
    }
}
