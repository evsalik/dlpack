//! Windows only: the wait for the game against real programs. This test program plays the game itself, as a copy of
//! it called deadlock.exe. (With the real game open the first check here fails.)
#![cfg(windows)]
use dlpack_shell::wait::{Waits, game_running};
use std::path::Path;
use std::process::{Child, Command};
use std::time::{Duration, Instant};

const EVERY: Duration = Duration::from_millis(200);

/// Runs in the copy only: it is open for as long as the variable says.
#[test]
fn the_game() {
    if let Ok(ms) = std::env::var("DLP_PLAY_MS") {
        std::thread::sleep(Duration::from_millis(ms.parse().unwrap()));
    }
}

fn open(dir: &Path, name: &str, ms: u32) -> Child {
    let program = dir.join(name);
    if !program.exists() {
        std::fs::copy(std::env::current_exe().unwrap(), &program).unwrap();
    }
    Command::new(program)
        .args(["--exact", "the_game"])
        .env("DLP_PLAY_MS", ms.to_string())
        .spawn()
        .unwrap()
}

#[test]
fn the_wait_ends_when_the_game_is_closed() {
    let dir = std::env::temp_dir().join(format!("dlp-wait-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    assert!(!game_running());
    // this app's own name begins like the game's
    let mut app = open(&dir, "DeadlockPack.exe", 60_000);
    std::thread::sleep(Duration::from_millis(500));
    assert!(!game_running());

    for name in ["Deadlock.exe", "project8.exe"] {
        let mut game = open(&dir, name, 2500);
        std::thread::sleep(Duration::from_millis(500));
        assert!(game_running(), "{name}");
        let started = Instant::now();
        assert!(Waits::default().closed(1, EVERY, &game_running));
        assert!(matches!(game.try_wait(), Ok(Some(_))), "{name} is still open");
        let took = started.elapsed();
        assert!(
            took > Duration::from_secs(1) && took < Duration::from_secs(20),
            "{name}: {took:?}"
        );
        assert!(!game_running());
    }
    let _ = app.kill();
    let _ = app.wait();
    let _ = std::fs::remove_dir_all(&dir);
}
