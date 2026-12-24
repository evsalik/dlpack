//! For developing away from Windows, without a window. Not part of the Windows program.
//!
//! Answers the page's requests, one JSON line each, on standard input and output; every answer names its command
//! (and the request's "id", if it had one). An install sends a {"step": ...} line for every step before its answer.
//! A fetch runs on its own and sends {"fetch": ...} lines, then {"ok":null,"cmd":"fetch"}: other requests are
//! answered meanwhile. DLP_UPDATE_SERVER names a server on this PC to ask instead of GitHub; without it nothing is
//! looked for. DLP_FETCH_DELAY_MS holds back each big download. A wait for the game runs on its own as well; a build
//! with test-server takes the game to run while the file named by DLP_GAME_RUNNING is there, and has the folder named
//! by DLP_START_MENU play the Start menu.
use crate::Args;
use dlpack_core::download::{Downloader, HttpDownloader, Response};
use dlpack_shell::back;
use dlpack_shell::run::{self, Step};
use dlpack_shell::setup::Choices;
use dlpack_shell::shortcut::StartMenu;
use dlpack_shell::trouble::{self, Places};
use dlpack_shell::update::{self, Store, Update};
use dlpack_shell::wait::{self, Waits};
use dlpack_shell::{Mods, details};
use serde_json::{Value, json};
use std::io::{BufRead, Write};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Without a server to ask, every request fails as it does without a connection.
struct Nowhere;

impl Downloader for Nowhere {
    fn get(&self, _: &str, _: u64) -> Result<Response<'_>, String> {
        Err("no server".into())
    }

    fn pause(&self, _: Duration) {}
}

fn server() -> Option<update::Redirect<HttpDownloader>> {
    let server = std::env::var("DLP_UPDATE_SERVER").ok()?;
    Some(update::Redirect {
        inner: HttpDownloader,
        server,
    })
}

/// A text file with the program's path in it, in place of a shortcut.
#[cfg(feature = "test-server")]
struct Pretend(PathBuf);

#[cfg(feature = "test-server")]
impl dlpack_shell::shortcut::Menu for Pretend {
    fn target(&self) -> Result<Option<PathBuf>, String> {
        match std::fs::read_to_string(&self.0) {
            Ok(text) => Ok(Some(text.into())),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e.to_string()),
        }
    }

    fn write(&self, exe: &std::path::Path) -> Result<(), String> {
        std::fs::write(&self.0, exe.to_string_lossy().as_bytes()).map_err(|e| e.to_string())
    }

    fn delete(&self) -> Result<(), String> {
        std::fs::remove_file(&self.0).map_err(|e| e.to_string())
    }
}

fn start_menu(mods: &Mods) -> Option<StartMenu> {
    #[cfg(feature = "test-server")]
    if let Some(dir) = std::env::var_os("DLP_START_MENU") {
        let file = PathBuf::from(dir).join("Deadlock Pack.txt");
        let exe = std::env::current_exe().ok()?;
        return Some(StartMenu::new(Box::new(Pretend(file)), exe, mods.store.clone()?));
    }
    dlpack_shell::shortcut::of_this_start(mods.store.as_ref(), mods.options.sandbox.is_some(), false)
}

fn say(line: Value) {
    let mut out = std::io::stdout().lock();
    let _ = writeln!(out, "{line}");
    let _ = out.flush();
}

/// The update commands, as the window has them.
fn updates(mods: &Mods, store: &Store, request: &Value) -> Option<Result<Value, String>> {
    Some(Ok(match request["cmd"].as_str().unwrap_or_default() {
        "about" => json!({
            "version": VERSION,
            "appNews": update::app_news(),
            "updatedFrom": store.updated_from(VERSION),
            "picks": null,
        }),
        "seen" => {
            store.seen(VERSION);
            Value::Null
        }
        "check" => {
            if let Some(net) = server() {
                let have = update::Have {
                    app: VERSION,
                    mods: mods.shown_serial(),
                    app_updates: true,
                };
                let asked = request["asked"].as_bool().unwrap_or(false);
                let at = Places::downloads(Some(store));
                update::check_with(store, &net, &have, asked, &mut |u: Update| {
                    say(json!({ "update": trouble::update(u, &at) }));
                });
            }
            Value::Null
        }
        "use_pack" => {
            if let Err(e) = mods.use_newer() {
                return Some(Err(trouble::unread(mods, &e)));
            }
            Value::Null
        }
        _ => return None,
    }))
}

