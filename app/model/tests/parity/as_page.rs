//! What the model shows, said the way the page said it, for the runs of the page: it had no switch "Only my
//! changes", and the changes from recommended were a panel of their own, two lists of lines with a link under
//! each. The names and values are the model's. What each change costs, the categories and "Take me there" are
//! new; `tests/only_changes.rs` has those. The page named what is recommended behind each value: `about` has it.

use dlpack_model::Model;
use serde_json::{Value, json};

/// The page left an empty panel standing where nothing was left to list. The window shows the whole list then: the
/// runs put it back where the page was, once they have seen that it did.
#[allow(dead_code)] // the harnesses whose runs hold that panel
pub fn stood_empty(main: &Value) -> bool {
    main["panel"]["panel"] == "plan" && main["panel"]["blocks"].as_array().is_some_and(Vec::is_empty)
}

/// The window keeps what stays of "Full list" behind "Show it". The page did not: the runs look at it shown.
pub fn shown(model: &Model) -> Model {
    let mut model = model.clone();
    model.flow.full.shown = true;
    model
}

/// `about`: where a name stands in the pack, and what is recommended for one that is a row of settings.
/// Everything else is a mod, switched on or off.
pub type About<'a> = &'a dyn Fn(&str) -> (usize, Option<String>);

/// [`About`] from the model's pack.
pub fn about(model: &Model, name: &str) -> (usize, Option<String>) {
    let p = &model.pack;
    match p.settings.iter().enumerate().find(|(_, d)| d.name == name) {
        Some((n, d)) => (n, Some(p.rec_label(&d.id))),
        None => {
            let n = p.mods.iter().position(|m| m.name == name);
            (n.map_or(usize::MAX, |n| p.settings.len() + n), None)
        }
    }
}

pub fn as_page(main: &mut Value, about: About) {
    // the page offered Install all the same where there was nothing to do
    if let Some(button) = main.get_mut("button").and_then(Value::as_object_mut)
        && button.remove("again").is_some()
    {
        button["label"] = json!("Install");
    }
    let plan = main["panel"]["panel"] == "plan";
    if let Some(tabs) = main.get_mut("tabs").and_then(Value::as_array_mut)
        && plan
    {
        // no tab was lit for that panel
        for tab in tabs.iter_mut().filter(|t| t["panel"] == "full") {
            tab["open"] = json!(false);
        }
    }
    let Some(blocks) = main.pointer_mut("/panel/blocks").and_then(Value::as_array_mut) else {
        return;
    };
    blocks.retain(|b| b.get("mine").is_none() && !newer_line(b));
    // the page had what stays out in the open: the runs look with it shown
    for lead in blocks.iter_mut().filter_map(|b| b.get_mut("lead")) {
        if lead.pointer("/link/act").is_some_and(|act| act == "rest") {
            lead.as_object_mut().expect("a heading").remove("link");
        }
    }
    hideout_on_the_map(blocks);
    if plan {
        *blocks = lists(blocks, about);
    }
}

/// The lines on the finished screen that the page did not have: what shows that the pack works, and what may hide the
/// gain. `tests/page/finished.rs` has those.
fn newer_line(block: &Value) -> bool {
    let text = block.pointer("/facts/parts/0/0/text").and_then(Value::as_str);
    text.is_some_and(|t| {
        ["Start Deadlock as usual.", "VSync ", "Your FPS limit of "]
            .iter()
            .any(|start| t.starts_with(start))
    })
}

/// The page had the Hideout fix among the map's rows, the window lists it with the must-have fixes.
/// `tests/kinds.rs` has that.
fn hideout_on_the_map(blocks: &mut Vec<Value>) {
    const NAME: &str = "Hideout fix";
    let named = |name: &str, b: &Value| b["say"]["name"] == name;
    let Some(at) = blocks.iter().position(|b| named("Must-have fixes", b)) else {
        return;
    };
    let Some(line) = blocks[at]["say"]["body"][0]["text"].as_str() else {
        return;
    };
    let mut names: Vec<&str> = line.split(", ").collect();
    let Some(n) = names.iter().position(|n| *n == NAME) else {
        return;
    };
    names.remove(n);
    let rest = names.join(", ");
    if rest.is_empty() {
        blocks.remove(at);
    } else {
        blocks[at]["say"]["body"][0]["text"] = json!(rest);
    }
    // where nothing else of the map stays, the page still had its line, behind those of the mods
    if !blocks.iter().any(|b| named("Map", b)) {
        let kinds = ["More FPS", "Must-have fixes", "Quality of life"];
        let after = blocks.iter().rposition(|b| kinds.iter().any(|k| named(k, b)));
        let empty = json!({ "say": { "name": "Map", "body": [], "kind": "plain" } });
        blocks.insert(after.map_or(at, |n| n + 1), empty);
    }
    let map = blocks.iter_mut().find(|b| named("Map", b));
    let body = map
        .and_then(|b| b["say"]["body"].as_array_mut())
        .expect("the map's line");
    // the chips of the rows stand before the line of the tab's mods
    let end = body
        .iter()
        .position(|x| x["chip"]["line"] == true)
        .unwrap_or(body.len());
    let chip = json!({ "chip": { "line": false, "from": false,
        "pieces": [{ "text": format!("{NAME} ") }, { "strong": "On" }] } });
    body.insert(end, chip);
}

fn lists(blocks: &[Value], about: About) -> Vec<Value> {
    let mut out = Vec::new();
    let mut values: Vec<(String, String)> = Vec::new();
    for block in blocks {
        let Some(body) = block.pointer("/say/body").and_then(Value::as_array) else {
            continue;
        };
        for piece in body {
            if let Some(pieces) = piece.pointer("/chip/pieces") {
                let name = pieces[0]["text"].as_str().expect("a name").trim_end();
                let now = pieces[1]["strong"].as_str().expect("a value");
                values.push((name.to_string(), now.to_string()));
            } else if let Some(link) = piece.get("link") {
                let (name, kind) = if link["act"] == "undo" {
                    ("Your old picks", "past")
                } else {
                    ("Your picks", "plain")
                };
                let mut link = link.clone();
                if link["act"] == "reset" {
                    link["label"] = json!("Use everything recommended");
                }
                let mut body = lines(std::mem::take(&mut values), about);
                body.push(json!({ "link": link }));
                out.push(json!({ "say": { "name": name, "body": body, "kind": kind } }));
            }
        }
    }
    out
}

/// The page listed by the pack's order, not by category. A row of settings has a line of its own; the mods that
/// are off share one, and those that are on.
fn lines(mut values: Vec<(String, String)>, about: About) -> Vec<Value> {
    values.sort_by_key(|(name, _)| about(name).0);
    let chip = |pieces: Value| json!({ "chip": { "line": true, "from": false, "pieces": pieces } });
    let mut out = Vec::new();
    let (mut off, mut on) = (Vec::new(), Vec::new());
    for (name, now) in values {
        if let Some(rec) = about(&name).1 {
            out.push(chip(json!([
                { "text": format!("{name} ") },
                { "strong": now },
                { "text": ", recommended " },
                { "strong": rec }
            ])));
        } else if now == "Off" {
            off.push(name);
        } else {
            on.push(name);
        }
    }
    for (word, names) in [("Off ", off), ("On ", on)] {
        if !names.is_empty() {
            out.push(chip(json!([{ "text": word }, { "strong": names.join(", ") }])));
        }
    }
    out
}
