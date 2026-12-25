//! Calls made on the page's setup-code.js (app 1.3.0), with its answers, and the same calls here. One JSON line each: a
//! pack (the calls name it by its place), or the hash of a name or a value, a write, a read, a use.
//!
//! page-calls.jsonl.gz holds every call the page's 48,814 checks of the share code made: when all answers are the same,
//! all those checks pass here too. random-calls.jsonl.gz is a small piece of the random run.
//!
//!   DLP_CALLS=<file.jsonl or .jsonl.gz>  another recording instead of the random one
use dlpack_setup_code::{Code, Mod, Pack, Problem, Row, Setup, apply, name_of, read, value_of, write};
use flate2::read::GzDecoder;
use serde_json::{Value, json};
use std::fs::File;
use std::io::{BufRead, BufReader, Read};
use std::path::Path;
use std::rc::Rc;

/// The page's setup as it is, with model.js's own rules for reading and picking a row.
#[derive(Clone)]
struct Page {
    rows: Rc<Vec<Value>>,
    s: Value,
}

/// A value as JavaScript's String() writes it.
fn text(v: &Value) -> String {
    v.as_str().map_or_else(|| v.to_string(), String::from)
}

/// What counts for `||` in JavaScript: a picked 0 counts as nothing picked.
fn truthy(v: &Value) -> bool {
    !matches!(v, Value::Null | Value::Bool(false)) && v != "" && v.as_f64() != Some(0.0)
}

impl Page {
    fn row(&self, id: &str) -> &Value {
        self.rows.iter().find(|r| r["id"] == id).unwrap()
    }
    fn is_on_now(&self, m: &Value) -> bool {
        self.s["mods"][text(m)] == true
    }
    fn raw(&self, id: &str) -> Value {
        let d = self.row(id);
        let picked = |v: &Value| if truthy(v) { v.clone() } else { d["start"].clone() };
        if let Some(see) = d["see"].as_str() {
            return picked(&self.s["see"][see]);
        }
        if d["generic"] == true {
            let off = !self.is_on_now(&d["mod"]) && !d["none"].is_null();
            return if off {
                "off".into()
            } else {
                picked(&self.s["options"][text(&d["mod"])])
            };
        }
        if !d["mod"].is_null() && !self.is_on_now(&d["mod"]) {
            return d["none"].clone();
        }
        if id == "thick" {
            picked(&self.s[id])
        } else {
            self.s[id].clone()
        }
    }
}

impl Setup for Page {
    fn value(&self, row: &str) -> String {
        text(&self.raw(row))
    }
    fn put(&mut self, id: &str, value: &str) {
        let d = self.row(id).clone();
        // the choice itself, which may be a number, or what stands there already, or the text
        let choices = d["choices"].as_array().unwrap();
        let v = choices
            .iter()
            .find(|c| text(c) == value)
            .cloned()
            .unwrap_or_else(|| {
                let now = self.raw(id);
                if text(&now) == value { now } else { value.into() }
            });
        if let Some(see) = d["see"].as_str() {
            self.s["see"][see] = v;
        } else if d["generic"] == true {
            let name = text(&d["mod"]);
            self.s["mods"][&name] = (value != "off").into();
            if value != "off" {
                self.s["options"][&name] = v;
            }
        } else if !d["mod"].is_null() {
            let on = v != d["none"];
            self.s["mods"][text(&d["mod"])] = on.into();
            if on {
                self.s[id] = v;
            }
        } else {
            self.s[id] = v;
        }
    }
    fn usable(&self, id: &str) -> bool {
        let d = self.row(id);
        let shown = d["only"].is_null() || self.s[text(&d["only"][0])] == d["only"][1];
        shown && (d["needs"] != "low" || self.s["low"] == "on")
    }
    fn is_on(&self, name: &str) -> bool {
        self.s["mods"][name] == true
    }
    fn switch(&mut self, name: &str, on: bool) {
        self.s["mods"][name] = on.into();
    }
    fn fov(&self) -> f64 {
        self.s["fov"].as_str().unwrap().parse().unwrap()
    }
    fn set_fov(&mut self, fov: f64) {
        self.s["fov"] = fov.to_string().into();
    }
}

