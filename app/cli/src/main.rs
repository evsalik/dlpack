//! dlp-plan: plans an install for a prepared PC and writes what the plan would do. It reads the game, Steam and
//! pack folders and writes only into --out, unless --install is given: then it installs, and only on a fake PC (see
//! install.rs). It is the app's side of the comparison with Install.ps1.
mod choices;
mod install;
mod report;

use dlpack_core::env::{Cpu, Env};
use dlpack_core::state::{self, Window};
use dlpack_core::{context, plan, ps};
use serde_json::Value;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

const USAGE: &str = "dlp-plan --pack <dir> --game <dir> --env <env.json> --choices <choices.json> --out <dir> \
[--install [--log <file>] [--sabotage <file>] [--no-wait] [--ps7] [--fail-at <n>] [--fail-step <name[:path]>] \
[--real-game-check]]";

fn read_json(path: &Path) -> Result<Value, String> {
    let text = ps::read_text(path).ok_or_else(|| format!("Cannot read {}", path.display()))?;
    serde_json::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))
}

fn read_env(path: &Path, pack_dir: &Path) -> Result<Env, String> {
    let v = read_json(path)?;
    let text = |v: &Value, k: &str| v.get(k).and_then(Value::as_str).map(str::to_string);
    let strings = |k: &str| {
        v.get(k)
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .map(str::to_string)
            .collect::<Vec<_>>()
    };
    Ok(Env {
        pack_dir: pack_dir.into(),
        backup_root: text(&v, "backupRoot").unwrap_or_default().into(),
        steam_path: text(&v, "steamPath").map(PathBuf::from),
        gpu_ids: strings("gpuIds"),
        cpu: v.get("cpu").filter(|c| !c.is_null()).map(|c| Cpu {
            manufacturer: text(c, "manufacturer").unwrap_or_default(),
            name: text(c, "name").unwrap_or_default(),
        }),
        game_running: v.get("gameRunning").and_then(Value::as_bool).unwrap_or(false),
        sol_cache_dirs: strings("solCacheDirs").into_iter().map(PathBuf::from).collect(),
        temp_dir: text(&v, "tempDir").unwrap_or_default().into(),
    })
}

fn run() -> Result<(), String> {
    let mut args = std::env::args_os().skip(1);
    let mut paths: HashMap<String, PathBuf> = HashMap::new();
    let mut want_install = false;
    let mut test = install::Test::default();
    while let Some(a) = args.next() {
        let a = a.to_string_lossy().into_owned();
        match a.as_str() {
            "--install" => want_install = true,
            "--no-wait" => test.no_wait = true,
            "--ps7" => test.ps7 = true,
            "--real-game-check" => test.real_game_check = true,
            "--log" => test.log = Some(args.next().ok_or(USAGE)?.into()),
            "--sabotage" => test.sabotage = Some(args.next().ok_or(USAGE)?.into()),
            "--fail-at" => test.fail_at.push(
                args.next()
                    .and_then(|v| v.to_string_lossy().parse().ok())
                    .ok_or(USAGE)?,
            ),
            "--fail-step" => test
                .fail_step
                .push(args.next().ok_or(USAGE)?.to_string_lossy().into_owned()),
            "--pack" | "--game" | "--env" | "--choices" | "--out" => {
                let value = args.next().ok_or(USAGE)?;
                paths.insert(a, value.into());
            }
            _ => return Err(USAGE.into()),
        }
    }
    let path = |k: &str| {
        paths
            .get(k)
            .map(PathBuf::as_path)
            .ok_or_else(|| USAGE.to_string())
    };
    let (pack, game, out) = (path("--pack")?, path("--game")?, path("--out")?);
    let env = read_env(path("--env")?, pack)?;
    let picked = read_json(path("--choices")?)?;

    let manifest = context::load_manifest(pack)?;
    if !context::is_game_folder(game) {
        return Err(format!("{} is not a Deadlock folder", game.display()));
    }
    let ctx = context::read(game, &manifest, &env);
    let mut window = Window::new(&ctx, &manifest, pack);
    let defaults = report::defaults(&window, &manifest);
    choices::apply(&mut window, &manifest, &picked);
    let state = window.state(&manifest)?;
    let plan = plan::build(&ctx, &manifest, &state, &env);
    let tags = state::tags(&ctx, &window, &plan);

    let result = report::result(&ctx, &manifest, &env, &plan, defaults, &tags);
    let write =
        |name: &str, bytes: &[u8]| std::fs::write(out.join(name), bytes).map_err(|e| format!("{name}: {e}"));
    write(
        "result.json",
        serde_json::to_string_pretty(&result)
            .map_err(|e| e.to_string())?
            .as_bytes(),
    )?;
    write("gameinfo.gi", plan.gameinfo.as_bytes())?;
    write("video.txt", plan.video.as_bytes())?;
    write("autoexec.cfg", plan.autoexec.as_bytes())?;
    if want_install {
        install::run(&ctx, &manifest, &plan, &env, game, out, test)?;
    }
    Ok(())
}

fn main() {
    if let Err(e) = run() {
        eprintln!("{e}");
        std::process::exit(1);
    }
}
