//! The update from 7.0.0-beta.3, for real: this test program is beta.3 (its own swap code, copied below) and the
//! app that replaces it. Also what the app then makes of what beta.3 left behind.
mod common;
use common::server::{Server, temp};
use dlpack_shell::update::{self, Have, Store, SwapError, Update};
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

const APP: &str = env!("CARGO_PKG_VERSION");
/// What app.json calls this app for beta.3 (dlp-ship --release writes it).
const BRIDGE: &str = "7.0.0-beta.4";

/// updates.json as beta.3 writes it, with a download that waits to be put in place.
fn updates_json(staged: bool) -> String {
    let app = if staged {
        format!(
            "{{\"version\":\"{BRIDGE}\",\"path\":\"app/DeadlockPack-{BRIDGE}.exe\",\"size\":1,\"sha256\":\"00\"}}"
        )
    } else {
        "null".into()
    };
    format!(
        "{{\n  \"pack\": null,\n  \"app\": {app},\n  \"bad\": [],\n  \"seen\": \"7.0.0-beta.3\",\n  \"report\": null\n}}"
    )
}

fn main() {
    let args: Vec<OsString> = std::env::args_os().skip(1).collect();
    // started as the new app: it answers as its window would
    if let Some(i) = args.iter().position(|a| a == update::DRAWN_FLAG) {
        let file = Path::new(&args[i + 1]);
        let store = Store::new(std::env::var_os("DLP_BRIDGE_STORE").unwrap().into());
        let answer = store.drawn_answer(file, APP);
        return update::drawn(file, &answer);
    }
    // started as beta.3, which replaces itself while it runs
    if let Ok(new) = std::env::var("DLP_BRIDGE_NEW") {
        return beta_3(Path::new(&new));
    }
    if args.iter().any(|a| a == "--list") {
        return;
    }
    beta_3_takes_the_new_app_and_it_starts_clean();
    what_beta_3_noted_is_not_acted_on();
    println!("bridge: all passed");
}

/// beta.3's start_new, around its swap.
fn beta_3(new: &Path) {
    let exe = std::env::current_exe().unwrap();
    let store = PathBuf::from(std::env::var_os("DLP_BRIDGE_STORE").unwrap());
    let file = store.join(format!("drawn-{}", std::process::id()));
    let args = update::restart_args(&[], &file, Some((10, 20)));
    let said = match swap_and_start(&exe, new, &args, &file, BRIDGE, Duration::from_secs(10)) {
        Ok(()) => {
            std::fs::write(store.join("updates.json"), updates_json(false)).unwrap();
            "ok".to_string()
        }
        Err(SwapError::Start(w)) => format!("Start: {w}"),
        Err(SwapError::Place(w)) => format!("Place: {w}"),
    };
    std::fs::write(exe.parent().unwrap().join("result"), said).unwrap();
}

fn beta_3_takes_the_new_app_and_it_starts_clean() {
    let dir = temp("bridge");
    let suffix = if cfg!(windows) { ".exe" } else { "" };
    let program = dir.join(format!("DeadlockPack{suffix}"));
    let me = std::env::current_exe().unwrap();
    std::fs::copy(&me, &program).unwrap();
    let mut bytes = std::fs::read(&me).unwrap();
    bytes.extend_from_slice(b"new app");
    let new = dir.join("downloaded.bin");
    std::fs::write(&new, &bytes).unwrap();
    let store = Store::new(dir.join("store"));
    std::fs::create_dir_all(&store.dir).unwrap();
    std::fs::write(store.dir.join("updates.json"), updates_json(true)).unwrap();

    let mut command = Command::new(&program);
    command
        .env("DLP_BRIDGE_NEW", &new)
        .env("DLP_BRIDGE_STORE", &store.dir);
    let status = loop {
        match command.status() {
            Err(e) if e.kind() == std::io::ErrorKind::ExecutableFileBusy => {
                std::thread::sleep(Duration::from_millis(50))
            }
            other => break other.unwrap(),
        }
    };
    assert!(status.success());
    let said = std::fs::read_to_string(dir.join("result")).unwrap();
    assert_eq!(said, "ok");
    assert!(
        std::fs::read(&program).unwrap() == bytes,
        "the new app is not in place"
    );

    // the changelog since beta.3 is shown once: the app's own entries, not beta.3's
    let from = store.updated_from(APP);
    assert_eq!(from, "7.0.0-beta.3");
    let news = update::app_news();
    assert_eq!(news[0].0, APP);
    let since: Vec<&str> = news
        .iter()
        .map(|(v, ..)| v.as_str())
        .take_while(|v| *v != from)
        .collect();
    // the program holds its four newest entries, so beta.3's own is long gone from them
    assert!(
        since.len() == 4 && since.iter().all(|v| !v.contains("beta")),
        "{since:?}"
    );
    store.seen(APP);
    assert_eq!(store.updated_from(APP), "");
    // beta.3's file is as beta.3 left it, for going back to it
    assert_eq!(
        std::fs::read_to_string(store.dir.join("updates.json")).unwrap(),
        updates_json(false)
    );
    let _ = std::fs::remove_dir_all(&dir);
}

