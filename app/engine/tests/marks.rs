//! `--marks`: a read of the PC and an install leave their steps in the file, in the order they happen. A test target of
//! its own: the marks are of the whole program, so no other test may run beside it.
#![allow(dead_code)]

#[macro_use]
#[path = "../../shell/tests/common/mod.rs"]
mod common;
#[path = "engine/pc.rs"]
mod pc;

use dlpack_engine::marks;
use std::time::Instant;

#[test]
fn a_read_and_an_install_leave_their_steps_in_order() {
    need_pack!();
    let _turn = pc::turn();
    let pc = pc::Pc::new("marks");
    let file = pc.root.join("marks.jsonl");
    marks::mark("before anything is open: goes nowhere");
    marks::open(&file, Instant::now());
    let engine = pc.with_pack();
    let picks = engine.setup().unwrap().unwrap().choices.unwrap();
    assert!(engine.install(&picks.for_engine(), &mut |_| {}).unwrap().ok);

    let lines: Vec<serde_json::Value> = std::fs::read_to_string(&file)
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    let names: Vec<&str> = lines.iter().map(|l| l["mark"].as_str().unwrap()).collect();
    assert_eq!(
        names[..4],
        ["main", "read: session made", "read: setup", "install: begins"]
    );
    assert!(names.iter().any(|n| n.starts_with("install: step ")), "{names:?}");
    assert_eq!(names.last(), Some(&"install: done"));
    assert!(lines[0]["at"].as_f64().unwrap() > 0.0);
    let times: Vec<f64> = lines.iter().map(|l| l["ms"].as_f64().unwrap()).collect();
    assert!(times.windows(2).all(|w| w[0] <= w[1]), "{times:?}");
}
