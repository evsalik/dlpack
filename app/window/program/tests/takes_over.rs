//! The real program in the place of an older version, with a real window. Without a screen (Linux with no
//! `DISPLAY`) there is nothing to try and the test says so: `xvfb-run -a cargo test --test takes_over`.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use dlpack_shell::VERSION;
use dlpack_shell::setup::MARKER;
use dlpack_shell::update::{START_WAIT, restart_args, swap_and_start};

/// A practice folder with nothing in it.
struct Practice(PathBuf);

impl Practice {
    fn new() -> Practice {
        let dir = std::env::temp_dir().join(format!("dlp-takes-over-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("pc")).unwrap();
        std::fs::write(dir.join("pc").join(MARKER), "").unwrap();
        Practice(dir)
    }
}

impl Drop for Practice {
    fn drop(&mut self) {
        // Windows keeps the file of a program until that has ended
        let began = Instant::now();
        while std::fs::remove_dir_all(&self.0).is_err() && began.elapsed() < Duration::from_secs(15) {
            std::thread::sleep(Duration::from_millis(200));
        }
    }
}

/// What every version from 1.0.0 on does with a new one, by its own code. The hardest start there is: nothing was
/// ever downloaded on this PC and there is no connection. The old version waits for a window, not for the mods.
#[test]
fn an_older_version_gives_way_to_the_window() {
    if cfg!(target_os = "linux") && std::env::var_os("DISPLAY").is_none_or(|d| d.is_empty()) {
        eprintln!("not tried: there is no screen");
        return;
    }
    let pc = Practice::new();
    let (place, up) = (pc.0.join("DeadlockPack.exe"), pc.0.join("up-1"));
    std::fs::write(&place, "the old one").unwrap();
    // the old version starts the new one in its own environment.
    // SAFETY: the only test of this file, and nothing here reads it.
    unsafe { std::env::set_var("DLP_UPDATE_SERVER", "http://127.0.0.1:9/") };
    let old_args = [
        "--sandbox".into(),
        pc.0.join("pc").into(),
        "--play".into(),
        "wait:8000;quit".into(),
    ];
    // a place no screen has: that of a window that was minimised
    let args = restart_args(&old_args, &up, Some((-32000, -32000)));
    let program = Path::new(env!("CARGO_BIN_EXE_DeadlockPack"));
    let done = swap_and_start(&place, program, &args, &up, VERSION, START_WAIT);
    assert_eq!(done, Ok(()));
    assert_eq!(std::fs::read(&place).unwrap(), std::fs::read(program).unwrap());
    assert!(!up.exists(), "the old version takes the file away");
}