fn what_beta_3_noted_is_not_acted_on() {
    // a download beta.3 never put in place, a version it gave up on, a problem it had not told yet
    let store = Store::new(temp("bridge notes"));
    let noted = updates_json(true)
        .replace("\"bad\": []", "\"bad\": [\"1.0.0-beta.5\"]")
        .replace("\"report\": null", "\"report\": \"old trouble\"");
    std::fs::write(store.dir.join("updates.json"), &noted).unwrap();
    assert!(store.staged_app(APP).is_none());
    let memory = store.memory();
    assert!(memory.app.is_none() && memory.bad.is_empty() && memory.report.is_none());

    // the app reads its own list only, whatever app.json says
    let server = Server::new();
    server.release("app.json", "beta", BRIDGE, b"MZ the bridge", "");
    server.release("release.json", "beta", APP, b"MZ this app", "");
    server.take_asked();
    let mut seen: Vec<Update> = Vec::new();
    let have = Have {
        app: APP,
        mods: None,
        app_updates: true,
    };
    update::check(&store, &server.net(), &have, &mut |u| seen.push(u));
    assert_eq!(seen.last().unwrap().state, "current", "{seen:?}");
    assert_eq!(server.take_asked(), ["api/release.json", "raw/release.json"]);

    // this app's own updater gets this app's version back, also while beta.3's note is still there
    assert_eq!(
        store.drawn_answer(&store.dir.join("up-12"), "1.0.0-beta.9"),
        "1.0.0-beta.9"
    );
    assert_eq!(store.drawn_answer(&store.dir.join("drawn-12"), APP), BRIDGE);
    let _ = std::fs::remove_dir_all(&store.dir);
}

/// 7.0.0-beta.3's swap_and_start, as released. Do not bring it up to date.
fn swap_and_start(
    current: &Path,
    new: &Path,
    args: &[OsString],
    drawn: &Path,
    version: &str,
    wait: Duration,
) -> Result<(), SwapError> {
    let beside = |ext: &str| {
        let mut name = current.file_stem().unwrap_or_default().to_os_string();
        name.push(format!(".{}.{ext}", std::process::id()));
        current.with_file_name(name)
    };
    let (old, incoming) = (beside("old"), beside("new"));
    let place = |e: std::io::Error| format!("The new version could not be put in the app's folder: {e}.");
    std::fs::copy(new, &incoming).map_err(|e| SwapError::Place(place(e)))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&incoming, std::fs::Permissions::from_mode(0o755));
    }
    if let Err(e) = retry(|| std::fs::rename(current, &old)) {
        let _ = std::fs::remove_file(&incoming);
        return Err(SwapError::Place(place(e)));
    }
    let back = |why: String| {
        // the new program may still hold its file for a moment after it ended
        let _ = retry(|| match std::fs::remove_file(current) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
            _ => Ok(()),
        });
        let _ = std::fs::remove_file(&incoming);
        match retry(|| std::fs::rename(&old, current)) {
            Ok(()) => why,
            Err(e) => format!("{why} The old program is at {}: {e}.", old.display()),
        }
    };
    if let Err(e) = std::fs::rename(&incoming, current) {
        return Err(SwapError::Place(back(place(e))));
    }
    let _ = std::fs::remove_file(drawn);
    let mut child = match std::process::Command::new(current).args(args).spawn() {
        Ok(child) => child,
        Err(e) => {
            return Err(SwapError::Start(back(format!(
                "Windows would not start it: {e}."
            ))));
        }
    };
    let started = Instant::now();
    let why = loop {
        if let Ok(said) = std::fs::read_to_string(drawn) {
            let _ = std::fs::remove_file(drawn);
            if said.trim() == version {
                return Ok(());
            }
            break format!("It calls itself {}.", said.trim());
        }
        let ended = !matches!(child.try_wait(), Ok(None));
        if ended || started.elapsed() > wait {
            // it may have written the file just before it ended or the time ran out
            if drawn.exists() {
                continue;
            }
            break if ended {
                "It closed before its window was up.".into()
            } else {
                "Its window did not come up.".into()
            };
        }
        std::thread::sleep(Duration::from_millis(50));
    };
    let _ = child.kill();
    let _ = child.wait();
    Err(SwapError::Start(back(why)))
}

fn retry(mut work: impl FnMut() -> std::io::Result<()>) -> std::io::Result<()> {
    let started = Instant::now();
    loop {
        match work() {
            Err(_) if started.elapsed() < Duration::from_secs(3) => {
                std::thread::sleep(Duration::from_millis(100));
            }
            result => return result,
        }
    }
}
