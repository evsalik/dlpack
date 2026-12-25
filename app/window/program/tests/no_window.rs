//! The real program on a PC where its window cannot open. Always as the new version of an update: then it opens
//! no box that would wait for somebody to press a button.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use dlpack_shell::setup::MARKER;
use dlpack_shell::update::{START_WAIT, SwapError, swap_and_start};

const PROGRAM: &str = env!("CARGO_BIN_EXE_DeadlockPack");

/// A practice folder with nothing in it.
struct Practice(PathBuf);

impl Practice {
    fn new(name: &str) -> Practice {
        let dir = std::env::temp_dir().join(format!("dlp-no-window-{}-{name}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join(MARKER), "").unwrap();
        Practice(dir)
    }

    fn log(&self) -> String {
        std::fs::read_to_string(self.0.join("backup/install-log.txt")).unwrap_or_default()
    }
}

impl Drop for Practice {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn it_ends_with_a_code_of_its_own_and_the_cause_is_in_the_log() {
    let pc = Practice::new("ends");
    let up = pc.0.join("up");
    let ended = Command::new(PROGRAM)
        .arg("--sandbox")
        .arg(&pc.0)
        .arg("--drawn")
        .arg(&up)
        .env("DLP_NO_WINDOW", "graphics")
        .output()
        .unwrap();
    assert_eq!(ended.status.code(), Some(dlpack_window::NO_WINDOW), "{ended:?}");
    assert!(
        pc.log()
            .contains("could not open its window: failed to initialize graphics")
    );
    assert!(!up.exists(), "nobody may take it for a window");
}

/// What a version from 1.0.0 on does with a new one, by its own code.
#[test]
fn an_older_version_is_back_in_its_place_at_once() {
    let pc = Practice::new("back");
    let (place, up) = (pc.0.join("DeadlockPack.exe"), pc.0.join("up-1"));
    std::fs::write(&place, "the old one").unwrap();
    // the old version starts the new one in its own environment.
    // SAFETY: the other test of this file gives its program the same value, and nothing here reads it.
    unsafe { std::env::set_var("DLP_NO_WINDOW", "graphics") };
    let args = [
        "--sandbox".into(),
        pc.0.clone().into(),
        "--drawn".into(),
        up.clone().into(),
    ];
    let began = Instant::now();
    let done = swap_and_start(&place, Path::new(PROGRAM), &args, &up, "2.0.0", START_WAIT);
    assert_eq!(
        done,
        Err(SwapError::Start("It closed before its window was up.".into()))
    );
    assert!(
        began.elapsed() < START_WAIT - Duration::from_secs(5),
        "it was not waited for"
    );
    assert_eq!(std::fs::read(&place).unwrap(), b"the old one");
    assert!(pc.log().contains("failed to initialize graphics"));
}
