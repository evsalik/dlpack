//! `--install`: really installs, on a fake PC only. It writes outcome.json (what the window would show) and
//! events.json (the status line and progress bar), for the comparison with Install.ps1.
use dlpack_core::context::Context;
use dlpack_core::download::{Downloader, HttpDownloader, Response};
use dlpack_core::env::Env;
use dlpack_core::install::{self, Event, Options, Outcome, StopReason};
use dlpack_core::plan::Plan;
use dlpack_core::ps;
use serde_json::{Value, json};
use std::cell::{Cell, RefCell};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// The file the test harness puts at the top of the folder it builds its fake PCs in.
const MARKER: &str = ".oracle-sandbox";

/// What the tests can ask for besides the install itself.
#[derive(Default)]
pub struct Test {
    pub log: Option<PathBuf>,
    pub sabotage: Option<PathBuf>,
    pub no_wait: bool,
    /// Do as the script does in PowerShell 7 (the records, a download cut short, a file that cannot be read).
    pub ps7: bool,
    /// Ask this PC's process list whether the game runs, as the app does, instead of taking it from the env file.
    pub real_game_check: bool,
    /// Fail the Nth step that changes the disk.
    pub fail_at: Vec<usize>,
    /// Fail the first step of this name whose path holds this text: "copy:gameinfo.gi".
    pub fail_step: Vec<String>,
}

/// The path with links resolved; what does not exist yet is added to its nearest folder that does.
fn resolve(path: &Path) -> Result<PathBuf, String> {
    let full = std::path::absolute(path).map_err(|e| format!("{}: {e}", path.display()))?;
    if full.components().any(|c| c == std::path::Component::ParentDir) {
        return Err(format!("{} has a \"..\" in it", path.display()));
    }
    let mut at = full.as_path();
    let mut rest = Vec::new();
    loop {
        if at.symlink_metadata().is_ok() {
            let mut real = at.canonicalize().map_err(|e| format!("{}: {e}", at.display()))?;
            real.extend(rest.iter().rev());
            return Ok(real);
        }
        rest.push(
            at.file_name()
                .ok_or_else(|| format!("{} cannot be resolved", path.display()))?
                .to_owned(),
        );
        at = at
            .parent()
            .ok_or_else(|| format!("{} cannot be resolved", path.display()))?;
    }
}

/// Refuses unless everything the install may write is in the marked folder that holds the game folder.
fn guard(game: &Path, paths: &[PathBuf]) -> Result<(), String> {
    let real = resolve(game)?;
    let sandbox = real.ancestors().skip(1).find(|d| d.join(MARKER).is_file());
    let sandbox = sandbox.ok_or_else(|| {
        format!(
            "--install only works on a fake PC: {} is not inside a folder with a {MARKER} file",
            game.display()
        )
    })?;
    for p in paths {
        if !resolve(p)?.starts_with(sandbox) {
            return Err(format!(
                "--install only works on a fake PC: {} is not inside {}",
                p.display(),
                sandbox.display()
            ));
        }
    }
    Ok(())
}

struct Quick<'a> {
    inner: &'a HttpDownloader,
    no_wait: bool,
}

impl Downloader for Quick<'_> {
    fn get(&self, url: &str, from: u64) -> Result<Response<'_>, String> {
        // the tests serve the release themselves; nothing else may be fetched
        if !url.starts_with("http://127.0.0.1:") {
            return Err(format!("--install only downloads from 127.0.0.1, not {url}"));
        }
        self.inner.get(url, from)
    }
    fn pause(&self, time: Duration) {
        if !self.no_wait {
            self.inner.pause(time);
        }
    }
}

struct Action {
    at: String,
    what: String,
    path: PathBuf,
}

fn flip(path: &Path) -> std::io::Result<()> {
    let mut f = std::fs::OpenOptions::new().read(true).write(true).open(path)?;
    let at = f.metadata()?.len() / 2;
    let mut b = [0u8];
    f.seek(SeekFrom::Start(at))?;
    f.read_exact(&mut b)?;
    f.seek(SeekFrom::Start(at))?;
    f.write_all(&[b[0] ^ 1])
}

/// A path whose parts may be "*": the first entry there, by name.
fn resolve_wild(path: &Path) -> PathBuf {
    let mut at = PathBuf::new();
    for part in path.components() {
        if part.as_os_str() == "*" {
            let mut names: Vec<_> = std::fs::read_dir(&at)
                .into_iter()
                .flatten()
                .flatten()
                .map(|e| e.file_name())
                .collect();
            names.sort();
            if let Some(first) = names.into_iter().next() {
                at.push(first);
                continue;
            }
        }
        at.push(part);
    }
    at
}

