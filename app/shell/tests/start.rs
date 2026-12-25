//! What must not happen on the way to the window: reading the PC starts no program.

use std::path::Path;

/// Windows' list of programs as a program of its own takes long to start. The game is looked for with
/// `dlpack_core::install::game_running`, which asks Windows itself.
#[test]
fn nothing_starts_the_list_of_programs() {
    fn look(dir: &Path, found: &mut Vec<String>) {
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                look(&path, found);
            } else if std::fs::read_to_string(&path).is_ok_and(|text| text.contains("tasklist.exe")) {
                found.push(path.display().to_string());
            }
        }
    }
    let here = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut found = Vec::new();
    for sources in ["src", "../core/src", "../engine/src"] {
        look(&here.join(sources), &mut found);
    }
    assert!(found.is_empty(), "{found:?}");
}
