//! Replacing a running program, for real: this test program is both the old version and the new one. It runs on
//! Linux and, cross-compiled, on Windows.
use dlpack_shell::update::{self, SwapError};
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

fn main() {
    let args: Vec<OsString> = std::env::args_os().skip(1).collect();
    // started as the new version
    if let Some(i) = args.iter().position(|a| a == update::DRAWN_FLAG) {
        return new_version(Path::new(&args[i + 1]));
    }
    // started as the old version, which replaces itself while it runs
    if let Ok(new) = std::env::var("DLP_SWAP_NEW") {
        return old_version(Path::new(&new));
    }
    if args.iter().any(|a| a == "--list") {
        return;
    }
    tidy_removes_only_what_updates_left();
    case("ok", "ok");
    case("exit", "Start: It closed before its window was up.");
    case("hang", "Start: Its window did not come up.");
    case("wrong", "Start: It calls itself 6.0.0.");
    case("nothing", "Place: ");
    println!("swap: all passed");
}

fn new_version(drawn: &Path) {
    match std::env::var("DLP_SWAP_AS").unwrap_or_default().as_str() {
        "exit" => {}
        "hang" => std::thread::sleep(Duration::from_secs(60)),
        "wrong" => {
            update::drawn(drawn, "6.0.0");
            std::thread::sleep(Duration::from_secs(60));
        }
        _ => update::drawn(drawn, "7.0.1"),
    }
}

fn old_version(new: &Path) {
    let exe = std::env::current_exe().unwrap();
    let dir = exe.parent().unwrap();
    let drawn = dir.join("drawn");
    let args = update::restart_args(&[], &drawn, Some((10, 20)));
    let new = if std::env::var("DLP_SWAP_AS").is_ok_and(|v| v == "nothing") {
        dir.join("not-there")
    } else {
        new.to_path_buf()
    };
    // long enough for the first start of a fresh copy on a busy Windows PC
    let wait = Duration::from_secs(10);
    let said = match update::swap_and_start(&exe, &new, &args, &drawn, "7.0.1", wait) {
        Ok(()) => "ok".to_string(),
        Err(SwapError::Start(w)) => format!("Start: {w}"),
        Err(SwapError::Place(w)) => format!("Place: {w}"),
    };
    std::fs::write(dir.join("result"), said).unwrap();
}

fn temp(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("dlp swap {} {tag}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn case(tag: &str, expected: &str) {
    let dir = temp(tag);
    let me = std::env::current_exe().unwrap();
    let suffix = if cfg!(windows) { ".exe" } else { "" };
    let program = dir.join(format!("DeadlockPack{suffix}"));
    std::fs::copy(&me, &program).unwrap();
    let original = std::fs::read(&program).unwrap();
    // the new version: the same program with a tail that tells them apart
    let new = dir.join("downloaded.bin");
    let mut bytes = original.clone();
    bytes.extend_from_slice(b"new version");
    std::fs::write(&new, &bytes).unwrap();
    let mut command = Command::new(&program);
    command.env("DLP_SWAP_NEW", &new).env("DLP_SWAP_AS", tag);
    let status = loop {
        match command.status() {
            // another thread of this test still had the copy open for a moment
            Err(e) if e.kind() == std::io::ErrorKind::ExecutableFileBusy => {
                std::thread::sleep(Duration::from_millis(50))
            }
            other => break other.unwrap(),
        }
    };
    assert!(status.success(), "{tag}");
    let said = std::fs::read_to_string(dir.join("result")).unwrap();
    assert!(said.starts_with(expected), "{tag}: {said}");
    let now = std::fs::read(&program).unwrap();
    assert!(
        now == if tag == "ok" { bytes } else { original },
        "{tag}: the wrong program is in place"
    );
    // an update leaves the old program beside the new one: it was still running when it was replaced
    if tag == "ok" {
        let old = std::fs::read_dir(&dir)
            .unwrap()
            .map(|e| e.unwrap().path())
            .find(|p| p.extension().is_some_and(|x| x == "old"))
            .expect("the old program");
        assert!(std::fs::read(old).unwrap() == std::fs::read(&me).unwrap());
    }
    // what an update leaves beside the program goes at the next start
    let leftovers = || {
        update::tidy(&update::Store::new(dir.join("store")), &program);
        let mut left: Vec<String> = std::fs::read_dir(&dir)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .filter(|n| n.ends_with(".old") || n.ends_with(".new"))
            .collect();
        left.sort();
        left
    };
    // Windows can hold on to a program for a moment after it has ended
    let mut left = leftovers();
    for _ in 0..50 {
        if left.is_empty() {
            break;
        }
        std::thread::sleep(Duration::from_millis(100));
        left = leftovers();
    }
    assert!(left.is_empty(), "{tag}: {left:?}");
    println!("swap {tag}: {said}");
    let _ = std::fs::remove_dir_all(&dir);
}

fn tidy_removes_only_what_updates_left() {
    let dir = temp("tidy");
    for name in [
        "DeadlockPack.12.old",
        "DeadlockPack.9.new",
        "DeadlockPack.old",
        "notes.12.old",
        "DeadlockPack.x.old",
    ] {
        std::fs::write(dir.join(name), "x").unwrap();
    }
    update::tidy(
        &update::Store::new(dir.join("store")),
        &dir.join("DeadlockPack.exe"),
    );
    let mut left: Vec<String> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    left.sort();
    assert_eq!(left, ["DeadlockPack.old", "DeadlockPack.x.old", "notes.12.old"]);
}
