//! What the model shows, said the way the page said it, for the runs of the page: it had no switch "Only my
//! changes", and the changes from recommended were a panel of their own, two lists of lines with a link under
//! each. The words are the model's: names, values and what is recommended. What each change costs and its own
//! "Put back" are new; `tests/only_changes.rs` has those.

use serde_json::{Value, json};

/// The page left an empty panel standing where nothing was left to list. The window shows the whole list then: the
/// runs put it back where the page was, once they have seen that it did.
#[allow(dead_code)] // the harnesses whose runs hold that panel
pub fn stood_empty(main: &Value) -> bool {
    main["panel"]["panel"] == "plan" && main["panel"]["blocks"].as_array().is_some_and(Vec::is_empty)
}

/// `setting`: whether this name is a row of settings. Everything else is a mod, switched on or off.
pub fn as_page(main: &mut Value, setting: &dyn Fn(&str) -> bool) {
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
    blocks.retain(|b| b.get("mine").is_none());
    if plan {
        *blocks = lists(blocks, setting);
    }
}

fn lists(blocks: &[Value], setting: &dyn Fn(&str) -> bool) -> Vec<Value> {
    let mut out = Vec::new();
    let mut rows: Vec<&Value> = Vec::new();
    for block in blocks {
        if let Some(row) = block.get("change") {
            rows.push(row);
        } else if let Some(link) = block.get("act") {
            let past = rows.first().is_some_and(|r| r["past"] == true);
            let (name, kind) = if past {
                ("Your old picks", "past")
            } else {
                ("Your picks", "plain")
            };
            let mut link = link.clone();
            if link["act"] == "reset" {
                link["label"] = json!("Use everything recommended");
            }
            let mut body = lines(&std::mem::take(&mut rows), setting);
            body.push(json!({ "link": link }));
            out.push(json!({ "say": { "name": name, "body": body, "kind": kind } }));
        }
    }
    out
}

/// A row of settings has a line of its own; the mods that are off share one, and those that are on.
fn lines(rows: &[&Value], setting: &dyn Fn(&str) -> bool) -> Vec<Value> {
    let chip = |pieces: Value| json!({ "chip": { "line": true, "from": false, "pieces": pieces } });
    let mut out = Vec::new();
    let (mut off, mut on) = (Vec::new(), Vec::new());
    for row in rows {
        let name = row["name"].as_str().expect("a name");
        let said = row["said"].as_str().expect("words");
        let (now, rec) = said.split_once(", recommended ").expect("both");
        if setting(name) {
            let rec = match rec {
                "on" => "On",
                "off" => "Off",
                other => other,
            };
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