/// Spoils the disk the way the case says, as the harness does on the script's side at the same moment.
fn spoil(a: &Action, running: &Cell<bool>, held: &RefCell<Vec<std::fs::File>>) -> Result<(), String> {
    let path = resolve_wild(&a.path);
    let done = match a.what.as_str() {
        // another process of the test does something now: tell it, and wait until it says it has
        "signal" => signal(&path),
        "flip" => flip(&path),
        "append" => std::fs::OpenOptions::new()
            .append(true)
            .open(&path)
            .and_then(|mut f| f.write_all(b"x")),
        "delete" => std::fs::remove_file(&path),
        "create" => std::fs::write(&path, "x"),
        "mkdir" => std::fs::create_dir_all(&path),
        "lock" => lock(&path, held),
        "game-running" => {
            running.set(true);
            Ok(())
        }
        other => return Err(format!("unknown sabotage \"{other}\"")),
    };
    done.map_err(|e| format!("sabotage {} {}: {e}", a.what, path.display()))
}

/// Creates `path` and waits until `<path>.ready` is there.
fn signal(path: &Path) -> std::io::Result<()> {
    std::fs::write(path, "go")?;
    let mut ready = path.as_os_str().to_owned();
    ready.push(".ready");
    let ready = PathBuf::from(ready);
    for _ in 0..600 {
        if ready.is_file() {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    Err(std::io::Error::other("no answer within 30 s"))
}

/// Makes a file impossible to change or delete until the harness unlocks it.
#[cfg(windows)]
fn lock(path: &Path, held: &RefCell<Vec<std::fs::File>>) -> std::io::Result<()> {
    use std::os::windows::fs::OpenOptionsExt;
    // others may read, not write or delete
    held.borrow_mut()
        .push(std::fs::OpenOptions::new().read(true).share_mode(1).open(path)?);
    Ok(())
}

#[cfg(not(windows))]
fn lock(path: &Path, _: &RefCell<Vec<std::fs::File>>) -> std::io::Result<()> {
    let status = std::process::Command::new("chattr")
        .arg("+i")
        .arg("--")
        .arg(path)
        .status()?;
    if status.success() {
        Ok(())
    } else {
        Err(std::io::Error::other("chattr +i did not work"))
    }
}

fn outcome_json(outcome: &Outcome) -> Value {
    match outcome {
        Outcome::Refused(errors) => json!({"kind": "refused", "errors": errors}),
        Outcome::Stopped(s) => json!({
            "kind": "stopped",
            "reason": match s.reason { StopReason::GameRunning => "game-running", StopReason::Download => "download", StopReason::Install => "install" },
            "title": s.title, "body": s.body, "status": s.status,
        }),
        Outcome::Finished(f) => json!({
            "kind": "finished",
            "failed": f.failed, "restored": f.restored, "error": f.error,
            "backupDir": ps::show(&f.backup_dir), "backupCount": f.backup_count,
            "checks": f.checks.iter().map(|c| json!({"name": c.name, "ok": c.ok, "detail": ps::show(&c.detail)})).collect::<Vec<_>>(),
            "restoreProblems": f.restore_problems,
            "title": f.title, "sub": f.sub, "ok": f.ok, "rows": f.rows,
            "notes": f.notes.iter().map(|n| json!({"text": n.text, "bad": n.bad})).collect::<Vec<_>>(),
            "backupText": f.backup_text, "status": f.status,
        }),
    }
}

pub fn run(
    ctx: &Context,
    manifest: &Value,
    plan: &Plan,
    env: &Env,
    game: &Path,
    out: &Path,
    test: Test,
) -> Result<(), String> {
    let mut writes: Vec<PathBuf> = vec![
        game.into(),
        env.backup_root.clone(),
        env.temp_dir.clone(),
        out.into(),
    ];
    writes.extend(env.steam_path.clone());
    writes.extend(env.sol_cache_dirs.iter().cloned());
    writes.extend(test.log.clone());
    writes.extend([
        ctx.gameinfo_path.clone(),
        ctx.video_path.clone(),
        ctx.autoexec_path.clone(),
        ctx.addons_dir.clone(),
    ]);
    writes.extend(plan.video_targets.iter().cloned());
    writes.extend(plan.carry.iter().map(|c| c.target.clone()));
    writes.extend(plan.addons.remove.iter().cloned());
    writes.extend(
        plan.addons
            .moves
            .iter()
            .flat_map(|m| [m.from.clone(), m.to.clone()]),
    );
    writes.extend(plan.map.maps.iter().map(|m| m.row.target.clone()));
    writes.extend(plan.map.own_record.clone());

    let mut actions = Vec::new();
    if let Some(path) = &test.sabotage {
        let text = ps::read_text(path).ok_or_else(|| format!("Cannot read {}", path.display()))?;
        let list: Value = serde_json::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))?;
        for a in ps::list(Some(&list)) {
            let get = |k: &str| ps::str_of(ps::prop(a, k));
            actions.push(Action {
                at: get("at"),
                what: get("do"),
                path: get("path").into(),
            });
        }
        writes.extend(
            actions
                .iter()
                .filter(|a| !a.path.as_os_str().is_empty())
                .map(|a| a.path.clone()),
        );
    }
    // empty paths are settings the fake PC does not have; they would resolve to the current folder
    if env.backup_root.as_os_str().is_empty() || env.temp_dir.as_os_str().is_empty() {
        return Err("--install needs backupRoot and tempDir in the env file".into());
    }
    guard(game, &writes)?;

    let running = Cell::new(env.game_running);
    let held = RefCell::new(Vec::new());
    let problems = RefCell::new(Vec::new());
    let steps = hooks(&test)?;

    let http = HttpDownloader;
    let downloader = Quick {
        inner: &http,
        no_wait: test.no_wait,
    };
    let game_running = game_check(&test, &running)?;
    let options = Options {
        downloader: &downloader,
        game_running: &*game_running,
        log_path: test.log.clone(),
    };
    let mut events = Vec::new();
    let mut pending: Vec<Option<Action>> = actions.into_iter().map(Some).collect();
    let mut on_event = |event: Event| {
        let (kind, text, percent) = match event {
            Event::Status(text) => ("status", text, None),
            Event::Progress { text, percent, .. } => ("progress", text, Some(percent)),
        };
        events.push(json!({"kind": kind, "text": text, "percent": percent}));
        for slot in &mut pending {
            if slot.as_ref().is_some_and(|a| text.starts_with(&a.at))
                && let Some(a) = slot.take()
                && let Err(e) = spoil(&a, &running, &held)
            {
                problems.borrow_mut().push(e);
            }
        }
    };
    let outcome = install::install(ctx, manifest, plan, env, &options, &mut on_event);
    #[cfg(feature = "test-hooks")]
    dlpack_core::install::hooks::clear();

    let mut result = outcome_json(&outcome);
    result["steps"] = json!(*steps.borrow());
    result["unused"] = json!(
        pending
            .iter()
            .flatten()
            .map(|a| format!("{} at \"{}\"", a.what, a.at))
            .collect::<Vec<_>>()
    );
    result["sabotageProblems"] = json!(*problems.borrow());
    let write = |name: &str, v: &Value| {
        let text = serde_json::to_string_pretty(v).map_err(|e| e.to_string())?;
        std::fs::write(out.join(name), text).map_err(|e| format!("{name}: {e}"))
    };
    write("outcome.json", &result)?;
    write("events.json", &Value::Array(events))
}

