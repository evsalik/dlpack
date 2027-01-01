//! The engine alone, without a window, for `tester/fuzz.py`: a second copy of a practice PC is changed the same way,
//! and the window's result is compared with it.
//!
//!     reference --sandbox <folder> --pack <folder>
//!
//! In, a line of JSON each: `{"install": <choices as Picks::for_engine gives them>}`, `{"undo": null}`,
//! `{"remove": <true: the player's own mods stay>}`. Out, the engine's answer to each.

use std::io::{BufRead, Write};
use std::path::PathBuf;

use dlpack_engine::{Engine, Start};
use serde_json::{Value, json};

fn main() {
    let mut start = Start::default();
    let mut args = std::env::args_os().skip(1);
    while let Some(arg) = args.next() {
        let value = args.next().map(PathBuf::from);
        match arg.to_string_lossy().as_ref() {
            "--sandbox" => start.options.sandbox = value,
            "--pack" => start.pack = value,
            other => panic!("unknown option {other}"),
        }
    }
    assert!(start.options.sandbox.is_some(), "give a --sandbox");
    let engine = Engine::new(start).with_game(|| false);
    for line in std::io::stdin().lock().lines().map_while(Result::ok) {
        let asked: Value = serde_json::from_str(&line).expect("a line of JSON");
        let answer = if let Some(choices) = asked.get("install") {
            engine.install(choices, &mut |_| {}).map(|r| json!(r))
        } else if asked.get("undo").is_some() {
            engine.undo(&mut |_| {}).map(|r| json!(r))
        } else if let Some(own) = asked.get("remove") {
            engine
                .remove(own.as_bool() == Some(true), &mut |_| {})
                .map(|r| json!(r))
        } else {
            Err(format!("what is {asked}?"))
        };
        let said = match answer {
            Ok(ok) => json!({ "ok": ok }),
            Err(error) => json!({ "error": error }),
        };
        let mut out = std::io::stdout().lock();
        writeln!(out, "{said}")
            .and_then(|()| out.flush())
            .expect("the answer goes out");
    }
}