fn pack(p: &Value) -> (Pack, Rc<Vec<Value>>) {
    let rows = p["rows"].as_array().unwrap();
    let row = |r: &Value| Row {
        id: text(&r["id"]),
        name: text(&r["name"]),
        choices: r["choices"].as_array().unwrap().iter().map(text).collect(),
        only: !r["only"].is_null(),
    };
    let one = |m: &Value| Mod {
        name: text(&m["name"]),
        is_row: m["choice"] == true,
        by_shape: !m["at"].is_null(),
    };
    let known = Pack {
        version: p["version"].as_str().unwrap_or_default().into(),
        rows: rows.iter().map(row).collect(),
        mods: p["mods"].as_array().unwrap().iter().map(one).collect(),
    };
    (known, Rc::new(rows.clone()))
}

fn told(r: &Result<Code, Problem>) -> Value {
    match r {
        Err(Problem::Missing) => "none".into(),
        Err(Problem::Broken) => "broken".into(),
        Err(Problem::Newer) => "newer".into(),
        Ok(c) => json!({ "pack": c.pack, "fov": c.fov.to_string(), "mods": c.mods, "rows": c.rows }),
    }
}

/// The first place where two answers differ.
fn difference(here: &Value, page: &Value, at: &str) -> String {
    if let (Some(a), Some(b)) = (here.as_object(), page.as_object())
        && a.keys().all(|k| b.contains_key(k))
        && let Some((k, v)) = b.iter().find(|(k, v)| a.get(*k) != Some(v))
    {
        return difference(a.get(k).unwrap_or(&Value::Null), v, &format!("{at}/{k}"));
    }
    format!("{at} is {here}, in the page {page}")
}

/// The calls of the page's own checks.
#[test]
fn every_call_of_the_checks_is_answered_the_same() {
    replay(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/page-calls.jsonl.gz"));
}

/// Random packs, setups and codes, with texts mangled as in a chat and texts right at the limits.
#[test]
fn every_random_call_is_answered_the_same() {
    let given = std::env::var("DLP_CALLS").ok();
    replay(given.as_deref().unwrap_or(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/random-calls.jsonl.gz"
    )));
}

fn replay(file: &str) {
    let open = File::open(file).unwrap();
    let plain = Path::new(file).extension().is_none_or(|e| e != "gz");
    let source: Box<dyn Read> = if plain {
        Box::new(open)
    } else {
        Box::new(GzDecoder::new(open))
    };
    let (mut packs, mut wrong) = (Vec::new(), Vec::new());
    // hashes, writes, reads, uses
    let mut count = [0; 4];
    for (n, line) in BufReader::new(source).lines().enumerate() {
        let call: Value = serde_json::from_str(&line.unwrap()).unwrap();
        if let Some(p) = call.get("pack") {
            packs.push(pack(p));
            continue;
        }
        let at = |key: &str| &packs[call[key].as_u64().unwrap() as usize];
        let range = || {
            (
                call["range"][0].as_f64().unwrap(),
                call["range"][1].as_f64().unwrap(),
            )
        };
        let setup = |rows: &Rc<Vec<Value>>| Page {
            rows: rows.clone(),
            s: call["setup"].clone(),
        };
        let (kind, is) = if let Some(name) = call["name"].as_str() {
            (0, name_of(name).into())
        } else if let Some(value) = call["value"].as_str() {
            (0, value_of(value).into())
        } else if let Some(text) = call["read"].as_str() {
            (2, told(&read(text)))
        } else if call.get("write").is_some() {
            let (pack, rows) = at("write");
            (1, write(pack, &setup(rows), range()).into())
        } else {
            let (pack, rows) = at("use");
            let is = read(call["code"].as_str().unwrap()).map(|code| {
                let u = apply(pack, &setup(rows), &code, range());
                json!({ "next": u.next.s, "unknown": u.unknown, "newer": u.newer, "version": u.version,
                    "kept": u.kept, "noSol": u.no_sol })
            });
            (3, is.unwrap_or_default())
        };
        count[kind] += 1;
        if is != call["is"] {
            wrong.push(format!("line {}: {}", n + 1, difference(&is, &call["is"], "")));
        }
    }
    println!(
        "{} hashes, {} writes, {} reads, {} uses, {} packs",
        count[0],
        count[1],
        count[2],
        count[3],
        packs.len()
    );
    assert!(count.iter().all(|&c| c > 50), "calls of every kind: {count:?}");
    let first: Vec<_> = wrong.iter().take(5).map(String::as_str).collect();
    assert!(
        wrong.is_empty(),
        "{} calls are answered otherwise, the first:\n{}",
        wrong.len(),
        first.join("\n")
    );
}