fn answer(mods: &Mods, menu: Option<&StartMenu>, request: &Value) -> Result<Value, String> {
    let to_value = |e: serde_json::Error| e.to_string();
    let cmd = request["cmd"].as_str().unwrap_or_default();
    if let Some(store) = &mods.store
        && let Some(answer) = updates(mods, store, request)
    {
        return answer;
    }
    let missing = || "The mods are not here yet.".to_string();
    match cmd {
        "details" => Ok(json!(details::text(
            mods,
            request["said"].as_str().unwrap_or_default()
        ))),
        "setup" => match mods
            .with(|s| s.setup(VERSION))
            .map_err(|e| trouble::unread(mods, &e))?
        {
            Some(setup) => serde_json::to_value(setup).map_err(to_value),
            None => Ok(Value::Null),
        },
        "install" => {
            let choices: Choices = serde_json::from_value(request["choices"].clone()).map_err(to_value)?;
            let reply = mods.with(|session| {
                let reply = run::install(session, &choices, &mut |step: Step| say(json!({ "step": step })));
                if let Some(menu) = menu.filter(|_| reply.ok) {
                    menu.installed(&session.env.backup_root.join(run::LOG_NAME));
                }
                reply
            })?;
            serde_json::to_value(reply.ok_or_else(missing)?).map_err(to_value)
        }
        "start_menu" => Ok(json!(menu.and_then(StartMenu::state))),
        "set_start_menu" => match menu {
            Some(menu) => Ok(json!(menu.set(request["on"] == true)?)),
            None => Ok(Value::Null),
        },
        "going_back" => match mods.with(back::going_back)? {
            Some(ways) => serde_json::to_value(ways).map_err(to_value),
            None => Ok(Value::Null),
        },
        "undo" | "remove" => {
            let own = request["own"].as_bool().unwrap_or(true);
            let mut step = |step: Step| say(json!({ "step": step }));
            let reply = mods.with(|s| match cmd {
                "undo" => back::undo(s, &mut step),
                _ => back::remove(s, own, &mut step),
            })?;
            serde_json::to_value(reply.ok_or_else(missing)?).map_err(to_value)
        }
        "clean_backups" => {
            let names: Vec<String> = serde_json::from_value(request["names"].clone()).map_err(to_value)?;
            let done = mods.with(|s| back::clean(s, &names))?;
            serde_json::to_value(done.ok_or_else(missing)?).map_err(to_value)
        }
        "steam_check" => {
            mods.with(|s| back::steam_check(s))?.ok_or_else(missing)??;
            Ok(Value::Null)
        }
        "keep_picks" => {
            mods.with(|s| s.keep_picks(Some(&request["picks"])))?;
            Ok(Value::Null)
        }
        "choose_folder" => {
            let dir = std::env::var_os("DLP_PICK").ok_or("No folder picked.")?;
            mods.with(|s| s.choose(&PathBuf::from(dir)))?
                .ok_or_else(missing)??;
            Ok(json!(true))
        }
        "game_running" => Ok(json!(wait::game_running())),
        other => Err(format!("unknown command {other}")),
    }
}

fn fetch(mods: &Mods) {
    let delay = std::env::var("DLP_FETCH_DELAY_MS")
        .ok()
        .and_then(|v| v.parse().ok())
        .map_or(Duration::ZERO, Duration::from_millis);
    let at = Places::downloads(mods.store.as_ref());
    let mut tell = |e| say(json!({ "fetch": trouble::fetch(e, &at) }));
    match server() {
        Some(net) => mods.fetch(&net, VERSION, delay, &mut tell),
        None => mods.fetch(&Nowhere, VERSION, delay, &mut tell),
    }
}

pub fn run(args: Args) {
    let mods = Arc::new(Mods::new(args.options, args.pack));
    let waits = Arc::new(Waits::default());
    let mut threads = Vec::new();
    let menu = start_menu(&mods);
    if let Some(menu) = &menu {
        let _ = menu.started(|| run::lock().ok());
    }
    for line in std::io::stdin().lock().lines() {
        let Ok(line) = line else { break };
        let request: Value = serde_json::from_str(&line).unwrap_or_default();
        let tagged = |mut reply: Value| {
            reply["cmd"] = request["cmd"].clone();
            if !request["id"].is_null() {
                reply["id"] = request["id"].clone();
            }
            reply
        };
        if request["cmd"] == "fetch" {
            let (mods, done) = (mods.clone(), tagged(json!({ "ok": null })));
            threads.push(std::thread::spawn(move || {
                fetch(&mods);
                say(done);
            }));
            continue;
        }
        let turn = request["turn"].as_u64().unwrap_or_default();
        if request["cmd"] == "wait_for_game" {
            let (waits, mut done) = (waits.clone(), tagged(json!({ "ok": null })));
            threads.push(std::thread::spawn(move || {
                done["ok"] = json!(waits.closed(turn, wait::EVERY, &wait::game_running));
                say(done);
            }));
            continue;
        }
        if request["cmd"] == "stop_waiting" {
            waits.stop(turn);
            say(tagged(json!({ "ok": null })));
            continue;
        }
        say(tagged(match answer(&mods, menu.as_ref(), &request) {
            Ok(value) => json!({ "ok": value }),
            Err(e) => json!({ "error": e }),
        }));
    }
    waits.stop(u64::MAX);
    for thread in threads {
        let _ = thread.join();
    }
}
