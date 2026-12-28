//! Deadlock Pack, the app's window. `args.rs` lists the command line.
#![cfg_attr(windows, windows_subsystem = "windows")]

use std::sync::Arc;

use dlpack_engine::{Engine, marks};
use dlpack_model::View;
use dlpack_shell::language;
use dlpack_window::Args;
use dlpack_words::Lang;

fn main() {
    let began = std::time::Instant::now();
    let mut args = Args::read(std::env::args_os().skip(1));
    if let Some(file) = &args.marks {
        marks::open(file, began);
    }
    let store = dlpack_shell::store(args.start.options.sandbox.as_deref());
    let lang = args.lang.as_deref().and_then(Lang::from_code);
    dlpack_words::set(lang.unwrap_or_else(|| language::at_start(store.as_ref().map(|s| s.dir.as_path()))));
    if let Some(file) = &args.view {
        let view = std::fs::read_to_string(file).map_err(|e| e.to_string());
        let view = view.and_then(|text| serde_json::from_str::<View>(&text).map_err(|e| e.to_string()));
        match view {
            Ok(view) => dlpack_window::run(args, None, view),
            Err(why) => {
                eprintln!("{}: {why}", file.display());
                std::process::exit(2);
            }
        }
        return;
    }
    let engine = Arc::new(Engine::new(std::mem::take(&mut args.start)));
    marks::mark("engine made");
    // a version downloaded last time takes over before there is a window
    if engine.start_waiting_update() {
        return;
    }
    marks::mark("waiting update looked at");
    engine.read_ahead();
    dlpack_window::run(args, Some(engine), View::default());
}
