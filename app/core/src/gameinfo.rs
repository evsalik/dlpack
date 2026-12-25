//! gameinfo.gi (L410-525): a hand-written reader of its key/value lines. The pack's file is the base; values are
//! replaced on their lines and lines are commented out, nothing else moves.
use crate::ps::{self, CiMap};
use regex::Regex;
use std::sync::LazyLock;

#[derive(Debug, Clone)]
pub struct Entry {
    /// The blocks the line sits in, "GameInfo/ConVars".
    pub path: String,
    pub key: String,
    pub value: String,
    pub line: usize,
    pub commented: bool,
}

static KV: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"^"?([^"\s{}]+)"?(?:\s+"?([^"]*?)"?)?$"#).expect("regex"));
static TAIL: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\s*//.*$").expect("regex"));
static INDENT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\s*").expect("regex"));

/// Get-GameInfoEntries (L410).
pub fn entries(text: &str) -> Vec<Entry> {
    let mut out = Vec::new();
    let mut path: Vec<String> = Vec::new();
    let mut pending: Option<String> = None;
    for (i, line) in text.split('\n').enumerate() {
        let s = ps::trim(line);
        if s.is_empty() {
            continue;
        }
        let commented = s.starts_with("//");
        let stripped;
        let body = if commented {
            ps::trim(s.trim_start_matches('/'))
        } else {
            stripped = TAIL.replace_all(s, "");
            let body = ps::trim(&stripped);
            if body == "{" {
                path.push(pending.take().unwrap_or_else(|| "?".into()));
                continue;
            }
            if body == "}" {
                path.pop();
                continue;
            }
            body
        };
        let Some(m) = KV.captures(body) else { continue };
        let key = m[1].to_string();
        let Some(value) = m.get(2) else {
            if !commented {
                pending = Some(key);
            }
            continue;
        };
        out.push(Entry {
            path: path.join("/"),
            key,
            value: value.as_str().to_string(),
            line: i,
            commented,
        });
    }
    out
}

/// Select-GameInfoEntry (L454): `name` is a console variable or "Block/Key".
pub fn select<'a>(entries: &'a [Entry], name: &str) -> Vec<&'a Entry> {
    let (section, key) = match name.rfind('/') {
        Some(i) => (&name[..i], &name[i + 1..]),
        None => ("ConVars", name),
    };
    let tail = format!("/{section}");
    entries
        .iter()
        .filter(|e| {
            !e.commented && ps::eq_ci(&e.key, key) && (ps::eq_ci(&e.path, section) || e.path.ends_with(&tail))
        })
        .collect()
}

/// Read-GameInfoValues (L474): the last active line wins.
pub fn values(text: Option<&str>, names: &[String]) -> CiMap<String> {
    let mut out = CiMap::new();
    let Some(text) = text else { return out };
    let entries = entries(text);
    for name in names.iter().filter(|n| !n.is_empty()) {
        if let Some(hit) = select(&entries, name).last() {
            out.insert(name.clone(), hit.value.clone());
        }
    }
    out
}

/// Set-KvLineValue (L488).
fn set_value(line: &str, key: &str, value: &str) -> String {
    let k = regex::escape(key);
    for tail in [r#""[^"]*""#, r#"[^\s"/]+"#] {
        let rx = Regex::new(&format!(r#"(?i)^(\s*"?{k}"?\s+){tail}"#)).expect("regex");
        if let Some(m) = rx.captures(line) {
            return format!(
                "{}\"{}\"{}",
                &m[1],
                value,
                &line[m.get(0).map_or(0, |a| a.end())..]
            );
        }
    }
    line.to_string()
}

/// The game's "Camera FOV", 75 to 90: how wide the view is at a given r_aspectratio. The pack has no line for it.
pub const CAMERA_FOV: &str = "citadel_camera_hero_fov";

/// `text` with a line for `name` behind the one of `after`, unless it has one already or there is no `after`.
pub fn with_line(text: &str, after: &str, name: &str, value: &str) -> String {
    let entries = entries(text);
    let place = select(&entries, after).last().map(|e| e.line);
    let (Some(place), true) = (place, select(&entries, name).is_empty()) else {
        return text.to_string();
    };
    let mut lines: Vec<String> = text.split('\n').map(str::to_string).collect();
    let end = if lines[place].ends_with('\r') { "\r" } else { "" };
    lines.insert(place + 1, format!("{name} \"{value}\"{end}"));
    lines.join("\n")
}

/// Merge-GameInfo (L501): the new text, and the names in `set` the pack file has no line for.
pub fn merge(pack: &str, set: &[(String, String)], comment_out: &[String]) -> (String, Vec<String>) {
    let mut lines: Vec<String> = pack.split('\n').map(str::to_string).collect();
    let entries = entries(pack);
    let mut missing = Vec::new();
    for (name, value) in set {
        let hits = select(&entries, name);
        if hits.is_empty() {
            missing.push(name.clone());
        }
        for h in hits {
            lines[h.line] = set_value(&lines[h.line], &h.key, value);
        }
    }
    for name in comment_out.iter().filter(|n| !n.is_empty()) {
        for h in select(&entries, name) {
            let line = &lines[h.line];
            let indent = INDENT.find(line).map_or(0, |m| m.end());
            lines[h.line] = format!("{}//{}", &line[..indent], &line[indent..]);
        }
    }
    (lines.join("\n"), missing)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replaces_values_and_comments_lines() {
        let pack = "GameInfo\r\n{\r\n\tConVars\r\n\t{\r\n\t\t\"r_farz\"\t\"6000\" // far\r\n\t\tfps_max 0\r\n\t}\r\n}\r\n";
        let (text, missing) = merge(
            pack,
            &[("r_farz".into(), "7000".into()), ("nope".into(), "1".into())],
            &["fps_max".into()],
        );
        assert!(text.contains("\t\t\"r_farz\"\t\"7000\" // far\r\n") && text.contains("\t\t//fps_max 0\r\n"));
        assert_eq!(missing, ["nope"]);
        assert_eq!(values(Some(&text), &["r_farz".into(), "fps_max".into()]).len(), 1);
    }

    #[test]
    fn a_line_is_added_once_and_only_where_it_belongs() {
        let pack = "GameInfo\r\n{\r\n\tConVars\r\n\t{\r\n\t\tr_farz \"6000\"\r\n\t}\r\n}\r\n";
        let text = with_line(pack, "r_farz", "own", "80");
        assert_eq!(text, pack.replace("6000\"\r\n", "6000\"\r\nown \"80\"\r\n"));
        assert_eq!(with_line(&text, "r_farz", "own", "75"), text);
        assert_eq!(with_line(pack, "nope", "own", "80"), pack);
    }
}