/// `Test-GameRunning`: from the env file and the case, or (test builds) the library's own look at the process list.
fn game_check<'a>(test: &Test, running: &'a Cell<bool>) -> Result<Box<dyn Fn() -> bool + 'a>, String> {
    if !test.real_game_check {
        return Ok(Box::new(|| running.get()));
    }
    #[cfg(feature = "test-hooks")]
    return Ok(Box::new(|| install::game_running() || running.get()));
    #[cfg(not(feature = "test-hooks"))]
    Err("this dlp-plan was built without --features test-hooks".into())
}

/// Counts the steps that change the disk and fails the ones asked for.
#[cfg(feature = "test-hooks")]
fn hooks(test: &Test) -> Result<std::rc::Rc<RefCell<Vec<String>>>, String> {
    let steps = std::rc::Rc::new(RefCell::new(Vec::new()));
    let log = steps.clone();
    let fail_at = test.fail_at.clone();
    let mut fail_step: Vec<(String, String)> = test
        .fail_step
        .iter()
        .map(|s| {
            s.split_once(':')
                .map_or((s.clone(), String::new()), |(a, b)| (a.into(), b.into()))
        })
        .collect();
    dlpack_core::install::hooks::set_powershell7(test.ps7);
    dlpack_core::install::hooks::set(move |what, path| {
        let mut log = log.borrow_mut();
        log.push(format!("{what} {}", path.display()));
        let asked = fail_step
            .iter()
            .position(|(w, p)| w == what && path.to_string_lossy().replace('\\', "/").contains(p.as_str()));
        if let Some(i) = asked {
            fail_step.remove(i);
        }
        if asked.is_some() || fail_at.contains(&log.len()) {
            return Err("Forced failure for testing.".into());
        }
        Ok(())
    });
    Ok(steps)
}

#[cfg(not(feature = "test-hooks"))]
fn hooks(test: &Test) -> Result<std::rc::Rc<RefCell<Vec<String>>>, String> {
    if test.ps7 || !test.fail_at.is_empty() || !test.fail_step.is_empty() {
        return Err("this dlp-plan was built without --features test-hooks".into());
    }
    Ok(Default::default())
}
