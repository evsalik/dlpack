//! Plays actions that were written down as JSON, and says after each what the window would show.
//!
//! One JSON line in, one JSON line out:
//!
//! ```text
//! {"load": <Setup>, "version": "1.3.0"}          a new model, the app's version, then Action::Load
//! {"load": <Setup>, "picks": <Picks>}            the same, with picks from before a restart
//! {"act": {"pick": {"id": "light", "value": "sol"}}}
//! {"act": "fine"}
//! ```
//!
//! The answer is `{"view": .., "effects": [..], "s": .., "was": .., "ui": .., "code": ..}`, or `{"error": ".."}` for a line
//! that could not be read or an action the model fell over. After such a fall every line gets the error until the
//! next "load", because nobody knows how far the action came.
//!
//! A third kind of line checks a view that was written down elsewhere against the types here:
//! `{"echo": {"tabs": [..], "rows": ..}}` reads it as a [`View`] (what it leaves out is as in an empty view) and
//! answers `{"view": ..}` with it written again, or the error that says what does not fit.
//!
//! `cargo run -q -p dlpack-model --example replay < steps.jsonl`

use dlpack_model::{Action, Model, Picks, Setup, View};
use serde_json::{Value, json};
use std::io::{BufRead, Write};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Mutex;

/// What the last panic said and where, for the answer line.
static FELL: Mutex<String> = Mutex::new(String::new());

fn fell() -> String {
    let said = FELL.lock().map(|t| t.clone()).unwrap_or_default();
    if said.is_empty() {
        "the model fell over".to_string()
    } else {
        said
    }
}

/// The action a line stands for. A "load" also starts the model anew.
fn read(model: &mut Model, mut request: Value) -> Result<Action, String> {
    let Some(line) = request.as_object_mut() else {
        return Err("a line is an object with \"load\" or \"act\"".to_string());
    };
    if let Some(setup) = line.remove("load") {
        let setup: Setup = serde_json::from_value(setup).map_err(|e| format!("load: {e}"))?;
        let picks: Option<Picks> = match line.remove("picks") {
            None | Some(Value::Null) => None,
            Some(picks) => Some(serde_json::from_value(picks).map_err(|e| format!("picks: {e}"))?),
        };
        *model = Model::new();
        if let Some(version) = line.get("version").and_then(Value::as_str) {
            model.pack.version = version.to_string();
        }
        return Ok(Action::Load {
            setup: Box::new(setup),
            picks: picks.map(Box::new),
        });
    }
    match line.remove("act") {
        Some(act) => serde_json::from_value(act).map_err(|e| format!("act: {e}")),
        None => Err("a line is an object with \"load\" or \"act\"".to_string()),
    }
}

/// A view from elsewhere, read with the types here and written again.
fn echo(given: Value) -> Result<Value, String> {
    let Value::Object(given) = given else {
        return Err("echo: a view is an object".to_string());
    };
    let mut whole = serde_json::to_value(View::default()).map_err(|e| e.to_string())?;
    for (key, value) in given {
        whole[key] = value;
    }
    let view: View = serde_json::from_value(whole).map_err(|e| format!("echo: {e}"))?;
    Ok(json!({ "view": view }))
}

/// The window's own state, as far as it decides what is shown.
fn ui(model: &Model) -> Value {
    let ui = &model.ui;
    json!({
        "open": ui.open,
        "group": ui.group,
        "part": ui.part,
        "telling": ui.telling,
        "refused": ui.refused,
        "met": ui.met,
        "pending": ui.pending,
    })
}

fn answer(model: &mut Model, broken: &mut bool, line: &str) -> Value {
    let mut request = match serde_json::from_str::<Value>(line) {
        Ok(request) => request,
        Err(e) => return json!({ "error": format!("not JSON: {e}") }),
    };
    if let Some(given) = request.as_object_mut().and_then(|line| line.remove("echo")) {
        return echo(given).unwrap_or_else(|e| json!({ "error": e }));
    }
    let loads = request.get("load").is_some();
    if *broken && !loads {
        return json!({ "error": "the model fell over before this line" });
    }
    let action = match read(model, request) {
        Ok(action) => action,
        Err(e) => return json!({ "error": e }),
    };
    if loads {
        *broken = false;
    }
    let played = catch_unwind(AssertUnwindSafe(|| {
        let effects = model.apply(action);
        json!({
            "view": model.view(),
            "effects": effects,
            "s": model.s,
            "was": model.was,
            "ui": ui(model),
            "code": model.share_code(),
        })
    }));
    played.unwrap_or_else(|_| {
        *broken = true;
        json!({ "error": fell() })
    })
}

fn main() {
    std::panic::set_hook(Box::new(|info| {
        if let Ok(mut said) = FELL.lock() {
            *said = info.to_string();
        }
    }));
    let (mut model, mut broken) = (Model::new(), false);
    let mut out = std::io::stdout().lock();
    for line in std::io::stdin().lock().lines() {
        let Ok(line) = line else { break };
        if line.trim().is_empty() {
            continue;
        }
        let reply = answer(&mut model, &mut broken, &line);
        if writeln!(out, "{reply}").and_then(|()| out.flush()).is_err() {
            break;
        }
    }
}
