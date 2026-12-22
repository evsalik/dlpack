//! For developing away from Windows, without a window. Not part of the Windows program.
//!
//! Answers the page's requests, one JSON line each, on standard input and output. An install sends a
//! {"step": ...} line for every step before its answer.
use crate::Args;
use dlpack_core::download::HttpDownloader;
use dlpack_shell::run::{self, Step};
use dlpack_shell::setup::{Choices, Session};
use dlpack_shell::update::{self, Store, Update};
use serde_json::{Value, json};
use std::io::{BufRead, Write};
use std::path::PathBuf;

/// The update commands, as the window has them. DLP_UPDATE_SERVER names a server on this PC to ask instead of
/// GitHub; without it nothing is looked for.
fn updates(session: &mut Session, store: &Store, cmd: &str) -> Option<Result<Value, String>> {
    let version = env!("CARGO_PKG_VERSION");
    Some(Ok(match cmd {
        "about" => json!({
            "version": version,
            "appNews": update::app_news(),
            "updatedFrom": store.updated_from(version),
            "picks": null,
        }),
        "seen" => {
            store.seen(version);
            Value::Null
        }
        "check" => {
            if let Ok(server) = std::env::var("DLP_UPDATE_SERVER") {
                let net = update::Redirect {
                    inner: HttpDownloader,
                    server,
                };
                let have = update::Have {
                    app: version,
                    pack: &session.pack.version,
                    app_updates: true,
                };
                update::check(store, &net, &have, &mut |u: Update| {
                    println!("{}", json!({ "update": u }));
                });
            }
            Value::Null
        }
        "use_pack" => {
            if let Some(dir) = store.newer_pack(&session.pack.version)
                && let Err(e) = session.use_pack(&dir)
            {
                return Some(Err(e));
            }
            Value::Null
        }
        _ => return None,
    }))
}

fn answer(session: &mut Session, store: Option<&Store>, request: &Value) -> Result<Value, String> {
    let to_value = |e: serde_json::Error| e.to_string();
    let cmd = request["cmd"].as_str().unwrap_or_default();
    if let Some(store) = store
        && let Some(answer) = updates(session, store, cmd)
    {
        return answer;
    }
    match cmd {
        "setup" => serde_json::to_value(session.setup(env!("CARGO_PKG_VERSION"))).map_err(to_value),
        "install" => {
            let choices: Choices = serde_json::from_value(request["choices"].clone()).map_err(to_value)?;
            let reply = run::install(session, &choices, &mut |step: Step| {
                println!("{}", json!({ "step": step }));
            });
            serde_json::to_value(reply).map_err(to_value)
        }
        "choose" => {
            let dir = std::env::var_os("DLP_PICK").ok_or("No folder picked.")?;
            session.choose(&PathBuf::from(dir))?;
            Ok(json!(true))
        }
        other => Err(format!("unknown command {other}")),
    }
}

pub fn run(args: Args) {
    let store = match &args.pack {
        Some(_) => None,
        None => dlpack_shell::store(args.options.sandbox.as_deref()),
    };
    let pack = match args.pack {
        Some(dir) => Ok(dir),
        None => dlpack_shell::pack_dir(store.as_ref()),
    };
    let session = pack.and_then(|p| Session::new(args.options, p));
    let mut session = match session {
        Ok(s) => s,
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(1);
        }
    };
    for line in std::io::stdin().lock().lines() {
        let Ok(line) = line else { break };
        let request: Value = serde_json::from_str(&line).unwrap_or_default();
        let reply = match answer(&mut session, store.as_ref(), &request) {
            Ok(value) => json!({ "ok": value }),
            Err(e) => json!({ "error": e }),
        };
        println!("{reply}");
        let _ = std::io::stdout().flush();
    }
}
